#![no_std]
#![no_main]

#[path = "../dos_rt.rs"]
mod dos_rt;

use dos_rt::*;
use fnstack::dns::{resolve, valid_hostname};
use fnstack::ftp::{parse_code, parse_pasv};

fn tcp_connect(tok: u16, ip: [u8; 4], port: u16) -> Option<u16> {
    let mut req = Req24::new(72);
    req.local_port = 0;
    req.peer_port = port;
    req.peer_ip = ip;
    let (ax, _, handle, _, _) = d7(0xd720, tok, 0, &mut req as *mut Req24 as u16);
    if ax == 0 {
        Some(handle)
    } else {
        None
    }
}

fn tcp_send_all(tok: u16, handle: u16, data: &[u8]) -> bool {
    let mut off = 0usize;
    while off < data.len() {
        let mut req = Req24::new(72);
        let chunk = (data.len() - off).min(1460) as u16;
        req.set_buf(data[off..].as_ptr(), chunk);
        let (ax, _, _, _, _) = d7(0xd721, tok, handle, &mut req as *mut Req24 as u16);
        if ax != 0 || req.actual == 0 {
            return false;
        }
        off += req.actual as usize;
    }
    true
}

fn tcp_close(tok: u16, handle: u16) {
    let mut req = Req24::new(36);
    let _ = d7(0xd723, tok, handle, &mut req as *mut Req24 as u16);
}

fn read_reply(tok: u16, ctrl: u16, buf: &mut [u8; 256]) -> Option<(u16, usize)> {
    let mut pos = 0usize;
    while pos < buf.len() {
        let mut req = Req24::new(72);
        let mut b = 0u8;
        req.set_buf_mut(&mut b as *mut u8, 1);
        let (ax, _, _, _, _) = d7(0xd722, tok, ctrl, &mut req as *mut Req24 as u16);
        if ax != 0 || req.actual == 0 {
            return None;
        }
        buf[pos] = b;
        pos += 1;
        if b == b'\n' {
            if pos >= 4 && buf[3] == b' ' {
                let code = parse_code(&buf[..pos])?;
                return Some((code, pos));
            }
            // Multi-line continuation: reset for next line.
            pos = 0;
        }
    }
    None
}

fn send_cmd(tok: u16, ctrl: u16, verb: &[u8], arg: &[u8]) -> bool {
    let mut line = [0u8; 160];
    let mut pos = 0usize;
    append_bytes(&mut line, &mut pos, verb);
    if !arg.is_empty() {
        append_bytes(&mut line, &mut pos, b" ");
        append_bytes(&mut line, &mut pos, arg);
    }
    append_bytes(&mut line, &mut pos, b"\r\n");
    tcp_send_all(tok, ctrl, &line[..pos])
}

/// Splits the host argument into the host part (IP literal or
/// hostname — the caller decides which) and the port. Port rules are
/// the ones this tool has always had: `:0` is invalid, no suffix
/// means 21.
fn parse_host_arg(s: &[u8]) -> Option<(&[u8], u16)> {
    if let Some(colon) = s.iter().position(|&b| b == b':') {
        let port = parse_u16(&s[colon + 1..])?;
        if port == 0 {
            return None;
        }
        Some((&s[..colon], port))
    } else {
        Some((s, 21))
    }
}

/// Resolves a hostname through the shared resolver, printing the
/// failure in the same vocabulary FNDNS uses so the tools read as one
/// suite. The UDP channel is closed before returning: the caller's
/// registration stays, its TCP session still has to live under it.
fn resolve_host(tok: u16, name: &[u8]) -> Option<[u8; 4]> {
    let server = match config_dns_server() {
        Ok(Some(ip)) => ip,
        _ => {
            puts(b"No DNS server configured.\r\n");
            return None;
        }
    };
    let mut udp = match D7DnsUdp::open(tok) {
        Some(u) => u,
        None => {
            puts(b"UDP open failed.\r\n");
            return None;
        }
    };
    let txid = (ticks() as u16) ^ 0x444e;
    let resolved = resolve(&mut udp, server, name, txid);
    udp.close();
    match resolved {
        Ok(ip) => Some(ip),
        Err(_) => {
            puts(b"DNS lookup failed.\r\n");
            None
        }
    }
}

fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        if a[i].to_ascii_uppercase() != b[i].to_ascii_uppercase() {
            return false;
        }
    }
    true
}

#[no_mangle]
pub extern "C" fn rust_main() -> u32 {
    if !check_fnstack(0x0119) {
        return 1;
    }
    let mut cmd = [0u8; 128];
    let clen = unsafe { rt_cmdline(cmd.as_mut_ptr()) } as usize;
    let mut args: [&[u8]; 4] = [b""; 4];
    let nargs = split_ws(&cmd[..clen], &mut args);
    if nargs < 2 {
        puts(b"Usage: FNFTP <host[:port]> <LIST|GET|PUT> [remote] [local]\r\n");
        return 1;
    }
    let (host_name, host_port) = match parse_host_arg(args[0]) {
        Some(hp) => hp,
        None => {
            puts(b"Invalid host.\r\n");
            return 1;
        }
    };
    // An IP literal takes the path this tool has always taken. A
    // hostname is gated on syntax here, before any registration, so
    // garbage input fails with the same message at the same point as
    // a bad literal always has; resolution itself happens after
    // registration, below.
    let host_ip = parse_ip(host_name);
    if host_ip.is_none() && !valid_hostname(host_name) {
        puts(b"Invalid host.\r\n");
        return 1;
    }
    let verb = args[1];
    let is_list = eq_ci(verb, b"LIST");
    let is_get = eq_ci(verb, b"GET");
    let is_put = eq_ci(verb, b"PUT");
    if (!is_list && !is_get && !is_put) || ((is_get || is_put) && nargs < 4) {
        puts(b"Invalid FTP command.\r\n");
        return 1;
    }

    let tok = match register_dyn() {
        Some(t) => t,
        None => {
            puts(b"Register failed.\r\n");
            return 1;
        }
    };
    let host_ip = match host_ip {
        Some(ip) => ip,
        None => match resolve_host(tok, host_name) {
            Some(ip) => ip,
            None => {
                unregister(tok);
                return 1;
            }
        },
    };
    let ctrl = match tcp_connect(tok, host_ip, host_port) {
        Some(h) => h,
        None => {
            puts(b"FTP connect failed.\r\n");
            unregister(tok);
            return 1;
        }
    };

    let mut line = [0u8; 256];
    let mut exit_code = 1u32;

    'session: loop {
        match read_reply(tok, ctrl, &mut line) {
            Some((220, _)) => {}
            _ => {
                puts(b"Bad FTP greeting.\r\n");
                break;
            }
        }
        if !send_cmd(tok, ctrl, b"USER", b"anonymous") {
            break;
        }
        match read_reply(tok, ctrl, &mut line) {
            Some((230, _)) => {}
            Some((331, _)) => {
                if !send_cmd(tok, ctrl, b"PASS", b"fnstack@dos") {
                    break;
                }
                match read_reply(tok, ctrl, &mut line) {
                    Some((230, _)) | Some((200, _)) => {}
                    _ => break,
                }
            }
            _ => break,
        }
        if is_get || is_put {
            if !send_cmd(tok, ctrl, b"TYPE", b"I") {
                break;
            }
            match read_reply(tok, ctrl, &mut line) {
                Some((200, _)) => {}
                _ => break,
            }
        }
        if !send_cmd(tok, ctrl, b"PASV", b"") {
            break;
        }
        let (data_ip, data_port) = match read_reply(tok, ctrl, &mut line) {
            Some((227, n)) => match parse_pasv(&line[..n]) {
                Some(ep) => ep,
                None => break,
            },
            _ => break,
        };
        let data = match tcp_connect(tok, data_ip, data_port) {
            Some(h) => h,
            None => {
                puts(b"PASV connect failed.\r\n");
                break;
            }
        };

        let mut xfer = [0u8; 1024];
        if is_list {
            let arg = if nargs >= 3 { args[2] } else { b"" };
            if !send_cmd(tok, ctrl, b"LIST", arg) {
                tcp_close(tok, data);
                break;
            }
            match read_reply(tok, ctrl, &mut line) {
                Some((125, _)) | Some((150, _)) => {}
                _ => {
                    tcp_close(tok, data);
                    break;
                }
            }
            loop {
                let mut req = Req24::new(72);
                req.set_buf_mut(xfer.as_mut_ptr(), xfer.len() as u16);
                let (ax, _, _, _, _) = d7(0xd722, tok, data, &mut req as *mut Req24 as u16);
                if ax == 0 && req.actual > 0 {
                    puts(&xfer[..req.actual as usize]);
                } else {
                    break;
                }
            }
            tcp_close(tok, data);
            if matches!(
                read_reply(tok, ctrl, &mut line),
                Some((226, _)) | Some((250, _))
            ) {
                exit_code = 0;
            }
        } else if is_get {
            let mut path = [0u8; 64];
            if args[3].len() >= 64 {
                tcp_close(tok, data);
                break;
            }
            path[..args[3].len()].copy_from_slice(args[3]);
            let fd = unsafe { rt_create(path.as_ptr()) };
            if fd < 0 {
                puts(b"Local create failed.\r\n");
                tcp_close(tok, data);
                break;
            }
            if !send_cmd(tok, ctrl, b"RETR", args[2]) {
                unsafe { rt_close(fd as u32) };
                tcp_close(tok, data);
                break;
            }
            match read_reply(tok, ctrl, &mut line) {
                Some((125, _)) | Some((150, _)) => {}
                _ => {
                    unsafe { rt_close(fd as u32) };
                    tcp_close(tok, data);
                    break;
                }
            }
            let mut write_ok = true;
            loop {
                let mut req = Req24::new(72);
                req.set_buf_mut(xfer.as_mut_ptr(), xfer.len() as u16);
                let (ax, _, _, _, _) = d7(0xd722, tok, data, &mut req as *mut Req24 as u16);
                if ax == 0 && req.actual > 0 {
                    let w = unsafe { rt_write(fd as u32, xfer.as_ptr(), req.actual as u32) };
                    if w != req.actual as i32 {
                        write_ok = false;
                        break;
                    }
                } else if ax == 0xff09 {
                    break;
                } else {
                    write_ok = false;
                    break;
                }
            }
            unsafe { rt_close(fd as u32) };
            tcp_close(tok, data);
            if write_ok
                && matches!(
                    read_reply(tok, ctrl, &mut line),
                    Some((226, _)) | Some((250, _))
                )
            {
                puts(b"FTP GET OK\r\n");
                exit_code = 0;
            }
        } else {
            // PUT takes the same argument order as GET and as the
            // usage line states: [remote] [local]. This branch
            // originally had the two transposed — it opened the
            // remote name as the local file and sent the local path
            // as the STOR name. GET-only emulator coverage let it
            // survive until the first live leg (2026-12-23), where
            // the open failed silently against a real directory.
            let mut path = [0u8; 64];
            if args[3].len() >= 64 {
                tcp_close(tok, data);
                break;
            }
            path[..args[3].len()].copy_from_slice(args[3]);
            let fd = unsafe { rt_open_ro(path.as_ptr()) };
            if fd < 0 {
                puts(b"Local file not found.\r\n");
                tcp_close(tok, data);
                break;
            }
            if !send_cmd(tok, ctrl, b"STOR", args[2]) {
                unsafe { rt_close(fd as u32) };
                tcp_close(tok, data);
                break;
            }
            match read_reply(tok, ctrl, &mut line) {
                Some((125, _)) | Some((150, _)) => {}
                _ => {
                    unsafe { rt_close(fd as u32) };
                    tcp_close(tok, data);
                    break;
                }
            }
            let mut send_ok = true;
            loop {
                let r = unsafe { rt_read(fd as u32, xfer.as_mut_ptr(), xfer.len() as u32) };
                if r < 0 {
                    send_ok = false;
                    break;
                }
                if r == 0 {
                    break;
                }
                if !tcp_send_all(tok, data, &xfer[..r as usize]) {
                    send_ok = false;
                    break;
                }
            }
            unsafe { rt_close(fd as u32) };
            tcp_close(tok, data);
            if send_ok
                && matches!(
                    read_reply(tok, ctrl, &mut line),
                    Some((226, _)) | Some((250, _))
                )
            {
                puts(b"FTP PUT OK\r\n");
                exit_code = 0;
            }
        }
        let _ = send_cmd(tok, ctrl, b"QUIT", b"");
        let _ = read_reply(tok, ctrl, &mut line);
        break 'session;
    }

    tcp_close(tok, ctrl);
    unregister(tok);
    exit_code
}
