use crate::arp::{ArpCache, ARP_TTL};
use crate::config::{NetConfig, NextHop, Stats, CONFIG_BLOCK_LEN, STATS_BLOCK_LEN};
use crate::consumers::Consumers;
use crate::dhcp::{
    build_request, parse_reply, DHCPACK, DHCPDISCOVER, DHCPOFFER, DHCPREQUEST, DHCP_MAGIC,
};
use crate::dns::{build_query, parse_a_record, resolve, valid_hostname, DnsUdp, ResolveError};
use crate::ftp::{parse_code, parse_ipv4, parse_pasv};
use crate::icmp::{IcmpState, ICMP_MAX_PAYLOAD};
use crate::stack::Stack;
use crate::tcp::{Phase, TcpState, TCP_MSS, TCP_POOL_BYTES, TCP_TIERS};
use crate::udp::{UdpState, UDP_POOL_BYTES};
use crate::wire::{
    build_arp, build_ipv4, multicast_mac, parse_ipv4 as parse_ip_frame, put, word, write32,
    BCAST_IP, BCAST_MAC, PROTO_ICMP, PROTO_TCP, PROTO_UDP,
};
use crate::{
    ERR_BADARG, ERR_BADHANDLE, ERR_BUSY, ERR_DUPLICATE, ERR_EXHAUSTED, ERR_OK, ERR_SHORTBUF,
    ERR_WOULDBLOCK,
};

const MAC_A: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x02];
const MAC_B: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x01];
const MAC_GW: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0xfe];
const IP_A: [u8; 4] = [192, 0, 2, 2];
const IP_B: [u8; 4] = [192, 0, 2, 1];
const MASK: [u8; 4] = [255, 255, 255, 0];

fn make_udp_frame(
    src_mac: [u8; 6],
    dst_mac: [u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    sport: u16,
    dport: u16,
    payload: &[u8],
) -> Vec<u8> {
    let mut out = [0u8; 1514];
    put(&mut out[34..], sport);
    put(&mut out[36..], dport);
    put(&mut out[38..], (8 + payload.len()) as u16);
    out[42..42 + payload.len()].copy_from_slice(payload);
    let n = build_ipv4(
        &mut out,
        &src_mac,
        &dst_mac,
        src_ip,
        dst_ip,
        PROTO_UDP,
        8 + payload.len(),
    );
    out[..n].to_vec()
}

fn make_tcp_frame(
    src_mac: [u8; 6],
    dst_mac: [u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    sport: u16,
    dport: u16,
    seq: u32,
    ack: u32,
    flags: u8,
    win: u16,
    opts: &[u8],
    payload: &[u8],
) -> Vec<u8> {
    let mut out = [0u8; 1514];
    let hlen = 20 + opts.len();
    put(&mut out[34..], sport);
    put(&mut out[36..], dport);
    write32(&mut out[38..], seq);
    write32(&mut out[42..], ack);
    out[46] = ((hlen / 4) as u8) << 4;
    out[47] = flags;
    put(&mut out[48..], win);
    out[54..54 + opts.len()].copy_from_slice(opts);
    out[34 + hlen..34 + hlen + payload.len()].copy_from_slice(payload);
    let n = build_ipv4(
        &mut out,
        &src_mac,
        &dst_mac,
        src_ip,
        dst_ip,
        PROTO_TCP,
        hlen + payload.len(),
    );
    out[..n].to_vec()
}

#[test]
fn wire_broadcast_multicast_and_dhcp_zero_ip() {
    let bcast = make_udp_frame(MAC_B, BCAST_MAC, IP_B, BCAST_IP, 67, 68, b"offer");
    assert!(parse_ip_frame(&bcast, &MAC_A, [0; 4], [0; 4]).is_some());

    let uni_dhcp = make_udp_frame(MAC_B, MAC_A, IP_B, IP_A, 67, 68, b"offer");
    assert!(parse_ip_frame(&uni_dhcp, &MAC_A, [0; 4], [0; 4]).is_some());

    let sbcast = make_udp_frame(MAC_B, BCAST_MAC, IP_B, [192, 0, 2, 255], 9000, 9001, b"hi");
    assert!(parse_ip_frame(&sbcast, &MAC_A, IP_A, MASK).is_some());

    let mcast_ip = [224, 0, 0, 251];
    let mmac = multicast_mac(mcast_ip);
    assert_eq!(mmac, [0x01, 0x00, 0x5e, 0x00, 0x00, 0xfb]);
    let mcast = make_udp_frame(MAC_B, mmac, IP_B, mcast_ip, 5353, 5353, b"mdns");
    let p = parse_ip_frame(&mcast, &MAC_A, IP_A, MASK).unwrap();
    assert_eq!(p.proto, PROTO_UDP);
    assert_eq!(&p.payload[8..], b"mdns");

    // Non-UDP rejected when unconfigured
    let tcp = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        80,
        50000,
        1,
        0,
        0x02,
        1460,
        &[],
        &[],
    );
    assert!(parse_ip_frame(&tcp, &MAC_A, [0; 4], [0; 4]).is_none());
}

#[test]
fn config_routing_and_blocks_roundtrip() {
    let mut cfg = NetConfig::new();
    assert_eq!(cfg.next_hop(IP_B), Some(NextHop::Unicast(IP_B)));
    assert_eq!(cfg.next_hop([8, 8, 8, 8]), None);
    assert_eq!(cfg.next_hop(BCAST_IP), Some(NextHop::Broadcast));
    assert_eq!(cfg.next_hop([192, 0, 2, 255]), Some(NextHop::Broadcast));
    assert_eq!(
        cfg.next_hop([224, 0, 0, 1]),
        Some(NextHop::Multicast([0x01, 0x00, 0x5e, 0x00, 0x00, 0x01]))
    );
    cfg.gateway = [192, 0, 2, 254];
    cfg.dns1 = [8, 8, 8, 8];
    cfg.dns2 = [1, 1, 1, 1];
    assert_eq!(
        cfg.next_hop([8, 8, 8, 8]),
        Some(NextHop::Unicast([192, 0, 2, 254]))
    );

    let mut raw = [0u8; CONFIG_BLOCK_LEN];
    cfg.encode(MAC_A, true, &mut raw);
    assert_eq!(u16::from_le_bytes([raw[0], raw[1]]), 36);
    assert_eq!(u16::from_le_bytes([raw[2], raw[3]]), 3); // configured + dhcp_mode
    let mut cfg2 = NetConfig::new();
    assert!(cfg2.decode_apply(&raw));
    assert_eq!(cfg2, cfg);

    let mut stats = Stats::new();
    stats.rx_frames = 11;
    stats.tcp_retrans = 3;
    let mut sraw = [0u8; STATS_BLOCK_LEN];
    stats.encode(0x0413, &mut sraw);
    assert_eq!(u16::from_le_bytes([sraw[0], sraw[1]]), 32);
    assert_eq!(u16::from_le_bytes([sraw[2], sraw[3]]), 0x0413);
    assert_eq!(u32::from_le_bytes([sraw[4], sraw[5], sraw[6], sraw[7]]), 11);
    assert_eq!(
        u32::from_le_bytes([sraw[20], sraw[21], sraw[22], sraw[23]]),
        3
    );
}

#[test]
fn arp_cache_lru_midnight_and_04b_refresh() {
    let mut arp = ArpCache::new();
    // Fill 8 entries, verify LRU eviction keeps newest
    for i in 1..=8u8 {
        arp.learn([192, 0, 2, 10 + i], [0x02, 0, 0, 0, 0, i], i as u32);
    }
    assert_eq!(arp.lookup([192, 0, 2, 11], 10), Some([0x02, 0, 0, 0, 0, 1]));
    arp.learn([192, 0, 2, 99], [0x02, 0, 0, 0, 0, 99], 20);
    assert_eq!(arp.lookup([192, 0, 2, 11], 20), None);
    assert_eq!(
        arp.lookup([192, 0, 2, 99], 20),
        Some([0x02, 0, 0, 0, 0, 99])
    );

    // Midnight rollover & expiry
    arp.clear();
    arp.learn(IP_B, MAC_B, 0x1800af);
    assert_eq!(arp.lookup(IP_B, 10), Some(MAC_B));
    assert_eq!(arp.lookup(IP_B, ARP_TTL), None);

    // 0.4b refresh works even past 540 ticks for matching (ip, mac), not foreign MAC
    arp.refresh(IP_B, [0x02, 0, 0, 0, 0, 0x99], ARP_TTL + 50);
    assert_eq!(arp.lookup(IP_B, ARP_TTL + 50), None);
    arp.refresh(IP_B, MAC_B, ARP_TTL + 50);
    assert_eq!(arp.lookup(IP_B, ARP_TTL + 55), Some(MAC_B));

    // Per-IP throttling
    arp.clear();
    assert!(arp.should_ask(IP_B, 100));
    assert!(!arp.should_ask(IP_B, 110));
    assert!(arp.should_ask(IP_B, 119));
}

#[test]
fn icmp_echo_reply_and_queue() {
    let mut icmp = IcmpState::new();
    let mut out = [0u8; 1514];
    let mut req = [0u8; 20];
    req[0] = 8; // Echo Request
    put(&mut req[4..], 0x1234);
    put(&mut req[6..], 7);
    req[8..].copy_from_slice(b"hello-world!");
    let n = icmp.handle_rx(&req, IP_B, &MAC_B, &MAC_A, IP_A, &mut out);
    assert!(n >= 60);
    assert_eq!(out[23], PROTO_ICMP);
    assert_eq!(out[34], 0); // Echo Reply
    assert_eq!(word(&out[38..40]), 0x1234);
    assert_eq!(word(&out[40..42]), 7);
    assert_eq!(&out[42..54], b"hello-world!");

    // 2-entry Echo Reply queue
    let mut rep = [0u8; 12];
    rep[0] = 0;
    for seq in 1..=3u16 {
        put(&mut rep[4..], 0x5555);
        put(&mut rep[6..], seq);
        rep[8..12].copy_from_slice(&seq.to_be_bytes()[..2].repeat(2));
        icmp.handle_rx(&rep, IP_B, &MAC_B, &MAC_A, IP_A, &mut out);
    }
    let r1 = icmp.pop().unwrap();
    let r2 = icmp.pop().unwrap();
    assert_eq!((r1.seq, r2.seq), (1, 2));
    assert!(icmp.pop().is_none());

    // Build Echo Request
    let m = IcmpState::build_echo_request(
        &mut out,
        &MAC_A,
        &MAC_B,
        IP_A,
        IP_B,
        0x464e,
        1,
        ICMP_MAX_PAYLOAD,
    );
    assert_eq!(m, 34 + 8 + ICMP_MAX_PAYLOAD);
    assert_eq!(out[34], 8);
}

#[test]
fn consumers_fixed_and_dynamic() {
    let mut c = Consumers::new();
    assert_eq!(c.register(1), Ok(1));
    assert_eq!(c.register(1), Err(ERR_DUPLICATE));
    assert_eq!(c.register(2), Ok(2));
    assert_eq!(c.bitmap(), 0b11);
    assert_eq!(c.register(0), Ok(3));
    assert_eq!(c.register(0), Ok(4));
    assert_eq!(c.register(9), Err(ERR_BADARG));
    assert_eq!(c.unregister(1, true), ERR_BUSY);
    assert_eq!(c.unregister(1, false), ERR_OK);
    assert_eq!(c.unregister(1, false), ERR_BADHANDLE);
    for _ in 5..=8 {
        assert!(c.register(0).is_ok());
    }
    assert_eq!(c.register(0), Err(ERR_EXHAUSTED));
}

#[test]
fn udp_four_sockets_cap_shortbuf_and_purge() {
    let mut udp = UdpState::new();
    let mut pool = [0u8; UDP_POOL_BYTES];
    let mut drops = 0u32;

    assert_eq!(udp.open(1, 8024, 0, 0), Err(ERR_DUPLICATE));
    let h0 = udp.open(1, 0, 0, 0).unwrap();
    let h1 = udp.open(1, 213, 0, 0).unwrap();
    let h2 = udp.open(2, 68, 0, 0).unwrap();
    let h3 = udp.open(3, 5300, 0, 0).unwrap();
    assert!(udp.sockets[0].port >= 49152);
    assert_eq!(udp.open(4, 5301, 0, 0), Err(ERR_EXHAUSTED));

    let seg = |sport: u16, dport: u16, data: &[u8]| {
        let mut b = vec![0u8; 8 + data.len()];
        put(&mut b[0..], sport);
        put(&mut b[2..], dport);
        let blen = b.len() as u16;
        put(&mut b[4..], blen);
        b[8..].copy_from_slice(data);
        b
    };

    assert!(udp.enqueue(
        &seg(1111, 213, b"one"),
        [10, 0, 0, 5],
        &mut pool,
        &mut drops
    ));
    assert!(udp.enqueue(
        &seg(2222, 213, b"two"),
        [10, 0, 0, 6],
        &mut pool,
        &mut drops
    ));
    assert!(udp.enqueue(
        &seg(3333, 213, b"three"),
        [10, 0, 0, 7],
        &mut pool,
        &mut drops
    ));
    assert_eq!(drops, 1);

    let mut dst = [0u8; 2];
    assert_eq!(
        udp.pop_into(1, h1, &mut dst, &mut pool),
        Err((ERR_SHORTBUF, 3))
    );
    let mut dst = [0u8; 16];
    let (n, sp, sip) = udp.pop_into(1, h1, &mut dst, &mut pool).unwrap();
    assert_eq!(
        (&dst[..n as usize], sp, sip),
        (b"one".as_slice(), 1111, [10, 0, 0, 5])
    );
    let (n, sp, sip) = udp.pop_into(1, h1, &mut dst, &mut pool).unwrap();
    assert_eq!(
        (&dst[..n as usize], sp, sip),
        (b"two".as_slice(), 2222, [10, 0, 0, 6])
    );
    assert_eq!(
        udp.pop_into(1, h1, &mut dst, &mut pool),
        Err((ERR_WOULDBLOCK, 0))
    );

    assert!(udp.enqueue(&seg(67, 68, b"dhcp"), IP_B, &mut pool, &mut drops));
    assert_eq!(udp.close(2, h2, &mut pool), ERR_OK);
    assert_eq!(udp.used, 0);
    assert_eq!(udp.close(1, h0, &mut pool), ERR_OK);
    assert_eq!(udp.close(3, h3, &mut pool), ERR_OK);
}

#[test]
fn tcp_pipeline_fast_rtx_server_and_four_streams() {
    let mut s = Stack::new();
    s.mac = MAC_A;
    s.cfg.local_ip = IP_A;
    s.cfg.netmask = MASK;
    s.cfg.gateway = MAC_GW[..4].try_into().unwrap();
    s.cfg.gateway = [192, 0, 2, 254];
    s.arp.learn(IP_B, MAC_B, 1);

    let mut upool = [0u8; UDP_POOL_BYTES];
    let mut tpool = [0u8; TCP_POOL_BYTES];
    let mut out = [0u8; 1514];

    // 1. Client connect + MSS=1460 option
    assert_eq!(
        s.tcp.connect_start_or_poll(2, 0, 8022, IP_B, &s.cfg, 1),
        Err(ERR_WOULDBLOCK)
    );
    let (n, _) = s.step(false, 1, &[], &mut upool, &mut tpool, &mut out);
    assert!(n >= 58 && out[47] == 0x02 && out[46] == 0x60); // SYN + MSS option
    assert_eq!(
        &out[54..58],
        &[2, 4, (TCP_MSS >> 8) as u8, (TCP_MSS & 0xff) as u8]
    );
    let cport = word(&out[34..36]);
    let iss = crate::wire::long(&out[38..42]);
    let synack = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        8022,
        cport,
        500,
        iss + 1,
        0x12,
        8192,
        &[2, 4, 5, 0xb4],
        &[],
    );
    let (n, _) = s.step(false, 2, &synack, &mut upool, &mut tpool, &mut out);
    assert!(n >= 54 && out[47] == 0x10);
    let h0 = s.tcp.finish_connect_poll(0).unwrap();

    // 2. Pipelining: send 2 * MSS (2920 B) -> BOTH segments emitted before ACK!
    let data = vec![0x5au8; 2920];
    assert_eq!(s.tcp.send_data(2, h0, &data, &mut tpool), Ok(2920));
    let (n1, more1) = s.step(false, 3, &[], &mut upool, &mut tpool, &mut out);
    assert_eq!(n1, 54 + 1460);
    assert!(more1);
    let seq1 = crate::wire::long(&out[38..42]);
    let (n2, more2) = s.tcp.drive_tx(
        3,
        &s.cfg,
        &mut s.arp,
        &s.mac,
        &tpool,
        &mut out,
        &mut s.stats,
    );
    assert_eq!(n2, 54 + 1460);
    assert!(!more2);
    assert_eq!(crate::wire::long(&out[38..42]), seq1 + 1460);
    assert_eq!(s.tcp.streams[0].in_flight, 2920);

    // 3. 3 duplicate ACKs -> immediate fast retransmit of seq1 without waiting for RTO!
    let dup = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        8022,
        cport,
        501,
        seq1,
        0x10,
        8192,
        &[],
        &[],
    );
    for _ in 0..3 {
        let _ = s.step(false, 4, &dup, &mut upool, &mut tpool, &mut out);
    }
    assert_eq!(s.stats.tcp_retrans, 1);
    assert_eq!(crate::wire::long(&out[38..42]), seq1);

    // 4. Ack all 2920 B, verify delayed peer FIN in Phase::Done
    let ack_all = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        8022,
        cport,
        501,
        seq1 + 2920,
        0x10,
        8192,
        &[],
        &[],
    );
    let _ = s.step(false, 5, &ack_all, &mut upool, &mut tpool, &mut out);
    assert_eq!(s.tcp.close_handle(2, h0), ERR_WOULDBLOCK);
    let (n, _) = s.step(false, 6, &[], &mut upool, &mut tpool, &mut out);
    assert!(n >= 54 && out[47] == 0x11); // FIN
    let fin_ack = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        8022,
        cport,
        501,
        seq1 + 2921,
        0x10,
        8192,
        &[],
        &[],
    );
    let _ = s.step(false, 7, &fin_ack, &mut upool, &mut tpool, &mut out);
    assert_eq!(s.tcp.streams[0].phase, Phase::Done);
    assert_eq!(s.tcp.finish_close_poll(2, h0), ERR_WOULDBLOCK); // still waiting for peer FIN
    let peer_fin = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        8022,
        cport,
        501,
        seq1 + 2921,
        0x11,
        8192,
        &[],
        &[],
    );
    let (n, _) = s.step(false, 8, &peer_fin, &mut upool, &mut tpool, &mut out);
    assert!(n >= 54 && out[47] == 0x10);
    assert_eq!(s.tcp.finish_close_poll(2, h0), ERR_OK);

    // 5. Passive TCP server LISTEN/ACCEPT holds no slot until SYN
    let lh = s.tcp.listen(2, 8023).unwrap();
    assert_eq!(s.tcp.active_stream_count(), 0);
    let syn = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        40000,
        8023,
        700,
        0,
        0x02,
        4096,
        &[],
        &[],
    );
    let (n, _) = s.step(false, 9, &syn, &mut upool, &mut tpool, &mut out);
    assert!(n >= 54 && out[47] == 0x12);
    let srv_iss = crate::wire::long(&out[38..42]);
    assert_eq!(s.tcp.accept(2, lh), Err(ERR_WOULDBLOCK));
    let hs_ack = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        40000,
        8023,
        701,
        srv_iss + 1,
        0x10,
        4096,
        &[],
        &[],
    );
    let _ = s.step(false, 10, &hs_ack, &mut upool, &mut tpool, &mut out);
    let (sh, pp, pip) = s.tcp.accept(2, lh).unwrap();
    assert_eq!((pp, pip), (40000, IP_B));

    // 6. Circular RX ring wraparound on slot 0 (2920 B)
    let mut seq_in = 701u32;
    let part1 = vec![0x11u8; 2000];
    let f1 = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        40000,
        8023,
        seq_in,
        srv_iss + 1,
        0x18,
        4096,
        &[],
        &part1[..1000],
    );
    let _ = s.step(false, 11, &f1, &mut upool, &mut tpool, &mut out);
    seq_in += 1000;
    let f2 = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        40000,
        8023,
        seq_in,
        srv_iss + 1,
        0x18,
        4096,
        &[],
        &part1[1000..],
    );
    let _ = s.step(false, 12, &f2, &mut upool, &mut tpool, &mut out);
    seq_in += 1000;
    let mut rbuf = [0u8; 1500];
    assert_eq!(s.tcp.recv_data(2, sh, &mut rbuf, &tpool), Ok(1500));
    let part2 = vec![0x22u8; 1200];
    let f3 = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        40000,
        8023,
        seq_in,
        srv_iss + 1,
        0x18,
        4096,
        &[],
        &part2,
    );
    let _ = s.step(false, 13, &f3, &mut upool, &mut tpool, &mut out);
    let mut rbuf2 = [0u8; 1700];
    assert_eq!(s.tcp.recv_data(2, sh, &mut rbuf2, &tpool), Ok(1700));
    assert!(rbuf2[..500].iter().all(|&x| x == 0x11));
    assert!(rbuf2[500..1700].iter().all(|&x| x == 0x22));

    // 7. Fill remaining 3 slots -> 5th stream exhausted, abort emits RST
    let _ = s.tcp.connect_start_or_poll(2, 0, 9001, IP_B, &s.cfg, 14);
    let _ = s.tcp.connect_start_or_poll(2, 0, 9002, IP_B, &s.cfg, 14);
    let _ = s.tcp.connect_start_or_poll(2, 0, 9003, IP_B, &s.cfg, 14);
    assert_eq!(
        s.tcp.connect_start_or_poll(2, 0, 9004, IP_B, &s.cfg, 14),
        Err(ERR_EXHAUSTED)
    );
    assert!(s.tcp.abort_prepare(2, sh).is_some());
    let (rst_n, _) = s.tcp.drive_tx(
        15,
        &s.cfg,
        &mut s.arp,
        &s.mac,
        &tpool,
        &mut out,
        &mut s.stats,
    );
    assert!(rst_n >= 54 && out[47] == 0x14);
    assert_eq!(s.tcp.close_handle(2, lh), ERR_OK);
    let _ = TCP_TIERS;
    let _ = TcpState::new();
}

#[test]
fn tcp_tx_ring_wraparound() {
    let mut s = Stack::new();
    s.mac = MAC_A;
    s.cfg.local_ip = IP_A;
    s.cfg.netmask = [255, 255, 255, 0];
    s.arp.learn(IP_B, MAC_B, 1);
    let mut upool = [0u8; UDP_POOL_BYTES];
    let mut tpool = [0u8; TCP_POOL_BYTES];
    let mut out = [0u8; 1514];

    // Establish slot 0 with a large peer window so sends can wrap around 5,840 B.
    let _ = s.tcp.connect_start_or_poll(1, 0, 8080, IP_B, &s.cfg, 1);
    let (syn_n, _) = s.step(false, 2, &[], &mut upool, &mut tpool, &mut out);
    assert!(syn_n >= 54);
    let iss = u32::from_be_bytes([out[38], out[39], out[40], out[41]]);
    let lport = u16::from_be_bytes([out[34], out[35]]);
    let synack = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        8080,
        lport,
        500,
        iss + 1,
        0x12,
        16384,
        &[2, 4, 0x05, 0xb4],
        &[],
    );
    let _ = s.step(false, 3, &synack, &mut upool, &mut tpool, &mut out);
    let h = s.tcp.finish_connect_poll(0).unwrap();

    // Fill 3,000 B, send + ACK it to advance tx_head past mid-buffer (cap = 4,096 B).
    let mut payload1 = vec![0u8; 3000];
    for (i, b) in payload1.iter_mut().enumerate() {
        *b = (i % 251) as u8;
    }
    assert_eq!(s.tcp.send_data(1, h, &payload1, &mut tpool), Ok(3000));
    let mut seq = iss + 1;
    let mut sent = 0usize;
    while sent < 3000 {
        let (n, _) = s.step(false, 4, &[], &mut upool, &mut tpool, &mut out);
        assert!(n > 54);
        let plen = n - 54;
        assert_eq!(&out[54..54 + plen], &payload1[sent..sent + plen]);
        sent += plen;
        seq = seq.wrapping_add(plen as u32);
    }
    let ack1 = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        8080,
        lport,
        501,
        seq,
        0x10,
        16384,
        &[],
        &[],
    );
    let _ = s.step(false, 5, &ack1, &mut upool, &mut tpool, &mut out);
    assert_eq!(s.tcp.streams[0].tx_head, 3000);
    assert_eq!(s.tcp.streams[0].tx_len, 0);

    // Now write 2,920 B (wraps past 4,096 B boundary) and verify exact byte-for-byte emission.
    let mut payload2 = vec![0u8; 2920];
    for (i, b) in payload2.iter_mut().enumerate() {
        *b = (0xA5u8).wrapping_add((i % 97) as u8);
    }
    assert_eq!(s.tcp.send_data(1, h, &payload2, &mut tpool), Ok(2920));
    let mut sent2 = 0usize;
    while sent2 < 2920 {
        let (n, _) = s.step(false, 6, &[], &mut upool, &mut tpool, &mut out);
        assert!(n > 54);
        let plen = n - 54;
        assert_eq!(&out[54..54 + plen], &payload2[sent2..sent2 + plen]);
        sent2 += plen;
        seq = seq.wrapping_add(plen as u32);
    }
    let ack2 = make_tcp_frame(
        MAC_B,
        MAC_A,
        IP_B,
        IP_A,
        8080,
        lport,
        501,
        seq,
        0x10,
        16384,
        &[],
        &[],
    );
    let _ = s.step(false, 7, &ack2, &mut upool, &mut tpool, &mut out);
    assert_eq!(s.tcp.streams[0].tx_head, (3000 + 2920) % 4096);
    assert_eq!(s.tcp.streams[0].tx_len, 0);

    // Verify slots 0 and 1 share the symmetric (4380, 4096) tier split.
    assert_eq!(TCP_TIERS[0], (3 * TCP_MSS, 4096));
    assert_eq!(TCP_TIERS[1], (3 * TCP_MSS, 4096));
}

#[test]
fn tcp_drive_tx_round_robin() {
    let mut s = Stack::new();
    s.mac = MAC_A;
    s.cfg.local_ip = IP_A;
    s.cfg.netmask = [255, 255, 255, 0];
    s.arp.learn(IP_B, MAC_B, 1);
    let mut upool = [0u8; UDP_POOL_BYTES];
    let mut tpool = [0u8; TCP_POOL_BYTES];
    let mut out = [0u8; 1514];

    // Open two concurrent streams (slot 0 -> port 8081, slot 1 -> port 8082).
    let mut handles = [0u16; 2];
    let mut tick = 2u32;
    for (idx, dport) in [8081u16, 8082u16].into_iter().enumerate() {
        let _ = s.tcp.connect_start_or_poll(1, 0, dport, IP_B, &s.cfg, tick);
        tick += 1;
        let (n, _) = s.step(false, tick, &[], &mut upool, &mut tpool, &mut out);
        assert!(n >= 54 && out[47] == 0x02);
        let lp = u16::from_be_bytes([out[34], out[35]]);
        let iss = u32::from_be_bytes([out[38], out[39], out[40], out[41]]);
        let synack = make_tcp_frame(
            MAC_B,
            MAC_A,
            IP_B,
            IP_A,
            dport,
            lp,
            500,
            iss + 1,
            0x12,
            16384,
            &[2, 4, 0x05, 0xb4],
            &[],
        );
        tick += 1;
        let _ = s.step(false, tick, &synack, &mut upool, &mut tpool, &mut out);
        handles[idx] = s.tcp.finish_connect_poll(idx).unwrap();
    }
    let (h0, h1) = (handles[0], handles[1]);
    // Drain any remaining handshake ACKs.
    tick += 1;
    for _ in 0..4 {
        let _ = s.step(false, tick, &[], &mut upool, &mut tpool, &mut out);
    }

    // Queue 2xMSS on both streams and verify emissions alternate between slot 0 and slot 1.
    let buf0 = vec![0x11u8; 2920];
    let buf1 = vec![0x22u8; 2920];
    assert_eq!(s.tcp.send_data(1, h0, &buf0, &mut tpool), Ok(2920));
    assert_eq!(s.tcp.send_data(1, h1, &buf1, &mut tpool), Ok(2920));

    let mut dports = Vec::new();
    let mut mores = Vec::new();
    tick += 1;
    for _ in 0..4 {
        let (n, more) = s.step(false, tick, &[], &mut upool, &mut tpool, &mut out);
        assert_eq!(n, 54 + 1460);
        dports.push(u16::from_be_bytes([out[36], out[37]]));
        mores.push(more);
    }
    assert_ne!(
        dports[0], dports[1],
        "slot 0 must not starve slot 1: {dports:?}"
    );
    assert_eq!(
        dports[0], dports[2],
        "round-robin should alternate: {dports:?}"
    );
    assert_eq!(
        dports[1], dports[3],
        "round-robin should alternate: {dports:?}"
    );
    assert_eq!(mores, vec![true, true, true, false]);
}

#[test]
fn dhcp_dns_ftp_codecs() {
    // DHCP
    let mut buf = [0u8; 320];
    let n = build_request(&mut buf, DHCPDISCOVER, 0x12345678, &MAC_A, None, None);
    assert_eq!(n, 300);
    assert_eq!(&buf[236..240], &DHCP_MAGIC);
    let r = build_request(
        &mut buf,
        DHCPREQUEST,
        0x12345678,
        &MAC_A,
        Some([10, 0, 0, 42]),
        Some([10, 0, 0, 1]),
    );
    assert_eq!(r, 300);

    let mut reply = [0u8; 300];
    reply[0] = 2;
    reply[1] = 1;
    reply[2] = 6;
    reply[4..8].copy_from_slice(&0x12345678u32.to_be_bytes());
    reply[16..20].copy_from_slice(&[10, 0, 0, 42]);
    reply[28..34].copy_from_slice(&MAC_A);
    reply[236..240].copy_from_slice(&DHCP_MAGIC);
    let opts = [
        53, 1, DHCPOFFER, 1, 4, 255, 255, 255, 0, 3, 4, 10, 0, 0, 1, 6, 8, 8, 8, 8, 8, 1, 1, 1, 1,
        54, 4, 10, 0, 0, 1, 255,
    ];
    reply[240..240 + opts.len()].copy_from_slice(&opts);
    let off = parse_reply(&reply, 0x12345678, &MAC_A).unwrap();
    assert_eq!(off.yiaddr, [10, 0, 0, 42]);
    assert_eq!(off.netmask, [255, 255, 255, 0]);
    assert_eq!(off.gateway, [10, 0, 0, 1]);
    assert_eq!(off.dns1, [8, 8, 8, 8]);
    assert_eq!(off.dns2, [1, 1, 1, 1]);
    assert_eq!(off.msg_type, DHCPOFFER);
    reply[242] = DHCPACK;
    assert_eq!(
        parse_reply(&reply, 0x12345678, &MAC_A).unwrap().msg_type,
        DHCPACK
    );

    // DNS query + compressed pointer response + RCODE error rejection
    let mut q = [0u8; 64];
    let qn = build_query(&mut q, 0xabcd, b"example.com").unwrap();
    assert_eq!(&q[12..qn], b"\x07example\x03com\x00\x00\x01\x00\x01");
    let mut resp = q[..qn].to_vec();
    resp[2] = 0x81;
    resp[3] = 0x80;
    resp[7] = 1;
    resp.extend_from_slice(&[0xc0, 0x0c, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34]);
    assert_eq!(parse_a_record(&resp, 0xabcd), Some([93, 184, 216, 34]));
    resp[3] = 0x83; // NXDOMAIN
    assert_eq!(parse_a_record(&resp, 0xabcd), None);

    // FTP helpers
    assert_eq!(
        parse_code(b"227 Entering Passive Mode (192,0,2,1,195,149)"),
        Some(227)
    );
    assert_eq!(
        parse_pasv(b"227 Entering Passive Mode (192,0,2,1,195,149)"),
        Some(([192, 0, 2, 1], 50069))
    );
    assert_eq!(parse_ipv4(b"192.168.1.42"), Some([192, 168, 1, 42]));
    assert_eq!(parse_ipv4(b"256.0.0.1"), None);
    let _ = build_arp;
}

/// In-memory `DnsUdp` for `resolve`: records what was sent and plays
/// back scripted replies, one per poll. An empty script models a
/// server that never answers.
struct ScriptUdp {
    send_ok: bool,
    replies: Vec<Vec<u8>>,
    sent: Vec<u8>,
    server: [u8; 4],
    polls: usize,
}

impl ScriptUdp {
    fn new(send_ok: bool, replies: Vec<Vec<u8>>) -> Self {
        Self {
            send_ok,
            replies,
            sent: Vec::new(),
            server: [0; 4],
            polls: 0,
        }
    }
}

impl DnsUdp for ScriptUdp {
    fn send_to(&mut self, server: [u8; 4], pkt: &[u8]) -> bool {
        self.server = server;
        self.sent = pkt.to_vec();
        self.send_ok
    }

    fn recv(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.polls += 1;
        if self.replies.is_empty() {
            return None;
        }
        let r = self.replies.remove(0);
        buf[..r.len()].copy_from_slice(&r);
        Some(r.len())
    }
}

fn dns_a_reply(txid: u16, ip: [u8; 4]) -> Vec<u8> {
    let mut q = [0u8; 64];
    let qn = build_query(&mut q, txid, b"example.com").unwrap();
    let mut resp = q[..qn].to_vec();
    resp[2] = 0x81;
    resp[3] = 0x80;
    resp[7] = 1;
    resp.extend_from_slice(&[0xc0, 0x0c, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4]);
    resp.extend_from_slice(&ip);
    resp
}

#[test]
fn dns_resolve_shared_exchange() {
    // Immediate answer: one poll, query carried the caller's TXID
    // and went to the server the caller picked.
    let mut udp = ScriptUdp::new(true, vec![dns_a_reply(0x1234, [93, 184, 216, 34])]);
    assert_eq!(
        resolve(&mut udp, [8, 8, 8, 8], b"example.com", 0x1234),
        Ok([93, 184, 216, 34])
    );
    assert_eq!(udp.server, [8, 8, 8, 8]);
    assert_eq!(&udp.sent[0..2], &0x1234u16.to_be_bytes());
    assert_eq!(udp.polls, 1);

    // A stale datagram (wrong TXID) is parsed, rejected, and does
    // not spend the exchange: the next poll still gets its chance.
    let mut udp = ScriptUdp::new(
        true,
        vec![
            dns_a_reply(0x9999, [10, 0, 0, 1]),
            dns_a_reply(0x1234, [93, 184, 216, 34]),
        ],
    );
    assert_eq!(
        resolve(&mut udp, [8, 8, 8, 8], b"example.com", 0x1234),
        Ok([93, 184, 216, 34])
    );
    assert_eq!(udp.polls, 2);

    // Send refusal is its own error, distinct from silence.
    let mut udp = ScriptUdp::new(false, vec![]);
    assert_eq!(
        resolve(&mut udp, [8, 8, 8, 8], b"example.com", 0x1234),
        Err(ResolveError::SendFailed)
    );
    assert_eq!(udp.polls, 0);

    // Silence costs exactly the 4-poll budget FNDNS has always used.
    let mut udp = ScriptUdp::new(true, vec![]);
    assert_eq!(
        resolve(&mut udp, [8, 8, 8, 8], b"example.com", 0x1234),
        Err(ResolveError::NoAnswer)
    );
    assert_eq!(udp.polls, 4);

    // A name the codec rejects never reaches the transport.
    let mut udp = ScriptUdp::new(true, vec![]);
    assert_eq!(
        resolve(&mut udp, [8, 8, 8, 8], b"", 0x1234),
        Err(ResolveError::InvalidName)
    );
    assert!(udp.sent.is_empty());
}

#[test]
fn dns_valid_hostname_gate() {
    assert!(valid_hostname(b"example.com"));
    assert!(valid_hostname(b"a"));
    assert!(valid_hostname(b"ftp-1.lan"));
    assert!(valid_hostname(b"192.0.2.1"));
    assert!(!valid_hostname(b""));
    assert!(!valid_hostname(b"-bad.com"));
    assert!(!valid_hostname(b"bad-.com"));
    assert!(!valid_hostname(b"a..b"));
    assert!(!valid_hostname(b"under_score.lan"));
    assert!(!valid_hostname(b"trailing."));
    assert!(!valid_hostname(&[b'a'; 64]));
}

#[test]
fn sha256_fips_vectors() {
    #[path = "sha256.rs"]
    mod sha256;
    use sha256::{to_hex, Sha256};

    let check = |input: &[u8], expected: &str| {
        let mut h = Sha256::new();
        h.update(input);
        let d = h.finalize();
        let mut hex = [0u8; 64];
        to_hex(&d, &mut hex);
        assert_eq!(core::str::from_utf8(&hex).unwrap(), expected);
    };

    check(
        b"",
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    );
    check(
        b"abc",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    );
    // Streaming multi-block checks (64, 128, and 1000 bytes)
    let mut h64 = Sha256::new();
    h64.update(&[b'A'; 31]);
    h64.update(&[b'A'; 33]);
    let mut hex = [0u8; 64];
    to_hex(&h64.finalize(), &mut hex);
    assert_eq!(
        core::str::from_utf8(&hex).unwrap(),
        "d53eda7a637c99cc7fb566d96e9fa109bf15c478410a3f5eb4d4c4e26cd081f6"
    );

    let mut h128 = Sha256::new();
    h128.update(&[b'B'; 128]);
    to_hex(&h128.finalize(), &mut hex);
    assert_eq!(
        core::str::from_utf8(&hex).unwrap(),
        "7abaa701a6f4bb8d9ea3872a315597eb6f2ccfd03392d8d10560837f6136d06a"
    );

    let mut h1000 = Sha256::new();
    for _ in 0..10 {
        h1000.update(&[b'a'; 100]);
    }
    to_hex(&h1000.finalize(), &mut hex);
    assert_eq!(
        core::str::from_utf8(&hex).unwrap(),
        "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
    );
}

#[test]
fn agentd_helpers_and_parsers() {
    #[path = "agentd.rs"]
    mod agentd;
    use agentd::{
        format_dos_datetime, format_job_path, format_temp_path, free_kb_from_dos,
        parse_job_id_from_name, parse_put_args, parse_sticky_count, split_verb, AgentdCfg,
        UserTable,
    };

    let mut cfg = AgentdCfg::new();
    cfg.parse_cfg_line(b"# comment\r\n");
    cfg.parse_cfg_line(b"PORT=9000\r\n");
    cfg.parse_cfg_line(b"IDLE_TIMEOUT=60");
    cfg.parse_cfg_line(b"LOCKOUT=45");
    cfg.parse_cfg_line(b"STICKYCOUNT=5");
    cfg.parse_cfg_line(b"USERS=C:\\AGENT\\U.TXT");
    cfg.parse_cfg_line(b"ALLOW=192.0.2.10, 192.0.2.11");
    cfg.parse_cfg_line(b"ALLOW=192.0.2.12");
    assert!(!cfg.invalid);
    assert_eq!(cfg.port, 9000);
    assert_eq!(cfg.idle_secs, 60);
    assert_eq!(cfg.lockout_secs, 45);
    assert_eq!(cfg.sticky_count, 5);
    assert_eq!(cfg.users_path_bytes(), b"C:\\AGENT\\U.TXT");
    assert!(cfg.peer_allowed([192, 0, 2, 11]));
    assert!(!cfg.peer_allowed([192, 0, 2, 99]));

    let mut bad = AgentdCfg::new();
    bad.parse_cfg_line(b"PORT=70000");
    assert!(bad.invalid);
    let mut bad2 = AgentdCfg::new();
    bad2.parse_cfg_line(b"ALLOW=999.0.0.1");
    assert!(bad2.invalid);

    let mut bad3 = AgentdCfg::new();
    for i in 0..9u8 {
        let line = format!("ALLOW=192.0.2.{}", i + 1);
        bad3.parse_cfg_line(line.as_bytes());
    }
    assert!(bad3.invalid);

    let mut users = UserTable::new();
    users.parse_user_line(b"# ignored");
    users.parse_user_line(b"Alice Secret123\r\n");
    assert_eq!(users.count, 1);
    assert!(users.check_credentials(b"alice", b"Secret123"));
    assert!(!users.check_credentials(b"alice", b"secret123"));

    assert_eq!(
        split_verb(b"PUT   C:\\A.BIN 12"),
        (b"PUT".as_slice(), b"C:\\A.BIN 12".as_slice())
    );
    assert_eq!(
        parse_put_args(b"C:\\TEST\\A.BIN 1234"),
        Some((b"C:\\TEST\\A.BIN".as_slice(), 1234))
    );
    assert_eq!(parse_put_args(b"C:/BAD.BIN 1"), None);
    assert_eq!(parse_put_args(b"C:\\*.BIN 1"), None);
    assert_eq!(parse_put_args(b"C:\\A.BIN 1 extra"), None);
    assert_eq!(parse_put_args(b"C:\\A.BIN -1"), None);

    let mut dt = [0u8; 32];
    let n = format_dos_datetime(
        ((2026 - 1980) << 9) | (12 << 5) | 22,
        (13 << 11) | (5 << 5) | 9,
        &mut dt,
    );
    assert_eq!(&dt[..n], b"2026-12-22 13:05:18");

    let mut tp = [0u8; 64];
    let tn = format_temp_path(b"C:\\FN2\\TEST.BIN", 42, b"TMP", &mut tp).unwrap();
    assert_eq!(&tp[..tn], b"C:\\FN2\\AG000042.TMP");
    let jn = format_job_path(b"C:\\AGENT\\JOBS", 7, b"OUT", &mut tp).unwrap();
    assert_eq!(&tp[..jn], b"C:\\AGENT\\JOBS\\JOB0007.OUT");

    assert_eq!(parse_sticky_count(b"10\r\n"), Some(10));
    assert_eq!(parse_sticky_count(b"bad"), None);
    assert_eq!(parse_job_id_from_name(b"JOB0042.OUT"), Some(42));
    assert_eq!(parse_job_id_from_name(b"README.TXT"), None);
    assert_eq!(free_kb_from_dos(8, 1000, 512), 4000);
    assert_eq!(free_kb_from_dos(1, 100, 512), 50);
}
