use crate::wire::{build_ipv4, put, word, Frame, PROTO_ICMP};

pub const ICMP_QUEUE: usize = 2;
pub const ICMP_MAX_PAYLOAD: usize = 64;

#[derive(Clone, Copy)]
pub struct IcmpReply {
    pub valid: bool,
    pub id: u16,
    pub seq: u16,
    pub src_ip: [u8; 4],
    pub len: u16,
    pub data: [u8; ICMP_MAX_PAYLOAD],
}

impl IcmpReply {
    const fn empty() -> Self {
        Self {
            valid: false,
            id: 0,
            seq: 0,
            src_ip: [0; 4],
            len: 0,
            data: [0; ICMP_MAX_PAYLOAD],
        }
    }
}

pub struct IcmpState {
    replies: [IcmpReply; ICMP_QUEUE],
    head: usize,
    count: usize,
}

impl IcmpState {
    pub const fn new() -> Self {
        Self {
            replies: [IcmpReply::empty(); ICMP_QUEUE],
            head: 0,
            count: 0,
        }
    }

    pub fn has_reply(&self) -> bool {
        self.count > 0
    }

    /// Processes a checksum-validated ICMP packet addressed to `local_ip`.
    /// Returns reply frame length if an Echo Reply was written to `out`.
    #[inline(never)]
    pub fn handle_rx(
        &mut self,
        payload: &[u8],
        src_ip: [u8; 4],
        src_mac: &[u8; 6],
        my_mac: &[u8; 6],
        local_ip: [u8; 4],
        out: &mut Frame,
    ) -> usize {
        if payload.len() < 8 {
            return 0;
        }
        let icmp_type = payload[0];
        let code = payload[1];
        if icmp_type == 8 && code == 0 {
            if src_ip == [0; 4] || src_ip == [255; 4] || !crate::wire::is_unicast_mac(src_mac) {
                return 0;
            }
            let n = payload.len().min(crate::MAX_FRAME - 34);
            out[34..34 + n].copy_from_slice(&payload[..n]);
            out[34] = 0; // Echo Reply
            out[35] = 0;
            return build_ipv4(out, my_mac, src_mac, local_ip, src_ip, PROTO_ICMP, n);
        }
        if icmp_type == 0 && code == 0 {
            let body = &payload[8..];
            if body.len() > ICMP_MAX_PAYLOAD || self.count >= ICMP_QUEUE {
                return 0;
            }
            let slot = (self.head + self.count) % ICMP_QUEUE;
            let mut r = IcmpReply::empty();
            r.valid = true;
            r.id = word(&payload[4..6]);
            r.seq = word(&payload[6..8]);
            r.src_ip = src_ip;
            r.len = body.len() as u16;
            r.data[..body.len()].copy_from_slice(body);
            self.replies[slot] = r;
            self.count += 1;
        }
        0
    }

    pub fn peek(&self) -> Option<&IcmpReply> {
        if self.count == 0 {
            None
        } else {
            Some(&self.replies[self.head])
        }
    }

    pub fn pop(&mut self) -> Option<IcmpReply> {
        if self.count == 0 {
            return None;
        }
        let r = self.replies[self.head];
        self.replies[self.head] = IcmpReply::empty();
        self.head = (self.head + 1) % ICMP_QUEUE;
        self.count -= 1;
        Some(r)
    }

    /// Builds an ICMP Echo Request whose payload (len bytes) is already staged at `out[42..]`.
    pub fn build_echo_request(
        out: &mut Frame,
        my_mac: &[u8; 6],
        dst_mac: &[u8; 6],
        local_ip: [u8; 4],
        dst_ip: [u8; 4],
        id: u16,
        seq: u16,
        payload_len: usize,
    ) -> usize {
        out[34] = 8; // Echo Request
        out[35] = 0;
        put(&mut out[36..], 0);
        put(&mut out[38..], id);
        put(&mut out[40..], seq);
        build_ipv4(
            out,
            my_mac,
            dst_mac,
            local_ip,
            dst_ip,
            PROTO_ICMP,
            8 + payload_len,
        )
    }
}
