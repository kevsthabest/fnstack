#![no_std]
#![no_main]

#[path = "../agentd.rs"]
mod agentd;
#[path = "../agentd_rt.rs"]
mod rt;
#[path = "../sha256.rs"]
mod sha256;

use agentd::{
    eq_ignore_ascii_case, format_dos_datetime, format_job_path, format_temp_path, free_kb_from_dos,
    parse_job_id_from_name, parse_put_args, parse_sticky_count, parse_u32, push_bytes, push_dec,
    split_verb, trim_ascii, AgentdCfg, UserTable, AGENTD_VERSION, EXIT_CLEAN_STOP,
    MAX_AUTH_FAILURES,
};
use core::ptr::addr_of_mut;
use fnstack::{elapsed, ERR_CLOSED, ERR_OK, ERR_TIMEOUT, ERR_WOULDBLOCK};
use rt::*;
use sha256::{to_hex, Sha256};

const NEED_CAPS: u16 = 0x0151; // REGISTER | ROUTING | TCP_SERVER | TCP_PIPE
const TICKS_PER_SEC: u32 = 18;
const STALL_TICKS: u32 = 30 * TICKS_PER_SEC;
const LINE_CAP: usize = 1024;
// Segment-aligned transfer buffer: exactly four MSS segments, so a
// full buffer never splits into a stub segment on the wire (2048 B
// produced a 1460 + 588 pair per read) and a PUT accumulates four
// segments per disk write instead of writing per arrival.
const XFER_CAP: usize = 5840;
const CMD_CAP: usize = 512;

static mut CFG: AgentdCfg = AgentdCfg::new();
static mut USERS: UserTable = UserTable::new();
static mut LOCAL_IP: [u8; 4] = [0; 4];
static mut TOK: u16 = 0;
static mut JOB_COUNTER: u16 = 0;
static mut JOBS_THIS_BOOT: u16 = 0;
static mut AUTH_FAILURES: u8 = 0;
static mut LOCKOUT_ACTIVE: bool = false;
static mut LOCKOUT_START: u32 = 0;
static mut LOCKOUT_DUR: u32 = 0;
static mut CTRL_ABORT: bool = false;

static mut HOME_DIR: [u8; 128] = [0; 128];
static mut HOME_LEN: usize = 0;
static mut LOG_PATH: [u8; 160] = [0; 160];
static mut LOG_LEN: usize = 0;
static mut JOBS_DIR: [u8; 160] = [0; 160];
static mut JOBS_LEN: usize = 0;
static mut STICKY_PATH: [u8; 160] = [0; 160];
static mut STICKY_LEN: usize = 0;

static mut LINE_BUF: [u8; LINE_CAP] = [0; LINE_CAP];
static mut LINE_POS: usize = 0;
static mut LINE_LEN: usize = 0;
static mut XFER_BUF: [u8; XFER_CAP] = [0; XFER_CAP];
static mut REPLY_BUF: [u8; 640] = [0; 640];
static mut CMD_BUF: [u8; CMD_CAP] = [0; CMD_CAP];
static mut FILE_LINE: [u8; 256] = [0; 256];
static mut PATH_A: [u8; 200] = [0; 200];
static mut PATH_B: [u8; 200] = [0; 200];
static mut PATH_C: [u8; 200] = [0; 200];
static mut DTA: FindData = FindData::empty();
static mut TAIL_BUF: [u8; 132] = [0; 132];
static mut LOG_BUF: [u8; 320] = [0; 320];

fn slice<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    unsafe { core::slice::from_raw_parts(ptr, len) }
}

fn slice_mut<'a>(ptr: *mut u8, len: usize) -> &'a mut [u8] {
    unsafe { core::slice::from_raw_parts_mut(ptr, len) }
}

fn home_bytes() -> &'static [u8] {
    unsafe { slice(addr_of_mut!(HOME_DIR) as *const u8, HOME_LEN) }
}

fn jobs_bytes() -> &'static [u8] {
    unsafe { slice(addr_of_mut!(JOBS_DIR) as *const u8, JOBS_LEN) }
}

fn sticky_cstr() -> *const u8 {
    addr_of_mut!(STICKY_PATH) as *const u8
}

fn push_ip(buf: &mut [u8], pos: &mut usize, ip: [u8; 4]) {
    let mut i = 0usize;
    while i < 4 {
        if i > 0 {
            push_bytes(buf, pos, b".");
        }
        push_dec(buf, pos, ip[i] as u32, 1);
        i += 1;
    }
}

fn push_timestamp(buf: &mut [u8], pos: &mut usize) {
    let (mut y, mut mo, mut d, mut h, mut mi, mut s) = (0u16, 0u8, 0u8, 0u8, 0u8, 0u8);
    unsafe {
        rt_datetime(&mut y, &mut mo, &mut d, &mut h, &mut mi, &mut s);
    }
    push_dec(buf, pos, y as u32, 4);
    push_bytes(buf, pos, b"-");
    push_dec(buf, pos, mo as u32, 2);
    push_bytes(buf, pos, b"-");
    push_dec(buf, pos, d as u32, 2);
    push_bytes(buf, pos, b" ");
    push_dec(buf, pos, h as u32, 2);
    push_bytes(buf, pos, b":");
    push_dec(buf, pos, mi as u32, 2);
    push_bytes(buf, pos, b":");
    push_dec(buf, pos, s as u32, 2);
}

fn log_msg(msg: &[u8]) {
    let lbuf = slice_mut(addr_of_mut!(LOG_BUF) as *mut u8, 320);
    let mut p = 0usize;
    push_timestamp(lbuf, &mut p);
    push_bytes(lbuf, &mut p, b" ");
    push_bytes(lbuf, &mut p, msg);
    push_bytes(lbuf, &mut p, b"\r\n");

    let lpath = addr_of_mut!(LOG_PATH) as *const u8;
    let fd = unsafe {
        let f = rt_open(lpath, 1);
        if f >= 0 {
            f
        } else {
            rt_create(lpath)
        }
    };
    if fd >= 0 {
        unsafe {
            let _ = rt_seek(fd as u32, 0, 2);
            let _ = write_all_fd(fd as u32, &lbuf[..p]);
            let _ = rt_close(fd as u32);
        }
    }
    puts(msg);
    puts(b"\r\n");
}

fn esc_pressed() -> bool {
    unsafe {
        if rt_key_ready() != 0 {
            let k = rt_key_read();
            if (k & 0xff) == 27 {
                CTRL_ABORT = true;
                return true;
            }
        }
        CTRL_ABORT
    }
}

fn free_disk_kb(drive: u32) -> u32 {
    let (mut spc, mut avail, mut bps) = (0u16, 0u16, 0u16);
    if unsafe { rt_diskfree(drive, &mut spc, &mut avail, &mut bps) } == 0 {
        return 0;
    }
    free_kb_from_dos(spc, avail, bps)
}

fn set_home_path(out: &mut [u8], suffix: &[u8]) -> usize {
    let h = home_bytes();
    let mut p = 0usize;
    push_bytes(out, &mut p, h);
    push_bytes(out, &mut p, suffix);
    if p < out.len() {
        out[p] = 0;
    }
    p
}

fn init_paths() {
    let hbuf = slice_mut(addr_of_mut!(HOME_DIR) as *mut u8, 128);
    let mut n = unsafe { rt_argv0(hbuf.as_mut_ptr(), 128) } as usize;
    let mut found_slash = false;
    if n > 0 {
        let mut i = n;
        while i > 0 {
            i -= 1;
            if hbuf[i] == b'\\' {
                n = i;
                found_slash = true;
                break;
            }
        }
    }
    if !found_slash {
        n = get_cwd_full(hbuf);
    }
    if n == 0 {
        let def = b"C:\\AGENT";
        hbuf[..def.len()].copy_from_slice(def);
        n = def.len();
    }
    while n > 3 && hbuf[n - 1] == b'\\' {
        n -= 1;
    }
    hbuf[n] = 0;
    unsafe {
        HOME_LEN = n;
        LOG_LEN = set_home_path(
            slice_mut(addr_of_mut!(LOG_PATH) as *mut u8, 160),
            b"\\AGENTD.LOG",
        );
        JOBS_LEN = set_home_path(slice_mut(addr_of_mut!(JOBS_DIR) as *mut u8, 160), b"\\JOBS");
        STICKY_LEN = set_home_path(
            slice_mut(addr_of_mut!(STICKY_PATH) as *mut u8, 160),
            b"\\STICKY",
        );
    }
}

fn read_small_file(path_cstr: *const u8, dst: &mut [u8]) -> Option<usize> {
    let fd = unsafe { rt_open(path_cstr, 0) };
    if fd < 0 {
        return None;
    }
    let mut total = 0usize;
    while total < dst.len() {
        let n = unsafe {
            rt_read(
                fd as u32,
                dst.as_mut_ptr().add(total),
                (dst.len() - total) as u32,
            )
        };
        if n <= 0 {
            break;
        }
        total += n as usize;
    }
    let _ = unsafe { rt_close(fd as u32) };
    Some(total)
}

fn for_each_line_in_file(path_cstr: *const u8, mut cb: impl FnMut(&[u8])) -> bool {
    let fd = unsafe { rt_open(path_cstr, 0) };
    if fd < 0 {
        return false;
    }
    let lbuf = slice_mut(addr_of_mut!(FILE_LINE) as *mut u8, 256);
    let xbuf = slice_mut(addr_of_mut!(XFER_BUF) as *mut u8, XFER_CAP);
    let mut llen = 0usize;
    loop {
        let got = unsafe { rt_read(fd as u32, xbuf.as_mut_ptr(), 512) };
        if got <= 0 {
            break;
        }
        let mut i = 0usize;
        while i < got as usize {
            let b = xbuf[i];
            i += 1;
            if b == b'\n' {
                cb(&lbuf[..llen]);
                llen = 0;
            } else if b != b'\r' && llen < lbuf.len() {
                lbuf[llen] = b;
                llen += 1;
            }
        }
    }
    if llen > 0 {
        cb(&lbuf[..llen]);
    }
    let _ = unsafe { rt_close(fd as u32) };
    true
}

fn load_config() {
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    let _ = set_home_path(pa, b"\\AGENTD.CFG");
    let def_users = slice_mut(addr_of_mut!(PATH_B) as *mut u8, 200);
    let un = set_home_path(def_users, b"\\USERS.TXT");
    unsafe {
        (*addr_of_mut!(CFG)).set_users_path(&def_users[..un]);
    }
    let ok = for_each_line_in_file(pa.as_ptr(), |line| unsafe {
        (*addr_of_mut!(CFG)).parse_cfg_line(line);
    });
    if !ok {
        puts(b"AGENTD.CFG not found, using defaults.\r\n");
    }
}

fn load_users() -> usize {
    let up = unsafe { (*addr_of_mut!(CFG)).users_path.as_ptr() };
    let _ = for_each_line_in_file(up, |line| unsafe {
        (*addr_of_mut!(USERS)).parse_user_line(line);
    });
    unsafe { (*addr_of_mut!(USERS)).count }
}

fn write_sticky_flag(count: u16) -> bool {
    let fd = unsafe { rt_create(sticky_cstr()) };
    if fd < 0 {
        return false;
    }
    let mut tmp = [0u8; 16];
    let mut p = 0usize;
    push_dec(&mut tmp, &mut p, count as u32, 1);
    push_bytes(&mut tmp, &mut p, b"\r\n");
    let wok = write_all_fd(fd as u32, &tmp[..p]);
    let cok = unsafe { rt_close(fd as u32) } == 0;
    wok && cok
}

fn sticky_check_main() -> u32 {
    let mut buf = [0u8; 32];
    let n = match read_small_file(sticky_cstr(), &mut buf) {
        Some(n) => n,
        None => {
            puts(b"STICKY: no flag, booting normally.\r\n");
            return 0;
        }
    };
    let count = match parse_sticky_count(&buf[..n]) {
        Some(v) if v > 0 => v,
        _ => {
            let _ = unsafe { rt_unlink(sticky_cstr()) };
            log_msg(b"STICKY flag unreadable or spent; deleted");
            return 0;
        }
    };
    if count == 1 {
        let _ = unsafe { rt_unlink(sticky_cstr()) };
        log_msg(b"STICKY counter spent last boot; deleted");
        return 0;
    }
    if !write_sticky_flag((count - 1) as u16) {
        let _ = unsafe { rt_unlink(sticky_cstr()) };
        log_msg(b"STICKY flag rewrite failed; deleted");
        return 0;
    }
    let mut msg = [0u8; 64];
    let mut p = 0usize;
    push_bytes(&mut msg, &mut p, b"STICKY boot granted, remaining=");
    push_dec(&mut msg, &mut p, (count - 1) as u32, 1);
    log_msg(&msg[..p]);
    1
}

fn scan_existing_jobs() -> u16 {
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    let mut p = 0usize;
    push_bytes(pa, &mut p, jobs_bytes());
    push_bytes(pa, &mut p, b"\\JOB*.*");
    pa[p] = 0;

    let mut max_id = 0u16;
    unsafe {
        rt_set_dta(addr_of_mut!(DTA) as *mut u8);
        if rt_findfirst(pa.as_ptr(), 0) == 0 {
            loop {
                if let Some(id) = parse_job_id_from_name((*addr_of_mut!(DTA)).name_bytes()) {
                    if id > max_id {
                        max_id = id;
                    }
                }
                if rt_findnext() != 0 {
                    break;
                }
            }
        }
    }
    max_id
}

// --- TCP helpers over FNSTACK v2.0 ----------------------------------------

fn conn_alive(conn: u16) -> bool {
    let tok = unsafe { TOK };
    let mut req = Req24::new(0);
    let (ax, _, _, _, _) = d7(0xd727, tok, conn, &mut req as *mut Req24 as u16);
    if ax != 0 {
        return false;
    }
    let state = req.local_port;
    state != 3 && state != 4
}

fn send_all(conn: u16, mut data: &[u8]) -> bool {
    let tok = unsafe { TOK };
    let mut last_progress = ticks();
    while !data.is_empty() {
        if esc_pressed() {
            return false;
        }
        // Offer up to XFER_CAP (5,840 B) per D721 call; the resident stack
        // clamps to available TX ring room (4,096 B on slots 0-1) and returns
        // the accepted byte count in req.actual, so partial returns are normal
        // and each disk read fills the ring in one INT 2Fh round-trip.
        let chunk = data.len().min(XFER_CAP);
        let mut req = Req24::new(18);
        req.set_buf(data.as_ptr(), chunk as u16);
        let (ax, _, _, _, _) = d7(0xd721, tok, conn, &mut req as *mut Req24 as u16);
        if ax == ERR_OK {
            let n = (req.actual as usize).min(chunk);
            if n > 0 {
                data = &data[n..];
                last_progress = ticks();
                continue;
            }
            if !conn_alive(conn) || elapsed(ticks(), last_progress) > STALL_TICKS {
                return false;
            }
        } else if ax == ERR_WOULDBLOCK || ax == ERR_TIMEOUT {
            if !conn_alive(conn) || elapsed(ticks(), last_progress) > STALL_TICKS {
                return false;
            }
        } else {
            return false;
        }
    }
    true
}

fn send_line(conn: u16, body: &[u8]) -> bool {
    let rbuf = slice_mut(addr_of_mut!(REPLY_BUF) as *mut u8, 640);
    let n = body.len().min(rbuf.len() - 2);
    rbuf[..n].copy_from_slice(&body[..n]);
    rbuf[n] = b'\r';
    rbuf[n + 1] = b'\n';
    send_all(conn, &rbuf[..n + 2])
}

/// Returns >0 bytes, 0 peer close, -1 stall timeout, -2 local ESC.
fn recv_raw(conn: u16, dst: &mut [u8]) -> i32 {
    unsafe {
        if LINE_LEN > 0 {
            let n = LINE_LEN.min(dst.len());
            let lbuf = slice(addr_of_mut!(LINE_BUF) as *const u8, LINE_CAP);
            dst[..n].copy_from_slice(&lbuf[LINE_POS..LINE_POS + n]);
            LINE_POS += n;
            LINE_LEN -= n;
            return n as i32;
        }
    }
    let tok = unsafe { TOK };
    let mut last_progress = ticks();
    loop {
        if esc_pressed() {
            return -2;
        }
        let mut req = Req24::new(18);
        req.set_buf_mut(dst.as_mut_ptr(), dst.len() as u16);
        let (ax, _, _, _, _) = d7(0xd722, tok, conn, &mut req as *mut Req24 as u16);
        if ax == ERR_OK {
            let n = req.actual as usize;
            if n > 0 {
                return n as i32;
            }
        } else if ax == ERR_WOULDBLOCK || ax == ERR_TIMEOUT {
            if elapsed(ticks(), last_progress) > STALL_TICKS {
                return -1;
            }
        } else {
            let _ = ERR_CLOSED;
            return 0;
        }
        let _ = &mut last_progress;
    }
}

/// Returns `(status, len)`: `1` ok, `0` closed/abort, `-1` idle timeout, `-2` overflow.
fn read_line(conn: u16, out: &mut [u8], idle_secs: u16) -> (i32, usize) {
    let idle_ticks = (idle_secs as u32).saturating_mul(TICKS_PER_SEC);
    let started = ticks();
    let mut last_activity = started;
    let mut out_pos = 0usize;
    let mut overflow = false;
    let tok = unsafe { TOK };

    loop {
        unsafe {
            while LINE_LEN > 0 {
                let lbuf = slice(addr_of_mut!(LINE_BUF) as *const u8, LINE_CAP);
                let c = lbuf[LINE_POS];
                LINE_POS += 1;
                LINE_LEN -= 1;
                last_activity = ticks();
                if c == b'\n' {
                    return (if overflow { -2 } else { 1 }, out_pos);
                }
                if c == b'\r' {
                    continue;
                }
                if c == 0 {
                    overflow = true;
                    continue;
                }
                if out_pos < out.len() {
                    out[out_pos] = c;
                    out_pos += 1;
                } else {
                    overflow = true;
                }
            }
        }

        if esc_pressed() {
            return (0, 0);
        }
        let now = ticks();
        if elapsed(now, last_activity) > idle_ticks || elapsed(now, started) > idle_ticks {
            return (-1, 0);
        }

        let lbuf = slice_mut(addr_of_mut!(LINE_BUF) as *mut u8, LINE_CAP);
        let mut req = Req24::new(9);
        req.set_buf_mut(lbuf.as_mut_ptr(), LINE_CAP as u16);
        let (ax, _, _, _, _) = d7(0xd722, tok, conn, &mut req as *mut Req24 as u16);
        if ax == ERR_OK {
            let n = req.actual as usize;
            if n > 0 {
                unsafe {
                    LINE_POS = 0;
                    LINE_LEN = n;
                }
            }
        } else if ax == ERR_WOULDBLOCK || ax == ERR_TIMEOUT {
            if !conn_alive(conn) {
                return (0, 0);
            }
        } else {
            return (0, 0);
        }
    }
}

fn close_graceful(handle: u16, wait_ticks: u16) {
    let tok = unsafe { TOK };
    let mut req = Req24::new(wait_ticks);
    let _ = d7(0xd723, tok, handle, &mut req as *mut Req24 as u16);
}

fn abort_rst(handle: u16) {
    let tok = unsafe { TOK };
    let _ = d7(0xd726, tok, handle, 0);
}

// --- Filesystem helpers ----------------------------------------------------

fn lookup_path(path_cstr: *const u8) -> Option<FindData> {
    unsafe {
        rt_set_dta(addr_of_mut!(DTA) as *mut u8);
        if rt_findfirst(path_cstr, DOS_ATTR_ALL) == 0 {
            Some(*addr_of_mut!(DTA))
        } else {
            None
        }
    }
}

fn reserve_temp(target: &[u8], ext: &[u8], out: &mut [u8]) -> Option<u32> {
    let mut idx = 0u32;
    while idx < 10000 {
        let _ = format_temp_path(target, idx, ext, out)?;
        let fd = unsafe { rt_create_new(out.as_ptr()) };
        if fd >= 0 {
            return Some(fd as u32);
        }
        if fd != DOS_ERR_EXIST {
            return None;
        }
        idx += 1;
    }
    None
}

fn chdir_with_drive(path: &[u8]) -> bool {
    let old_drv = unsafe { rt_get_drive() };
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    if cstr_copy(path, pa).is_none() {
        return false;
    }
    if path.len() >= 2 && path[1] == b':' {
        let drv = drive_of_path(path);
        if drv == 0 || drv > 26 {
            return false;
        }
        unsafe {
            let _ = rt_set_drive(drv);
            if rt_get_drive() != drv {
                let _ = rt_set_drive(old_drv);
                return false;
            }
        }
    }
    if unsafe { rt_chdir(pa.as_ptr()) } == 0 {
        true
    } else {
        unsafe {
            let _ = rt_set_drive(old_drv);
        }
        false
    }
}

fn stream_file(conn: u16, path_cstr: *const u8) -> bool {
    let fd = unsafe { rt_open(path_cstr, 0) };
    if fd < 0 {
        let _ = send_line(conn, b"550 Cannot open file");
        return true;
    }
    let size = unsafe { rt_seek(fd as u32, 0, 2) };
    if size < 0 || unsafe { rt_seek(fd as u32, 0, 0) } < 0 {
        let _ = unsafe { rt_close(fd as u32) };
        let _ = send_line(conn, b"550 Cannot determine file size");
        return true;
    }
    let mut hdr = [0u8; 32];
    let mut p = 0usize;
    push_bytes(&mut hdr, &mut p, b"200 ");
    push_dec(&mut hdr, &mut p, size as u32, 1);
    if !send_line(conn, &hdr[..p]) {
        let _ = unsafe { rt_close(fd as u32) };
        return false;
    }
    let xbuf = slice_mut(addr_of_mut!(XFER_BUF) as *mut u8, XFER_CAP);
    let mut rem = size as u32;
    while rem > 0 {
        let want = rem.min(XFER_CAP as u32);
        let got = unsafe { rt_read(fd as u32, xbuf.as_mut_ptr(), want) };
        if got <= 0 || !send_all(conn, &xbuf[..got as usize]) {
            let _ = unsafe { rt_close(fd as u32) };
            return false;
        }
        rem -= got as u32;
    }
    let _ = unsafe { rt_close(fd as u32) };
    true
}

// --- Command handlers ------------------------------------------------------

fn do_hello(conn: u16) -> bool {
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    let clen = get_cwd_full(pa);
    if clen == 0 {
        return send_line(conn, b"550 Cannot determine current directory");
    }
    let mut buf = [0u8; 256];
    let mut p = 0usize;
    push_bytes(&mut buf, &mut p, b"200 AGENTD ");
    push_bytes(&mut buf, &mut p, AGENTD_VERSION);
    push_bytes(&mut buf, &mut p, b" ip=");
    push_ip(&mut buf, &mut p, unsafe { LOCAL_IP });
    push_bytes(&mut buf, &mut p, b" dir=");
    push_bytes(&mut buf, &mut p, &pa[..clen]);
    push_bytes(&mut buf, &mut p, b" free=");
    push_dec(&mut buf, &mut p, free_disk_kb(0), 1);
    push_bytes(&mut buf, &mut p, b"KB jobs=");
    push_dec(&mut buf, &mut p, unsafe { JOBS_THIS_BOOT as u32 }, 1);
    send_line(conn, &buf[..p])
}

fn do_pwd(conn: u16) -> bool {
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    let clen = get_cwd_full(pa);
    if clen == 0 {
        return send_line(conn, b"550 Cannot determine current directory");
    }
    let mut buf = [0u8; 210];
    let mut p = 0usize;
    push_bytes(&mut buf, &mut p, b"200 ");
    push_bytes(&mut buf, &mut p, &pa[..clen]);
    send_line(conn, &buf[..p])
}

fn do_cd(conn: u16, path: &[u8]) -> bool {
    if path.is_empty() {
        return send_line(conn, b"500 CD needs a directory");
    }
    if chdir_with_drive(path) {
        do_pwd(conn)
    } else {
        let mut buf = [0u8; 200];
        let mut p = 0usize;
        push_bytes(&mut buf, &mut p, b"550 Cannot change directory to ");
        push_bytes(&mut buf, &mut p, path);
        send_line(conn, &buf[..p])
    }
}

fn do_list(conn: u16, path: &[u8]) -> bool {
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    let mut p = 0usize;
    if path.is_empty() {
        push_bytes(pa, &mut p, b"*.*");
    } else {
        push_bytes(pa, &mut p, path);
        if path[path.len() - 1] != b'\\' {
            push_bytes(pa, &mut p, b"\\");
        }
        push_bytes(pa, &mut p, b"*.*");
    }
    pa[p] = 0;

    unsafe {
        rt_set_dta(addr_of_mut!(DTA) as *mut u8);
        if rt_findfirst(pa.as_ptr(), DOS_ATTR_ALL) != 0 {
            return send_line(conn, b"550 Cannot list directory");
        }
    }
    let mut count = 0u32;
    let mut line = [0u8; 128];
    let mut dt = [0u8; 32];
    loop {
        let ft = unsafe { *addr_of_mut!(DTA) };
        let dn = format_dos_datetime(ft.wr_date, ft.wr_time, &mut dt);
        let name = ft.name_bytes();
        let mut lp = 0usize;
        push_bytes(&mut line, &mut lp, b"200- ");
        push_bytes(&mut line, &mut lp, name);
        let mut pad = 13usize.saturating_sub(name.len());
        while pad > 0 {
            push_bytes(&mut line, &mut lp, b" ");
            pad -= 1;
        }
        push_bytes(&mut line, &mut lp, b" ");
        if ft.attrib & 0x10 != 0 {
            push_bytes(&mut line, &mut lp, b"<DIR>      ");
        } else {
            push_dec(&mut line, &mut lp, ft.size, 10);
            push_bytes(&mut line, &mut lp, b" ");
        }
        push_bytes(&mut line, &mut lp, &dt[..dn]);
        if !send_line(conn, &line[..lp]) {
            return false;
        }
        count += 1;
        if unsafe { rt_findnext() } != 0 {
            break;
        }
    }
    let mut sum = [0u8; 32];
    let mut sp = 0usize;
    push_bytes(&mut sum, &mut sp, b"200 ");
    push_dec(&mut sum, &mut sp, count, 1);
    push_bytes(&mut sum, &mut sp, b" entries");
    send_line(conn, &sum[..sp])
}

fn do_stat(conn: u16, path: &[u8]) -> bool {
    if path.is_empty() {
        return send_line(conn, b"500 STAT needs a path");
    }
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    if cstr_copy(path, pa).is_none() {
        return send_line(conn, b"500 Invalid path");
    }
    let ft = match lookup_path(pa.as_ptr()) {
        Some(f) => f,
        None => {
            let mut buf = [0u8; 200];
            let mut p = 0usize;
            push_bytes(&mut buf, &mut p, b"404 Not found: ");
            push_bytes(&mut buf, &mut p, path);
            return send_line(conn, &buf[..p]);
        }
    };
    let mut dt = [0u8; 32];
    let dn = format_dos_datetime(ft.wr_date, ft.wr_time, &mut dt);
    let mut buf = [0u8; 64];
    let mut p = 0usize;
    push_bytes(&mut buf, &mut p, b"200 ");
    if ft.attrib & 0x10 != 0 {
        push_bytes(&mut buf, &mut p, b"DIR ");
    } else {
        push_dec(&mut buf, &mut p, ft.size, 1);
        push_bytes(&mut buf, &mut p, b" ");
    }
    push_bytes(&mut buf, &mut p, &dt[..dn]);
    send_line(conn, &buf[..p])
}

/// Returns `0` continue, `1` end session, `2` stop daemon.
fn do_put(conn: u16, user: &[u8], rest: &[u8]) -> u8 {
    let (path, size) = match parse_put_args(rest) {
        Some(v) => v,
        None => {
            let _ = send_line(conn, b"500 Invalid PUT path or size");
            return 0;
        }
    };
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    if cstr_copy(path, pa).is_none() {
        let _ = send_line(conn, b"500 Invalid PUT path");
        return 0;
    }
    let target_exists = match lookup_path(pa.as_ptr()) {
        Some(ft) if ft.attrib & 0x10 != 0 => {
            let _ = send_line(conn, b"550 Target is a directory");
            return 0;
        }
        Some(_) => true,
        None => false,
    };
    let need_kb = (size / 1024) + u32::from(size % 1024 != 0);
    if need_kb > free_disk_kb(drive_of_path(path)) {
        let _ = send_line(conn, b"507 Not enough disk space");
        return 0;
    }
    let part = slice_mut(addr_of_mut!(PATH_B) as *mut u8, 200);
    let part_fd = match reserve_temp(path, b"TMP", part) {
        Some(fd) => fd,
        None => {
            let _ = send_line(conn, b"550 Cannot reserve staging file");
            return 0;
        }
    };

    let mut lmsg = [0u8; 200];
    let mut lp = 0usize;
    push_bytes(&mut lmsg, &mut lp, b"PUT ");
    push_bytes(&mut lmsg, &mut lp, path);
    push_bytes(&mut lmsg, &mut lp, b" by ");
    push_bytes(&mut lmsg, &mut lp, user);
    push_bytes(&mut lmsg, &mut lp, b" started");
    log_msg(&lmsg[..lp]);

    if !send_line(conn, b"200 Ready") {
        let _ = unsafe { rt_close(part_fd) };
        let _ = unsafe { rt_unlink(part.as_ptr()) };
        return 1;
    }

    let xbuf = slice_mut(addr_of_mut!(XFER_BUF) as *mut u8, XFER_CAP);
    let mut rem = size;
    let mut fail = 0u8; // 0 ok, 1 net lost, 2 esc, 3 write err
    while rem > 0 && fail == 0 {
        // Fill the buffer across as many receives as it takes before
        // writing: the network delivers segment-sized pieces, and a
        // DOS write per piece costs a filesystem round trip each. An
        // abort mid-fill discards the partial buffer together with
        // the staging file, exactly as an abort mid-write did.
        let want_total = rem.min(XFER_CAP as u32) as usize;
        let mut filled = 0usize;
        while filled < want_total {
            let n = recv_raw(conn, &mut xbuf[filled..want_total]);
            if n == -2 {
                fail = 2;
                break;
            }
            if n <= 0 {
                fail = 1;
                break;
            }
            filled += n as usize;
        }
        if fail != 0 {
            break;
        }
        if !write_all_fd(part_fd, &xbuf[..filled]) {
            fail = 3;
            break;
        }
        rem -= filled as u32;
    }
    if unsafe { rt_close(part_fd) } != 0 && fail == 0 {
        fail = 3;
    }
    if fail != 0 {
        let _ = unsafe { rt_unlink(part.as_ptr()) };
        log_msg(b"PUT aborted; staging file deleted");
        return if fail == 2 { 2 } else { 1 };
    }

    let bak = slice_mut(addr_of_mut!(PATH_C) as *mut u8, 200);
    if target_exists {
        let bfd = match reserve_temp(path, b"BAK", bak) {
            Some(fd) => fd,
            None => {
                let _ = send_line(conn, b"550 Cannot reserve backup file");
                return 0;
            }
        };
        if unsafe { rt_close(bfd) } != 0
            || unsafe { rt_unlink(bak.as_ptr()) } != 0
            || unsafe { rt_rename(pa.as_ptr(), bak.as_ptr()) } != 0
        {
            let _ = send_line(conn, b"550 Cannot move original to backup");
            return 0;
        }
    }
    if unsafe { rt_rename(part.as_ptr(), pa.as_ptr()) } != 0 {
        if target_exists {
            let _ = unsafe { rt_rename(bak.as_ptr(), pa.as_ptr()) };
        }
        let _ = send_line(conn, b"550 Activation failed");
        return 0;
    }
    if target_exists {
        let _ = unsafe { rt_unlink(bak.as_ptr()) };
    }
    log_msg(b"PUT stored");
    let _ = send_line(conn, b"200 Stored");
    0
}

fn do_get(conn: u16, path: &[u8]) -> bool {
    if path.is_empty() {
        return send_line(conn, b"500 GET needs a path");
    }
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    if cstr_copy(path, pa).is_none() {
        return send_line(conn, b"500 Invalid path");
    }
    match lookup_path(pa.as_ptr()) {
        None => {
            let mut buf = [0u8; 200];
            let mut p = 0usize;
            push_bytes(&mut buf, &mut p, b"404 Not found: ");
            push_bytes(&mut buf, &mut p, path);
            send_line(conn, &buf[..p])
        }
        Some(ft) if ft.attrib & 0x10 != 0 => send_line(conn, b"550 Target is a directory"),
        Some(_) => stream_file(conn, pa.as_ptr()),
    }
}

fn do_hash(conn: u16, path: &[u8]) -> bool {
    if path.is_empty() {
        return send_line(conn, b"500 HASH needs a path");
    }
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    if cstr_copy(path, pa).is_none() {
        return send_line(conn, b"500 Invalid path");
    }
    match lookup_path(pa.as_ptr()) {
        None => {
            let mut buf = [0u8; 200];
            let mut p = 0usize;
            push_bytes(&mut buf, &mut p, b"404 Not found: ");
            push_bytes(&mut buf, &mut p, path);
            return send_line(conn, &buf[..p]);
        }
        Some(ft) if ft.attrib & 0x10 != 0 => return send_line(conn, b"550 Target is a directory"),
        Some(_) => {}
    }
    let fd = unsafe { rt_open(pa.as_ptr(), 0) };
    if fd < 0 {
        return send_line(conn, b"550 Cannot open file");
    }
    let mut ctx = Sha256::new();
    let xbuf = slice_mut(addr_of_mut!(XFER_BUF) as *mut u8, XFER_CAP);
    loop {
        let got = unsafe { rt_read(fd as u32, xbuf.as_mut_ptr(), XFER_CAP as u32) };
        if got < 0 {
            let _ = unsafe { rt_close(fd as u32) };
            return send_line(conn, b"550 Read error");
        }
        if got == 0 {
            break;
        }
        ctx.update(&xbuf[..got as usize]);
        if esc_pressed() || !conn_alive(conn) {
            let _ = unsafe { rt_close(fd as u32) };
            return false;
        }
    }
    let _ = unsafe { rt_close(fd as u32) };
    let digest = ctx.finalize();
    let mut hex = [0u8; 64];
    to_hex(&digest, &mut hex);
    let mut out = [0u8; 72];
    let mut p = 0usize;
    push_bytes(&mut out, &mut p, b"200 ");
    push_bytes(&mut out, &mut p, &hex);
    send_line(conn, &out[..p])
}

fn do_del(conn: u16, path: &[u8]) -> bool {
    if path.is_empty() {
        return send_line(conn, b"500 DEL needs a path");
    }
    let pa = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    if cstr_copy(path, pa).is_none() {
        return send_line(conn, b"500 Invalid path");
    }
    match lookup_path(pa.as_ptr()) {
        None => {
            let mut buf = [0u8; 200];
            let mut p = 0usize;
            push_bytes(&mut buf, &mut p, b"404 Not found: ");
            push_bytes(&mut buf, &mut p, path);
            send_line(conn, &buf[..p])
        }
        Some(ft) if ft.attrib & 0x10 != 0 => {
            send_line(conn, b"550 Directory; DEL deletes files only")
        }
        Some(_) => {
            if unsafe { rt_unlink(pa.as_ptr()) } == 0 {
                log_msg(b"DEL ok");
                send_line(conn, b"200 Deleted")
            } else {
                send_line(conn, b"550 Cannot delete file")
            }
        }
    }
}

fn do_exec(conn: u16, user: &[u8], cmdline: &[u8]) -> bool {
    if cmdline.is_empty() {
        return send_line(conn, b"500 EXEC needs a command line");
    }
    let id = unsafe {
        if JOB_COUNTER >= 9999 {
            return send_line(conn, b"507 Job ID space exhausted");
        }
        JOB_COUNTER += 1;
        JOB_COUNTER
    };
    let bat = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    let outp = slice_mut(addr_of_mut!(PATH_B) as *mut u8, 200);
    let rec = slice_mut(addr_of_mut!(PATH_C) as *mut u8, 200);
    let bat_len = match format_job_path(jobs_bytes(), id, b"BAT", bat) {
        Some(n) => n,
        None => return send_line(conn, b"550 Job path too long"),
    };
    if format_job_path(jobs_bytes(), id, b"OUT", outp).is_none()
        || format_job_path(jobs_bytes(), id, b"REC", rec).is_none()
    {
        return send_line(conn, b"550 Job path too long");
    }

    let bfd = unsafe { rt_create(bat.as_ptr()) };
    if bfd < 0 {
        return send_line(conn, b"500 Cannot create job file");
    }
    let bok = write_all_fd(bfd as u32, b"@ECHO OFF\r\n")
        && write_all_fd(bfd as u32, cmdline)
        && write_all_fd(bfd as u32, b"\r\n");
    if unsafe { rt_close(bfd as u32) } != 0 || !bok {
        return send_line(conn, b"550 Cannot write job batch");
    }

    let ofd0 = unsafe { rt_create(outp.as_ptr()) };
    if ofd0 < 0 || unsafe { rt_close(ofd0 as u32) } != 0 {
        return send_line(conn, b"500 Cannot create output file");
    }
    let rfd0 = unsafe { rt_create(rec.as_ptr()) };
    if rfd0 < 0 {
        return send_line(conn, b"550 Cannot create job record");
    }
    let rok = write_all_fd(rfd0 as u32, b"running\r\n");
    if unsafe { rt_close(rfd0 as u32) } != 0 || !rok {
        return send_line(conn, b"550 Cannot persist job record");
    }

    log_msg(b"EXEC started");
    let started = ticks();
    let mut comspec = [0u8; 128];
    let cslen = unsafe { rt_getenv_comspec(comspec.as_mut_ptr(), 128) } as usize;
    if cslen == 0 {
        let def = b"C:\\COMMAND.COM\0";
        comspec[..def.len()].copy_from_slice(def);
    }

    let tail = slice_mut(addr_of_mut!(TAIL_BUF) as *mut u8, 132);
    let mut tp = 1usize;
    push_bytes(tail, &mut tp, b" /C ");
    push_bytes(tail, &mut tp, &bat[..bat_len]);
    tail[0] = (tp - 1) as u8;
    tail[tp] = b'\r';

    let mut rc = -1i32;
    let out_fd = unsafe { rt_open(outp.as_ptr(), 1) };
    let saved_out = unsafe { rt_dup(1) };
    let saved_err = unsafe { rt_dup(2) };
    if out_fd >= 0 && saved_out >= 0 && saved_err >= 0 {
        let ok1 = unsafe { rt_dup2(out_fd as u32, 1) } == 0;
        let ok2 = unsafe { rt_dup2(out_fd as u32, 2) } == 0;
        if ok1 && ok2 {
            rc = unsafe { rt_exec(comspec.as_ptr(), tail.as_ptr()) };
        }
        let r1 = unsafe { rt_dup2(saved_out as u32, 1) } == 0;
        let r2 = unsafe { rt_dup2(saved_err as u32, 2) } == 0;
        if !r1 || !r2 {
            rc = -1;
        }
    }
    if out_fd >= 0 {
        let _ = unsafe { rt_close(out_fd as u32) };
    }
    if saved_out >= 0 {
        let _ = unsafe { rt_close(saved_out as u32) };
    }
    if saved_err >= 0 {
        let _ = unsafe { rt_close(saved_err as u32) };
    }

    let secs = elapsed(ticks(), started) / TICKS_PER_SEC;
    let rfd = unsafe { rt_open(rec.as_ptr(), 1) };
    let mut rline = [0u8; 256];
    let mut rp = 0usize;
    push_bytes(&mut rline, &mut rp, b"exit=");
    if rc < 0 {
        push_bytes(&mut rline, &mut rp, b"-");
        push_dec(&mut rline, &mut rp, (-rc) as u32, 1);
    } else {
        push_dec(&mut rline, &mut rp, rc as u32, 1);
    }
    push_bytes(&mut rline, &mut rp, b" user=");
    push_bytes(&mut rline, &mut rp, user);
    push_bytes(&mut rline, &mut rp, b" secs=");
    push_dec(&mut rline, &mut rp, secs, 1);
    push_bytes(&mut rline, &mut rp, b" cmd=");
    push_bytes(&mut rline, &mut rp, cmdline);
    push_bytes(&mut rline, &mut rp, b"\r\n");

    let mut persisted = false;
    if rfd >= 0 {
        let _ = unsafe { rt_seek(rfd as u32, 0, 2) };
        let wok = write_all_fd(rfd as u32, &rline[..rp]);
        persisted = unsafe { rt_close(rfd as u32) } == 0 && wok;
    }
    if !persisted {
        return send_line(conn, b"550 Job outcome not persisted");
    }

    unsafe {
        JOBS_THIS_BOOT += 1;
    }
    let mut reply = [0u8; 64];
    let mut p = 0usize;
    push_bytes(&mut reply, &mut p, b"200 Job ");
    push_dec(&mut reply, &mut p, id as u32, 4);
    push_bytes(&mut reply, &mut p, b" exit=");
    if rc < 0 {
        push_bytes(&mut reply, &mut p, b"-");
        push_dec(&mut reply, &mut p, (-rc) as u32, 1);
    } else {
        push_dec(&mut reply, &mut p, rc as u32, 1);
    }
    send_line(conn, &reply[..p])
}

fn do_status(conn: u16, arg: &[u8]) -> bool {
    let id = match parse_u32(trim_ascii(arg)) {
        Some(v) if v > 0 && v <= 9999 => v as u16,
        _ => return send_line(conn, b"500 STATUS needs a job id"),
    };
    let rec = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    if format_job_path(jobs_bytes(), id, b"REC", rec).is_none() {
        return send_line(conn, b"404 No such job");
    }
    let mut buf = [0u8; 256];
    let n = match read_small_file(rec.as_ptr(), &mut buf) {
        Some(n) => n,
        None => {
            let bat = slice_mut(addr_of_mut!(PATH_B) as *mut u8, 200);
            let _ = format_job_path(jobs_bytes(), id, b"BAT", bat);
            if lookup_path(bat.as_ptr()).is_some() {
                return send_line(conn, b"200 UNKNOWN job has no record");
            }
            return send_line(conn, b"404 No such job");
        }
    };
    let mut chosen = b"".as_slice();
    for raw in buf[..n].split(|&b| b == b'\n') {
        let l = trim_ascii(raw);
        if !l.is_empty() && l != b"running" {
            chosen = l;
        }
    }
    if !chosen.starts_with(b"exit=") {
        return send_line(conn, b"200 UNKNOWN job interrupted or incomplete");
    }
    let after = &chosen[5..];
    let mut end = 0usize;
    if end < after.len() && after[end] == b'-' {
        end += 1;
    }
    while end < after.len() && after[end].is_ascii_digit() {
        end += 1;
    }
    let mut reply = [0u8; 300];
    let mut p = 0usize;
    push_bytes(&mut reply, &mut p, b"200 DONE exit=");
    push_bytes(&mut reply, &mut p, &after[..end]);
    push_bytes(&mut reply, &mut p, b" (");
    push_bytes(&mut reply, &mut p, chosen);
    push_bytes(&mut reply, &mut p, b")");
    send_line(conn, &reply[..p])
}

fn do_out(conn: u16, arg: &[u8]) -> bool {
    let id = match parse_u32(trim_ascii(arg)) {
        Some(v) if v > 0 && v <= 9999 => v as u16,
        _ => return send_line(conn, b"500 OUT needs a job id"),
    };
    let outp = slice_mut(addr_of_mut!(PATH_A) as *mut u8, 200);
    if format_job_path(jobs_bytes(), id, b"OUT", outp).is_none() {
        return send_line(conn, b"404 No output for job");
    }
    if lookup_path(outp.as_ptr()).is_none() {
        return send_line(conn, b"404 No output for job");
    }
    stream_file(conn, outp.as_ptr())
}

fn do_reboot(conn: u16, rest: &[u8]) -> u8 {
    let arg = trim_ascii(rest);
    let mode = if arg.is_empty() || eq_ignore_ascii_case(arg, b"STICKY") {
        0u8
    } else if eq_ignore_ascii_case(arg, b"ONCE") {
        1u8
    } else if eq_ignore_ascii_case(arg, b"CLEAR") {
        2u8
    } else {
        let _ = send_line(conn, b"500 REBOOT takes STICKY, ONCE or CLEAR");
        return 0;
    };

    if mode == 0 && !write_sticky_flag(unsafe { (*addr_of_mut!(CFG)).sticky_count }) {
        let _ = send_line(conn, b"550 Sticky flag could not be written");
        return 0;
    }
    if mode == 2 {
        let rc = unsafe { rt_unlink(sticky_cstr()) };
        if rc != 0 && rc != DOS_ERR_NOENT {
            let _ = send_line(conn, b"550 Cannot clear sticky flag");
            return 0;
        }
    }
    log_msg(match mode {
        0 => b"REBOOT STICKY",
        1 => b"REBOOT ONCE",
        _ => b"REBOOT CLEAR",
    });
    let _ = send_line(conn, b"200 Rebooting");
    close_graceful(conn, 18);
    let start = ticks();
    while elapsed(ticks(), start) < 18 {
        unsafe { rt_int28() };
    }
    unsafe { rt_warm_boot() };
    log_msg(b"REBOOT FAILED");
    1
}

// --- Session loop ----------------------------------------------------------

/// Returns `true` if operator pressed ESC to stop daemon.
fn serve_session(conn: u16) -> bool {
    unsafe {
        LINE_POS = 0;
        LINE_LEN = 0;
    }
    let idle_secs = unsafe { (*addr_of_mut!(CFG)).idle_secs };
    let lockout_secs = unsafe { (*addr_of_mut!(CFG)).lockout_secs };
    let auth_started = ticks();
    let mut authed = false;
    let mut user = [0u8; 24];
    let mut user_len = 0usize;

    let mut banner = [0u8; 48];
    let mut bp = 0usize;
    push_bytes(&mut banner, &mut bp, b"220 AGENTD ");
    push_bytes(&mut banner, &mut bp, AGENTD_VERSION);
    push_bytes(&mut banner, &mut bp, b" ready");
    if !send_line(conn, &banner[..bp]) {
        return unsafe { CTRL_ABORT };
    }

    let cmd = slice_mut(addr_of_mut!(CMD_BUF) as *mut u8, CMD_CAP);
    loop {
        let (rc, len) = read_line(conn, cmd, idle_secs);
        if unsafe { CTRL_ABORT } {
            return true;
        }
        if rc == 0 {
            return false;
        }
        if rc == -1 {
            let _ = send_line(conn, b"421 Idle timeout, closing");
            return false;
        }
        if rc == -2 {
            let _ = send_line(conn, b"500 Line too long");
            continue;
        }

        let (verb, rest) = split_verb(&cmd[..len]);
        if eq_ignore_ascii_case(verb, b"QUIT") {
            let _ = send_line(conn, b"200 Bye");
            return false;
        }

        if !authed {
            if elapsed(ticks(), auth_started) > (idle_secs as u32).saturating_mul(TICKS_PER_SEC) {
                let _ = send_line(conn, b"421 Authentication deadline expired");
                return false;
            }
            if !eq_ignore_ascii_case(verb, b"AUTH") {
                if !send_line(conn, b"530 Authenticate first") {
                    return false;
                }
                continue;
            }
            let (u, r2) = split_verb(rest);
            let (s, _) = split_verb(r2);
            if !u.is_empty() && unsafe { (*addr_of_mut!(USERS)).check_credentials(u, s) } {
                authed = true;
                let n = u.len().min(user.len());
                user[..n].copy_from_slice(&u[..n]);
                user_len = n;
                unsafe {
                    AUTH_FAILURES = 0;
                }
                log_msg(b"AUTH ok");
                let mut ok = [0u8; 48];
                let mut op = 0usize;
                push_bytes(&mut ok, &mut op, b"200 Authenticated as ");
                push_bytes(&mut ok, &mut op, &user[..user_len]);
                if !send_line(conn, &ok[..op]) {
                    return false;
                }
            } else {
                unsafe {
                    AUTH_FAILURES = AUTH_FAILURES.saturating_add(1);
                }
                log_msg(b"AUTH failed");
                if unsafe { AUTH_FAILURES } >= MAX_AUTH_FAILURES {
                    unsafe {
                        AUTH_FAILURES = 0;
                        LOCKOUT_ACTIVE = true;
                        LOCKOUT_START = ticks();
                        LOCKOUT_DUR = (lockout_secs as u32).saturating_mul(TICKS_PER_SEC);
                    }
                    let _ = send_line(conn, b"421 Too many failures, closing");
                    return false;
                }
                if !send_line(conn, b"530 Authentication failed") {
                    return false;
                }
            }
            continue;
        }

        let ok = if eq_ignore_ascii_case(verb, b"HELLO") {
            do_hello(conn)
        } else if eq_ignore_ascii_case(verb, b"PWD") {
            do_pwd(conn)
        } else if eq_ignore_ascii_case(verb, b"CD") {
            do_cd(conn, rest)
        } else if eq_ignore_ascii_case(verb, b"LIST") {
            do_list(conn, rest)
        } else if eq_ignore_ascii_case(verb, b"STAT") {
            do_stat(conn, rest)
        } else if eq_ignore_ascii_case(verb, b"EXEC") {
            do_exec(conn, &user[..user_len], rest)
        } else if eq_ignore_ascii_case(verb, b"STATUS") {
            do_status(conn, rest)
        } else if eq_ignore_ascii_case(verb, b"OUT") {
            do_out(conn, rest)
        } else if eq_ignore_ascii_case(verb, b"PUT") {
            let act = do_put(conn, &user[..user_len], rest);
            if act == 2 {
                return true;
            }
            act == 0
        } else if eq_ignore_ascii_case(verb, b"GET") {
            do_get(conn, rest)
        } else if eq_ignore_ascii_case(verb, b"HASH") {
            do_hash(conn, rest)
        } else if eq_ignore_ascii_case(verb, b"DEL") {
            do_del(conn, rest)
        } else if eq_ignore_ascii_case(verb, b"REBOOT") {
            let act = do_reboot(conn, rest);
            if act != 0 {
                return false;
            }
            true
        } else if eq_ignore_ascii_case(verb, b"AUTH") {
            send_line(conn, b"200 Already authenticated")
        } else {
            send_line(conn, b"500 Unknown command")
        };
        if !ok {
            return unsafe { CTRL_ABORT };
        }
    }
}

#[no_mangle]
pub extern "C" fn rust_main() -> u32 {
    puts(b"FNAGENTD ");
    puts(AGENTD_VERSION);
    puts(b" - AGENTD over FNSTACK v2.0\r\n");

    init_paths();

    let mut cmd = [0u8; 128];
    let clen = unsafe { rt_cmdline(cmd.as_mut_ptr()) } as usize;
    let tail = trim_ascii(&cmd[..clen]);
    if eq_ignore_ascii_case(tail, b"/STICKY") || eq_ignore_ascii_case(tail, b"-STICKY") {
        return sticky_check_main();
    }

    let _ = unsafe { rt_mkdir(addr_of_mut!(JOBS_DIR) as *const u8) };
    load_config();
    if unsafe { (*addr_of_mut!(CFG)).invalid } {
        puts(b"Invalid AGENTD.CFG; refusing to start.\r\n");
        return EXIT_CLEAN_STOP;
    }
    if load_users() == 0 {
        puts(b"No usable credentials in USERS.TXT; refusing to start.\r\n");
        return EXIT_CLEAN_STOP;
    }

    if !check_fnstack(NEED_CAPS) {
        return EXIT_CLEAN_STOP;
    }
    let mut netcfg = ConfigBlock::new();
    if !get_config(&mut netcfg) || netcfg.local_ip == [0; 4] {
        puts(b"FNSTACK not configured (local_ip=0.0.0.0); run FNDHCP first.\r\n");
        return EXIT_CLEAN_STOP;
    }
    unsafe {
        LOCAL_IP = netcfg.local_ip;
    }
    let tok = match register_dyn() {
        Some(t) => t,
        None => {
            puts(b"FNSTACK register failed.\r\n");
            return EXIT_CLEAN_STOP;
        }
    };
    unsafe {
        TOK = tok;
        JOB_COUNTER = scan_existing_jobs();
    }
    let _ = chdir_with_drive(home_bytes());

    let port = unsafe { (*addr_of_mut!(CFG)).port };
    let mut sbuf = [0u8; 96];
    let mut sp = 0usize;
    push_bytes(&mut sbuf, &mut sp, b"FNAGENTD started on ");
    push_ip(&mut sbuf, &mut sp, unsafe { LOCAL_IP });
    push_bytes(&mut sbuf, &mut sp, b" port ");
    push_dec(&mut sbuf, &mut sp, port as u32, 1);
    log_msg(&sbuf[..sp]);

    loop {
        let mut lreq = Req24::new(0);
        lreq.local_port = port;
        let (ax, _, lh, _, _) = d7(0xd724, tok, 0, &mut lreq as *mut Req24 as u16);
        if ax != 0 {
            puts(b"TCP listen failed.\r\n");
            break;
        }

        let mut conn = 0u16;
        let mut peer_ip = [0u8; 4];
        let mut stop = false;
        loop {
            if esc_pressed() {
                stop = true;
                break;
            }
            let mut areq = Req24::new(2);
            let (aax, _, ch, _, _) = d7(0xd725, tok, lh, &mut areq as *mut Req24 as u16);
            if aax == 0 && ch != 0 {
                conn = ch;
                peer_ip = areq.peer_ip;
                break;
            }
        }
        close_graceful(lh, 0);

        if stop {
            if conn != 0 {
                abort_rst(conn);
            }
            log_msg(b"FNAGENTD stopped from console");
            break;
        }

        if !unsafe { (*addr_of_mut!(CFG)).peer_allowed(peer_ip) } {
            log_msg(b"Rejected peer: not on allowlist");
            abort_rst(conn);
            continue;
        }
        unsafe {
            if LOCKOUT_ACTIVE {
                if elapsed(ticks(), LOCKOUT_START) < LOCKOUT_DUR {
                    log_msg(b"Dropped peer during lockout");
                    abort_rst(conn);
                    continue;
                }
                LOCKOUT_ACTIVE = false;
            }
        }

        let stop_after = serve_session(conn);
        close_graceful(conn, 18);
        if stop_after {
            log_msg(b"FNAGENTD stopped from console");
            break;
        }
    }

    unregister(tok);
    EXIT_CLEAN_STOP
}
