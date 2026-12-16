// Adapted from FerricNet afb9bd64 src/wire.rs and src/lib.rs.
use crate::MAX;
pub type Frame = [u8; MAX];
#[derive(Clone, Copy)]
pub(crate) struct Route {
    pub local: [u8; 4],
    pub peer: [u8; 4],
    pub dest: [u8; 6],
}
pub fn word(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}
pub fn long(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}
pub fn put(b: &mut [u8], v: u16) {
    b[..2].copy_from_slice(&v.to_be_bytes())
}
pub fn write32(b: &mut [u8], v: u32) {
    b[..4].copy_from_slice(&v.to_be_bytes())
}
fn sum(bytes: &[u8]) -> u32 {
    // Two network words per iteration. Only the final byte needs padding.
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
fn transport(ip: &[u8]) -> u16 {
    let mut n = sum(&ip[12..]) + ip[9] as u32 + (ip.len() - 20) as u32;
    while n > 65535 {
        n = (n >> 16) + (n & 65535)
    }
    !(n as u16)
}
pub(crate) fn receive<'a>(
    f: &'a [u8],
    mac: &[u8; 6],
    boot: bool,
    r: Route,
) -> Option<(u8, &'a [u8])> {
    let h = f.get(..34)?;
    if h[6..12] != r.dest
        || !(h[..6] == *mac || boot && h[..6] == [255; 6])
        || h[12..15] != [8, 0, 69]
        || h[26..30] != r.peer
        || !(h[30..34] == r.local || boot && h[30..34] == [255; 4])
        || h[22] == 0
        || word(&h[20..]) & 0xbfff != 0
        || crate::checksum(&h[14..]) != 0
    {
        return None;
    }
    let n = word(&h[16..]) as usize;
    if !(28..=1500).contains(&n) {
        return None;
    }
    let ip = f.get(14..14 + n)?;
    let body = &ip[20..];
    match h[23] {
        17 if word(&body[4..]) as usize == body.len()
            && (word(&body[6..]) == 0 || transport(ip) == 0) =>
        {
            Some((17, body))
        }
        6 if !boot && body.len() >= 20 && transport(ip) == 0 => Some((6, body)),
        _ => None,
    }
}
pub(crate) fn route_frame(
    out: &mut Frame,
    mac: &[u8; 6],
    boot: bool,
    proto: u8,
    len: usize,
    r: Route,
) -> usize {
    let end = 34 + len;
    out[..34].fill(0);
    out[..6].copy_from_slice(if boot { &[255; 6] } else { &r.dest });
    out[6..12].copy_from_slice(mac);
    out[12..15].copy_from_slice(&[8, 0, 69]);
    put(&mut out[16..], (20 + len) as u16);
    out[20] = 64;
    out[22] = 64;
    out[23] = proto;
    if boot {
        out[30..34].fill(255)
    } else {
        out[26..30].copy_from_slice(&r.local);
        out[30..34].copy_from_slice(&r.peer)
    }
    let ip_ck = crate::checksum(&out[14..34]);
    put(&mut out[24..], ip_ck);
    let pos = if proto == 17 { 40 } else { 50 };
    put(&mut out[pos..], 0);
    let ck = transport(&out[14..end]);
    put(
        &mut out[pos..],
        if proto == 17 && ck == 0 { 65535 } else { ck },
    );
    if end < 60 {
        out[end..60].fill(0)
    }
    end.max(60)
}
