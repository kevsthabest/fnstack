#![no_std]
#![no_main]

use fnstack::config::{CONFIG_BLOCK_LEN, STATS_BLOCK_LEN};
use fnstack::icmp::ICMP_MAX_PAYLOAD;
use fnstack::stack::Stack;
use fnstack::tcp::{Phase, TCP_POOL_BYTES, TCP_TIERS};
use fnstack::udp::{UdpMeta, UDP_MAX_PAYLOAD, UDP_POOL_BYTES};
use fnstack::wire::Frame;
use fnstack::{ERR_BADARG, ERR_BADHANDLE, ERR_CLOSED, ERR_OK, ERR_SHORTBUF, ERR_WOULDBLOCK};

// Keep UPPER and TELEMETRY .set directives in ONE global_asm block (see 0.4d note).
#[cfg(all(feature = "upper", feature = "telemetry"))]
core::arch::global_asm!(".set UPPER, 1\n.set TELEMETRY, 1");
#[cfg(all(feature = "upper", not(feature = "telemetry")))]
core::arch::global_asm!(".set UPPER, 1");
#[cfg(all(feature = "telemetry", not(feature = "upper")))]
core::arch::global_asm!(".set TELEMETRY, 1");

core::arch::global_asm!(
    include_str!("entry.S"),
    include_str!("api.S"),
    include_str!("wait.S"),
    options(att_syntax)
);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop()
    }
}

#[repr(C)]
pub struct ApiBox {
    pub op: u16,       // +0
    pub bx: u16,       // +2
    pub cx: u16,       // +4
    pub a1: u16,       // +6
    pub a2: u16,       // +8
    pub a3: u16,       // +10
    pub a4: u16,       // +12
    pub a5: u16,       // +14
    pub ip: [u8; 4],   // +16
    pub now: u32,      // +20
    pub chain: u8,     // +24
    pub post_pump: u8, // +25
    pub pad: u16,      // +26
    pub buf: [u8; 64], // +28..92
}

static mut STACK: Stack = Stack::new();
static mut UDP_POOL: [u8; UDP_POOL_BYTES] = [0; UDP_POOL_BYTES];
static mut TCP_POOL: [u8; TCP_POOL_BYTES] = [0; TCP_POOL_BYTES];
static mut SCRATCH_META: UdpMeta = UdpMeta {
    offset: 0,
    len: 0,
    src_port: 0,
    src_ip: [0; 4],
};

extern "C" {
    static mac: [u8; 6];
    static cfg_local: [u8; 4];
    static cfg_peer: [u8; 4];
    static cfg_mask: [u8; 4];
    static cfg_gateway: [u8; 4];
    static cfg_dns1: [u8; 4];
    static cfg_dns2: [u8; 4];
    static dhcp_flag: u8;
    static mut tx: Frame;
    static mut result: u16;
    static mut tx_more: u8;
    static mut cb_count_asm: u8;
    static mut idle_flag_asm: u8;
    static mut tcp_active_asm: u8;
    static mut tick_tcp_skip_asm: u8;
    static mut rx_drops_ctr: u32;
    static mut tx_frames_ctr: u32;
    static mut consumers_asm: u16;
    static to_owner: u16;
    static to_handle: u16;
    static to_port: u16;
    static to_size: u16;
    static to_id: u16;
    static to_seq: u16;
    static to_dst: [u8; 4];
    static mut api_box: ApiBox;
}

#[inline(always)]
unsafe fn st() -> &'static mut Stack {
    &mut *core::ptr::addr_of_mut!(STACK)
}

#[inline(always)]
unsafe fn upool() -> &'static mut [u8; UDP_POOL_BYTES] {
    &mut *core::ptr::addr_of_mut!(UDP_POOL)
}

#[inline(always)]
unsafe fn tpool() -> &'static mut [u8; TCP_POOL_BYTES] {
    &mut *core::ptr::addr_of_mut!(TCP_POOL)
}

#[inline(never)]
unsafe fn sync_flags() {
    let s = st();
    cb_count_asm = s.udp.cb_count;
    idle_flag_asm = s.has_idle_work() as u8;
    let pub_tcp = s.tcp.active_stream_count();
    tcp_active_asm = pub_tcp;
    tick_tcp_skip_asm = pub_tcp | (if s.test_active { 1 } else { 0 });
    consumers_asm = s.consumers.bitmap();
}

#[link_section = ".init"]
#[no_mangle]
unsafe extern "C" fn stack_init() {
    let s = st();
    s.mac = mac;
    s.dhcp_mode = dhcp_flag != 0;
    if s.dhcp_mode {
        s.cfg.local_ip = [0; 4];
        s.cfg.netmask = [0; 4];
        s.cfg.gateway = [0; 4];
        s.cfg.dns1 = [0; 4];
        s.cfg.dns2 = [0; 4];
    } else {
        s.cfg.local_ip = cfg_local;
        s.cfg.netmask = cfg_mask;
        s.cfg.gateway = cfg_gateway;
        s.cfg.dns1 = cfg_dns1;
        s.cfg.dns2 = cfg_dns2;
    }
    s.cfg.peer_ip = cfg_peer;
    sync_flags();
}

/// Core packet/TX pump called by `entry.S` on the private stack.
/// `op`: 0 foreground, 1 start /T, 2 idle, 3 D712 UDP send, 4 tick RX-only,
///       5 TX continuation burst, 6 D730 ICMP send, 7 gratuitous ARP, 8 D726 RST abort.
#[no_mangle]
unsafe extern "C" fn poll(op: u32, now: u32, p: *const u8, len: usize) -> usize {
    let s = st();
    let o = &mut *core::ptr::addr_of_mut!(tx);
    tx_more = 0;

    let frame_len = match op {
        1 => {
            if let Err(e) = s.start_test(now) {
                result = e;
                sync_flags();
                return 0;
            }
            let (n, more) = s.step(false, now, &[], upool(), tpool(), o);
            tx_more = more as u8;
            result = s.test_status();
            n
        }
        3 => {
            let (n, err) = s.send_udp_op(
                to_owner,
                to_handle,
                to_dst,
                to_port,
                to_size as usize,
                now,
                o,
            );
            result = err;
            n
        }
        5 => {
            let (n, more) =
                s.tcp
                    .drive_tx(now, &s.cfg, &mut s.arp, &s.mac, tpool(), o, &mut s.stats);
            tx_more = more as u8;
            result = s.test_status();
            n
        }
        6 => {
            let (n, err) = s.send_ping_op(to_id, to_seq, to_dst, to_size as usize, now, o);
            result = err;
            n
        }
        7 => {
            result = ERR_OK;
            s.send_gratuitous_arp(o)
        }
        8 => {
            result = ERR_OK;
            if s.tcp.abort_prepare(to_owner, to_handle).is_some() {
                let (n, _) =
                    s.tcp
                        .drive_tx(now, &s.cfg, &mut s.arp, &s.mac, tpool(), o, &mut s.stats);
                n
            } else {
                0
            }
        }
        _ => {
            let input = if len > 0 {
                core::slice::from_raw_parts(p, len)
            } else {
                &[]
            };
            let (n, more) = s.step(op == 4, now, input, upool(), tpool(), o);
            tx_more = more as u8;
            result = s.test_status();
            n
        }
    };
    sync_flags();
    frame_len
}

/// Consolidated API entry point called by `api.S` and `wait.S` via shared `api_box`.
#[no_mangle]
unsafe extern "C" fn api_dispatch() -> u32 {
    let s = st();
    let b = &mut *core::ptr::addr_of_mut!(api_box);
    let res: u16 = match b.op {
        0x02 => match s.consumers.register(b.cx) {
            Ok(tok) => {
                b.a1 = tok;
                ERR_OK
            }
            Err(e) => e,
        },
        0x03 => {
            let busy = s.owner_busy(b.bx);
            s.consumers.unregister(b.bx, busy)
        }
        0x05 => {
            s.get_config(&mut *(b.buf.as_mut_ptr() as *mut [u8; CONFIG_BLOCK_LEN]));
            ERR_OK
        }
        0x06 => match s.set_config(&*(b.buf.as_ptr() as *const [u8; CONFIG_BLOCK_LEN])) {
            Ok(garp) => {
                b.a1 = garp as u16;
                ERR_OK
            }
            Err(e) => e,
        },
        0x07 => {
            s.stats.rx_drops = rx_drops_ctr;
            s.stats.tx_frames = tx_frames_ctr;
            s.get_stats(&mut *(b.buf.as_mut_ptr() as *mut [u8; STATS_BLOCK_LEN]));
            ERR_OK
        }
        0x28 => {
            let secs = u32::from_le_bytes([b.buf[4], b.buf[5], b.buf[6], b.buf[7]]);
            let mut sid = [0u8; 4];
            sid.copy_from_slice(&b.buf[8..12]);
            if secs == 0 || s.cfg.local_ip == [0; 4] {
                ERR_BADARG
            } else {
                s.renew.arm(b.now, secs, sid);
                ERR_OK
            }
        }
        0x29 => {
            let (state, secs, sid, next, left) = s.renew.status(b.now);
            b.buf[0..2].copy_from_slice(&20u16.to_le_bytes());
            b.buf[2] = state;
            b.buf[3] = s.renew.pending as u8;
            b.buf[4..8].copy_from_slice(&secs.to_le_bytes());
            b.buf[8..12].copy_from_slice(&sid);
            b.buf[12..16].copy_from_slice(&next.to_le_bytes());
            b.buf[16..20].copy_from_slice(&left.to_le_bytes());
            ERR_OK
        }
        0x2a => {
            s.renew.force(b.now);
            ERR_OK
        }
        0x10 => match s.udp.open(b.bx, b.a1, b.a2, b.a3) {
            Ok(h) => {
                b.a1 = h;
                ERR_OK
            }
            Err(e) => e,
        },
        0x11 => s.udp.close(b.bx, b.cx, upool()),
        0x12 => {
            if s.udp.find(b.bx, b.cx).is_none() {
                ERR_BADHANDLE
            } else if b.a1 == 0 || b.a2 as usize > UDP_MAX_PAYLOAD || s.cfg.next_hop(b.ip).is_none()
            {
                ERR_BADARG
            } else {
                ERR_OK
            }
        }
        0x13 => match s.udp.find(b.bx, b.cx) {
            None => ERR_BADHANDLE,
            Some(slot) => match s.udp.peek_socket(slot, upool()) {
                None => ERR_WOULDBLOCK,
                Some(meta) => {
                    b.a1 = meta.len;
                    if (b.a2 as usize) < meta.len as usize {
                        ERR_SHORTBUF
                    } else {
                        SCRATCH_META = meta;
                        b.a2 = meta.src_port;
                        b.ip = meta.src_ip;
                        b.a3 = slot as u16;
                        b.a4 = (core::ptr::addr_of!(UDP_POOL) as usize + meta.offset) as u16;
                        ERR_OK
                    }
                }
            },
        },
        0x14 => {
            s.udp.remove_meta(b.a3 as usize, SCRATCH_META, upool());
            ERR_OK
        }
        0x20 => {
            if s.test_active && s.test_status() != 0 {
                s.test_active = false;
                s.tcp.streams[0].clear();
            }
            match s
                .tcp
                .connect_start_or_poll(b.bx, b.a1, b.a2, b.ip, &s.cfg, b.now)
            {
                Ok(h) => {
                    b.a1 = h;
                    ERR_OK
                }
                Err(e) => e,
            }
        }
        0x81 => {
            let mut found = None;
            for (i, st) in s.tcp.streams.iter().enumerate() {
                if st.public
                    && !st.claimed
                    && st.listen_handle == 0
                    && st.owner == b.bx
                    && st.peer_ip == b.ip
                    && st.peer_port == b.a2
                    && st.phase != Phase::Free
                {
                    found = Some(i);
                    break;
                }
            }
            match found {
                Some(slot) => match s.tcp.finish_connect_poll(slot) {
                    Ok(h) => {
                        b.a1 = h;
                        ERR_OK
                    }
                    Err(e) => e,
                },
                None => ERR_WOULDBLOCK,
            }
        }
        0x82 => match s.tcp.find_stream(b.bx, b.cx) {
            None => ERR_BADHANDLE,
            Some(slot) => {
                let st_ref = &s.tcp.streams[slot];
                if b.a1 == 0 {
                    ERR_BADARG
                } else if st_ref.phase != Phase::Data || st_ref.closing {
                    ERR_CLOSED
                } else {
                    let (_, tx_cap) = TCP_TIERS[slot];
                    let tx_free = tx_cap.saturating_sub(st_ref.tx_len as usize);
                    let win_room =
                        (st_ref.peer_win as usize).saturating_sub(st_ref.tx_len as usize);
                    let room = tx_free.min(win_room);
                    if room == 0 {
                        ERR_WOULDBLOCK
                    } else {
                        let n = (b.a1 as usize).min(room);
                        let base = fnstack::tcp::tier_tx_offset(slot);
                        let tail = (st_ref.tx_head as usize + st_ref.tx_len as usize) % tx_cap;
                        let first = n.min(tx_cap - tail);
                        let pool_ptr = core::ptr::addr_of_mut!(TCP_POOL) as u16;
                        b.a1 = n as u16;
                        b.a2 = pool_ptr.wrapping_add((base + tail) as u16);
                        b.a3 = first as u16;
                        b.a4 = pool_ptr.wrapping_add(base as u16);
                        b.a5 = slot as u16;
                        ERR_OK
                    }
                }
            }
        },
        0x88 => {
            s.tcp.streams[b.a5 as usize].tx_len += b.a1;
            ERR_OK
        }
        0x83 => match s.tcp.find_stream(b.bx, b.cx) {
            None => ERR_BADHANDLE,
            Some(slot) => {
                let st_ref = &s.tcp.streams[slot];
                if b.a1 == 0 {
                    ERR_BADARG
                } else if st_ref.rx_len == 0 {
                    if st_ref.phase == Phase::Data && !st_ref.peer_fin {
                        ERR_WOULDBLOCK
                    } else {
                        ERR_CLOSED
                    }
                } else {
                    let (rx_cap, _) = TCP_TIERS[slot];
                    let n = (b.a1 as usize).min(st_ref.rx_len as usize);
                    let base = fnstack::tcp::tier_rx_offset(slot);
                    let head = st_ref.rx_head as usize;
                    let first = n.min(rx_cap - head);
                    let pool_ptr = core::ptr::addr_of!(TCP_POOL) as u16;
                    b.a1 = n as u16;
                    b.a2 = pool_ptr.wrapping_add((base + head) as u16);
                    b.a3 = first as u16;
                    b.a4 = pool_ptr.wrapping_add(base as u16);
                    ERR_OK
                }
            }
        },
        0x89 => {
            if let Some(slot) = s.tcp.find_stream(b.bx, b.cx) {
                let (rx_cap, _) = TCP_TIERS[slot];
                let st_ref = &mut s.tcp.streams[slot];
                st_ref.rx_head = ((st_ref.rx_head as usize + b.a1 as usize) % rx_cap) as u16;
                st_ref.rx_len -= b.a1;
                st_ref.win_update = true;
            }
            ERR_OK
        }
        0x23 => s.tcp.close_handle(b.bx, b.cx),
        0x84 => s.tcp.finish_close_poll(b.bx, b.cx),
        0x24 => match s.tcp.listen(b.bx, b.a1) {
            Ok(h) => {
                b.a1 = h;
                ERR_OK
            }
            Err(e) => e,
        },
        0x85 => match s.tcp.accept(b.bx, b.cx) {
            Ok((h, port, ip)) => {
                b.a1 = h;
                b.a2 = port;
                b.ip = ip;
                ERR_OK
            }
            Err(e) => e,
        },
        0x27 => match s.tcp.info(b.bx, b.cx) {
            Ok((state, pport, pip, rx_avail, tx_free)) => {
                b.a1 = state;
                b.a2 = pport;
                b.ip = pip;
                b.a3 = rx_avail;
                b.a4 = tx_free;
                ERR_OK
            }
            Err(e) => e,
        },
        0x30 => {
            if b.a1 as usize > ICMP_MAX_PAYLOAD
                || !s.cfg.is_valid_unicast_dst(b.ip)
                || s.cfg.next_hop(b.ip).is_none()
            {
                ERR_BADARG
            } else {
                ERR_OK
            }
        }
        0x86 => match s.icmp.peek() {
            None => ERR_WOULDBLOCK,
            Some(r) => {
                b.a1 = r.len;
                if (b.a2 as usize) < r.len as usize {
                    ERR_SHORTBUF
                } else {
                    b.a2 = r.id;
                    b.a3 = r.seq;
                    b.ip = r.src_ip;
                    core::ptr::copy_nonoverlapping(
                        r.data.as_ptr(),
                        b.buf.as_mut_ptr(),
                        r.len as usize,
                    );
                    ERR_OK
                }
            }
        },
        0x8a => {
            let _ = s.icmp.pop();
            ERR_OK
        }
        0xfc => {
            if s.consumers.is_valid(b.bx) {
                ERR_OK
            } else {
                ERR_BADHANDLE
            }
        }
        0xfd => {
            s.udp.reset_notifications();
            ERR_OK
        }
        0xfe => match s.udp.next_notification() {
            Some((_slot, owner, handle, off, seg)) => {
                b.a1 = owner;
                b.a2 = handle;
                b.a3 = off;
                b.a4 = seg;
                1
            }
            None => 0,
        },
        0xff => {
            if b.a1 == 0xd720 {
                s.tcp.cancel_pending_connect(b.bx, b.ip, b.a2);
            } else if b.a1 == 0xd723 {
                s.tcp.force_release(b.bx, b.cx);
            }
            ERR_OK
        }
        _ => fnstack::ERR_UNSUPPORTED,
    };
    sync_flags();
    res as u32
}
