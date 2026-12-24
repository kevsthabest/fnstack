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

/// Datagram transport driven by `resolve`. The seam exists so the
/// exchange policy lives in exactly one place while this module stays
/// free of OS and stack calls: the resident stack links this crate,
/// and a resolver that calls DOS or INT 2Fh has no business in it.
/// Callers plug in their own channel (the DOS tools use the `D7DnsUdp`
/// adapter in `dos_rt.rs`) and own its lifecycle, because only the
/// caller knows when its registration may die relative to its session.
pub trait DnsUdp {
    /// Send one datagram to `server:DNS_PORT`; `false` = transport error.
    fn send_to(&mut self, server: [u8; 4], pkt: &[u8]) -> bool;
    /// Poll once for a received datagram; `Some(n)` = `n` valid bytes in `buf`.
    fn recv(&mut self, buf: &mut [u8]) -> Option<usize>;
}

/// Why a resolution failed. One vocabulary for every client, so tools
/// can map outcomes to their own messages without re-deriving causes
/// from transport return codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// `build_query` rejected the name.
    InvalidName,
    /// The transport refused the query datagram.
    SendFailed,
    /// Polls exhausted with no usable A record.
    NoAnswer,
}

/// Resolves `name` to an IPv4 address through `server` — the exchange
/// FNDNS ran inline before this was factored out, with its behaviour
/// preserved exactly: the query is sent once, then receive is polled
/// up to 4 times and every datagram is parsed, because a stray or
/// stale datagram must not spend the whole budget; the first datagram
/// whose TXID matches and that carries an A record wins. The TXID is
/// a parameter rather than generated here so this module needs no
/// clock source; callers pass FNDNS's existing derivation.
pub fn resolve(
    udp: &mut impl DnsUdp,
    server: [u8; 4],
    name: &[u8],
    txid: u16,
) -> Result<[u8; 4], ResolveError> {
    let mut pkt = [0u8; 512];
    let qlen = match build_query(&mut pkt, txid, name) {
        Some(n) => n,
        None => return Err(ResolveError::InvalidName),
    };
    if !udp.send_to(server, &pkt[..qlen]) {
        return Err(ResolveError::SendFailed);
    }
    for _ in 0..4 {
        if let Some(n) = udp.recv(&mut pkt) {
            if let Some(ip) = parse_a_record(&pkt[..n], txid) {
                return Ok(ip);
            }
        }
    }
    Err(ResolveError::NoAnswer)
}

/// Syntactic hostname gate (RFC 1035 label rules) for callers that
/// must tell "not an IP literal" apart from "not a name at all"
/// before touching the network. `build_query` deliberately accepts
/// almost anything; this is the stricter check a command line needs.
pub fn valid_hostname(name: &[u8]) -> bool {
    if name.is_empty() || name.len() > 253 {
        return false;
    }
    for label in name.split(|&b| b == b'.') {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        if label[0] == b'-' || label[label.len() - 1] == b'-' {
            return false;
        }
        if !label
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return false;
        }
    }
    true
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
