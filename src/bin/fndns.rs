#![no_std]
#![no_main]

#[path = "../dos_rt.rs"]
mod dos_rt;

use dos_rt::*;
use fnstack::dns::{build_query, resolve};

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
        match config_dns_server() {
            Ok(Some(ip)) => ip,
            Ok(None) => {
                puts(b"No DNS server configured.\r\n");
                return 1;
            }
            Err(()) => {
                puts(b"GET_CONFIG failed.\r\n");
                return 1;
            }
        }
    };

    // Pre-validate the name before registering, as this tool always
    // has: an invalid hostname must say so even on a machine where
    // registration would fail. resolve() rebuilds the same query
    // internally; the duplicate build is invisible outside this check.
    let txid = (ticks() as u16) ^ 0x444e;
    let mut scratch = [0u8; 512];
    if build_query(&mut scratch, txid, host).is_none() {
        puts(b"Invalid hostname.\r\n");
        return 1;
    }

    let tok = match register_dyn() {
        Some(t) => t,
        None => {
            puts(b"Register failed.\r\n");
            return 1;
        }
    };
    let mut udp = match D7DnsUdp::open(tok) {
        Some(u) => u,
        None => {
            puts(b"UDP open failed.\r\n");
            unregister(tok);
            return 1;
        }
    };
    let resolved = resolve(&mut udp, server, host, txid);
    udp.close();
    unregister(tok);

    match resolved {
        Ok(ip) => {
            puts(host);
            puts(b" -> ");
            put_ip(ip);
            puts(b"\r\n");
            0
        }
        Err(_) => {
            puts(b"DNS lookup failed.\r\n");
            1
        }
    }
}
