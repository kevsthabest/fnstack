// Shared helper wrappers over src/dos_rt.S for FNSTACK v2 companion .COM tools.
#![allow(dead_code)]
core::arch::global_asm!(include_str!("dos_rt.S"), options(att_syntax));

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop()
    }
}

extern "C" {
    pub fn rt_ds() -> u32;
    pub fn rt_ticks() -> u32;
    pub fn rt_cmdline(dst: *mut u8) -> u32;
    pub fn rt_write(handle: u32, buf: *const u8, len: u32) -> i32;
    pub fn rt_read(handle: u32, buf: *mut u8, len: u32) -> i32;
    pub fn rt_create(path: *const u8) -> i32;
    pub fn rt_open_ro(path: *const u8) -> i32;
    pub fn rt_close(handle: u32);
    pub fn rt_int2f(
        ax: u32,
        bx: u32,
        cx: u32,
        si: u32,
        out_bx: *mut u16,
        out_cx: *mut u16,
        out_dx: *mut u16,
        out_si: *mut u16,
    ) -> u32;
}

pub fn ds() -> u16 {
    unsafe { rt_ds() as u16 }
}

pub fn ticks() -> u32 {
    unsafe { rt_ticks() }
}

pub fn puts(s: &[u8]) {
    unsafe {
        let _ = rt_write(1, s.as_ptr(), s.len() as u32);
    }
}

pub fn put_u32(mut v: u32) {
    let mut buf = [0u8; 10];
    if v == 0 {
        puts(b"0");
        return;
    }
    let mut i = 10;
    while v > 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    puts(&buf[i..]);
}

pub fn put_hex16(v: u16) {
    let mut buf = [0u8; 4];
    for i in 0..4 {
        let n = ((v >> ((3 - i) * 4)) & 0xF) as u8;
        buf[i] = if n < 10 { b'0' + n } else { b'A' + (n - 10) };
    }
    puts(&buf);
}

pub fn put_ip(ip: [u8; 4]) {
    for i in 0..4 {
        if i > 0 {
            puts(b".");
        }
        put_u32(ip[i] as u32);
    }
}

pub fn d7(ax: u16, bx: u16, cx: u16, si: u16) -> (u16, u16, u16, u16, u16) {
    let (mut obx, mut ocx, mut odx, mut osi) = (0u16, 0u16, 0u16, 0u16);
    let oax = unsafe {
        rt_int2f(
            ax as u32, bx as u32, cx as u32, si as u32, &mut obx, &mut ocx, &mut odx, &mut osi,
        ) as u16
    };
    (oax, obx, ocx, odx, osi)
}

pub fn check_fnstack(need_caps: u16) -> bool {
    let (ax, bx, cx, dx, _) = d7(0xd700, 0, 0, 0);
    if ax != 0xd7ff || bx != 0x4e46 || cx != 0x5453 || dx != 0x0100 {
        puts(b"FNSTACK not installed.\r\n");
        return false;
    }
    let (ax, caps, _, _, _) = d7(0xd701, 0, 0, 0);
    if ax != 0 || (caps & need_caps) != need_caps {
        puts(b"FNSTACK v2 capability missing.\r\n");
        return false;
    }
    true
}

pub fn register_dyn() -> Option<u16> {
    let (ax, tok, _, _, _) = d7(0xd702, 0, 0, 0);
    if ax == 0 && tok != 0 {
        Some(tok)
    } else {
        None
    }
}

pub fn unregister(tok: u16) {
    let _ = d7(0xd703, tok, 0, 0);
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Req24 {
    pub size: u16,
    pub timeout: u16,
    pub local_port: u16,
    pub peer_port: u16,
    pub peer_ip: [u8; 4],
    pub buf_off: u16,
    pub buf_seg: u16,
    pub len: u16,
    pub actual: u16,
    pub cb_off: u16,
    pub cb_seg: u16,
}

impl Req24 {
    pub const fn new(timeout: u16) -> Self {
        Self {
            size: 24,
            timeout,
            local_port: 0,
            peer_port: 0,
            peer_ip: [0; 4],
            buf_off: 0,
            buf_seg: 0,
            len: 0,
            actual: 0,
            cb_off: 0,
            cb_seg: 0,
        }
    }

    pub fn set_buf(&mut self, ptr: *const u8, len: u16) {
        self.buf_off = ptr as u16;
        self.buf_seg = ds();
        self.len = len;
        self.actual = 0;
    }

    pub fn set_buf_mut(&mut self, ptr: *mut u8, len: u16) {
        self.set_buf(ptr as *const u8, len);
    }
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct ConfigBlock {
    pub size: u16,
    pub flags: u16,
    pub local_ip: [u8; 4],
    pub netmask: [u8; 4],
    pub gateway: [u8; 4],
    pub dns1: [u8; 4],
    pub dns2: [u8; 4],
    pub peer_ip: [u8; 4],
    pub mac: [u8; 6],
    pub mtu: u16,
}

impl ConfigBlock {
    pub const fn new() -> Self {
        Self {
            size: 36,
            flags: 0,
            local_ip: [0; 4],
            netmask: [0; 4],
            gateway: [0; 4],
            dns1: [0; 4],
            dns2: [0; 4],
            peer_ip: [0; 4],
            mac: [0; 6],
            mtu: 0,
        }
    }
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct StatsBlock {
    pub size: u16,
    pub active_mask: u16,
    pub rx_frames: u32,
    pub tx_frames: u32,
    pub rx_drops: u32,
    pub udp_drops: u32,
    pub tcp_retrans: u32,
    pub arp_hits: u32,
    pub arp_misses: u32,
}

impl StatsBlock {
    pub const fn new() -> Self {
        Self {
            size: 32,
            active_mask: 0,
            rx_frames: 0,
            tx_frames: 0,
            rx_drops: 0,
            udp_drops: 0,
            tcp_retrans: 0,
            arp_hits: 0,
            arp_misses: 0,
        }
    }
}

pub fn get_stats(st: &mut StatsBlock) -> bool {
    st.size = 32;
    let (ax, _, _, _, _) = d7(0xd707, 0, 0, st as *mut StatsBlock as u16);
    ax == 0
}

pub fn get_config(cfg: &mut ConfigBlock) -> bool {
    cfg.size = 36;
    let (ax, _, _, _, _) = d7(0xd705, 0, 0, cfg as *mut ConfigBlock as u16);
    ax == 0
}

/// The configured DNS server every client resolves through: the first
/// non-zero of dns1, dns2. FNDNS picked its server this way inline;
/// the selection is shared so no two tools can drift into different
/// fallback orders. `Err(())` = GET_CONFIG failed, `Ok(None)` =
/// neither server is configured.
pub fn config_dns_server() -> Result<Option<[u8; 4]>, ()> {
    let mut cfg = ConfigBlock::new();
    if !get_config(&mut cfg) {
        return Err(());
    }
    if cfg.dns1 != [0; 4] {
        Ok(Some(cfg.dns1))
    } else if cfg.dns2 != [0; 4] {
        Ok(Some(cfg.dns2))
    } else {
        Ok(None)
    }
}

/// UDP channel for `fnstack::dns::resolve` over the resident's D7
/// verbs. The request shapes (timeouts 0/54/36, ephemeral local port)
/// are FNDNS's proven ones, copied verbatim — the factoring must not
/// retune the exchange the hardware legs already validated.
pub struct D7DnsUdp {
    tok: u16,
    handle: u16,
}

impl D7DnsUdp {
    pub fn open(tok: u16) -> Option<Self> {
        let mut req = Req24::new(0);
        req.local_port = 0; // ephemeral
        let (ax, _, handle, _, _) = d7(0xd710, tok, 0, &mut req as *mut Req24 as u16);
        if ax == 0 {
            Some(Self { tok, handle })
        } else {
            None
        }
    }

    pub fn close(self) {
        let _ = d7(0xd711, self.tok, self.handle, 0);
    }
}

impl fnstack::dns::DnsUdp for D7DnsUdp {
    fn send_to(&mut self, server: [u8; 4], pkt: &[u8]) -> bool {
        let mut req = Req24::new(54);
        req.peer_port = fnstack::dns::DNS_PORT;
        req.peer_ip = server;
        req.set_buf(pkt.as_ptr(), pkt.len() as u16);
        let (ax, _, _, _, _) = d7(0xd712, self.tok, self.handle, &mut req as *mut Req24 as u16);
        ax == 0
    }

    fn recv(&mut self, buf: &mut [u8]) -> Option<usize> {
        let mut req = Req24::new(36);
        req.set_buf_mut(buf.as_mut_ptr(), buf.len() as u16);
        let (ax, _, _, _, _) = d7(0xd713, self.tok, self.handle, &mut req as *mut Req24 as u16);
        if ax == 0 {
            Some(req.actual as usize)
        } else {
            None
        }
    }
}

pub fn set_config(cfg: &mut ConfigBlock, garp: bool) -> bool {
    set_config_raw(cfg, garp) == 0
}

/// set_config with the resident's raw return code preserved. The
/// boolean wrapper above throws away exactly the evidence needed
/// when a call fails in the field; callers that print diagnostics
/// use this form.
pub fn set_config_raw(cfg: &mut ConfigBlock, garp: bool) -> u16 {
    cfg.size = 36;
    cfg.flags = if garp { 1 } else { 0 };
    let (ax, _, _, _, _) = d7(0xd706, 0, 0, cfg as *mut ConfigBlock as u16);
    ax
}

/// Whether two config blocks agree on the five address fields a
/// DHCP client sets. peer_ip/MAC/MTU are the resident's own state,
/// not the client's intent, so they are excluded. This is the
/// readback predicate for deciding whether a set_config that
/// reported an error nevertheless landed.
pub fn config_addrs_match(a: &ConfigBlock, b: &ConfigBlock) -> bool {
    a.local_ip == b.local_ip
        && a.netmask == b.netmask
        && a.gateway == b.gateway
        && a.dns1 == b.dns1
        && a.dns2 == b.dns2
}

/// The D728 lease block: one 20-byte layout in both directions.
/// SET carries lease_secs + server_id; GET returns the engine's
/// state, the armed terms, and second-granularity countdowns.
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct LeaseBlock {
    pub size: u16,
    pub state: u8,
    pub pending: u8,
    pub lease_secs: u32,
    pub server_id: [u8; 4],
    pub secs_to_next: u32,
    pub secs_to_expiry: u32,
}

impl LeaseBlock {
    pub const fn new() -> Self {
        Self {
            size: 20,
            state: 0,
            pending: 0,
            lease_secs: 0,
            server_id: [0; 4],
            secs_to_next: 0,
            secs_to_expiry: 0,
        }
    }
}

pub fn set_lease(blk: &LeaseBlock) -> bool {
    let (ax, _, _, _, _) = d7(0xd728, 0, 0, blk as *const LeaseBlock as u16);
    ax == 0
}

pub fn get_lease(blk: &mut LeaseBlock) -> bool {
    blk.size = 20;
    let (ax, _, _, _, _) = d7(0xd729, 0, 0, blk as *mut LeaseBlock as u16);
    ax == 0
}

pub fn renew_now() -> bool {
    let (ax, _, _, _, _) = d7(0xd72a, 0, 0, 0);
    ax == 0
}

/// Case-insensitive byte-slice equality for command-line verbs:
/// DOS tooling must not be case-sensitive.
pub fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.to_ascii_uppercase() == y.to_ascii_uppercase())
}

pub fn split_ws<'a>(s: &'a [u8], out: &mut [&'a [u8]]) -> usize {
    let mut count = 0usize;
    let mut i = 0usize;
    while i < s.len() && count < out.len() {
        while i < s.len() && (s[i] == b' ' || s[i] == b'\t') {
            i += 1;
        }
        if i >= s.len() {
            break;
        }
        let start = i;
        while i < s.len() && s[i] != b' ' && s[i] != b'\t' {
            i += 1;
        }
        out[count] = &s[start..i];
        count += 1;
    }
    count
}

pub fn parse_u16(s: &[u8]) -> Option<u16> {
    if s.is_empty() {
        return None;
    }
    let mut v = 0u32;
    for &b in s {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (b - b'0') as u32;
        if v > 65535 {
            return None;
        }
    }
    Some(v as u16)
}

pub fn parse_ip(s: &[u8]) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut idx = 0usize;
    for part in s.split(|&b| b == b'.') {
        if idx >= 4 || part.is_empty() || part.len() > 3 {
            return None;
        }
        let v = parse_u16(part)?;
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

pub fn append_bytes(dst: &mut [u8], pos: &mut usize, s: &[u8]) {
    let n = s.len().min(dst.len().saturating_sub(*pos));
    dst[*pos..*pos + n].copy_from_slice(&s[..n]);
    *pos += n;
}

pub fn append_ip(dst: &mut [u8], pos: &mut usize, ip: [u8; 4]) {
    for i in 0..4 {
        if i > 0 {
            append_bytes(dst, pos, b".");
        }
        let mut v = ip[i];
        let mut tmp = [0u8; 3];
        let mut n = 0usize;
        if v >= 100 {
            tmp[n] = b'0' + v / 100;
            v %= 100;
            n += 1;
            tmp[n] = b'0' + v / 10;
            n += 1;
            tmp[n] = b'0' + v % 10;
            n += 1;
        } else if v >= 10 {
            tmp[n] = b'0' + v / 10;
            n += 1;
            tmp[n] = b'0' + v % 10;
            n += 1;
        } else {
            tmp[n] = b'0' + v;
            n += 1;
        }
        append_bytes(dst, pos, &tmp[..n]);
    }
}
