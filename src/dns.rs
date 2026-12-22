// Minimal RFC 1035 DNS A-record query/response codec with pointer compression (no_std, zero heap).
pub const DNS_PORT: u16 = 53;

/// Encodes a standard recursive A-record query for `name` (e.g. b"example.com") into `out`.
/// Returns byte length or `None` if name is invalid or buffer is too small.
pub fn build_query(out: &mut [u8], txid: u16, name: &[u8]) -> Option<usize> {
    if name.is_empty() || out.len() < 18 {
        return None;
    }
    out[..12].fill(0);
    out[0..2].copy_from_slice(&txid.to_be_bytes());
    out[2] = 0x01; // RD=1
    out[5] = 1; // QDCOUNT=1
    let mut pos = 12;
    for label in name.split(|&b| b == b'.') {
        if label.is_empty() {
            continue;
        }
        if label.len() > 63 || pos + 1 + label.len() + 5 > out.len() {
            return None;
        }
        out[pos] = label.len() as u8;
        pos += 1;
        out[pos..pos + label.len()].copy_from_slice(label);
        pos += label.len();
    }
    if pos == 12 {
        return None;
    }
    out[pos] = 0; // root label
    out[pos + 1..pos + 5].copy_from_slice(&[0, 1, 0, 1]); // QTYPE=A, QCLASS=IN
    Some(pos + 5)
}

fn skip_name(pkt: &[u8], mut pos: usize) -> Option<usize> {
    let mut jumps = 0;
    loop {
        if pos >= pkt.len() || jumps > 16 {
            return None;
        }
        let len = pkt[pos];
        if len == 0 {
            return Some(pos + 1);
        }
        if len & 0xc0 == 0xc0 {
            if pos + 1 >= pkt.len() {
                return None;
            }
            return Some(pos + 2);
        }
        if len & 0xc0 != 0 {
            return None;
        }
        pos += 1 + len as usize;
        jumps += 1;
    }
}

/// Parses a DNS response and returns the first IPv4 A record matching `txid`.
pub fn parse_a_record(pkt: &[u8], expected_txid: u16) -> Option<[u8; 4]> {
    if pkt.len() < 12 {
        return None;
    }
    let txid = u16::from_be_bytes([pkt[0], pkt[1]]);
    let flags = u16::from_be_bytes([pkt[2], pkt[3]]);
    if txid != expected_txid || flags & 0x8000 == 0 || flags & 0x000f != 0 {
        return None;
    }
    let qdcount = u16::from_be_bytes([pkt[4], pkt[5]]) as usize;
    let ancount = u16::from_be_bytes([pkt[6], pkt[7]]) as usize;
    let mut pos = 12;
    for _ in 0..qdcount {
        pos = skip_name(pkt, pos)?;
        if pos + 4 > pkt.len() {
            return None;
        }
        pos += 4;
    }
    for _ in 0..ancount {
        pos = skip_name(pkt, pos)?;
        if pos + 10 > pkt.len() {
            return None;
        }
        let rtype = u16::from_be_bytes([pkt[pos], pkt[pos + 1]]);
        let rclass = u16::from_be_bytes([pkt[pos + 2], pkt[pos + 3]]);
        let rdlen = u16::from_be_bytes([pkt[pos + 8], pkt[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > pkt.len() {
            return None;
        }
        if rtype == 1 && rclass == 1 && rdlen == 4 {
            return Some([pkt[pos], pkt[pos + 1], pkt[pos + 2], pkt[pos + 3]]);
        }
        pos += rdlen;
    }
    None
}
