// Minimal DHCPv4 (RFC 2131) message codec (no_std, zero heap).
pub const DHCP_CLIENT_PORT: u16 = 68;
pub const DHCP_SERVER_PORT: u16 = 67;
pub const DHCP_MAGIC: [u8; 4] = [99, 130, 83, 99];

pub const DHCPDISCOVER: u8 = 1;
pub const DHCPOFFER: u8 = 2;
pub const DHCPREQUEST: u8 = 3;
pub const DHCPACK: u8 = 5;
pub const DHCPNAK: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DhcpLease {
    pub msg_type: u8,
    pub xid: u32,
    pub yiaddr: [u8; 4],
    pub server_id: [u8; 4],
    pub netmask: [u8; 4],
    pub gateway: [u8; 4],
    pub dns1: [u8; 4],
    pub dns2: [u8; 4],
    pub lease_secs: u32,
}

impl DhcpLease {
    pub const fn empty() -> Self {
        Self {
            msg_type: 0,
            xid: 0,
            yiaddr: [0; 4],
            server_id: [0; 4],
            netmask: [0; 4],
            gateway: [0; 4],
            dns1: [0; 4],
            dns2: [0; 4],
            lease_secs: 0,
        }
    }
}

/// Builds a DHCPDISCOVER or DHCPREQUEST packet in `out` (needs >= 300 bytes).
/// Returns exact byte length (300).
pub fn build_request(
    out: &mut [u8],
    msg_type: u8,
    xid: u32,
    mac: &[u8; 6],
    requested_ip: Option<[u8; 4]>,
    server_id: Option<[u8; 4]>,
) -> usize {
    let n = 300;
    out[..n].fill(0);
    out[0] = 1; // BOOTREQUEST
    out[1] = 1; // Ethernet
    out[2] = 6; // MAC len
    out[4..8].copy_from_slice(&xid.to_be_bytes());
    out[10] = 0x80; // BROADCAST flag so replies reach 0.0.0.0 clients
    out[28..34].copy_from_slice(mac);
    out[236..240].copy_from_slice(&DHCP_MAGIC);
    let mut p = 240;
    // Option 53: DHCP Message Type
    out[p..p + 3].copy_from_slice(&[53, 1, msg_type]);
    p += 3;
    // Option 61: Client identifier (Ethernet)
    out[p..p + 3].copy_from_slice(&[61, 7, 1]);
    out[p + 3..p + 9].copy_from_slice(mac);
    p += 9;
    // Option 55: Parameter Request List (subnet, router, DNS)
    out[p..p + 5].copy_from_slice(&[55, 3, 1, 3, 6]);
    p += 5;
    if let Some(ip) = requested_ip {
        out[p..p + 2].copy_from_slice(&[50, 4]);
        out[p + 2..p + 6].copy_from_slice(&ip);
        p += 6;
    }
    if let Some(sid) = server_id {
        out[p..p + 2].copy_from_slice(&[54, 4]);
        out[p + 2..p + 6].copy_from_slice(&sid);
        p += 6;
    }
    out[p] = 255; // END
    n
}

pub fn parse_reply(pkt: &[u8], expected_xid: u32, mac: &[u8; 6]) -> Option<DhcpLease> {
    if pkt.len() < 244 || pkt[0] != 2 || pkt[1] != 1 || pkt[2] != 6 {
        return None;
    }
    let xid = u32::from_be_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
    if xid != expected_xid || &pkt[28..34] != mac || pkt[236..240] != DHCP_MAGIC {
        return None;
    }
    let mut lease = DhcpLease::empty();
    lease.xid = xid;
    lease.yiaddr.copy_from_slice(&pkt[16..20]);
    let mut p = 240;
    while p < pkt.len() {
        let opt = pkt[p];
        if opt == 255 {
            break;
        }
        if opt == 0 {
            p += 1;
            continue;
        }
        if p + 1 >= pkt.len() {
            return None;
        }
        let len = pkt[p + 1] as usize;
        if p + 2 + len > pkt.len() {
            return None;
        }
        let val = &pkt[p + 2..p + 2 + len];
        match opt {
            53 if len == 1 => lease.msg_type = val[0],
            1 if len == 4 => lease.netmask.copy_from_slice(val),
            3 if len >= 4 => lease.gateway.copy_from_slice(&val[..4]),
            6 if len >= 4 => {
                lease.dns1.copy_from_slice(&val[..4]);
                if len >= 8 {
                    lease.dns2.copy_from_slice(&val[4..8]);
                }
            }
            51 if len == 4 => {
                lease.lease_secs = u32::from_be_bytes([val[0], val[1], val[2], val[3]])
            }
            54 if len == 4 => lease.server_id.copy_from_slice(val),
            _ => {}
        }
        p += 2 + len;
    }
    if lease.msg_type == 0 {
        return None;
    }
    if lease.server_id == [0; 4] && pkt[20..24] != [0; 4] {
        lease.server_id.copy_from_slice(&pkt[20..24]);
    }
    Some(lease)
}

/// Builds a renewal/rebinding DHCPREQUEST (RFC 2131 §4.4.5) in `out`
/// (needs >= 300 bytes). Unlike `build_request`, the client's current
/// address travels in ciaddr and no option 50 is sent: a renewal asks
/// to keep the address it already holds. The BROADCAST flag is set
/// only for the broadcast (rebinding) form; a T1 renewal is unicast
/// and expects a unicast reply. Option 54 is included on the unicast
/// form only — a broadcast rebind addresses whatever server answers.
/// Returns exact byte length (300).
pub fn build_renewal(
    out: &mut [u8],
    xid: u32,
    mac: &[u8; 6],
    ciaddr: [u8; 4],
    server_id: Option<[u8; 4]>,
    broadcast: bool,
) -> usize {
    let n = 300;
    out[..n].fill(0);
    out[0] = 1; // BOOTREQUEST
    out[1] = 1; // Ethernet
    out[2] = 6; // MAC len
    out[4..8].copy_from_slice(&xid.to_be_bytes());
    if broadcast {
        out[10] = 0x80; // BROADCAST flag
    }
    out[12..16].copy_from_slice(&ciaddr);
    out[28..34].copy_from_slice(mac);
    out[236..240].copy_from_slice(&DHCP_MAGIC);
    let mut p = 240;
    out[p..p + 3].copy_from_slice(&[53, 1, DHCPREQUEST]);
    p += 3;
    out[p..p + 3].copy_from_slice(&[61, 7, 1]);
    out[p + 3..p + 9].copy_from_slice(mac);
    p += 9;
    if let Some(sid) = server_id {
        out[p..p + 2].copy_from_slice(&[54, 4]);
        out[p + 2..p + 6].copy_from_slice(&sid);
        p += 6;
    }
    out[p] = 255; // END
    n
}
