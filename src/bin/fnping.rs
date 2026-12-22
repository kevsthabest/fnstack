#![no_std]
#![no_main]

#[path = "../dos_rt.rs"]
mod dos_rt;

use dos_rt::*;

#[no_mangle]
pub extern "C" fn rust_main() -> u32 {
    if !check_fnstack(0x0081) {
        return 1;
    }
    let mut cmd = [0u8; 128];
    let clen = unsafe { rt_cmdline(cmd.as_mut_ptr()) } as usize;
    let mut args: [&[u8]; 3] = [b""; 3];
    let nargs = split_ws(&cmd[..clen], &mut args);
    if nargs < 1 {
        puts(b"Usage: FNPING <ip|gw> [count]\r\n");
        return 1;
    }
    let target = if args[0] == b"gw" || args[0] == b"GW" {
        let mut cfg = ConfigBlock::new();
        if !get_config(&mut cfg) || cfg.gateway == [0; 4] {
            puts(b"No gateway configured.\r\n");
            return 1;
        }
        cfg.gateway
    } else {
        match parse_ip(args[0]) {
            Some(ip) => ip,
            None => {
                puts(b"Invalid IP.\r\n");
                return 1;
            }
        }
    };
    let count = if nargs >= 2 {
        parse_u16(args[1]).unwrap_or(4).clamp(1, 20)
    } else {
        4
    };
    let tok = match register_dyn() {
        Some(t) => t,
        None => {
            puts(b"Register failed.\r\n");
            return 1;
        }
    };

    let payload = b"FNSTACKv2-PING-0123456789abcdef";
    let mut rx = [0u8; 64];
    let id = 0x464eu16;
    let mut received = 0u32;

    for seq in 1..=count {
        let t0 = ticks();
        let mut req = Req24::new(36);
        req.local_port = id;
        req.peer_port = seq;
        req.peer_ip = target;
        req.set_buf(payload.as_ptr(), payload.len() as u16);
        let (ax, _, _, _, _) = d7(0xd730, tok, 0, &mut req as *mut Req24 as u16);
        if ax != 0 {
            puts(b"Send failed.\r\n");
            continue;
        }
        let mut got = false;
        for _ in 0..4 {
            req = Req24::new(18);
            req.set_buf_mut(rx.as_mut_ptr(), rx.len() as u16);
            let (rax, _, _, _, _) = d7(0xd731, tok, 0, &mut req as *mut Req24 as u16);
            if rax == 0 && req.local_port == id && req.peer_port == seq {
                let rtt = fnstack::elapsed(ticks(), t0);
                puts(b"Reply from ");
                put_ip(req.peer_ip);
                puts(b" seq=");
                put_u32(seq as u32);
                puts(b" rtt=");
                put_u32(rtt);
                puts(b" ticks\r\n");
                received += 1;
                got = true;
                break;
            }
            if rax != 0 && rax != 0xff06 && rax != 0xff07 {
                break;
            }
        }
        if !got {
            puts(b"Request timed out.\r\n");
        }
    }

    unregister(tok);
    puts(b"Sent=");
    put_u32(count as u32);
    puts(b" Received=");
    put_u32(received);
    puts(b"\r\n");
    if received > 0 {
        0
    } else {
        1
    }
}
