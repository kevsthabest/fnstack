#![no_std]
#![no_main]
mod wire;
use wire::*;
const MAX: usize = 1514;
core::arch::global_asm!(include_str!("entry.S"), options(att_syntax));
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop()
    }
}

fn checksum(data: &[u8]) -> u16 {
    let mut sum = 0u32;
    for pair in data.chunks(2) {
        sum += u16::from_be_bytes([pair[0], pair.get(1).copied().unwrap_or(0)]) as u32;
    }
    while sum > 65535 {
        sum = (sum & 65535) + (sum >> 16);
    }
    !(sum as u16)
}
const REQUEST: &[u8] = b"HEALTH\r\n";
const ANSWER: &[u8] = b"OK\r\n";
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Arp,
    Syn,
    Data,
    Fin,
    Done,
    Failed,
}
struct Client {
    phase: Phase,
    peer_fin: bool,
    remote: [u8; 6],
    seq: u32,
    ack: u32,
    last: u32,
    retries: u8,
    received: usize,
    echo: bool,
    pending_ack: bool,
    port: u16,
}
static mut CLIENT: Client = Client {
    phase: Phase::Idle,
    peer_fin: false,
    remote: [0; 6],
    seq: 0,
    ack: 0,
    last: 0,
    retries: 0,
    received: 0,
    echo: false,
    pending_ack: false,
    port: 49151,
};
extern "C" {
    static mac: [u8; 6];
    static local: [u8; 4];
    static peer: [u8; 4];
    static mut tx: Frame;
    static mut result: u16;
}
#[no_mangle]
unsafe extern "C" fn poll(op: u32, now: u32, p: *const u8, len: usize) -> usize {
    let c = &mut *core::ptr::addr_of_mut!(CLIENT);
    if op == 1 {
        c.phase = Phase::Arp;
        c.peer_fin = false;
        c.remote = [0; 6];
        c.retries = 0;
        c.received = 0;
        c.echo = false;
        c.pending_ack = false;
        c.seq = now
            .wrapping_mul(13703)
            .wrapping_add(c.seq)
            .wrapping_add(100003);
        c.port = 49152 | c.port.wrapping_add(1);
        c.ack = 0;
    }

    let r = Route {
        local,
        peer,
        dest: c.remote,
    };
    let input = core::slice::from_raw_parts(p, len);
    let n = c.step(now, input, &mac, r, &mut *core::ptr::addr_of_mut!(tx));
    result = match c.phase {
        Phase::Done if c.peer_fin && c.echo => 1,
        Phase::Failed => 2,
        _ => 0,
    };
    n
}
impl Client {
    fn step(&mut self, now: u32, f: &[u8], m: &[u8; 6], mut r: Route, o: &mut Frame) -> usize {
        use Phase::*;
        if f.len() >= 42
            && f[12..21] == [8, 6, 0, 1, 8, 0, 6, 4, 0]
            && f[6..12] == f[22..28]
            && f[6] & 1 == 0
            && f[6..12] != [0; 6]
            && f[6..12] != *m
            && f[28..32] == r.peer
            && f[38..42] == r.local
        {
            if f[21] == 1 && (f[..6] == *m || f[..6] == [255; 6]) {
                o[..60].fill(0);
                o[..6].copy_from_slice(&f[6..12]);
                o[6..12].copy_from_slice(m);
                o[12..21].copy_from_slice(&f[12..21]);
                o[21] = 2;
                o[22..28].copy_from_slice(m);
                o[28..32].copy_from_slice(&r.local);
                o[32..42].copy_from_slice(&f[22..32]);
                return 60;
            }
            if self.phase == Arp && f[21] == 2 && f[..6] == *m && f[32..38] == *m {
                self.remote.copy_from_slice(&f[6..12]);
                r.dest = self.remote;
                self.phase = Syn;
                self.retries = 0;
            }
        }
        if self.remote != [0; 6] {
            if let Some((proto, t)) = receive(f, m, false, r) {
                if proto == 17 && word(&t[2..]) == 8024 && word(t) != 0 {
                    o[34..34 + t.len()].copy_from_slice(t);
                    put(&mut o[34..], 8024);
                    put(&mut o[36..], word(t));
                    self.echo = true;
                    return route_frame(o, m, false, 17, t.len(), r);
                }
                if proto == 6 && word(t) == 8023 && word(&t[2..]) == self.port {
                    let h = (t[12] >> 4) as usize * 4;
                    let flags = t[13];
                    let seq = long(&t[4..]);
                    let ack = long(&t[8..]);
                    if h >= 20 && h <= t.len() && flags & 4 == 0 && flags & 16 != 0 {
                        if self.phase == Syn
                            && flags & 3 == 2
                            && ack == self.seq.wrapping_add(1)
                            && word(&t[14..]) >= REQUEST.len() as u16
                        {
                            self.seq = ack;
                            self.ack = seq.wrapping_add(1);
                            self.phase = Data;
                            self.retries = 0;
                        } else if self.phase == Data
                            && flags & 2 == 0
                            && ack == self.seq.wrapping_add(REQUEST.len() as u32)
                        {
                            if seq == self.ack {
                                let payload = &t[h..];
                                if !ANSWER[self.received..].starts_with(payload) {
                                    self.phase = Failed;
                                    return 0;
                                }
                                self.received += payload.len();
                                self.ack = self.ack.wrapping_add(payload.len() as u32);
                                if flags & 1 != 0 {
                                    self.peer_fin = true;
                                    self.ack = self.ack.wrapping_add(1);
                                }
                                if self.received == ANSWER.len() {
                                    self.phase = Fin;
                                    self.seq = ack;
                                    self.retries = 0;
                                } else if flags & 1 != 0 {
                                    self.phase = Failed;
                                    return 0;
                                }
                            }
                            if self.phase == Data && (t.len() > h || seq != self.ack) {
                                self.pending_ack = true;
                            }
                        } else if self.phase == Fin
                            && flags & 3 == 1
                            && seq == self.ack
                            && ack == self.seq
                            && !self.peer_fin
                        {
                            // The two FINs crossed. The next ACK still owes our FIN.
                            self.peer_fin = true;
                            self.ack = self.ack.wrapping_add(1);
                            self.pending_ack = true;
                        } else if self.phase == Fin
                            && flags & 2 == 0
                            && seq == self.ack
                            && ack == self.seq.wrapping_add(1)
                        {
                            self.seq = ack;
                            self.phase = Done;
                            if flags & 1 != 0 {
                                self.peer_fin = true;
                                self.ack = self.ack.wrapping_add(1);
                                self.pending_ack = true;
                            }
                        } else if self.phase == Done && flags & 1 != 0 {
                            if seq == self.ack {
                                self.peer_fin = true;
                                self.ack = self.ack.wrapping_add(1);
                            }
                            self.pending_ack = true;
                        }
                    }
                }
            }
        }
        let pure = self.pending_ack;
        self.pending_ack = false;
        if !pure {
            if matches!(self.phase, Idle | Done | Failed) {
                return 0;
            }
            if self.retries > 0 && now.wrapping_sub(self.last) < (19 << (self.retries - 1)) {
                return 0;
            }
            if self.retries >= 6 {
                self.phase = Failed;
                return 0;
            }
            self.last = now;
            self.retries += 1;
        }
        if self.phase == Arp {
            o[..60].fill(0);
            o[..6].fill(255);
            o[6..12].copy_from_slice(m);
            o[12..22].copy_from_slice(&[8, 6, 0, 1, 8, 0, 6, 4, 0, 1]);
            o[22..28].copy_from_slice(m);
            o[28..32].copy_from_slice(&r.local);
            o[38..42].copy_from_slice(&r.peer);
            return 60;
        }
        let t = &mut o[34..];
        t[..20].fill(0);
        put(t, self.port);
        put(&mut t[2..], 8023);
        let skip = if pure && self.phase == Data {
            REQUEST.len() as u32
        } else if pure && self.phase == Fin {
            1
        } else {
            0
        };
        write32(&mut t[4..], self.seq.wrapping_add(skip));
        write32(&mut t[8..], self.ack);
        t[12] = 80;
        put(&mut t[14..], 1460);
        let mut n = 20;
        t[13] = if pure {
            16
        } else {
            match self.phase {
                Syn => 2,
                Data => {
                    n += REQUEST.len();
                    t[20..n].copy_from_slice(REQUEST);
                    24
                }
                Fin => 17,
                _ => return 0,
            }
        };
        route_frame(o, m, false, 6, n, r)
    }
}
