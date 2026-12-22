#![no_std]
#![no_main]

#[path = "../dos_rt.rs"]
mod dos_rt;

use dos_rt::*;

fn line(label: &[u8], v: u32) {
    puts(label);
    put_u32(v);
    puts(b"\r\n");
}

#[no_mangle]
pub extern "C" fn rust_main() -> u32 {
    if !check_fnstack(0x0000) {
        return 1;
    }
    let mut st = StatsBlock::new();
    if !get_stats(&mut st) {
        puts(b"Stats query failed.\r\n");
        return 1;
    }
    // Packed wire struct: copy fields out before printing.
    let (rx_f, tx_f, rx_d, udp_d, rtx, ah, am) = (
        st.rx_frames,
        st.tx_frames,
        st.rx_drops,
        st.udp_drops,
        st.tcp_retrans,
        st.arp_hits,
        st.arp_misses,
    );
    line(b"rx_frames=", rx_f);
    line(b"tx_frames=", tx_f);
    line(b"rx_drops=", rx_d);
    line(b"udp_drops=", udp_d);
    line(b"tcp_retrans=", rtx);
    line(b"arp_hits=", ah);
    line(b"arp_misses=", am);
    0
}
