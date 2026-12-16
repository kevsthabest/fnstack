// RC8 dos/transfer.rs emits exactly 13 spaced hexadecimal counters.
pub const HEALTH_LEN: usize = 6 + 13 * 9 + 2;
pub fn valid_health(line: &[u8; HEALTH_LEN]) -> bool {
    if !line.starts_with(b"200 H1") || !line.ends_with(b"\r\n") {
        return false;
    }
    for (i, chunk) in line[6..HEALTH_LEN - 2].chunks_exact(9).enumerate() {
        if chunk[0] != b' ' {
            return false;
        }
        let mut value = 0u32;
        for &b in &chunk[1..] {
            let digit = match b {
                b'0'..=b'9' => b - b'0',
                b'A'..=b'F' => b - b'A' + 10,
                _ => return false,
            };
            value = (value << 4) | digit as u32;
        }
        let limit = match i {
            6 => 16,
            0..=8 | 11 => 65535,
            12 => 777600,
            _ => u32::MAX,
        };
        if value > limit {
            return false;
        }
    }
    true
}
