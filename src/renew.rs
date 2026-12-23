//! DHCP lease renewal engine (RFC 2131 §4.4.5), resident in the stack.
//!
//! FNDHCP performs the initial DISCOVER/REQUEST exchange and arms this
//! engine with the granted lease (D728). From then on the engine owns
//! the lease's lifetime: a unicast renewal REQUEST at T1 (half the
//! lease), a broadcast rebind at T2 (7/8), and a fail-open expiry —
//! the address is kept and the rebind keeps retrying, because on the
//! networks this stack serves, losing the address mid-session is
//! worse than holding one the server has gone silent about. The one
//! hard stop is an explicit DHCPNAK: the server has actively refused
//! the address, so the engine reports Lost and the stack clears it.
//!
//! All times are BIOS ticks (~18.2 Hz). The BIOS tick wraps daily
//! at 0x1800B0, not at 2^32, and a lease's deadlines can be a day or
//! more out — far beyond what a raw wrapping comparison survives.
//! The engine therefore unwraps the raw tick into a private
//! monotonic counter: every call observes the raw delta (modulo the
//! daily wrap) and accumulates it. Passes are frequent (every frame
//! and API call), so the delta between observations is always far
//! below a day and the unwrap is unambiguous. Deadlines live in
//! monotonic time and are compared with wrapping signed deltas.

use crate::dhcp::{DhcpLease, DHCPACK, DHCPNAK};

/// Ticks per second under the stack's timer convention (TCP_RTO_BASE
/// uses the same 19-ticks-is-about-a-second approximation).
pub const TICKS_PER_SEC: u32 = 19;

/// Lease states, exported verbatim in the D728 status block.
pub const ST_NONE: u8 = 0;
pub const ST_BOUND: u8 = 1;
pub const ST_RENEWING: u8 = 2;
pub const ST_REBINDING: u8 = 3;
pub const ST_EXPIRED: u8 = 4;
pub const ST_LOST: u8 = 5;

/// What the engine wants the stack to transmit on this pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Unicast renewal REQUEST to this server address (T1 form).
    Unicast([u8; 4]),
    /// Broadcast rebind REQUEST (T2 and post-expiry form).
    Broadcast,
}

/// Outcome of feeding the engine a parsed reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Ignored,
    Renewed,
    Nak,
}

/// The BIOS tick's daily wrap point (ticks per day at 18.2065 Hz).
const TICKS_PER_DAY: u32 = 0x1800B0;

#[derive(Clone, Copy)]
pub struct Renewal {
    pub state: u8,
    pub server_id: [u8; 4],
    pub lease_secs: u32,
    pub xid: u32,
    pub pending: bool,
    expire_at: u32,
    t2_at: u32,
    next_at: u32,
    last_raw: u32,
    mono: u32,
}

const fn secs_to_ticks(secs: u32) -> u32 {
    // Clamp so lease-length * TICKS_PER_SEC can never approach the
    // 2^31 wrapping window: ~3 years of lease is beyond any real
    // grant, and deltas stay unambiguous.
    let s = if secs > 100_000_000 {
        100_000_000
    } else {
        secs
    };
    s * TICKS_PER_SEC
}

const fn reached(now: u32, deadline: u32) -> bool {
    (now.wrapping_sub(deadline) as i32) >= 0
}

const fn ticks_left(now: u32, deadline: u32) -> u32 {
    if reached(now, deadline) {
        0
    } else {
        deadline.wrapping_sub(now)
    }
}

impl Renewal {
    pub const fn new() -> Self {
        Self {
            state: ST_NONE,
            server_id: [0; 4],
            lease_secs: 0,
            xid: 0,
            pending: false,
            expire_at: 0,
            t2_at: 0,
            next_at: 0,
            last_raw: 0,
            mono: 0,
        }
    }

    /// Unwraps a raw BIOS tick into the engine's monotonic clock.
    fn mono_now(&mut self, raw: u32) -> u32 {
        let delta = if raw >= self.last_raw {
            raw - self.last_raw
        } else {
            raw + (TICKS_PER_DAY - self.last_raw)
        };
        self.last_raw = raw;
        self.mono = self.mono.wrapping_add(delta);
        self.mono
    }

    /// Arms the engine with a freshly granted lease. Called by the
    /// D728 set-lease verb right after FNDHCP's set_config.
    pub fn arm(&mut self, raw_now: u32, lease_secs: u32, server_id: [u8; 4]) {
        let now = self.mono_now(raw_now);
        self.arm_at(now, lease_secs, server_id);
    }

    fn arm_at(&mut self, now: u32, lease_secs: u32, server_id: [u8; 4]) {
        if lease_secs == 0 {
            self.disarm();
            return;
        }
        let total = secs_to_ticks(lease_secs);
        self.state = ST_BOUND;
        self.server_id = server_id;
        self.lease_secs = lease_secs;
        self.xid = now ^ 0x464E_5257; // arbitrary, varies per arm
        self.pending = false;
        self.expire_at = now.wrapping_add(total);
        self.t2_at = now.wrapping_add(total - total / 8);
        self.next_at = now.wrapping_add(total / 2);
    }

    pub fn disarm(&mut self) {
        self.state = ST_NONE;
        self.pending = false;
        self.lease_secs = 0;
        self.server_id = [0; 4];
    }

    /// Asks for an immediate attempt at the next drive (FNDHCP RENEW).
    /// A no-op when no lease is armed or one was refused.
    pub fn force(&mut self, raw_now: u32) {
        let now = self.mono_now(raw_now);
        match self.state {
            ST_BOUND | ST_RENEWING | ST_REBINDING | ST_EXPIRED => {
                self.next_at = now;
            }
            _ => {}
        }
    }

    /// Decides what to transmit on this pass. When an action is
    /// returned the caller either sends it or reports the send could
    /// not start (`note_arp_wait`).
    pub fn drive(&mut self, raw_now: u32) -> Action {
        let now = self.mono_now(raw_now);
        match self.state {
            ST_BOUND | ST_RENEWING | ST_REBINDING | ST_EXPIRED => {}
            _ => return Action::None,
        }
        if !reached(now, self.next_at) {
            return Action::None;
        }
        // Boundary transitions, evaluated in deadline order.
        if self.state != ST_EXPIRED && reached(now, self.expire_at) {
            self.state = ST_EXPIRED;
        } else if self.state == ST_RENEWING && reached(now, self.t2_at) {
            self.state = ST_REBINDING;
        } else if self.state == ST_BOUND {
            self.state = ST_RENEWING;
        }
        self.xid = self.xid.wrapping_add(1);
        self.pending = true;
        // Schedule the next attempt now; a reply re-arms everything.
        // Renewing/rebinding retry every ~60 s but never step past
        // the next boundary; expired retries every ~300 s forever.
        let retry = match self.state {
            ST_EXPIRED => secs_to_ticks(300),
            _ => secs_to_ticks(60),
        };
        let mut next = now.wrapping_add(retry);
        if self.state == ST_RENEWING && !reached(self.t2_at, next) {
            next = self.t2_at;
        }
        if self.state == ST_REBINDING && !reached(self.expire_at, next) {
            next = self.expire_at;
        }
        self.next_at = next;
        match self.state {
            ST_RENEWING => Action::Unicast(self.server_id),
            _ => Action::Broadcast,
        }
    }

    /// The REQUEST could not start (ARP unresolved): stay unpending
    /// and try again in about a second.
    pub fn note_arp_wait(&mut self, raw_now: u32) {
        let now = self.mono_now(raw_now);
        self.pending = false;
        self.next_at = now.wrapping_add(TICKS_PER_SEC);
    }

    /// Feeds a reply already validated against `self.xid` and our MAC
    /// by the DHCP parser. ACK re-arms from the reply's own lease
    /// terms (falling back to the current ones when the server omits
    /// them); NAK is the hard stop.
    pub fn on_reply(&mut self, lease: &DhcpLease, raw_now: u32) -> Reply {
        let now = self.mono_now(raw_now);
        if !self.pending {
            return Reply::Ignored;
        }
        match lease.msg_type {
            DHCPACK => {
                self.pending = false;
                let secs = if lease.lease_secs > 0 {
                    lease.lease_secs
                } else {
                    self.lease_secs
                };
                let sid = if lease.server_id != [0; 4] {
                    lease.server_id
                } else {
                    self.server_id
                };
                self.arm_at(now, secs, sid);
                Reply::Renewed
            }
            DHCPNAK => {
                self.pending = false;
                self.state = ST_LOST;
                Reply::Nak
            }
            _ => Reply::Ignored,
        }
    }

    /// D728 status: (state, lease_secs, server_id, secs to next
    /// action, secs of lease remaining). Remaining clamps at zero;
    /// in Expired it stays zero while the retries continue.
    pub fn status(&mut self, raw_now: u32) -> (u8, u32, [u8; 4], u32, u32) {
        let now = self.mono_now(raw_now);
        if self.state == ST_NONE || self.state == ST_LOST {
            return (self.state, 0, [0; 4], 0, 0);
        }
        (
            self.state,
            self.lease_secs,
            self.server_id,
            ticks_left(now, self.next_at) / TICKS_PER_SEC,
            ticks_left(now, self.expire_at) / TICKS_PER_SEC,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dhcp::DhcpLease;

    const SRV: [u8; 4] = [192, 168, 2, 1];
    // 120-second lease: T1 at +60 s, T2 at +105 s, expiry at +120 s.
    const LEASE: u32 = 120;
    const T: u32 = TICKS_PER_SEC;

    fn ack(secs: u32) -> DhcpLease {
        let mut l = DhcpLease::empty();
        l.msg_type = DHCPACK;
        l.lease_secs = secs;
        l.server_id = SRV;
        l
    }

    #[test]
    fn t1_fires_unicast_and_ack_rearms() {
        let mut r = Renewal::new();
        r.arm(1_000, LEASE, SRV);
        assert_eq!(r.drive(1_000 + 59 * T), Action::None);
        assert_eq!(r.drive(1_000 + 60 * T), Action::Unicast(SRV));
        assert_eq!(r.state, ST_RENEWING);
        assert!(r.pending);
        // The ACK re-arms: a fresh T1 lies another 60 s out.
        assert_eq!(r.on_reply(&ack(LEASE), 1_000 + 61 * T), Reply::Renewed);
        assert_eq!(r.state, ST_BOUND);
        assert_eq!(r.drive(1_000 + 120 * T), Action::None);
        assert_eq!(r.drive(1_000 + 121 * T), Action::Unicast(SRV));
    }

    #[test]
    fn silence_escalates_to_broadcast_then_expiry() {
        let mut r = Renewal::new();
        r.arm(0, LEASE, SRV);
        assert_eq!(r.drive(60 * T), Action::Unicast(SRV));
        // No reply: the retry is clamped to the T2 boundary, and the
        // attempt there is a broadcast rebind.
        assert_eq!(r.drive(105 * T), Action::Broadcast);
        assert_eq!(r.state, ST_REBINDING);
        // Still silent past expiry: state flips, retries continue
        // as broadcasts (fail-open), status shows zero remaining.
        let a = r.drive(120 * T);
        assert_eq!(a, Action::Broadcast);
        assert_eq!(r.state, ST_EXPIRED);
        let (_, _, _, _, left) = r.status(121 * T);
        assert_eq!(left, 0);
        assert_eq!(r.drive(120 * T + 300 * T), Action::Broadcast);
    }

    #[test]
    fn nak_is_the_hard_stop() {
        let mut r = Renewal::new();
        r.arm(0, LEASE, SRV);
        assert_eq!(r.drive(60 * T), Action::Unicast(SRV));
        let mut nak = DhcpLease::empty();
        nak.msg_type = DHCPNAK;
        assert_eq!(r.on_reply(&nak, 61 * T), Reply::Nak);
        assert_eq!(r.state, ST_LOST);
        assert_eq!(r.drive(200 * T), Action::None);
    }

    #[test]
    fn stray_replies_are_ignored() {
        let mut r = Renewal::new();
        r.arm(0, LEASE, SRV);
        // Nothing pending yet: even a well-formed ACK means nothing.
        assert_eq!(r.on_reply(&ack(LEASE), 10 * T), Reply::Ignored);
        assert_eq!(r.state, ST_BOUND);
    }

    #[test]
    fn deadlines_survive_the_daily_tick_wrap() {
        // The BIOS tick wraps at 0x1800B0, not 2^32: a lease armed
        // 30 s before midnight must still renew an hour later, on
        // the far side of the wrap, because the engine unwraps the
        // raw tick into monotonic time.
        let mut r = Renewal::new();
        let base = 0x1800B0 - 30 * T;
        r.arm(base, LEASE, SRV);
        let t59 = (base + 59 * T) % 0x1800B0;
        let t60 = (base + 60 * T) % 0x1800B0;
        assert_eq!(r.drive(t59), Action::None);
        assert_eq!(r.drive(t60), Action::Unicast(SRV));
    }

    #[test]
    fn force_requests_an_early_attempt() {
        let mut r = Renewal::new();
        r.arm(0, LEASE, SRV);
        r.force(10 * T);
        assert_eq!(r.drive(10 * T), Action::Unicast(SRV));
    }
}
