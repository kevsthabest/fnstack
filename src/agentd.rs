//! Pure `#![no_std]` protocol, config, auth, and path helpers for `FNAGENTD.COM`.
#![allow(dead_code)]

pub const AGENTD_VERSION: &[u8] = b"0.5-fnstack";
pub const DEFAULT_PORT: u16 = 8023;
pub const DEFAULT_IDLE_SECS: u16 = 120;
pub const DEFAULT_LOCKOUT_SECS: u16 = 60;
pub const DEFAULT_STICKY_COUNT: u16 = 10;
pub const MAX_AUTH_FAILURES: u8 = 3;

pub const MAX_USERS: usize = 16;
pub const MAX_ALLOW: usize = 8;
pub const USER_LEN: usize = 24;
pub const SECRET_LEN: usize = 48;
pub const USERS_PATH_LEN: usize = 128;

pub const EXIT_CLEAN_STOP: u32 = 99;

pub fn eq_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0usize;
    while i < a.len() {
        if a[i].to_ascii_lowercase() != b[i].to_ascii_lowercase() {
            return false;
        }
        i += 1;
    }
    true
}

pub fn trim_ascii(mut s: &[u8]) -> &[u8] {
    while let Some(&b) = s.first() {
        if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
            s = &s[1..];
        } else {
            break;
        }
    }
    while let Some(&b) = s.last() {
        if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
            s = &s[..s.len() - 1];
        } else {
            break;
        }
    }
    s
}

pub fn split_verb(line: &[u8]) -> (&[u8], &[u8]) {
    let mut i = 0usize;
    while i < line.len() && line[i] != b' ' && line[i] != b'\t' {
        i += 1;
    }
    let verb = &line[..i];
    let mut j = i;
    while j < line.len() && (line[j] == b' ' || line[j] == b'\t') {
        j += 1;
    }
    (verb, &line[j..])
}

pub fn parse_u32(s: &[u8]) -> Option<u32> {
    if s.is_empty() {
        return None;
    }
    let mut v = 0u32;
    for &b in s {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_add((b - b'0') as u32)?;
    }
    Some(v)
}

pub fn parse_ip4(s: &[u8]) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut idx = 0usize;
    for part in s.split(|&b| b == b'.') {
        if idx >= 4 || part.is_empty() || part.len() > 3 {
            return None;
        }
        let v = parse_u32(part)?;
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

pub fn parse_put_args(rest: &[u8]) -> Option<(&[u8], u32)> {
    let mut i = 0usize;
    while i < rest.len() && (rest[i] == b' ' || rest[i] == b'\t') {
        i += 1;
    }
    let p_start = i;
    while i < rest.len() && rest[i] != b' ' && rest[i] != b'\t' {
        i += 1;
    }
    let path = &rest[p_start..i];
    if path.is_empty() || path.len() >= 159 {
        return None;
    }
    for &b in path {
        if b == b'/' || b == b'*' || b == b'?' {
            return None;
        }
    }
    while i < rest.len() && (rest[i] == b' ' || rest[i] == b'\t') {
        i += 1;
    }
    let c_start = i;
    while i < rest.len() && rest[i] != b' ' && rest[i] != b'\t' {
        i += 1;
    }
    let count_tok = &rest[c_start..i];
    let size = parse_u32(count_tok)?;
    while i < rest.len() && (rest[i] == b' ' || rest[i] == b'\t') {
        i += 1;
    }
    if i != rest.len() {
        return None;
    }
    Some((path, size))
}

pub struct AgentdCfg {
    pub port: u16,
    pub idle_secs: u16,
    pub lockout_secs: u16,
    pub sticky_count: u16,
    pub users_path: [u8; USERS_PATH_LEN],
    pub users_path_len: usize,
    pub allow: [[u8; 4]; MAX_ALLOW],
    pub allow_count: usize,
    pub invalid: bool,
}

impl AgentdCfg {
    pub const fn new() -> Self {
        Self {
            port: DEFAULT_PORT,
            idle_secs: DEFAULT_IDLE_SECS,
            lockout_secs: DEFAULT_LOCKOUT_SECS,
            sticky_count: DEFAULT_STICKY_COUNT,
            users_path: [0; USERS_PATH_LEN],
            users_path_len: 0,
            allow: [[0; 4]; MAX_ALLOW],
            allow_count: 0,
            invalid: false,
        }
    }

    pub fn set_users_path(&mut self, path: &[u8]) {
        let n = path.len().min(USERS_PATH_LEN - 1);
        self.users_path[..n].copy_from_slice(&path[..n]);
        self.users_path[n] = 0;
        self.users_path_len = n;
    }

    pub fn users_path_bytes(&self) -> &[u8] {
        &self.users_path[..self.users_path_len]
    }

    pub fn parse_cfg_line(&mut self, raw: &[u8]) {
        let line = trim_ascii(raw);
        if line.is_empty() || line[0] == b'#' || line[0] == b';' {
            return;
        }
        let eq = match line.iter().position(|&b| b == b'=') {
            Some(p) => p,
            None => return,
        };
        let key = trim_ascii(&line[..eq]);
        let val = trim_ascii(&line[eq + 1..]);

        if eq_ignore_ascii_case(key, b"PORT") {
            match parse_u32(val) {
                Some(v) if v >= 1 && v <= 65535 => self.port = v as u16,
                _ => self.invalid = true,
            }
        } else if eq_ignore_ascii_case(key, b"IDLE_TIMEOUT") {
            if let Some(v) = parse_u32(val) {
                if (10..=3600).contains(&v) {
                    self.idle_secs = v as u16;
                }
            }
        } else if eq_ignore_ascii_case(key, b"LOCKOUT") {
            if let Some(v) = parse_u32(val) {
                if v <= 3600 {
                    self.lockout_secs = v as u16;
                }
            }
        } else if eq_ignore_ascii_case(key, b"STICKYCOUNT") {
            if let Some(v) = parse_u32(val) {
                if (1..=1000).contains(&v) {
                    self.sticky_count = v as u16;
                }
            }
        } else if eq_ignore_ascii_case(key, b"USERS") {
            self.set_users_path(val);
        } else if eq_ignore_ascii_case(key, b"ALLOW") {
            let mut saw_any = false;
            for tok in val.split(|&b| b == b',') {
                let t = trim_ascii(tok);
                if t.is_empty() {
                    self.invalid = true;
                    return;
                }
                saw_any = true;
                if self.allow_count >= MAX_ALLOW {
                    self.invalid = true;
                    return;
                }
                match parse_ip4(t) {
                    Some(ip) => {
                        self.allow[self.allow_count] = ip;
                        self.allow_count += 1;
                    }
                    None => {
                        self.invalid = true;
                        return;
                    }
                }
            }
            if !saw_any {
                self.invalid = true;
            }
        }
    }

    pub fn peer_allowed(&self, ip: [u8; 4]) -> bool {
        if self.allow_count == 0 {
            return true;
        }
        let mut i = 0usize;
        while i < self.allow_count {
            if self.allow[i] == ip {
                return true;
            }
            i += 1;
        }
        false
    }
}

#[derive(Clone, Copy)]
pub struct UserEntry {
    pub user: [u8; USER_LEN],
    pub user_len: usize,
    pub secret: [u8; SECRET_LEN],
    pub secret_len: usize,
}

impl UserEntry {
    pub const fn empty() -> Self {
        Self {
            user: [0; USER_LEN],
            user_len: 0,
            secret: [0; SECRET_LEN],
            secret_len: 0,
        }
    }
}

pub struct UserTable {
    pub entries: [UserEntry; MAX_USERS],
    pub count: usize,
}

impl UserTable {
    pub const fn new() -> Self {
        Self {
            entries: [UserEntry::empty(); MAX_USERS],
            count: 0,
        }
    }

    pub fn parse_user_line(&mut self, raw: &[u8]) {
        if self.count >= MAX_USERS {
            return;
        }
        let line = trim_ascii(raw);
        if line.is_empty() || line[0] == b'#' {
            return;
        }
        let (user, rest) = split_verb(line);
        let (secret, _) = split_verb(rest);
        if user.is_empty()
            || secret.is_empty()
            || user.len() >= USER_LEN
            || secret.len() >= SECRET_LEN
        {
            return;
        }
        let e = &mut self.entries[self.count];
        e.user[..user.len()].copy_from_slice(user);
        e.user_len = user.len();
        e.secret[..secret.len()].copy_from_slice(secret);
        e.secret_len = secret.len();
        self.count += 1;
    }

    pub fn check_credentials(&self, user: &[u8], secret: &[u8]) -> bool {
        if user.is_empty() {
            return false;
        }
        let mut i = 0usize;
        while i < self.count {
            let e = &self.entries[i];
            if eq_ignore_ascii_case(&e.user[..e.user_len], user)
                && &e.secret[..e.secret_len] == secret
            {
                return true;
            }
            i += 1;
        }
        false
    }
}

pub fn parse_sticky_count(data: &[u8]) -> Option<i32> {
    let s = trim_ascii(data);
    if s.is_empty() {
        return None;
    }
    let (neg, digits) = if s[0] == b'-' {
        (true, &s[1..])
    } else if s[0] == b'+' {
        (false, &s[1..])
    } else {
        (false, s)
    };
    let mut end = 0usize;
    while end < digits.len() && digits[end].is_ascii_digit() {
        end += 1;
    }
    if end == 0 {
        return None;
    }
    let mut v = 0i32;
    let mut i = 0usize;
    while i < end {
        v = v.checked_mul(10)?.checked_add((digits[i] - b'0') as i32)?;
        i += 1;
    }
    Some(if neg { -v } else { v })
}

pub fn parse_job_id_from_name(name: &[u8]) -> Option<u16> {
    if name.len() < 5 || !eq_ignore_ascii_case(&name[..3], b"JOB") {
        return None;
    }
    let mut i = 3usize;
    let mut val = 0u32;
    while i < name.len() && name[i].is_ascii_digit() {
        val = val.checked_mul(10)?.checked_add((name[i] - b'0') as u32)?;
        i += 1;
    }
    if i > 3 && i < name.len() && name[i] == b'.' && val <= 9999 {
        Some(val as u16)
    } else {
        None
    }
}

pub fn push_dec(buf: &mut [u8], pos: &mut usize, mut v: u32, min_width: usize) {
    let mut tmp = [0u8; 10];
    let mut n = 0usize;
    if v == 0 {
        tmp[0] = b'0';
        n = 1;
    } else {
        while v > 0 {
            tmp[n] = b'0' + (v % 10) as u8;
            v /= 10;
            n += 1;
        }
    }
    let mut pad = min_width.saturating_sub(n);
    while pad > 0 && *pos < buf.len() {
        buf[*pos] = b'0';
        *pos += 1;
        pad -= 1;
    }
    while n > 0 && *pos < buf.len() {
        n -= 1;
        buf[*pos] = tmp[n];
        *pos += 1;
    }
}

pub fn push_bytes(buf: &mut [u8], pos: &mut usize, s: &[u8]) {
    let n = s.len().min(buf.len().saturating_sub(*pos));
    buf[*pos..*pos + n].copy_from_slice(&s[..n]);
    *pos += n;
}

pub fn format_dos_datetime(wr_date: u16, wr_time: u16, out: &mut [u8]) -> usize {
    let day = (wr_date & 0x1f) as u32;
    let month = ((wr_date >> 5) & 0x0f) as u32;
    let year = ((wr_date >> 9) & 0x7f) as u32 + 1980;
    let sec = ((wr_time & 0x1f) as u32) * 2;
    let min = ((wr_time >> 5) & 0x3f) as u32;
    let hour = ((wr_time >> 11) & 0x1f) as u32;
    let mut pos = 0usize;
    push_dec(out, &mut pos, year, 4);
    push_bytes(out, &mut pos, b"-");
    push_dec(out, &mut pos, month, 2);
    push_bytes(out, &mut pos, b"-");
    push_dec(out, &mut pos, day, 2);
    push_bytes(out, &mut pos, b" ");
    push_dec(out, &mut pos, hour, 2);
    push_bytes(out, &mut pos, b":");
    push_dec(out, &mut pos, min, 2);
    push_bytes(out, &mut pos, b":");
    push_dec(out, &mut pos, sec, 2);
    pos
}

/// Formats `<dir>AGnnnnnn.<ext>` matching `dynabook-agentd/src/agentd.cpp::reserveTemp`.
pub fn format_temp_path(target: &[u8], idx: u32, ext: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut prefix = 0usize;
    let mut i = 0usize;
    while i < target.len() {
        if target[i] == b'\\' || target[i] == b':' {
            prefix = i + 1;
        }
        i += 1;
    }
    let need = prefix + 8 + 1 + ext.len() + 1;
    if need > out.len() {
        return None;
    }
    let mut pos = 0usize;
    push_bytes(out, &mut pos, &target[..prefix]);
    push_bytes(out, &mut pos, b"AG");
    push_dec(out, &mut pos, idx, 6);
    push_bytes(out, &mut pos, b".");
    push_bytes(out, &mut pos, ext);
    out[pos] = 0;
    Some(pos)
}

/// Formats `<jobs_dir>\JOBnnnn.<ext>`.
pub fn format_job_path(jobs_dir: &[u8], id: u16, ext: &[u8], out: &mut [u8]) -> Option<usize> {
    let need = jobs_dir.len() + 1 + 7 + 1 + ext.len() + 1;
    if need > out.len() {
        return None;
    }
    let mut pos = 0usize;
    push_bytes(out, &mut pos, jobs_dir);
    push_bytes(out, &mut pos, b"\\JOB");
    push_dec(out, &mut pos, id as u32, 4);
    push_bytes(out, &mut pos, b".");
    push_bytes(out, &mut pos, ext);
    out[pos] = 0;
    Some(pos)
}

/// Computes free disk KiB using 32-bit shifts/arithmetic (zero 64-bit division).
pub fn free_kb_from_dos(spc: u16, avail: u16, bps: u16) -> u32 {
    if bps == 0 || spc == 0 || avail == 0 {
        return 0;
    }
    let bpc = (spc as u32) * (bps as u32);
    if bpc >= 1024 && (bpc & 1023) == 0 {
        let kb_per_cluster = bpc >> 10;
        (avail as u32).saturating_mul(kb_per_cluster)
    } else if bpc == 512 {
        (avail as u32) >> 1
    } else {
        // Fallback: split quotient/remainder in u32.
        let q = bpc / 1024;
        let r = bpc % 1024;
        (avail as u32)
            .saturating_mul(q)
            .saturating_add(((avail as u32).saturating_mul(r)) >> 10)
    }
}
