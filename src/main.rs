#![no_std]
#![no_main]
mod wire;
use wire::*;
const MAX: usize = 1514;
// Receive inbox capacity, mirrored by the inbox .space in tcp.S; the
// two must change together or the shared Stream layout shifts.
const INBOX: u16 = 4096;
const TX_MAX: u16 = 1400;
#[cfg(feature = "upper")]
core::arch::global_asm!(".set UPPER, 1");
#[cfg(feature = "telemetry")]
core::arch::global_asm!(".set TELEMETRY, 1");
core::arch::global_asm!(
    include_str!("entry.S"),
    include_str!("udp.S"),
    include_str!("tcp.S"),
    include_str!("wait.S"),
    options(att_syntax)
);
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
mod health;
use health::*;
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
    neighbor: [u8; 6],
    learned: u32,
    asked: Option<u32>,
    seq: u32,
    ack: u32,
    last: u32,
    retries: u8,
    sent: u16,
    public: bool,
    echo: bool,
    pending_ack: bool,
    port: u16,
    adv_win: u16,
    win_t0: u32,
    win_stage: u8,
}
static mut CLIENT: Client = Client {
    phase: Phase::Idle,
    peer_fin: false,
    remote: [0; 6],
    neighbor: [0; 6],
    learned: 0,
    asked: None,
    seq: 0,
    ack: 0,
    last: 0,
    retries: 0,
    sent: 0,
    public: false,
    echo: false,
    pending_ack: false,
    port: 49151,
    adv_win: 0,
    win_t0: 0,
    win_stage: 0,
};
// Packed word layout shared with tcp.S. State 0 connecting, 1 open,
// 2 peer EOF, 3 closed, 4 reset or retry exhaustion.
#[repr(C)]
struct Stream {
    owner: u16,
    dest: u16,
    start: u16,
    state: u16,
    closing: u16,
    update: u16,
    room: u16,
    flight: u16,
    available: u16,
    payload: [u8; TX_MAX as usize],
    inbox: [u8; INBOX as usize],
}
extern "C" {
    static mut stream: Stream;
    static mac: [u8; 6];
    static local: [u8; 4];
    static peer: [u8; 4];
    static mut tx: Frame;
    static mut result: u16;
    static to_port: u16;
    static to_size: u16;
    static udp_port: u16;
    static mut queued: u16;
    static front: u16;
    static mut lost: u16;
    static mut queue: [u8; 2952];
}
fn elapsed(now: u32, then: u32) -> u32 {
    if now < then { now + 0x1800b0 - then } else { now - then }
}

#[no_mangle]
unsafe extern "C" fn poll(op: u32, now: u32, p: *const u8, len: usize) -> usize {
    let c = &mut *core::ptr::addr_of_mut!(CLIENT);
    let st = &mut *core::ptr::addr_of_mut!(stream);
    if op == 1 || st.start != 0 {
        st.start = 0;
        c.public = st.owner != 0;
        if !c.public {
            st.dest = 8023;
        }
        st.state = 0;
        st.closing = 0;
        st.update = 0;
        st.flight = 0;
        st.available = 0;
        st.room = 0;
        c.sent = 0;
        c.phase = Phase::Arp;
        c.peer_fin = false;
        c.remote = [0; 6];
        c.retries = 0;

        c.echo = false;
        c.pending_ack = false;
        c.adv_win = 0;
        c.win_stage = 0;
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
    if op == 3 {
        let o = &mut *core::ptr::addr_of_mut!(tx);
        if c.neighbor == [0; 6] || elapsed(now, c.learned) >= 540 {
            result = 0xff06;
            if c.asked.is_some_and(|last| elapsed(now, last) < 19) {
                return 0;
            }
            c.asked = Some(now);
            let target = if c.neighbor != [0; 6] && elapsed(now, c.learned) < 600 { Some(c.neighbor) } else { None };
            return arp_request(o, &mac, r, target);
        }
        let n = to_size as usize + 8;
        put(&mut o[34..], udp_port);
        put(&mut o[36..], to_port);
        put(&mut o[38..], n as u16);
        result = 0;
        return route_frame(
            o,
            &mac,
            false,
            17,
            n,
            Route {
                dest: c.neighbor,
                ..r
            },
        );
    }
    let input = core::slice::from_raw_parts(p, len);
    let n = c.step(
        st,
        op == 4 || (op == 2 && st.owner == 0) || (c.public && st.owner == 0),
        now,
        input,
        &mac,
        r,
        &mut *core::ptr::addr_of_mut!(tx),
    );
    if c.phase == Phase::Failed {
        st.state = 4
    }
    if c.phase == Phase::Done && c.peer_fin {
        st.state = 3
    }
    result = match c.phase {
        Phase::Done if c.peer_fin && c.echo => 1,
        Phase::Failed => 2,
        _ => 0,
    };
    n
}
// The service lock prevents socket mutation until the deferred callback.
// The packet ISR writes only to the separate raw frame ring.
unsafe fn enqueue(t: &[u8]) {
    if queued == 2 {
        lost = lost.wrapping_add(1);
        return;
    }
    let pos = if queued == 0 { front } else { front ^ 1476 } as usize;
    let slot = &mut (*core::ptr::addr_of_mut!(queue));
    slot[pos..pos + 2].copy_from_slice(&((t.len() - 8) as u16).to_le_bytes());
    slot[pos + 2..pos + 4].copy_from_slice(&word(t).to_le_bytes());
    slot[pos + 4..pos + 4 + t.len() - 8].copy_from_slice(&t[8..]);
    queued += 1;
}

fn arp_request(o: &mut Frame, m: &[u8; 6], r: Route, dst: Option<[u8; 6]>) -> usize {
    o[..60].fill(0);
    match dst {
        Some(t) if t != [0; 6] => o[..6].copy_from_slice(&t),
        _ => o[..6].fill(255),
    }
    o[6..12].copy_from_slice(m);
    o[12..22].copy_from_slice(&[8, 6, 0, 1, 8, 0, 6, 4, 0, 1]);
    o[22..28].copy_from_slice(m);
    o[28..32].copy_from_slice(&r.local);
    o[38..42].copy_from_slice(&r.peer);
    60
}
impl Client {
    fn step(
        &mut self,
        st: &mut Stream,
        idle: bool,
        now: u32,
        f: &[u8],
        m: &[u8; 6],
        mut r: Route,
        o: &mut Frame,
    ) -> usize {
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
            if f[21] == 2 && f[..6] == *m && f[32..38] == *m {
                self.neighbor.copy_from_slice(&f[6..12]);
                self.learned = now;
                self.asked = None;
            }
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
            if !idle && self.phase == Arp && f[21] == 2 && f[..6] == *m && f[32..38] == *m {
                self.remote.copy_from_slice(&f[6..12]);
                r.dest = self.remote;
                self.phase = Syn;
                self.retries = 0;
            }
        }
        // The configured LAN peer may send before the TCP bench starts.
        if unsafe { udp_port } != 0
            && f.len() >= 42
            && f[23] == 17
            && f[6] & 1 == 0
            && f[6..12] != [0; 6]
            && f[6..12] != *m
        {
            let mut src = r;
            src.dest.copy_from_slice(&f[6..12]);
            if let Some((17, t)) = receive(f, m, false, src) {
                // Validated traffic from the peer proves the neighbor
                // mapping is alive, so it refreshes the entry's age.
                // Only the timestamp moves: the MAC is never relearned
                // from a data frame, so a genuinely changed mapping
                // still expires on schedule and re-resolves by ARP.
                // Without this, renewal depended on an ARP reply
                // reaching a foreground pass, which a game loop may
                // never make (0.4b).
                if f[6..12] == self.neighbor {
                    self.learned = now;
                }
                if word(t) != 0 && word(&t[2..]) == unsafe { udp_port } {
                    unsafe { enqueue(t) }
                    return 0;
                }
            }
        }
        if idle {
            return 0;
        }
        if self.remote != [0; 6] {
            if let Some((proto, t)) = receive(f, m, false, r) {
                // Same traffic refresh as the UDP path above (0.4b).
                if f[6..12] == self.neighbor {
                    self.learned = now;
                }
                if !self.public && proto == 17 && word(&t[2..]) == 8024 && word(t) != 0 {
                    o[34..34 + t.len()].copy_from_slice(t);
                    put(&mut o[34..], 8024);
                    put(&mut o[36..], word(t));
                    self.echo = true;
                    return route_frame(o, m, false, 17, t.len(), r);
                }
                if proto == 6 && word(t) == st.dest && word(&t[2..]) == self.port {
                    let h = (t[12] >> 4) as usize * 4;
                    let flags = t[13];
                    let seq = long(&t[4..]);
                    let ack = long(&t[8..]);
                    if h < 20 || h > t.len() {
                        return 0;
                    }
                    if flags & 4 != 0 {
                        if (self.phase == Syn && flags & 16 != 0 && ack == self.seq.wrapping_add(1))
                            || (self.phase != Syn && seq == self.ack)
                        {
                            self.phase = Failed;
                        }
                        return 0;
                    }
                    if flags & 16 != 0 {
                        if self.phase == Syn && flags & 3 == 2 && ack == self.seq.wrapping_add(1) {
                            self.seq = ack;
                            self.ack = seq.wrapping_add(1);
                            self.phase = Data;
                            self.retries = 0;
                            st.room = word(&t[14..]).min(TX_MAX);
                            st.state = 1;
                            if self.public {
                                self.pending_ack = true;
                            } else {
                                st.payload[..REQUEST.len()].copy_from_slice(REQUEST);
                                st.flight = REQUEST.len() as u16;
                            }
                        } else if self.phase == Data && flags & 2 == 0 {
                            let accepted = ack.wrapping_sub(self.seq);
                            if seq != self.ack || accepted > self.sent as u32 {
                                self.pending_ack = true;
                            } else {
                                st.room = word(&t[14..]).min(TX_MAX);
                                if accepted != 0 {
                                    st.payload
                                        .copy_within(accepted as usize..st.flight as usize, 0);
                                    st.flight -= accepted as u16;
                                    self.sent -= accepted as u16;
                                    self.seq = ack;
                                    self.retries = 0;
                                }
                                let payload = &t[h..];
                                let pos = st.available as usize;
                                let end = pos + payload.len();
                                if !self.public && end > HEALTH_LEN {
                                    self.phase = Failed;
                                    return 0;
                                }
                                if end <= INBOX as usize && !self.peer_fin {
                                    st.inbox[pos..end].copy_from_slice(payload);
                                    st.available = end as u16;
                                    self.ack = self.ack.wrapping_add(payload.len() as u32);
                                    // Receive progress is the cancel signal for
                                    // window re-advertisement: the peer is
                                    // sending again, so the update got through.
                                    self.win_stage = 0;
                                    if flags & 1 != 0 {
                                        self.peer_fin = true;
                                        self.ack = self.ack.wrapping_add(1);
                                        st.state = 2;
                                    }
                                    if !self.public {
                                        if end == HEALTH_LEN && st.flight == 0 {
                                            if !valid_health(
                                                st.inbox[..HEALTH_LEN].try_into().unwrap(),
                                            ) {
                                                self.phase = Failed;
                                                return 0;
                                            }
                                            st.closing = 1;
                                        } else if self.peer_fin || payload.contains(&b'\n') {
                                            self.phase = Failed;
                                            return 0;
                                        }
                                    }
                                }
                                self.pending_ack = !payload.is_empty() || flags & 1 != 0;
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
        if self.phase == Data {
            if st.update != 0 {
                st.update = 0;
                let free = INBOX - st.available;
                if st.available == 0 || (free >= TX_MAX && free > self.adv_win) {
                    self.pending_ack = true;
                }
            }
            // Window re-advertisement: a pure ACK that expands the window
            // is fire-and-forget today, and a lost one strands the peer in
            // silly-window avoidance until its persist timer fires seconds
            // later — longer than a consumer's whole transaction budget.
            // Re-send the update at +3/+9/+18 ticks until receive progress
            // (the cancel in the receive path) proves it landed.
            if self.win_stage != 0 {
                const DUE: [u32; 3] = [3, 9, 18];
                if elapsed(now, self.win_t0) >= DUE[(self.win_stage - 1) as usize] {
                    self.pending_ack = true;
                    self.win_stage = if self.win_stage >= 3 {
                        0
                    } else {
                        self.win_stage + 1
                    };
                }
            }
            if st.flight == 0 && st.closing != 0 {
                self.phase = Fin;
                self.retries = 0;
                self.pending_ack = false;
            } else if st.flight == 0 && !self.pending_ack {
                return 0;
            }
        }
        let pure = self.pending_ack;
        self.pending_ack = false;
        if !pure {
            if matches!(self.phase, Idle | Done | Failed) {
                return 0;
            }
            if self.retries > 0 && elapsed(now, self.last) < (19 << (self.retries - 1)) {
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
            let target = if self.remote != [0; 6] && self.retries <= 2 { Some(self.remote) } else { None };
            return arp_request(o, m, r, target);
        }
        let t = &mut o[34..];
        t[..20].fill(0);
        put(t, self.port);
        put(&mut t[2..], st.dest);
        let skip = if pure && self.phase == Data {
            self.sent as u32
        } else if pure && self.phase == Fin {
            1
        } else {
            0
        };
        write32(&mut t[4..], self.seq.wrapping_add(skip));
        write32(&mut t[8..], self.ack);
        t[12] = 80;
        // Tiny-window suppression: while data remains in the inbox, never
        // advertise a small increase (a header-sized read would offer the
        // peer a 16-byte window and arm its silly-window avoidance). Hold
        // the previously advertised value, capped at what is actually
        // free, until at least 128 bytes are free or the inbox drains.
        let free = INBOX - st.available;
        let adv = if free < TX_MAX && st.available != 0 {
            self.adv_win.min(free)
        } else {
            free
        };
        put(&mut t[14..], adv);
        // Any segment carrying a window increase arms re-advertisement;
        // the re-sends themselves recompute the same adv and do not
        // re-arm, so the schedule stays bounded at three.
        if self.phase == Data && adv > self.adv_win {
            self.win_t0 = now;
            self.win_stage = 1;
        }
        self.adv_win = adv;
        let mut n = 20;
        t[13] = if pure {
            16
        } else {
            match self.phase {
                Syn => 2,
                Data => {
                    self.sent = st.flight;
                    n += self.sent as usize;
                    t[20..n].copy_from_slice(&st.payload[..self.sent as usize]);
                    24
                }
                Fin => 17,
                _ => return 0,
            }
        };
        route_frame(o, m, false, 6, n, r)
    }
}
