use crate::arp::ArpCache;
use crate::config::{NetConfig, NextHop, Stats, CONFIG_BLOCK_LEN, STATS_BLOCK_LEN};
use crate::consumers::Consumers;
use crate::dhcp::{build_renewal, parse_reply, DHCP_CLIENT_PORT, DHCP_SERVER_PORT};
use crate::icmp::IcmpState;
use crate::renew::{Action, Renewal, Reply};
use crate::tcp::{Phase, TcpState, TCP_POOL_BYTES};
use crate::udp::{UdpState, RESERVED_TEST_PORT, UDP_MAX_PAYLOAD, UDP_POOL_BYTES};
use crate::wire::{
    build_arp, build_ipv4, is_unicast_mac, parse_ipv4, put, word, Frame, BCAST_IP, BCAST_MAC,
    PROTO_ICMP, PROTO_TCP, PROTO_UDP,
};
use crate::{ERR_BADARG, ERR_EXHAUSTED, ERR_OK, ERR_WOULDBLOCK};

pub const HEALTH_REQ: &[u8] = b"HEALTH\r\n";

pub struct Stack {
    pub cfg: NetConfig,
    pub mac: [u8; 6],
    pub dhcp_mode: bool,
    pub arp: ArpCache,
    pub icmp: IcmpState,
    pub udp: UdpState,
    pub tcp: TcpState,
    pub consumers: Consumers,
    pub renew: Renewal,
    pub stats: Stats,
    pub test_active: bool,
    pub test_echo: bool,
}

impl Stack {
    pub const fn new() -> Self {
        Self {
            cfg: NetConfig::new(),
            mac: [0; 6],
            dhcp_mode: false,
            arp: ArpCache::new(),
            icmp: IcmpState::new(),
            udp: UdpState::new(),
            tcp: TcpState::new(),
            consumers: Consumers::new(),
            renew: Renewal::new(),
            stats: Stats::new(),
            test_active: false,
            test_echo: false,
        }
    }

    pub fn active_mask(&self) -> u16 {
        let mut m = self.udp.active_mask() | self.tcp.active_mask();
        if self.icmp.has_reply() {
            m |= 1 << 10;
        }
        m
    }

    pub fn has_idle_work(&self) -> bool {
        self.udp.open_count > 0 || self.tcp.has_work() || self.test_active
    }

    pub fn owner_busy(&self, owner: u16) -> bool {
        self.udp.owner_has_open(owner) || self.tcp.owner_has_open(owner)
    }

    pub fn get_config(&self, out: &mut [u8; CONFIG_BLOCK_LEN]) {
        self.cfg.encode(self.mac, self.dhcp_mode, out);
    }

    /// Applies `ConfigBlock`. Returns `true` if caller requested gratuitous ARP (`flags & 1`).
    pub fn set_config(&mut self, buf: &[u8; CONFIG_BLOCK_LEN]) -> Result<bool, u16> {
        let flags = u16::from_le_bytes([buf[2], buf[3]]);
        if !self.cfg.decode_apply(buf) {
            return Err(ERR_BADARG);
        }
        self.arp.clear();
        // A fresh config invalidates any armed lease: the address
        // the engine was renewing may not be the address just set.
        // FNDHCP re-arms via D728 immediately after its set_config.
        self.renew.disarm();
        Ok(flags & 1 != 0 && self.cfg.local_ip != [0; 4])
    }

    pub fn get_stats(&self, out: &mut [u8; STATS_BLOCK_LEN]) {
        self.stats.encode(self.active_mask(), out);
    }

    pub fn start_test(&mut self, now: u32) -> Result<(), u16> {
        if self.tcp.active_stream_count() > 0 {
            return Err(ERR_EXHAUSTED);
        }
        self.test_active = true;
        self.test_echo = false;
        self.tcp.start_test_stream(self.cfg.peer_ip, now)?;
        Ok(())
    }

    pub fn test_status(&self) -> u16 {
        if !self.test_active {
            return 0;
        }
        match self.tcp.streams[0].phase {
            Phase::Done if self.tcp.streams[0].peer_fin && self.test_echo => 1,
            Phase::Failed => 2,
            _ => 0,
        }
    }

    pub fn send_gratuitous_arp(&self, out: &mut Frame) -> usize {
        if self.cfg.local_ip == [0; 4] {
            return 0;
        }
        build_arp(
            out,
            1,
            &self.mac,
            self.cfg.local_ip,
            &[0; 6],
            self.cfg.local_ip,
        )
    }

    /// Transmits whatever the renewal engine has due on this pass.
    /// A unicast renewal whose next hop is not in the ARP cache
    /// emits the ARP request instead and retries the REQUEST on a
    /// later pass — the reply is learned by the normal frame path.
    fn drive_renewal(&mut self, now: u32, out: &mut Frame) -> Option<usize> {
        if self.cfg.local_ip == [0; 4] {
            return None;
        }
        match self.renew.drive(now) {
            Action::None => None,
            Action::Broadcast => Some(self.build_dhcp_frame(out, &BCAST_MAC, BCAST_IP, true)),
            Action::Unicast(server) => {
                let nh_ip = match self.cfg.next_hop(server) {
                    Some(NextHop::Unicast(ip)) => ip,
                    Some(NextHop::Broadcast) => server,
                    // No route to the server: a broadcast REQUEST is
                    // always legal, and it is what rebind would do.
                    _ => return Some(self.build_dhcp_frame(out, &BCAST_MAC, BCAST_IP, true)),
                };
                match self.arp.lookup(nh_ip, now) {
                    Some(mac) => Some(self.build_dhcp_frame(out, &mac, server, false)),
                    None => {
                        self.renew.note_arp_wait(now);
                        Some(build_arp(
                            out,
                            1,
                            &self.mac,
                            self.cfg.local_ip,
                            &[0; 6],
                            nh_ip,
                        ))
                    }
                }
            }
        }
    }

    fn build_dhcp_frame(
        &self,
        out: &mut Frame,
        dst_mac: &[u8; 6],
        dst_ip: [u8; 4],
        broadcast: bool,
    ) -> usize {
        let mut pkt = [0u8; 300];
        let n = build_renewal(
            &mut pkt,
            self.renew.xid,
            &self.mac,
            self.cfg.local_ip,
            if broadcast {
                None
            } else {
                Some(self.renew.server_id)
            },
            broadcast,
        );
        out[42..42 + n].copy_from_slice(&pkt[..n]);
        put(&mut out[34..], DHCP_CLIENT_PORT);
        put(&mut out[36..], DHCP_SERVER_PORT);
        put(&mut out[38..], (8 + n) as u16);
        put(&mut out[40..], 0);
        build_ipv4(
            out,
            &self.mac,
            dst_mac,
            self.cfg.local_ip,
            dst_ip,
            PROTO_UDP,
            8 + n,
        )
    }

    /// Sends a UDP payload returning `(frame_len, api_err)`. Handles ARP-miss cleanly.
    #[allow(clippy::too_many_arguments)]
    pub fn send_udp_op(
        &mut self,
        owner: u16,
        handle: u16,
        dst_ip: [u8; 4],
        dst_port: u16,
        payload_len: usize,
        now: u32,
        out: &mut Frame,
    ) -> (usize, u16) {
        let slot = match self.udp.find(owner, handle) {
            Some(i) => i,
            None => return (0, crate::ERR_BADHANDLE),
        };
        if dst_port == 0 || payload_len > UDP_MAX_PAYLOAD {
            return (0, ERR_BADARG);
        }
        let hop = match self.cfg.next_hop(dst_ip) {
            Some(h) => h,
            None => return (0, ERR_BADARG),
        };
        let dst_mac = match hop {
            NextHop::Broadcast => BCAST_MAC,
            NextHop::Multicast(m) => m,
            NextHop::Unicast(ip) => {
                if let Some(m) = self.arp.lookup(ip, now) {
                    self.stats.arp_hits = self.stats.arp_hits.wrapping_add(1);
                    m
                } else {
                    self.stats.arp_misses = self.stats.arp_misses.wrapping_add(1);
                    if self.arp.should_ask(ip, now) {
                        return (
                            build_arp(out, 1, &self.mac, self.cfg.local_ip, &[0; 6], ip),
                            ERR_WOULDBLOCK,
                        );
                    }
                    return (0, ERR_WOULDBLOCK);
                }
            }
        };
        let src_port = self.udp.sockets[slot].port;
        let l4 = UdpState::build_udp_header(out, src_port, dst_port, payload_len);
        let n = build_ipv4(
            out,
            &self.mac,
            &dst_mac,
            self.cfg.local_ip,
            dst_ip,
            PROTO_UDP,
            l4,
        );
        (n, ERR_OK)
    }

    /// Sends an ICMP Echo Request whose payload is already copied into `out[42..42+len]`.
    #[allow(clippy::too_many_arguments)]
    pub fn send_ping_op(
        &mut self,
        id: u16,
        seq: u16,
        dst_ip: [u8; 4],
        payload_len: usize,
        now: u32,
        out: &mut Frame,
    ) -> (usize, u16) {
        if payload_len > crate::icmp::ICMP_MAX_PAYLOAD || !self.cfg.is_valid_unicast_dst(dst_ip) {
            return (0, ERR_BADARG);
        }
        let hop = match self.cfg.next_hop(dst_ip) {
            Some(NextHop::Unicast(ip)) => ip,
            _ => return (0, ERR_BADARG),
        };
        let dst_mac = if let Some(m) = self.arp.lookup(hop, now) {
            self.stats.arp_hits = self.stats.arp_hits.wrapping_add(1);
            m
        } else {
            self.stats.arp_misses = self.stats.arp_misses.wrapping_add(1);
            if self.arp.should_ask(hop, now) {
                return (
                    build_arp(out, 1, &self.mac, self.cfg.local_ip, &[0; 6], hop),
                    ERR_WOULDBLOCK,
                );
            }
            return (0, ERR_WOULDBLOCK);
        };
        let n = IcmpState::build_echo_request(
            out,
            &self.mac,
            &dst_mac,
            self.cfg.local_ip,
            dst_ip,
            id,
            seq,
            payload_len,
        );
        (n, ERR_OK)
    }

    /// Processes one inbound frame (if non-empty) and optionally emits one outbound frame.
    /// Returns `(frame_len, has_more_tx)`.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        tick_only: bool,
        now: u32,
        frame: &[u8],
        udp_pool: &mut [u8; UDP_POOL_BYTES],
        tcp_pool: &mut [u8; TCP_POOL_BYTES],
        out: &mut Frame,
    ) -> (usize, bool) {
        if !frame.is_empty() {
            self.stats.rx_frames = self.stats.rx_frames.wrapping_add(1);
            if let Some(reply_len) =
                self.handle_frame(tick_only, now, frame, udp_pool, tcp_pool, out)
            {
                return (reply_len, false);
            }
        }
        // Renewal is stack liveness, like ARP refresh: the engine
        // gets its chance on every pass type, so a lease renews on
        // schedule even when the machine is otherwise idle.
        if let Some(n) = self.drive_renewal(now, out) {
            return (n, true);
        }
        if tick_only {
            return (0, false);
        }
        self.tcp.drive_tx(
            now,
            &self.cfg,
            &mut self.arp,
            &self.mac,
            tcp_pool,
            out,
            &mut self.stats,
        )
    }

    #[inline(never)]
    fn handle_frame(
        &mut self,
        tick_only: bool,
        now: u32,
        f: &[u8],
        udp_pool: &mut [u8; UDP_POOL_BYTES],
        tcp_pool: &mut [u8; TCP_POOL_BYTES],
        out: &mut Frame,
    ) -> Option<usize> {
        // ARP handling (always processed, including on timer ticks per 0.4b).
        if f.len() >= 42
            && f[12..21] == [8, 6, 0, 1, 8, 0, 6, 4, 0]
            && f[6..12] == f[22..28]
            && is_unicast_mac(&f[6..12])
            && f[6..12] != self.mac
        {
            let mut src_ip = [0u8; 4];
            let mut target_ip = [0u8; 4];
            let mut src_mac = [0u8; 6];
            src_ip.copy_from_slice(&f[28..32]);
            target_ip.copy_from_slice(&f[38..42]);
            src_mac.copy_from_slice(&f[6..12]);
            let op = f[21];
            let for_me = self.cfg.local_ip != [0; 4] && target_ip == self.cfg.local_ip;
            if op == 2 && for_me && f[..6] == self.mac && f[32..38] == self.mac {
                self.arp.learn(src_ip, src_mac, now);
                return None;
            }
            if op == 1 && for_me && (f[..6] == self.mac || f[..6] == BCAST_MAC) {
                self.arp.refresh(src_ip, src_mac, now);
                return Some(build_arp(
                    out,
                    2,
                    &self.mac,
                    self.cfg.local_ip,
                    &src_mac,
                    src_ip,
                ));
            }
            return None;
        }

        let ip = parse_ipv4(f, &self.mac, self.cfg.local_ip, self.cfg.netmask)?;
        if is_unicast_mac(&ip.src_mac) && ip.src_mac != self.mac {
            self.arp.refresh(ip.src_ip, ip.src_mac, now);
        }

        match ip.proto {
            PROTO_UDP => {
                // A DHCP reply is consumed by the renewal engine
                // before socket delivery, but only while it has a
                // REQUEST outstanding — and the parser's xid/MAC
                // check decides: a reply that fails it falls through
                // to the sockets untouched, so FNDHCP's own port-68
                // exchanges are never stolen.
                if self.renew.pending
                    && ip.payload.len() >= 8
                    && word(&ip.payload[0..2]) == DHCP_SERVER_PORT
                    && word(&ip.payload[2..4]) == DHCP_CLIENT_PORT
                {
                    if let Some(lease) = parse_reply(&ip.payload[8..], self.renew.xid, &self.mac) {
                        match self.renew.on_reply(&lease, now) {
                            Reply::Renewed => {
                                // The server moved us: adopt the new
                                // address and drop now-stale ARP state.
                                if lease.yiaddr != [0; 4] && lease.yiaddr != self.cfg.local_ip {
                                    self.cfg.local_ip = lease.yiaddr;
                                    self.arp.clear();
                                }
                            }
                            Reply::Nak => {
                                self.cfg.local_ip = [0; 4];
                                self.arp.clear();
                            }
                            Reply::Ignored => {}
                        }
                        return None;
                    }
                }
                if self
                    .udp
                    .enqueue(ip.payload, ip.src_ip, udp_pool, &mut self.stats.udp_drops)
                {
                    return None;
                }
                if !tick_only
                    && self.test_active
                    && ip.src_ip == self.cfg.peer_ip
                    && ip.payload.len() >= 8
                    && word(&ip.payload[2..4]) == RESERVED_TEST_PORT
                    && word(&ip.payload[0..2]) != 0
                {
                    let len = ip.payload.len();
                    out[34..34 + len].copy_from_slice(ip.payload);
                    put(&mut out[34..], RESERVED_TEST_PORT);
                    put(&mut out[36..], word(&ip.payload[0..2]));
                    self.test_echo = true;
                    return Some(build_ipv4(
                        out,
                        &self.mac,
                        &ip.src_mac,
                        self.cfg.local_ip,
                        ip.src_ip,
                        PROTO_UDP,
                        len,
                    ));
                }
            }
            PROTO_ICMP if !tick_only => {
                let n = self.icmp.handle_rx(
                    ip.payload,
                    ip.src_ip,
                    &ip.src_mac,
                    &self.mac,
                    self.cfg.local_ip,
                    out,
                );
                if n > 0 {
                    return Some(n);
                }
            }
            PROTO_TCP if !tick_only => {
                self.tcp.handle_rx(
                    ip.payload,
                    ip.src_ip,
                    ip.src_mac,
                    now,
                    tcp_pool,
                    &mut self.stats,
                );
            }
            _ => {}
        }
        None
    }
}
