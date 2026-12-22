use crate::wire::{is_multicast_ip, is_subnet_bcast, multicast_mac, BCAST_IP};

pub const CONFIG_BLOCK_LEN: usize = 36;
pub const STATS_BLOCK_LEN: usize = 32;
pub const LINK_MTU: u16 = 1500;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct ConfigWire {
    size: u16,
    flags: u16,
    local_ip: [u8; 4],
    netmask: [u8; 4],
    gateway: [u8; 4],
    dns1: [u8; 4],
    dns2: [u8; 4],
    peer_ip: [u8; 4],
    mac: [u8; 6],
    mtu: u16,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct StatsWire {
    size: u16,
    active_mask: u16,
    rx_frames: u32,
    tx_frames: u32,
    rx_drops: u32,
    udp_drops: u32,
    tcp_retrans: u32,
    arp_hits: u32,
    arp_misses: u32,
}

#[cfg_attr(test, derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NetConfig {
    pub local_ip: [u8; 4],
    pub peer_ip: [u8; 4],
    pub netmask: [u8; 4],
    pub gateway: [u8; 4],
    pub dns1: [u8; 4],
    pub dns2: [u8; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextHop {
    Broadcast,
    Multicast([u8; 6]),
    Unicast([u8; 4]),
}

impl NetConfig {
    pub const fn new() -> Self {
        Self {
            local_ip: [192, 0, 2, 2],
            peer_ip: [192, 0, 2, 1],
            netmask: [255, 255, 255, 0],
            gateway: [0; 4],
            dns1: [0; 4],
            dns2: [0; 4],
        }
    }

    pub fn is_valid_unicast_dst(&self, dst: [u8; 4]) -> bool {
        dst != [0; 4]
            && dst != BCAST_IP
            && !is_multicast_ip(dst)
            && !is_subnet_bcast(dst, self.local_ip, self.netmask)
    }

    pub fn next_hop(&self, dst: [u8; 4]) -> Option<NextHop> {
        if dst == [0; 4] {
            return None;
        }
        if dst == BCAST_IP || is_subnet_bcast(dst, self.local_ip, self.netmask) {
            return Some(NextHop::Broadcast);
        }
        if is_multicast_ip(dst) {
            return Some(NextHop::Multicast(multicast_mac(dst)));
        }
        if self.local_ip == [0; 4] {
            return None;
        }
        if self.same_subnet(dst) {
            return Some(NextHop::Unicast(dst));
        }
        if self.gateway != [0; 4] {
            return Some(NextHop::Unicast(self.gateway));
        }
        None
    }

    pub fn same_subnet(&self, dst: [u8; 4]) -> bool {
        if self.netmask == [0; 4] {
            return false;
        }
        for i in 0..4 {
            if (dst[i] & self.netmask[i]) != (self.local_ip[i] & self.netmask[i]) {
                return false;
            }
        }
        true
    }

    pub fn encode(&self, mac: [u8; 6], dhcp_mode: bool, out: &mut [u8; CONFIG_BLOCK_LEN]) {
        let mut flags = 0u16;
        if self.local_ip != [0; 4] {
            flags |= 1;
        }
        if dhcp_mode {
            flags |= 2;
        }
        let wire = ConfigWire {
            size: (CONFIG_BLOCK_LEN as u16).to_le(),
            flags: flags.to_le(),
            local_ip: self.local_ip,
            netmask: self.netmask,
            gateway: self.gateway,
            dns1: self.dns1,
            dns2: self.dns2,
            peer_ip: self.peer_ip,
            mac,
            mtu: LINK_MTU.to_le(),
        };
        unsafe {
            core::ptr::write_unaligned(out.as_mut_ptr() as *mut ConfigWire, wire);
        }
    }

    pub fn decode_apply(&mut self, buf: &[u8; CONFIG_BLOCK_LEN]) -> bool {
        let wire = unsafe { core::ptr::read_unaligned(buf.as_ptr() as *const ConfigWire) };
        if u16::from_le(wire.size) != CONFIG_BLOCK_LEN as u16 {
            return false;
        }
        self.local_ip = wire.local_ip;
        self.netmask = wire.netmask;
        self.gateway = wire.gateway;
        self.dns1 = wire.dns1;
        self.dns2 = wire.dns2;
        self.peer_ip = wire.peer_ip;
        true
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Stats {
    pub rx_frames: u32,
    pub tx_frames: u32,
    pub rx_drops: u32,
    pub udp_drops: u32,
    pub tcp_retrans: u32,
    pub arp_hits: u32,
    pub arp_misses: u32,
}

impl Stats {
    pub const fn new() -> Self {
        Self {
            rx_frames: 0,
            tx_frames: 0,
            rx_drops: 0,
            udp_drops: 0,
            tcp_retrans: 0,
            arp_hits: 0,
            arp_misses: 0,
        }
    }

    pub fn encode(&self, active_mask: u16, out: &mut [u8; STATS_BLOCK_LEN]) {
        let wire = StatsWire {
            size: (STATS_BLOCK_LEN as u16).to_le(),
            active_mask: active_mask.to_le(),
            rx_frames: self.rx_frames.to_le(),
            tx_frames: self.tx_frames.to_le(),
            rx_drops: self.rx_drops.to_le(),
            udp_drops: self.udp_drops.to_le(),
            tcp_retrans: self.tcp_retrans.to_le(),
            arp_hits: self.arp_hits.to_le(),
            arp_misses: self.arp_misses.to_le(),
        };
        unsafe {
            core::ptr::write_unaligned(out.as_mut_ptr() as *mut StatsWire, wire);
        }
    }
}
