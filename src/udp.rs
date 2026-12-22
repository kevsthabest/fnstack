use crate::wire::{word, PROTO_UDP};
use crate::{
    ERR_BADARG, ERR_BADHANDLE, ERR_DUPLICATE, ERR_EXHAUSTED, ERR_OK, ERR_SHORTBUF, ERR_WOULDBLOCK,
};

pub const UDP_SOCKETS: usize = 4;
pub const UDP_POOL_BYTES: usize = 2976;
pub const UDP_PER_SOCK_MAX: u8 = 2;
pub const UDP_MAX_PAYLOAD: usize = 1472;
pub const UDP_HDR_LEN: usize = 10; // [sock, pad, len_lo, len_hi, port_lo, port_hi, ip0..ip3]
pub const RESERVED_TEST_PORT: u16 = 8024;

#[derive(Clone, Copy)]
pub struct UdpSocket {
    pub owner: u16,
    pub port: u16,
    pub handle: u16,
    pub cb_off: u16,
    pub cb_seg: u16,
    pub queued: u8,
    pub notified: bool,
}

impl UdpSocket {
    const fn empty() -> Self {
        Self {
            owner: 0,
            port: 0,
            handle: 0,
            cb_off: 0,
            cb_seg: 0,
            queued: 0,
            notified: false,
        }
    }

    pub fn has_callback(&self) -> bool {
        self.cb_off != 0 || self.cb_seg != 0
    }
}

#[derive(Clone, Copy)]
pub struct UdpMeta {
    pub offset: usize,
    pub len: u16,
    pub src_port: u16,
    pub src_ip: [u8; 4],
}

pub struct UdpState {
    pub sockets: [UdpSocket; UDP_SOCKETS],
    gen: u16,
    next_ephemeral: u16,
    pub used: usize,
    pub cb_count: u8,
    pub open_count: u8,
}

impl UdpState {
    pub const fn new() -> Self {
        Self {
            sockets: [UdpSocket::empty(); UDP_SOCKETS],
            gen: 0,
            next_ephemeral: 49152,
            used: 0,
            cb_count: 0,
            open_count: 0,
        }
    }

    pub fn active_mask(&self) -> u16 {
        let mut mask = 0u16;
        for (i, s) in self.sockets.iter().enumerate() {
            if s.owner != 0 {
                mask |= 1u16 << i;
            }
        }
        mask
    }

    pub fn owner_has_open(&self, owner: u16) -> bool {
        self.sockets.iter().any(|s| s.owner == owner)
    }

    pub fn is_port_open(&self, port: u16) -> bool {
        self.sockets.iter().any(|s| s.owner != 0 && s.port == port)
    }

    pub fn find(&self, owner: u16, handle: u16) -> Option<usize> {
        if owner == 0 || handle == 0 {
            return None;
        }
        self.sockets
            .iter()
            .position(|s| s.owner == owner && s.handle == handle)
    }

    pub fn open(
        &mut self,
        owner: u16,
        requested_port: u16,
        cb_off: u16,
        cb_seg: u16,
    ) -> Result<u16, u16> {
        let slot = match self.sockets.iter().position(|s| s.owner == 0) {
            Some(i) => i,
            None => return Err(ERR_EXHAUSTED),
        };
        let port = if requested_port == 0 {
            let mut chosen = 0u16;
            for _ in 0..16383 {
                let cand = self.next_ephemeral;
                self.next_ephemeral = if cand >= 65534 { 49152 } else { cand + 1 };
                if cand != RESERVED_TEST_PORT && !self.is_port_open(cand) {
                    chosen = cand;
                    break;
                }
            }
            if chosen == 0 {
                return Err(ERR_EXHAUSTED);
            }
            chosen
        } else {
            if requested_port == RESERVED_TEST_PORT || self.is_port_open(requested_port) {
                return Err(ERR_DUPLICATE);
            }
            requested_port
        };
        self.gen = self.gen.wrapping_add(1) & 0x3fff;
        if self.gen == 0 {
            self.gen = 1;
        }
        let handle = (self.gen << 2) | (slot as u16);
        let has_cb = cb_off != 0 || cb_seg != 0;
        self.sockets[slot] = UdpSocket {
            owner,
            port,
            handle,
            cb_off,
            cb_seg,
            queued: 0,
            notified: false,
        };
        self.open_count += 1;
        if has_cb {
            self.cb_count += 1;
        }
        Ok(handle)
    }

    pub fn close(&mut self, owner: u16, handle: u16, pool: &mut [u8; UDP_POOL_BYTES]) -> u16 {
        let slot = match self.find(owner, handle) {
            Some(i) => i,
            None => return ERR_BADHANDLE,
        };
        self.purge_socket(slot, pool);
        let had_cb = self.sockets[slot].has_callback();
        self.sockets[slot] = UdpSocket::empty();
        self.open_count -= 1;
        if had_cb {
            self.cb_count -= 1;
        }
        ERR_OK
    }

    pub fn purge_socket(&mut self, slot: usize, pool: &mut [u8; UDP_POOL_BYTES]) {
        let mut pos = 0usize;
        while pos + UDP_HDR_LEN <= self.used {
            let rec_sock = pool[pos] as usize;
            let len = u16::from_le_bytes([pool[pos + 2], pool[pos + 3]]) as usize;
            let total = UDP_HDR_LEN + len;
            if rec_sock == slot {
                crate::shift_left(pool, pos, pos + total, self.used - (pos + total));
                self.used -= total;
            } else {
                pos += total;
            }
        }
        self.sockets[slot].queued = 0;
        self.sockets[slot].notified = false;
    }

    /// Enqueues a validated UDP segment (including its 8-byte UDP header) if a matching socket is open.
    /// Returns `true` if the frame matched an open socket (even if dropped due to overflow).
    #[inline(never)]
    pub fn enqueue(
        &mut self,
        udp_seg: &[u8],
        src_ip: [u8; 4],
        pool: &mut [u8; UDP_POOL_BYTES],
        drops: &mut u32,
    ) -> bool {
        if udp_seg.len() < 8 {
            return false;
        }
        let src_port = word(&udp_seg[0..2]);
        let dst_port = word(&udp_seg[2..4]);
        let slot = match self
            .sockets
            .iter()
            .position(|s| s.owner != 0 && s.port == dst_port)
        {
            Some(i) => i,
            None => return false,
        };
        let payload = &udp_seg[8..];
        if src_port == 0 || payload.len() > UDP_MAX_PAYLOAD {
            return true;
        }
        let needed = UDP_HDR_LEN + payload.len();
        if self.sockets[slot].queued >= UDP_PER_SOCK_MAX || self.used + needed > UDP_POOL_BYTES {
            *drops = drops.wrapping_add(1);
            return true;
        }
        let pos = self.used;
        pool[pos] = slot as u8;
        pool[pos + 1] = 0;
        pool[pos + 2..pos + 4].copy_from_slice(&(payload.len() as u16).to_le_bytes());
        pool[pos + 4..pos + 6].copy_from_slice(&src_port.to_le_bytes());
        pool[pos + 6..pos + 10].copy_from_slice(&src_ip);
        pool[pos + UDP_HDR_LEN..pos + needed].copy_from_slice(payload);
        self.used += needed;
        self.sockets[slot].queued += 1;
        true
    }

    pub fn peek_socket(&self, slot: usize, pool: &[u8; UDP_POOL_BYTES]) -> Option<UdpMeta> {
        let mut pos = 0usize;
        while pos + UDP_HDR_LEN <= self.used {
            let rec_sock = pool[pos] as usize;
            let len = u16::from_le_bytes([pool[pos + 2], pool[pos + 3]]);
            let total = UDP_HDR_LEN + len as usize;
            if rec_sock == slot {
                let src_port = u16::from_le_bytes([pool[pos + 4], pool[pos + 5]]);
                let mut src_ip = [0u8; 4];
                src_ip.copy_from_slice(&pool[pos + 6..pos + 10]);
                return Some(UdpMeta {
                    offset: pos + UDP_HDR_LEN,
                    len,
                    src_port,
                    src_ip,
                });
            }
            pos += total;
        }
        None
    }

    pub fn remove_meta(&mut self, slot: usize, meta: UdpMeta, pool: &mut [u8; UDP_POOL_BYTES]) {
        let rec_start = meta.offset - UDP_HDR_LEN;
        let rec_end = meta.offset + meta.len as usize;
        crate::shift_left(pool, rec_start, rec_end, self.used - rec_end);
        self.used -= rec_end - rec_start;
        self.sockets[slot].queued = self.sockets[slot].queued.saturating_sub(1);
    }

    pub fn pop_into(
        &mut self,
        owner: u16,
        handle: u16,
        dst: &mut [u8],
        pool: &mut [u8; UDP_POOL_BYTES],
    ) -> Result<(u16, u16, [u8; 4]), (u16, u16)> {
        let slot = match self.find(owner, handle) {
            Some(i) => i,
            None => return Err((ERR_BADHANDLE, 0)),
        };
        let meta = match self.peek_socket(slot, pool) {
            Some(m) => m,
            None => return Err((ERR_WOULDBLOCK, 0)),
        };
        if dst.len() < meta.len as usize {
            return Err((ERR_SHORTBUF, meta.len));
        }
        dst[..meta.len as usize]
            .copy_from_slice(&pool[meta.offset..meta.offset + meta.len as usize]);
        self.remove_meta(slot, meta, pool);
        Ok((meta.len, meta.src_port, meta.src_ip))
    }

    pub fn reset_notifications(&mut self) {
        for s in &mut self.sockets {
            s.notified = false;
        }
    }

    pub fn next_notification(&mut self) -> Option<(usize, u16, u16, u16, u16)> {
        for (i, s) in self.sockets.iter_mut().enumerate() {
            if s.owner != 0 && s.queued > 0 && s.has_callback() && !s.notified {
                s.notified = true;
                return Some((i, s.owner, s.handle, s.cb_off, s.cb_seg));
            }
        }
        None
    }

    pub fn build_udp_header(
        out: &mut crate::wire::Frame,
        src_port: u16,
        dst_port: u16,
        payload_len: usize,
    ) -> usize {
        let l4 = payload_len + 8;
        crate::wire::put(&mut out[34..], src_port);
        crate::wire::put(&mut out[36..], dst_port);
        crate::wire::put(&mut out[38..], l4 as u16);
        let _ = (ERR_BADARG, ERR_OK, PROTO_UDP);
        l4
    }
}
