use crate::arp::ArpCache;
use crate::config::{NetConfig, NextHop, Stats};
use crate::elapsed;
use crate::wire::{build_arp, build_ipv4, long, put, write32, Frame, PROTO_TCP};
use crate::{
    ERR_BADARG, ERR_BADHANDLE, ERR_CLOSED, ERR_DUPLICATE, ERR_EXHAUSTED, ERR_OK, ERR_WOULDBLOCK,
};

pub const TCP_STREAMS: usize = 4;
pub const TCP_LISTENERS: usize = 2;
pub const TCP_MSS: usize = 1460;
pub const TCP_MAX_RETRIES: u8 = 6;
pub const TCP_RTO_BASE: u32 = 19;

// Tiered (rx_cap, tx_cap) buffers per stream slot.
pub const TCP_TIERS: [(usize, usize); TCP_STREAMS] = [
    (4380, 4096), // slot 0: 3xMSS RX, 4 KiB TX (8,476 B)
    (4380, 4096), // slot 1: 3xMSS RX, 4 KiB TX (8,476 B)
    (256, 256),   // slot 2: 512 B
    (256, 256),   // slot 3: 512 B
];

pub const TCP_POOL_BYTES: usize = 8476 + 8476 + 512 + 512;

pub const fn tier_rx_offset(slot: usize) -> usize {
    let mut off = 0usize;
    let mut i = 0usize;
    while i < slot {
        off += TCP_TIERS[i].0 + TCP_TIERS[i].1;
        i += 1;
    }
    off
}

pub const fn tier_tx_offset(slot: usize) -> usize {
    tier_rx_offset(slot) + TCP_TIERS[slot].0
}

#[cfg_attr(test, derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Free,
    Arp,
    Syn,
    SynAck,
    Data,
    Fin,
    Done,
    Failed,
}

#[derive(Clone, Copy)]
pub struct Listener {
    pub owner: u16,
    pub port: u16,
    pub handle: u16,
}

impl Listener {
    const fn empty() -> Self {
        Self {
            owner: 0,
            port: 0,
            handle: 0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct TcpStream {
    pub owner: u16,
    pub handle: u16,
    pub claimed: bool,
    pub listen_handle: u16,
    pub accepted: bool,
    pub public: bool,
    pub phase: Phase,
    pub local_port: u16,
    pub peer_port: u16,
    pub peer_ip: [u8; 4],
    pub peer_mac: [u8; 6],
    pub peer_mss: u16,
    pub peer_win: u16,
    pub peer_fin: bool,
    pub closing: bool,
    pub pending_ack: bool,
    pub win_update: bool,
    pub send_rst: bool,
    pub fast_rtx: bool,
    pub need_rtx: bool,
    pub seq: u32,
    pub ack: u32,
    pub last_tx: u32,
    pub retries: u8,
    pub dup_acks: u8,
    pub rx_head: u16,
    pub rx_len: u16,
    pub tx_head: u16,
    pub tx_len: u16,
    pub in_flight: u16,
    pub adv_win: u16,
    pub win_t0: u32,
    pub win_stage: u8,
}

impl TcpStream {
    const fn empty() -> Self {
        Self {
            owner: 0,
            handle: 0,
            claimed: false,
            listen_handle: 0,
            accepted: false,
            public: true,
            phase: Phase::Free,
            local_port: 0,
            peer_port: 0,
            peer_ip: [0; 4],
            peer_mac: [0; 6],
            peer_mss: TCP_MSS as u16,
            peer_win: 0,
            peer_fin: false,
            closing: false,
            pending_ack: false,
            win_update: false,
            send_rst: false,
            fast_rtx: false,
            need_rtx: false,
            seq: 0,
            ack: 0,
            last_tx: 0,
            retries: 0,
            dup_acks: 0,
            rx_head: 0,
            rx_len: 0,
            tx_head: 0,
            tx_len: 0,
            in_flight: 0,
            adv_win: 0,
            win_t0: 0,
            win_stage: 0,
        }
    }

    pub fn api_state(&self) -> u16 {
        match self.phase {
            Phase::Arp | Phase::Syn | Phase::SynAck => 0,
            Phase::Data if self.peer_fin => 2,
            Phase::Data => 1,
            Phase::Fin => {
                if self.peer_fin {
                    2
                } else {
                    1
                }
            }
            Phase::Done => 3,
            Phase::Failed => 4,
            Phase::Free => 3,
        }
    }

    #[inline(never)]
    pub fn clear(&mut self) {
        *self = Self::empty();
    }
}

pub struct TcpState {
    pub streams: [TcpStream; TCP_STREAMS],
    pub listeners: [Listener; TCP_LISTENERS],
    stream_gen: u16,
    listen_gen: u16,
    next_ephemeral: u16,
    seq_seed: u32,
    rr_next: u8,
}

impl TcpState {
    pub const fn new() -> Self {
        Self {
            streams: [TcpStream::empty(); TCP_STREAMS],
            listeners: [Listener::empty(); TCP_LISTENERS],
            stream_gen: 0,
            listen_gen: 0,
            next_ephemeral: 49152,
            seq_seed: 100003,
            rr_next: 0,
        }
    }

    pub fn active_stream_count(&self) -> u8 {
        self.streams
            .iter()
            .filter(|s| s.phase != Phase::Free && s.public)
            .count() as u8
    }

    pub fn active_mask(&self) -> u16 {
        let mut mask = 0u16;
        for (i, s) in self.streams.iter().enumerate() {
            if s.phase != Phase::Free {
                mask |= 1u16 << (4 + i);
            }
        }
        for (i, l) in self.listeners.iter().enumerate() {
            if l.owner != 0 {
                mask |= 1u16 << (8 + i);
            }
        }
        mask
    }

    pub fn has_work(&self) -> bool {
        self.streams.iter().any(|s| s.phase != Phase::Free)
            || self.listeners.iter().any(|l| l.owner != 0)
    }

    pub fn owner_has_open(&self, owner: u16) -> bool {
        self.streams
            .iter()
            .any(|s| s.owner == owner && s.phase != Phase::Free)
            || self.listeners.iter().any(|l| l.owner == owner)
    }

    pub fn find_stream(&self, owner: u16, handle: u16) -> Option<usize> {
        if owner == 0 || handle == 0 || handle & 0x8000 != 0 {
            return None;
        }
        self.streams.iter().position(|s| {
            s.phase != Phase::Free && s.owner == owner && s.handle == handle && s.claimed
        })
    }

    pub fn find_listener(&self, owner: u16, handle: u16) -> Option<usize> {
        if owner == 0 || handle & 0x8000 == 0 {
            return None;
        }
        self.listeners
            .iter()
            .position(|l| l.owner == owner && l.handle == handle)
    }

    fn alloc_stream_handle(&mut self, slot: usize) -> u16 {
        self.stream_gen = self.stream_gen.wrapping_add(1) & 0x0fff;
        if self.stream_gen == 0 {
            self.stream_gen = 1;
        }
        (self.stream_gen << 3) | (slot as u16)
    }

    fn alloc_ephemeral(&mut self) -> u16 {
        let p = self.next_ephemeral;
        self.next_ephemeral = if p >= 65534 { 49152 } else { p + 1 };
        p
    }

    fn next_seq(&mut self, now: u32) -> u32 {
        self.seq_seed = now
            .wrapping_mul(13703)
            .wrapping_add(self.seq_seed)
            .wrapping_add(100003);
        self.seq_seed
    }

    pub fn listen(&mut self, owner: u16, port: u16) -> Result<u16, u16> {
        if port == 0 {
            return Err(ERR_BADARG);
        }
        if self
            .listeners
            .iter()
            .any(|l| l.owner != 0 && l.port == port)
        {
            return Err(ERR_DUPLICATE);
        }
        let slot = match self.listeners.iter().position(|l| l.owner == 0) {
            Some(i) => i,
            None => return Err(ERR_EXHAUSTED),
        };
        self.listen_gen = self.listen_gen.wrapping_add(1) & 0x1fff;
        if self.listen_gen == 0 {
            self.listen_gen = 1;
        }
        let handle = 0x8000 | (self.listen_gen << 2) | (slot as u16);
        self.listeners[slot] = Listener {
            owner,
            port,
            handle,
        };
        Ok(handle)
    }

    pub fn accept(&mut self, owner: u16, listen_handle: u16) -> Result<(u16, u16, [u8; 4]), u16> {
        if self.find_listener(owner, listen_handle).is_none() {
            return Err(ERR_BADHANDLE);
        }
        for s in &mut self.streams {
            if s.listen_handle == listen_handle
                && !s.accepted
                && matches!(s.phase, Phase::Data | Phase::Fin)
            {
                s.accepted = true;
                s.claimed = true;
                s.owner = owner;
                return Ok((s.handle, s.peer_port, s.peer_ip));
            }
        }
        Err(ERR_WOULDBLOCK)
    }

    pub fn connect_start_or_poll(
        &mut self,
        owner: u16,
        local_port: u16,
        peer_port: u16,
        peer_ip: [u8; 4],
        cfg: &NetConfig,
        now: u32,
    ) -> Result<u16, u16> {
        if peer_port == 0 || !cfg.is_valid_unicast_dst(peer_ip) || cfg.local_ip == [0; 4] {
            return Err(ERR_BADARG);
        }
        // Check if this owner already has an unclaimed pending connect matching (peer_ip, peer_port).
        if let Some(slot) = self.streams.iter().position(|s| {
            s.public
                && !s.claimed
                && s.listen_handle == 0
                && s.owner == owner
                && s.peer_ip == peer_ip
                && s.peer_port == peer_port
                && s.phase != Phase::Free
        }) {
            return self.finish_connect_poll(slot);
        }
        // Allocate lowest (largest-buffer) free slot.
        let slot = match self.streams.iter().position(|s| s.phase == Phase::Free) {
            Some(i) => i,
            None => return Err(ERR_EXHAUSTED),
        };
        let lport = if local_port == 0 {
            self.alloc_ephemeral()
        } else {
            local_port
        };
        let handle = self.alloc_stream_handle(slot);
        let seq = self.next_seq(now);
        self.streams[slot] = TcpStream {
            owner,
            handle,
            claimed: false,
            listen_handle: 0,
            accepted: true,
            public: true,
            phase: Phase::Arp,
            local_port: lport,
            peer_port,
            peer_ip,
            peer_mac: [0; 6],
            peer_mss: TCP_MSS as u16,
            peer_win: 0,
            peer_fin: false,
            closing: false,
            pending_ack: false,
            win_update: false,
            send_rst: false,
            fast_rtx: false,
            need_rtx: false,
            seq,
            ack: 0,
            last_tx: 0,
            retries: 0,
            dup_acks: 0,
            rx_head: 0,
            rx_len: 0,
            tx_head: 0,
            tx_len: 0,
            in_flight: 0,
            adv_win: 0,
            win_t0: 0,
            win_stage: 0,
        };
        Err(ERR_WOULDBLOCK)
    }

    pub fn finish_connect_poll(&mut self, slot: usize) -> Result<u16, u16> {
        let s = &mut self.streams[slot];
        match s.phase {
            Phase::Arp | Phase::Syn => Err(ERR_WOULDBLOCK),
            Phase::Data | Phase::Fin => {
                s.claimed = true;
                Ok(s.handle)
            }
            Phase::Done | Phase::Failed | Phase::Free => {
                s.clear();
                Err(ERR_CLOSED)
            }
            Phase::SynAck => Err(ERR_WOULDBLOCK),
        }
    }

    pub fn cancel_pending_connect(&mut self, owner: u16, peer_ip: [u8; 4], peer_port: u16) {
        for s in &mut self.streams {
            if s.public
                && !s.claimed
                && s.listen_handle == 0
                && s.owner == owner
                && s.peer_ip == peer_ip
                && s.peer_port == peer_port
            {
                s.clear();
            }
        }
    }

    pub fn start_test_stream(&mut self, peer_ip: [u8; 4], now: u32) -> Result<usize, u16> {
        if self.active_stream_count() > 0 {
            return Err(ERR_EXHAUSTED);
        }
        let slot = 0;
        let lport = self.alloc_ephemeral();
        let seq = self.next_seq(now);
        self.streams[slot] = TcpStream {
            owner: 0,
            handle: 0,
            claimed: false,
            listen_handle: 0,
            accepted: true,
            public: false,
            phase: Phase::Arp,
            local_port: lport,
            peer_port: 8023,
            peer_ip,
            seq,
            ..TcpStream::empty()
        };
        Ok(slot)
    }

    pub fn send_data(
        &mut self,
        owner: u16,
        handle: u16,
        data: &[u8],
        pool: &mut [u8; TCP_POOL_BYTES],
    ) -> Result<u16, u16> {
        let slot = match self.find_stream(owner, handle) {
            Some(i) => i,
            None => return Err(ERR_BADHANDLE),
        };
        if data.is_empty() {
            return Err(ERR_BADARG);
        }
        let s = &mut self.streams[slot];
        if s.phase != Phase::Data || s.closing {
            return Err(ERR_CLOSED);
        }
        let (_, tx_cap) = TCP_TIERS[slot];
        let tx_free = tx_cap.saturating_sub(s.tx_len as usize);
        let win_room = (s.peer_win as usize).saturating_sub(s.tx_len as usize);
        let room = tx_free.min(win_room);
        if room == 0 {
            return Err(ERR_WOULDBLOCK);
        }
        let n = data.len().min(room);
        let base = tier_tx_offset(slot);
        let tail = (s.tx_head as usize + s.tx_len as usize) % tx_cap;
        let first = n.min(tx_cap - tail);
        pool[base + tail..base + tail + first].copy_from_slice(&data[..first]);
        if n > first {
            pool[base..base + (n - first)].copy_from_slice(&data[first..n]);
        }
        s.tx_len += n as u16;
        Ok(n as u16)
    }

    pub fn recv_data(
        &mut self,
        owner: u16,
        handle: u16,
        dst: &mut [u8],
        pool: &[u8; TCP_POOL_BYTES],
    ) -> Result<u16, u16> {
        let slot = match self.find_stream(owner, handle) {
            Some(i) => i,
            None => return Err(ERR_BADHANDLE),
        };
        if dst.is_empty() {
            return Err(ERR_BADARG);
        }
        let s = &mut self.streams[slot];
        if s.rx_len == 0 {
            return if s.phase == Phase::Data && !s.peer_fin {
                Err(ERR_WOULDBLOCK)
            } else {
                Err(ERR_CLOSED)
            };
        }
        let (rx_cap, _) = TCP_TIERS[slot];
        let n = dst.len().min(s.rx_len as usize);
        let base = tier_rx_offset(slot);
        let head = s.rx_head as usize;
        let first = n.min(rx_cap - head);
        dst[..first].copy_from_slice(&pool[base + head..base + head + first]);
        if n > first {
            dst[first..n].copy_from_slice(&pool[base..base + (n - first)]);
        }
        s.rx_head = ((head + n) % rx_cap) as u16;
        s.rx_len -= n as u16;
        s.win_update = true;
        Ok(n as u16)
    }

    pub fn close_handle(&mut self, owner: u16, handle: u16) -> u16 {
        if let Some(lslot) = self.find_listener(owner, handle) {
            self.listeners[lslot] = Listener::empty();
            for s in &mut self.streams {
                if s.listen_handle == handle && !s.accepted {
                    s.clear();
                }
            }
            return ERR_OK;
        }
        let slot = match self.find_stream(owner, handle) {
            Some(i) => i,
            None => return ERR_BADHANDLE,
        };
        let s = &mut self.streams[slot];
        s.closing = true;
        match s.phase {
            Phase::Done if s.peer_fin => {
                s.clear();
                ERR_OK
            }
            Phase::Failed | Phase::Free => {
                s.clear();
                ERR_CLOSED
            }
            _ => ERR_WOULDBLOCK,
        }
    }

    pub fn finish_close_poll(&mut self, owner: u16, handle: u16) -> u16 {
        if let Some(slot) = self.find_stream(owner, handle) {
            let s = &mut self.streams[slot];
            match s.phase {
                Phase::Done if s.peer_fin => {
                    s.clear();
                    ERR_OK
                }
                Phase::Failed => {
                    s.clear();
                    ERR_CLOSED
                }
                _ => ERR_WOULDBLOCK,
            }
        } else {
            ERR_BADHANDLE
        }
    }

    pub fn force_release(&mut self, owner: u16, handle: u16) {
        if let Some(slot) = self.find_stream(owner, handle) {
            self.streams[slot].clear();
        }
    }

    pub fn abort_prepare(&mut self, owner: u16, handle: u16) -> Option<usize> {
        if let Some(lslot) = self.find_listener(owner, handle) {
            self.listeners[lslot] = Listener::empty();
            for s in &mut self.streams {
                if s.listen_handle == handle && !s.accepted {
                    s.clear();
                }
            }
            return None;
        }
        let slot = self.find_stream(owner, handle)?;
        if matches!(
            self.streams[slot].phase,
            Phase::Syn | Phase::SynAck | Phase::Data | Phase::Fin
        ) && self.streams[slot].peer_mac != [0; 6]
        {
            self.streams[slot].send_rst = true;
            self.rr_next = slot as u8;
            Some(slot)
        } else {
            self.streams[slot].clear();
            None
        }
    }

    pub fn info(&self, owner: u16, handle: u16) -> Result<(u16, u16, [u8; 4], u16, u16), u16> {
        let slot = match self.find_stream(owner, handle) {
            Some(i) => i,
            None => return Err(ERR_BADHANDLE),
        };
        let s = &self.streams[slot];
        let (_, tx_cap) = TCP_TIERS[slot];
        let tx_free = tx_cap.saturating_sub(s.tx_len as usize) as u16;
        Ok((s.api_state(), s.peer_port, s.peer_ip, s.rx_len, tx_free))
    }

    #[inline(never)]
    pub fn handle_rx(
        &mut self,
        seg: &[u8],
        src_ip: [u8; 4],
        src_mac: [u8; 6],
        now: u32,
        pool: &mut [u8; TCP_POOL_BYTES],
        stats: &mut Stats,
    ) -> bool {
        if seg.len() < 20 {
            return false;
        }
        let sport = crate::wire::word(&seg[0..2]);
        let dport = crate::wire::word(&seg[2..4]);
        let hdr_len = (seg[12] >> 4) as usize * 4;
        if hdr_len < 20 || hdr_len > seg.len() {
            return false;
        }
        let flags = seg[13];
        let seq = long(&seg[4..8]);
        let ack = long(&seg[8..12]);
        let win = crate::wire::word(&seg[14..16]);
        let payload = &seg[hdr_len..];

        // Find matching active stream first.
        if let Some(slot) = self.streams.iter().position(|s| {
            s.phase != Phase::Free
                && s.phase != Phase::Failed
                && s.peer_ip == src_ip
                && s.peer_port == sport
                && s.local_port == dport
        }) {
            self.process_segment(
                slot,
                flags,
                seq,
                ack,
                win,
                &seg[20..hdr_len],
                payload,
                now,
                pool,
                stats,
            );
            return true;
        }

        // Check listeners for inbound SYN (no ACK, no RST).
        if flags & 0x16 == 0x02 {
            if let Some(lslot) = self
                .listeners
                .iter()
                .position(|l| l.owner != 0 && l.port == dport)
            {
                if let Some(slot) = self.streams.iter().position(|s| s.phase == Phase::Free) {
                    let lowner = self.listeners[lslot].owner;
                    let lhandle = self.listeners[lslot].handle;
                    let handle = self.alloc_stream_handle(slot);
                    let iss = self.next_seq(now);
                    let mss = parse_mss_opt(&seg[20..hdr_len]);
                    self.streams[slot] = TcpStream {
                        owner: lowner,
                        handle,
                        claimed: false,
                        listen_handle: lhandle,
                        accepted: false,
                        public: true,
                        phase: Phase::SynAck,
                        local_port: dport,
                        peer_port: sport,
                        peer_ip: src_ip,
                        peer_mac: src_mac,
                        peer_mss: mss,
                        peer_win: win,
                        seq: iss,
                        ack: seq.wrapping_add(1),
                        ..TcpStream::empty()
                    };
                    return true;
                }
            }
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn process_segment(
        &mut self,
        slot: usize,
        flags: u8,
        seq: u32,
        ack: u32,
        win: u16,
        opts: &[u8],
        payload: &[u8],
        now: u32,
        pool: &mut [u8; TCP_POOL_BYTES],
        stats: &mut Stats,
    ) {
        let (rx_cap, tx_cap) = TCP_TIERS[slot];
        let s = &mut self.streams[slot];
        if flags & 4 != 0 {
            if (s.phase == Phase::Syn && flags & 16 != 0 && ack == s.seq.wrapping_add(1))
                || (s.phase != Phase::Syn && seq == s.ack)
            {
                s.phase = Phase::Failed;
            }
            return;
        }
        if flags & 16 == 0 {
            if s.phase == Phase::SynAck && flags & 2 != 0 && seq.wrapping_add(1) == s.ack {
                s.retries = 0; // duplicate SYN -> resend SYN-ACK immediately
            }
            return;
        }
        match s.phase {
            Phase::Syn if flags & 3 == 2 && ack == s.seq.wrapping_add(1) => {
                s.seq = ack;
                s.ack = seq.wrapping_add(1);
                s.peer_mss = parse_mss_opt(opts);
                s.peer_win = win;
                s.phase = Phase::Data;
                s.retries = 0;
                if s.public {
                    s.pending_ack = true;
                } else {
                    let base = tier_tx_offset(slot);
                    pool[base..base + crate::stack::HEALTH_REQ.len()]
                        .copy_from_slice(crate::stack::HEALTH_REQ);
                    s.tx_head = 0;
                    s.tx_len = crate::stack::HEALTH_REQ.len() as u16;
                }
            }
            Phase::SynAck if flags & 2 == 0 && ack == s.seq.wrapping_add(1) && seq == s.ack => {
                s.seq = ack;
                s.peer_win = win;
                s.phase = Phase::Data;
                s.retries = 0;
                if !payload.is_empty() || flags & 1 != 0 {
                    Self::accept_rx_data(s, slot, payload, flags & 1 != 0, rx_cap, pool);
                    s.pending_ack = true;
                }
            }
            Phase::Data if flags & 2 == 0 => {
                let accepted = ack.wrapping_sub(s.seq);
                if seq != s.ack || accepted > s.in_flight as u32 {
                    s.pending_ack = true;
                    return;
                }
                let prev_win = s.peer_win;
                s.peer_win = win;
                if accepted != 0 {
                    let acc = accepted as usize;
                    s.tx_head = ((s.tx_head as usize + acc) % tx_cap) as u16;
                    s.tx_len -= acc as u16;
                    s.in_flight -= acc as u16;
                    s.seq = ack;
                    // Progress restarts the retransmission clock at the
                    // first backoff step. Zeroing retries here read back
                    // to the scheduler as "due now" while data was still
                    // in flight, so a healthy partial ACK retransmitted
                    // the next segment instantly — and uncounted, because
                    // the scheduler keys is_rtx off retries > 0.
                    s.last_tx = now;
                    s.retries = 1;
                    s.dup_acks = 0;
                    // Partial ACK within a single unpipelined segment triggers immediate retransmit
                    // (preserves v1 test compatibility without disrupting full-MSS pipelining).
                    if s.in_flight > 0 && acc < s.peer_mss as usize && s.in_flight <= s.peer_mss {
                        s.need_rtx = true;
                    }
                } else if s.in_flight > 0 && payload.is_empty() && flags & 1 == 0 {
                    if win == prev_win {
                        s.dup_acks = s.dup_acks.saturating_add(1);
                        if s.dup_acks == 3 {
                            s.fast_rtx = true;
                            stats.tcp_retrans = stats.tcp_retrans.wrapping_add(1);
                        }
                    } else {
                        // A changed advertised window makes this ACK new
                        // information rather than a duplicate (RFC 5681),
                        // so window updates must never accumulate toward
                        // fast retransmit — they signal a draining peer.
                        s.dup_acks = 0;
                    }
                }
                if !payload.is_empty() || flags & 1 != 0 {
                    if !s.public && (s.rx_len as usize + payload.len()) > crate::health::HEALTH_LEN
                    {
                        s.phase = Phase::Failed;
                        return;
                    }
                    let wrote =
                        Self::accept_rx_data(s, slot, payload, flags & 1 != 0, rx_cap, pool);
                    if !s.public && wrote {
                        let end = s.rx_len as usize;
                        if end == crate::health::HEALTH_LEN && s.tx_len == 0 {
                            let base = tier_rx_offset(slot);
                            let mut line = [0u8; crate::health::HEALTH_LEN];
                            for (i, dst) in line.iter_mut().enumerate() {
                                *dst = pool[base + ((s.rx_head as usize + i) % rx_cap)];
                            }
                            if !crate::health::valid_health(&line) {
                                s.phase = Phase::Failed;
                                return;
                            }
                            s.closing = true;
                        } else if s.peer_fin || has_byte(payload, b'\n') {
                            s.phase = Phase::Failed;
                            return;
                        }
                    }
                    s.pending_ack = true;
                }
                let _ = now;
            }
            Phase::Fin if flags & 3 == 1 && seq == s.ack && ack == s.seq && !s.peer_fin => {
                s.peer_fin = true;
                s.ack = s.ack.wrapping_add(1);
                s.pending_ack = true;
            }
            Phase::Fin if flags & 2 == 0 && seq == s.ack && ack == s.seq.wrapping_add(1) => {
                s.seq = ack;
                s.phase = Phase::Done;
                if flags & 1 != 0 {
                    s.peer_fin = true;
                    s.ack = s.ack.wrapping_add(1);
                    s.pending_ack = true;
                }
            }
            Phase::Done if flags & 1 != 0 => {
                if seq == s.ack {
                    s.peer_fin = true;
                    s.ack = s.ack.wrapping_add(1);
                }
                s.pending_ack = true;
            }
            _ => {}
        }
    }

    fn accept_rx_data(
        s: &mut TcpStream,
        slot: usize,
        payload: &[u8],
        has_fin: bool,
        rx_cap: usize,
        pool: &mut [u8; TCP_POOL_BYTES],
    ) -> bool {
        let free = rx_cap.saturating_sub(s.rx_len as usize);
        if payload.len() > free || s.peer_fin {
            return false;
        }
        let base = tier_rx_offset(slot);
        let tail = (s.rx_head as usize + s.rx_len as usize) % rx_cap;
        let first = payload.len().min(rx_cap - tail);
        pool[base + tail..base + tail + first].copy_from_slice(&payload[..first]);
        if payload.len() > first {
            pool[base..base + (payload.len() - first)].copy_from_slice(&payload[first..]);
        }
        s.rx_len += payload.len() as u16;
        s.ack = s.ack.wrapping_add(payload.len() as u32);
        s.win_stage = 0;
        if has_fin {
            s.peer_fin = true;
            s.ack = s.ack.wrapping_add(1);
        }
        true
    }

    /// Emits at most one frame across all active streams (round-robin). Returns `(frame_len, has_more_tx)`.
    pub fn drive_tx(
        &mut self,
        now: u32,
        cfg: &NetConfig,
        arp: &mut ArpCache,
        my_mac: &[u8; 6],
        pool: &[u8; TCP_POOL_BYTES],
        out: &mut Frame,
        stats: &mut Stats,
    ) -> (usize, bool) {
        let start = (self.rr_next as usize) % TCP_STREAMS;
        for off in 0..TCP_STREAMS {
            let slot = (start + off) % TCP_STREAMS;
            let len = self.drive_slot(slot, now, cfg, arp, my_mac, pool, out, stats);
            if len > 0 {
                self.rr_next = ((slot + 1) % TCP_STREAMS) as u8;
                let mut more = false;
                for s in &self.streams {
                    if s.phase == Phase::Data && s.tx_len > s.in_flight && s.in_flight < s.peer_win
                    {
                        more = true;
                        break;
                    }
                }
                return (len, more);
            }
        }
        (0, false)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn drive_slot(
        &mut self,
        slot: usize,
        now: u32,
        cfg: &NetConfig,
        arp: &mut ArpCache,
        my_mac: &[u8; 6],
        pool: &[u8; TCP_POOL_BYTES],
        out: &mut Frame,
        stats: &mut Stats,
    ) -> usize {
        let (rx_cap, tx_cap) = TCP_TIERS[slot];
        let s = &mut self.streams[slot];
        if s.phase == Phase::Free {
            return 0;
        }
        if s.send_rst {
            let lport = s.local_port;
            let pport = s.peer_port;
            let pip = s.peer_ip;
            let pmac = s.peer_mac;
            let seq = s.seq.wrapping_add(s.in_flight as u32);
            let ack = s.ack;
            s.clear();
            return build_tcp_hdr(
                out,
                my_mac,
                &pmac,
                cfg.local_ip,
                pip,
                lport,
                pport,
                seq,
                ack,
                0x14,
                0,
                &[],
                0,
            );
        }
        if s.phase == Phase::Arp {
            if let Some(NextHop::Unicast(hop)) = cfg.next_hop(s.peer_ip) {
                if let Some(mac) = arp.lookup(hop, now) {
                    s.peer_mac = mac;
                    s.phase = Phase::Syn;
                    s.retries = 0;
                    stats.arp_hits = stats.arp_hits.wrapping_add(1);
                } else {
                    if s.retries > 0 && elapsed(now, s.last_tx) < (TCP_RTO_BASE << (s.retries - 1))
                    {
                        return 0;
                    }
                    if s.retries >= TCP_MAX_RETRIES {
                        s.phase = Phase::Failed;
                        return 0;
                    }
                    s.last_tx = now;
                    s.retries += 1;
                    stats.arp_misses = stats.arp_misses.wrapping_add(1);
                    if arp.should_ask(hop, now) {
                        return build_arp(out, 1, my_mac, cfg.local_ip, &[0; 6], hop);
                    }
                    return 0;
                }
            } else {
                s.phase = Phase::Failed;
                return 0;
            }
        }
        if s.phase == Phase::Data {
            if s.win_update {
                s.pending_ack = true;
                s.win_update = false;
            }
            if s.win_stage != 0 {
                const DUE: [u32; 3] = [3, 9, 18];
                if elapsed(now, s.win_t0) >= DUE[(s.win_stage - 1) as usize] {
                    s.pending_ack = true;
                    s.win_stage = if s.win_stage >= 3 { 0 } else { s.win_stage + 1 };
                }
            }
            if s.tx_len == 0 && s.closing {
                s.phase = Phase::Fin;
                s.retries = 0;
                s.pending_ack = false;
            }
        }

        let adv = compute_adv_win(rx_cap, s.rx_len as usize, s.adv_win);
        if s.phase == Phase::Data && adv > s.adv_win && !s.pending_ack && s.tx_len == 0 {
            s.pending_ack = true;
        }

        // Priority 1: Fast retransmit (3 dup ACKs) or partial-ACK single-segment retransmit.
        if (s.fast_rtx || s.need_rtx) && s.phase == Phase::Data && s.in_flight > 0 {
            s.fast_rtx = false;
            s.need_rtx = false;
            s.last_tx = now;
            if s.retries == 0 {
                s.retries = 1;
            }
            let n = (s.in_flight as usize).min(s.peer_mss as usize);
            copy_tx_ring(pool, slot, tx_cap, s.tx_head as usize, 0, n, &mut out[54..]);
            update_win_timer(s, adv, now);
            return build_tcp_hdr(
                out,
                my_mac,
                &s.peer_mac,
                cfg.local_ip,
                s.peer_ip,
                s.local_port,
                s.peer_port,
                s.seq,
                s.ack,
                0x18,
                adv,
                &[],
                n,
            );
        }

        // Priority 2: Unsent pipelined data.
        if s.phase == Phase::Data && s.tx_len > s.in_flight && s.in_flight < s.peer_win {
            let off = s.in_flight as usize;
            let avail = (s.tx_len as usize - off)
                .min(s.peer_mss as usize)
                .min(s.peer_win as usize - off);
            if avail > 0 {
                copy_tx_ring(
                    pool,
                    slot,
                    tx_cap,
                    s.tx_head as usize,
                    off,
                    avail,
                    &mut out[54..],
                );
                let seq = s.seq.wrapping_add(off as u32);
                s.in_flight += avail as u16;
                s.last_tx = now;
                if s.retries == 0 {
                    s.retries = 1;
                }
                s.pending_ack = false;
                update_win_timer(s, adv, now);
                return build_tcp_hdr(
                    out,
                    my_mac,
                    &s.peer_mac,
                    cfg.local_ip,
                    s.peer_ip,
                    s.local_port,
                    s.peer_port,
                    seq,
                    s.ack,
                    0x18,
                    adv,
                    &[],
                    avail,
                );
            }
        }

        let rto_due = s.phase == Phase::Data
            && s.in_flight > 0
            && (s.retries == 0 || elapsed(now, s.last_tx) >= (TCP_RTO_BASE << (s.retries - 1)));

        // Priority 3: Pure ACK (skip if a data RTO retransmit is due; it already carries adv).
        if s.pending_ack && !rto_due {
            s.pending_ack = false;
            let skip = if s.phase == Phase::Data {
                s.in_flight as u32
            } else if s.phase == Phase::Fin {
                1
            } else {
                0
            };
            update_win_timer(s, adv, now);
            return build_tcp_hdr(
                out,
                my_mac,
                &s.peer_mac,
                cfg.local_ip,
                s.peer_ip,
                s.local_port,
                s.peer_port,
                s.seq.wrapping_add(skip),
                s.ack,
                0x10,
                adv,
                &[],
                0,
            );
        }

        // Priority 4: RTO retransmit for SYN, SYN-ACK, Data in-flight, or FIN.
        if matches!(s.phase, Phase::Free | Phase::Done | Phase::Failed) {
            return 0;
        }
        if s.phase == Phase::Data && s.in_flight == 0 {
            return 0;
        }
        if s.retries > 0 && elapsed(now, s.last_tx) < (TCP_RTO_BASE << (s.retries - 1)) {
            return 0;
        }
        if s.retries >= TCP_MAX_RETRIES {
            s.phase = Phase::Failed;
            return 0;
        }
        let is_rtx = s.retries > 0;
        s.last_tx = now;
        s.retries += 1;
        s.pending_ack = false;
        if is_rtx && s.phase == Phase::Data {
            stats.tcp_retrans = stats.tcp_retrans.wrapping_add(1);
        }
        let mss_opt = [2, 4, (TCP_MSS >> 8) as u8, (TCP_MSS & 0xff) as u8];
        match s.phase {
            Phase::Syn => build_tcp_hdr(
                out,
                my_mac,
                &s.peer_mac,
                cfg.local_ip,
                s.peer_ip,
                s.local_port,
                s.peer_port,
                s.seq,
                0,
                0x02,
                adv,
                &mss_opt,
                0,
            ),
            Phase::SynAck => build_tcp_hdr(
                out,
                my_mac,
                &s.peer_mac,
                cfg.local_ip,
                s.peer_ip,
                s.local_port,
                s.peer_port,
                s.seq,
                s.ack,
                0x12,
                adv,
                &mss_opt,
                0,
            ),
            Phase::Data => {
                let n = (s.in_flight as usize).min(s.peer_mss as usize);
                copy_tx_ring(pool, slot, tx_cap, s.tx_head as usize, 0, n, &mut out[54..]);
                update_win_timer(s, adv, now);
                build_tcp_hdr(
                    out,
                    my_mac,
                    &s.peer_mac,
                    cfg.local_ip,
                    s.peer_ip,
                    s.local_port,
                    s.peer_port,
                    s.seq,
                    s.ack,
                    0x18,
                    adv,
                    &[],
                    n,
                )
            }
            Phase::Fin => build_tcp_hdr(
                out,
                my_mac,
                &s.peer_mac,
                cfg.local_ip,
                s.peer_ip,
                s.local_port,
                s.peer_port,
                s.seq,
                s.ack,
                0x11,
                adv,
                &[],
                0,
            ),
            _ => 0,
        }
    }
}

fn compute_adv_win(rx_cap: usize, rx_len: usize, prev_adv: u16) -> u16 {
    let free = rx_cap.saturating_sub(rx_len) as u16;
    if free < 128 && rx_len != 0 {
        prev_adv.min(free)
    } else {
        free
    }
}

fn update_win_timer(s: &mut TcpStream, adv: u16, now: u32) {
    if s.phase == Phase::Data && adv > s.adv_win {
        s.win_t0 = now;
        s.win_stage = 1;
    }
    s.adv_win = adv;
}

fn parse_mss_opt(opts: &[u8]) -> u16 {
    let mut i = 0;
    while i < opts.len() {
        match opts[i] {
            0 => break,
            1 => i += 1,
            2 if i + 4 <= opts.len() && opts[i + 1] == 4 => {
                let v = u16::from_be_bytes([opts[i + 2], opts[i + 3]]);
                return v.clamp(64, TCP_MSS as u16);
            }
            _ => {
                if i + 1 >= opts.len() || opts[i + 1] < 2 {
                    break;
                }
                i += opts[i + 1] as usize;
            }
        }
    }
    TCP_MSS as u16
}

fn has_byte(b: &[u8], needle: u8) -> bool {
    for &x in b {
        if x == needle {
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn build_tcp_hdr(
    out: &mut Frame,
    my_mac: &[u8; 6],
    dst_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    src_port: u16,
    dst_port: u16,
    seq: u32,
    ack: u32,
    flags: u8,
    win: u16,
    opts: &[u8],
    payload_len: usize,
) -> usize {
    let hdr_len = 20 + opts.len();
    let t = &mut out[34..];
    t[..20].fill(0);
    put(&mut t[0..], src_port);
    put(&mut t[2..], dst_port);
    write32(&mut t[4..], seq);
    write32(&mut t[8..], ack);
    t[12] = ((hdr_len / 4) as u8) << 4;
    t[13] = flags;
    put(&mut t[14..], win);
    if !opts.is_empty() {
        t[20..20 + opts.len()].copy_from_slice(opts);
    }
    build_ipv4(
        out,
        my_mac,
        dst_mac,
        src_ip,
        dst_ip,
        PROTO_TCP,
        hdr_len + payload_len,
    )
}

#[inline(never)]
fn copy_tx_ring(
    pool: &[u8; TCP_POOL_BYTES],
    slot: usize,
    tx_cap: usize,
    head: usize,
    off: usize,
    len: usize,
    dst: &mut [u8],
) {
    let base = tier_tx_offset(slot);
    let pos = (head + off) % tx_cap;
    let first = len.min(tx_cap - pos);
    dst[..first].copy_from_slice(&pool[base + pos..base + pos + first]);
    if len > first {
        dst[first..len].copy_from_slice(&pool[base..base + (len - first)]);
    }
}
