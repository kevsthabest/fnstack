#![no_std]
#![no_main]

#[path = "../dos_rt.rs"]
mod dos_rt;

use dos_rt::*;
use fnstack::dhcp::{
    build_request, parse_reply, DHCPACK, DHCPDISCOVER, DHCPNAK, DHCPOFFER, DHCPREQUEST,
    DHCP_CLIENT_PORT, DHCP_SERVER_PORT,
};

#[no_mangle]
pub extern "C" fn rust_main() -> u32 {
    if !check_fnstack(0x0031) {
        return 1;
    }
    let mut cmd = [0u8; 128];
    let clen = unsafe { rt_cmdline(cmd.as_mut_ptr()) } as usize;
    let mut args: [&[u8]; 2] = [b""; 2];
    let nargs = split_ws(&cmd[..clen], &mut args);

    let mut cfg = ConfigBlock::new();
    if !get_config(&mut cfg) {
        puts(b"GET_CONFIG failed.\r\n");
        return 1;
    }
    let tok = match register_dyn() {
        Some(t) => t,
        None => {
            puts(b"Register failed.\r\n");
            return 1;
        }
    };

    let mut req = Req24::new(0);
    req.local_port = DHCP_CLIENT_PORT;
    let (ax, _, handle, _, _) = d7(0xd710, tok, 0, &mut req as *mut Req24 as u16);
    if ax != 0 {
        puts(b"UDP 68 open failed.\r\n");
        unregister(tok);
        return 1;
    }

    let xid = ticks() ^ 0x464e_3230;
    let mac = cfg.mac;
    let mut pkt = [0u8; 576];
    let dlen = build_request(&mut pkt, DHCPDISCOVER, xid, &mac, None, None);

    let mut ok = false;
    let mut ack_lease = fnstack::dhcp::DhcpLease::empty();

    req = Req24::new(36);
    req.peer_port = DHCP_SERVER_PORT;
    req.peer_ip = [255, 255, 255, 255];
    req.set_buf(pkt.as_ptr(), dlen as u16);
    let (ax, _, _, _, _) = d7(0xd712, tok, handle, &mut req as *mut Req24 as u16);
    if ax == 0 {
        let mut offer = None;
        for _ in 0..8 {
            req = Req24::new(18);
            req.set_buf_mut(pkt.as_mut_ptr(), pkt.len() as u16);
            let (rax, _, _, _, _) = d7(0xd713, tok, handle, &mut req as *mut Req24 as u16);
            if rax == 0 {
                let n = req.actual as usize;
                if let Some(l) = parse_reply(&pkt[..n], xid, &mac) {
                    if l.msg_type == DHCPOFFER {
                        offer = Some(l);
                        break;
                    }
                }
            }
        }
        if let Some(off) = offer {
            let rlen = build_request(
                &mut pkt,
                DHCPREQUEST,
                xid,
                &mac,
                Some(off.yiaddr),
                Some(off.server_id),
            );
            req = Req24::new(36);
            req.peer_port = DHCP_SERVER_PORT;
            req.peer_ip = [255, 255, 255, 255];
            req.set_buf(pkt.as_ptr(), rlen as u16);
            let (ax, _, _, _, _) = d7(0xd712, tok, handle, &mut req as *mut Req24 as u16);
            if ax == 0 {
                for _ in 0..8 {
                    req = Req24::new(18);
                    req.set_buf_mut(pkt.as_mut_ptr(), pkt.len() as u16);
                    let (rax, _, _, _, _) = d7(0xd713, tok, handle, &mut req as *mut Req24 as u16);
                    if rax == 0 {
                        let n = req.actual as usize;
                        if let Some(l) = parse_reply(&pkt[..n], xid, &mac) {
                            if l.msg_type == DHCPACK {
                                ack_lease = l;
                                ok = true;
                                break;
                            }
                            if l.msg_type == DHCPNAK {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    let _ = d7(0xd711, tok, handle, 0);
    unregister(tok);

    if !ok {
        puts(b"DHCP failed.\r\n");
        return 1;
    }

    cfg.local_ip = ack_lease.yiaddr;
    cfg.netmask = ack_lease.netmask;
    cfg.gateway = ack_lease.gateway;
    cfg.dns1 = ack_lease.dns1;
    cfg.dns2 = ack_lease.dns2;
    if !set_config(&mut cfg, true) {
        puts(b"SET_CONFIG failed.\r\n");
        return 1;
    }

    puts(b"DHCP OK ip=");
    put_ip(ack_lease.yiaddr);
    puts(b" mask=");
    put_ip(ack_lease.netmask);
    puts(b" gw=");
    put_ip(ack_lease.gateway);
    puts(b" dns=");
    put_ip(ack_lease.dns1);
    puts(b"\r\n");

    if nargs >= 1 && !args[0].is_empty() && args[0].len() < 64 {
        let mut path = [0u8; 64];
        path[..args[0].len()].copy_from_slice(args[0]);
        let fd = unsafe { rt_create(path.as_ptr()) };
        if fd < 0 {
            puts(b"Lease write failed.\r\n");
            return 1;
        }
        let mut out = [0u8; 160];
        let mut pos = 0usize;
        append_bytes(&mut out, &mut pos, b"PACKETINT 0x60\r\nIPADDR ");
        append_ip(&mut out, &mut pos, ack_lease.yiaddr);
        append_bytes(&mut out, &mut pos, b"\r\nNETMASK ");
        append_ip(&mut out, &mut pos, ack_lease.netmask);
        append_bytes(&mut out, &mut pos, b"\r\nGATEWAY ");
        append_ip(&mut out, &mut pos, ack_lease.gateway);
        if ack_lease.dns1 != [0; 4] {
            append_bytes(&mut out, &mut pos, b"\r\nNAMESERVER ");
            append_ip(&mut out, &mut pos, ack_lease.dns1);
        }
        append_bytes(&mut out, &mut pos, b"\r\n");
        unsafe {
            let _ = rt_write(fd as u32, out.as_ptr(), pos as u32);
            rt_close(fd as u32);
        }
    }
    0
}
