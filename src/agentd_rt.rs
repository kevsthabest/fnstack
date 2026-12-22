//! Rust wrappers over `src/agentd_rt.S` for `FNAGENTD.COM`.
#![allow(dead_code)]
core::arch::global_asm!(include_str!("agentd_rt.S"), options(att_syntax));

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
    pub fn rt_argv0(dst: *mut u8, cap: u32) -> u32;
    pub fn rt_getenv_comspec(dst: *mut u8, cap: u32) -> u32;
    pub fn rt_int28();
    pub fn rt_key_ready() -> u32;
    pub fn rt_key_read() -> u32;
    pub fn rt_datetime(
        year: *mut u16,
        month: *mut u8,
        day: *mut u8,
        hour: *mut u8,
        min: *mut u8,
        sec: *mut u8,
    );
    pub fn rt_diskfree(drive: u32, spc: *mut u16, avail: *mut u16, bps: *mut u16) -> u32;
    pub fn rt_get_drive() -> u32;
    pub fn rt_set_drive(drive: u32) -> u32;
    pub fn rt_getcwd(buf: *mut u8) -> i32;
    pub fn rt_chdir(path: *const u8) -> i32;
    pub fn rt_mkdir(path: *const u8) -> i32;
    pub fn rt_unlink(path: *const u8) -> i32;
    pub fn rt_rename(old: *const u8, new: *const u8) -> i32;
    pub fn rt_create(path: *const u8) -> i32;
    pub fn rt_create_new(path: *const u8) -> i32;
    pub fn rt_open(path: *const u8, mode: u32) -> i32;
    pub fn rt_read(fd: u32, buf: *mut u8, len: u32) -> i32;
    pub fn rt_write(fd: u32, buf: *const u8, len: u32) -> i32;
    pub fn rt_seek(fd: u32, off: i32, origin: u32) -> i32;
    pub fn rt_close(fd: u32) -> i32;
    pub fn rt_dup(fd: u32) -> i32;
    pub fn rt_dup2(old_fd: u32, new_fd: u32) -> i32;
    pub fn rt_set_dta(dta: *mut u8);
    pub fn rt_findfirst(pattern: *const u8, attr: u32) -> i32;
    pub fn rt_findnext() -> i32;
    pub fn rt_exec(prog: *const u8, tail_pascal: *const u8) -> i32;
    pub fn rt_warm_boot();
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

pub const DOS_ATTR_ALL: u32 = 0x16; // hidden | system | subdir
pub const DOS_ERR_EXIST: i32 = -80;
pub const DOS_ERR_NOENT: i32 = -2;

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct FindData {
    pub reserved: [u8; 21],
    pub attrib: u8,
    pub wr_time: u16,
    pub wr_date: u16,
    pub size: u32,
    pub name: [u8; 13],
}

impl FindData {
    pub const fn empty() -> Self {
        Self {
            reserved: [0; 21],
            attrib: 0,
            wr_time: 0,
            wr_date: 0,
            size: 0,
            name: [0; 13],
        }
    }

    pub fn name_bytes(&self) -> &[u8] {
        let mut n = 0usize;
        while n < self.name.len() && self.name[n] != 0 {
            n += 1;
        }
        &self.name[..n]
    }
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

pub fn write_all_fd(fd: u32, mut data: &[u8]) -> bool {
    while !data.is_empty() {
        let n = unsafe { rt_write(fd, data.as_ptr(), data.len() as u32) };
        if n <= 0 {
            return false;
        }
        data = &data[n as usize..];
    }
    true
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

pub fn get_config(cfg: &mut ConfigBlock) -> bool {
    cfg.size = 36;
    let (ax, _, _, _, _) = d7(0xd705, 0, 0, cfg as *mut ConfigBlock as u16);
    ax == 0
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

pub fn get_cwd_full(out: &mut [u8]) -> usize {
    if out.len() < 4 {
        return 0;
    }
    let drv = unsafe { rt_get_drive() } as u8;
    out[0] = b'A' + drv.saturating_sub(1);
    out[1] = b':';
    out[2] = b'\\';
    let rc = unsafe { rt_getcwd(out.as_mut_ptr().add(3)) };
    if rc != 0 {
        return 0;
    }
    let mut n = 3usize;
    while n < out.len() && out[n] != 0 {
        n += 1;
    }
    n
}

pub fn drive_of_path(path: &[u8]) -> u32 {
    if path.len() >= 2 && path[1] == b':' {
        (path[0].to_ascii_uppercase().saturating_sub(b'A') + 1) as u32
    } else {
        0
    }
}

pub fn cstr_copy(src: &[u8], dst: &mut [u8]) -> Option<usize> {
    if src.len() + 1 > dst.len() {
        return None;
    }
    dst[..src.len()].copy_from_slice(src);
    dst[src.len()] = 0;
    Some(src.len())
}

pub fn cstr_len(buf: &[u8]) -> usize {
    let mut n = 0usize;
    while n < buf.len() && buf[n] != 0 {
        n += 1;
    }
    n
}
