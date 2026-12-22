// Minimal FTP reply / PASV tuple parser (no_std, zero heap).

/// Parses the 3-digit FTP reply code at the start of a line (e.g. b"227 Entering...").
pub fn parse_code(line: &[u8]) -> Option<u16> {
    if line.len() < 3
        || !line[0].is_ascii_digit()
        || !line[1].is_ascii_digit()
        || !line[2].is_ascii_digit()
    {
        return None;
    }
    Some(((line[0] - b'0') as u16) * 100 + ((line[1] - b'0') as u16) * 10 + (line[2] - b'0') as u16)
}

/// Parses an FTP `227` PASV response like `227 Entering Passive Mode (192,168,1,5,195,149)`.
pub fn parse_pasv(line: &[u8]) -> Option<([u8; 4], u16)> {
    let start = line.iter().position(|&b| b == b'(')? + 1;
    let end = start + line[start..].iter().position(|&b| b == b')')?;
    let inner = &line[start..end];
    let mut nums = [0u16; 6];
    let mut idx = 0usize;
    let mut cur = 0u16;
    let mut saw_digit = false;
    for &b in inner {
        if b.is_ascii_digit() {
            cur = cur.checked_mul(10)?.checked_add((b - b'0') as u16)?;
            if cur > 255 {
                return None;
            }
            saw_digit = true;
        } else if b == b',' && saw_digit && idx < 5 {
            nums[idx] = cur;
            idx += 1;
            cur = 0;
            saw_digit = false;
        } else {
            return None;
        }
    }
    if idx != 5 || !saw_digit {
        return None;
    }
    nums[5] = cur;
    let ip = [nums[0] as u8, nums[1] as u8, nums[2] as u8, nums[3] as u8];
    let port = (nums[4] << 8) | nums[5];
    if port == 0 {
        return None;
    }
    Some((ip, port))
}

/// Parses a dotted-quad IPv4 address like `b"192.168.1.1"`.
pub fn parse_ipv4(s: &[u8]) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut idx = 0usize;
    for part in s.split(|&b| b == b'.') {
        if idx >= 4 || part.is_empty() || part.len() > 3 {
            return None;
        }
        let mut v = 0u16;
        for &b in part {
            if !b.is_ascii_digit() {
                return None;
            }
            v = v * 10 + (b - b'0') as u16;
        }
        if v > 255 {
            return None;
        }
        out[idx] = v as u8;
        idx += 1;
    }
    if idx == 4 {
        Some(out)
    } else {
        None
    }
}
