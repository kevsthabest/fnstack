#![no_std]
#![no_main]

#[path = "../dos_rt.rs"]
mod dos_rt;

use dos_rt::*;
use fnstack::dns::{build_query, parse_a_record, DNS_PORT};

#[no_mangle]
pub extern "C" fn rust_main() -> u32 {
    if !check_fnstack(0x0031) {
        return 1;
    }
    let mut cmd = [0u8; 128];
    let clen = unsafe { rt_cmdline(cmd.as_mut_ptr()) } as usize;
    let mut args: [&[u8]; 3] = [b""; 3];
    let nargs = split_ws(&cmd[..clen], &mut args);
    if nargs < 1 {
        puts(b"Usage: FNDNS <hostname> [server_ip]\r\n");
        return 1;
    }
    let host = args[0];
    let server = if nargs >= 2 {
        match parse_ip(args[1]) {
            Some(ip) => ip,
            None => {
                puts(b"Invalid DNS server IP.\r\n");
                return 1;
            }
        }
    } else {
        let mut cfg = ConfigBlock::new();
        if !get_config(&mut cfg) {
            puts(b"GET_CONFIG failed.\r\n");
            return 1;
        }
        if cfg.dns1 != [0; 4] {
            cfg.dns1
        } else if cfg.dns2 != [0; 4] {
            cfg.dns2
        } else {
            puts(b"No DNS server configured.\r\n");
            return 1;
        }
    };

    let mut pkt = [0u8; 512];
    let txid = (ticks() as u16) ^ 0x444e;
    let qlen = match build_query(&mut pkt, txid, host) {
        Some(n) => n,
        None => {
            puts(b"Invalid hostname.\r\n");
            return 1;
        }
    };

    let tok = match register_dyn() {
        Some(t) => t,
        None => {
            puts(b"Register failed.\r\n");
            return 1;
        }
    };
    let mut req = Req24::new(0);
    req.local_port = 0; // ephemeral
    let (ax, _, handle, _, _) = d7(0xd710, tok, 0, &mut req as *mut Req24 as u16);
    if ax != 0 {
        puts(b"UDP open failed.\r\n");
        unregister(tok);
        return 1;
    }

    let mut resolved = None;
    req = Req24::new(54);
    req.peer_port = DNS_PORT;
    req.peer_ip = server;
    req.set_buf(pkt.as_ptr(), qlen as u16);
    let (ax, _, _, _, _) = d7(0xd712, tok, handle, &mut req as *mut Req24 as u16);
    if ax == 0 {
        for _ in 0..4 {
            req = Req24::new(36);
            req.set_buf_mut(pkt.as_mut_ptr(), pkt.len() as u16);
            let (rax, _, _, _, _) = d7(0xd713, tok, handle, &mut req as *mut Req24 as u16);
            if rax == 0 {
                let n = req.actual as usize;
                if let Some(ip) = parse_a_record(&pkt[..n], txid) {
                    resolved = Some(ip);
                    break;
                }
            }
        }
    }

    let _ = d7(0xd711, tok, handle, 0);
    unregister(tok);

    match resolved {
        Some(ip) => {
            puts(host);
            puts(b" -> ");
            put_ip(ip);
            puts(b"\r\n");
            0
        }
        None => {
            puts(b"DNS lookup failed.\r\n");
            1
        }
    }
}
