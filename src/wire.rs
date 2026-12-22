// Ethernet, ARP, IPv4, ICMP, UDP, and TCP wire helpers.
use crate::MAX_FRAME;

pub type Frame = [u8; MAX_FRAME];

pub const ETH_TYPE_IPV4: [u8; 2] = [0x08, 0x00];
pub const ETH_TYPE_ARP: [u8; 2] = [0x08, 0x06];
pub const PROTO_ICMP: u8 = 1;
pub const PROTO_TCP: u8 = 6;
pub const PROTO_UDP: u8 = 17;

pub const BCAST_MAC: [u8; 6] = [0xff; 6];
pub const BCAST_IP: [u8; 4] = [0xff; 4];

pub fn word(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

pub fn long(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

pub fn put(b: &mut [u8], v: u16) {
    b[..2].copy_from_slice(&v.to_be_bytes());
}

pub fn write32(b: &mut [u8], v: u32) {
    b[..4].copy_from_slice(&v.to_be_bytes());
}

pub fn sum(bytes: &[u8]) -> u32 {
    let mut blocks = bytes.chunks_exact(4);
    let mut total = 0u32;
    for b in &mut blocks {
        let pair = long(b);
        total += (pair >> 16) + (pair & 0xffff);
    }
    let tail = blocks.remainder();
    if tail.len() >= 2 {
        total += word(tail) as u32;
    }
    if tail.len() & 1 != 0 {
        total += (tail[tail.len() - 1] as u32) << 8;
    }
    total
}

pub fn transport_cksum(ip: &[u8]) -> u16 {
    let mut n = sum(&ip[12..]) + ip[9] as u32 + (ip.len() - 20) as u32;
    while n > 0xffff {
        n = (n >> 16) + (n & 0xffff);
    }
    !(n as u16)
}

pub fn is_unicast_mac(m: &[u8]) -> bool {
    m.len() == 6 && m[0] & 1 == 0 && m != [0; 6]
}

pub fn is_multicast_ip(ip: [u8; 4]) -> bool {
    ip[0] & 0xf0 == 0xe0
}

pub fn multicast_mac(ip: [u8; 4]) -> [u8; 6] {
    [0x01, 0x00, 0x5e, ip[1] & 0x7f, ip[2], ip[3]]
}

#[derive(Clone, Copy)]
pub struct ParsedIp<'a> {
    pub src_mac: [u8; 6],
    pub src_ip: [u8; 4],
    pub dst_ip: [u8; 4],
    pub proto: u8,
    pub payload: &'a [u8],
}

pub fn is_subnet_bcast(ip: [u8; 4], local: [u8; 4], mask: [u8; 4]) -> bool {
    if local == [0; 4] || mask == [0; 4] || mask == [255; 4] {
        return false;
    }
    let mut b = [0u8; 4];
    for i in 0..4 {
        b[i] = (local[i] & mask[i]) | !mask[i];
    }
    ip == b
}

pub fn parse_ipv4<'a>(
    f: &'a [u8],
    my_mac: &[u8; 6],
    my_ip: [u8; 4],
    netmask: [u8; 4],
) -> Option<ParsedIp<'a>> {
    let h = f.get(..34)?;
    if h[12..15] != [0x08, 0x00, 0x45]
        || h[22] == 0
        || word(&h[20..]) & 0xbfff != 0
        || crate::checksum(&h[14..]) != 0
    {
        return None;
    }
    let dst_mac = &h[..6];
    let dst_ip = [h[30], h[31], h[32], h[33]];
    let eth_ok = dst_mac == my_mac
        || dst_mac == BCAST_MAC
        || (is_multicast_ip(dst_ip) && dst_mac == multicast_mac(dst_ip));
    if !eth_ok {
        return None;
    }
    let proto = h[23];
    let ip_ok = if my_ip == [0; 4] {
        // In DHCP /D mode accept broadcast or unicast-MAC UDP replies before lease install.
        proto == PROTO_UDP && (dst_ip == BCAST_IP || dst_mac == my_mac)
    } else {
        dst_ip == my_ip
            || dst_ip == BCAST_IP
            || is_subnet_bcast(dst_ip, my_ip, netmask)
            || is_multicast_ip(dst_ip)
    };
    if !ip_ok {
        return None;
    }
    let n = word(&h[16..]) as usize;
    if !(28..=1500).contains(&n) {
        return None;
    }
    let ip = f.get(14..14 + n)?;
    let body = &ip[20..];
    let valid = match proto {
        PROTO_UDP => {
            body.len() >= 8
                && word(&body[4..]) as usize == body.len()
                && (word(&body[6..]) == 0 || transport_cksum(ip) == 0)
        }
        PROTO_TCP => {
            dst_ip == my_ip && my_ip != [0; 4] && body.len() >= 20 && transport_cksum(ip) == 0
        }
        PROTO_ICMP => {
            dst_ip == my_ip && my_ip != [0; 4] && body.len() >= 8 && crate::checksum(body) == 0
        }
        _ => false,
    };
    if !valid {
        return None;
    }
    let mut src_mac = [0u8; 6];
    src_mac.copy_from_slice(&h[6..12]);
    let src_ip = [h[26], h[27], h[28], h[29]];
    Some(ParsedIp {
        src_mac,
        src_ip,
        dst_ip,
        proto,
        payload: body,
    })
}

pub fn build_ipv4(
    out: &mut Frame,
    src_mac: &[u8; 6],
    dst_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    proto: u8,
    l4_len: usize,
) -> usize {
    let end = 34 + l4_len;
    out[..34].fill(0);
    out[..6].copy_from_slice(dst_mac);
    out[6..12].copy_from_slice(src_mac);
    out[12..15].copy_from_slice(&[0x08, 0x00, 0x45]);
    put(&mut out[16..], (20 + l4_len) as u16);
    out[20] = 64;
    out[22] = 64;
    out[23] = proto;
    out[26..30].copy_from_slice(&src_ip);
    out[30..34].copy_from_slice(&dst_ip);
    let ip_ck = crate::checksum(&out[14..34]);
    put(&mut out[24..], ip_ck);
    match proto {
        PROTO_UDP => {
            put(&mut out[40..], 0);
            let ck = transport_cksum(&out[14..end]);
            put(&mut out[40..], if ck == 0 { 0xffff } else { ck });
        }
        PROTO_TCP => {
            put(&mut out[50..], 0);
            let ck = transport_cksum(&out[14..end]);
            put(&mut out[50..], ck);
        }
        PROTO_ICMP => {
            put(&mut out[36..], 0);
            let ck = crate::checksum(&out[34..end]);
            put(&mut out[36..], ck);
        }
        _ => {}
    }
    if end < 60 {
        out[end..60].fill(0);
    }
    end.max(60)
}

pub fn build_arp(
    out: &mut Frame,
    op: u16,
    src_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_mac: &[u8; 6],
    dst_ip: [u8; 4],
) -> usize {
    out[..60].fill(0);
    if op == 1 {
        out[..6].copy_from_slice(&BCAST_MAC);
    } else {
        out[..6].copy_from_slice(dst_mac);
        out[32..38].copy_from_slice(dst_mac);
    }
    out[6..12].copy_from_slice(src_mac);
    out[12..20].copy_from_slice(&[8, 6, 0, 1, 8, 0, 6, 4]);
    put(&mut out[20..], op);
    out[22..28].copy_from_slice(src_mac);
    out[28..32].copy_from_slice(&src_ip);
    out[38..42].copy_from_slice(&dst_ip);
    60
}
