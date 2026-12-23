#![cfg_attr(not(test), no_std)]

pub mod arp;
pub mod config;
pub mod consumers;
pub mod dhcp;
pub mod dns;
pub mod ftp;
pub mod health;
pub mod icmp;
pub mod renew;
pub mod stack;
pub mod tcp;
#[cfg(test)]
mod tests;
pub mod udp;
pub mod wire;

pub const MAX_FRAME: usize = 1514;
pub const BIOS_MIDNIGHT: u32 = 0x1800b0;

pub const ERR_OK: u16 = 0;
pub const ERR_UNSUPPORTED: u16 = 0xff01;
pub const ERR_BUSY: u16 = 0xff02;
pub const ERR_BADARG: u16 = 0xff03;
pub const ERR_BADHANDLE: u16 = 0xff04;
pub const ERR_EXHAUSTED: u16 = 0xff05;
pub const ERR_WOULDBLOCK: u16 = 0xff06;
pub const ERR_TIMEOUT: u16 = 0xff07;
pub const ERR_SHORTBUF: u16 = 0xff08;
pub const ERR_CLOSED: u16 = 0xff09;
pub const ERR_LINK: u16 = 0xff0a;
pub const ERR_DUPLICATE: u16 = 0xff0b;

pub const CAPS_V2: u16 = 0x03ff;

pub fn checksum(data: &[u8]) -> u16 {
    let mut sum = wire::sum(data);
    while sum > 0xffff {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

pub fn elapsed(now: u32, then: u32) -> u32 {
    if now < then {
        now.wrapping_add(BIOS_MIDNIGHT).wrapping_sub(then)
    } else {
        now - then
    }
}

#[inline(never)]
pub fn shift_left(buf: &mut [u8], dst: usize, src: usize, len: usize) {
    let mut i = 0usize;
    while i < len {
        buf[dst + i] = buf[src + i];
        i += 1;
    }
}
