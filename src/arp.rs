use crate::elapsed;
use crate::wire::is_unicast_mac;

pub const ARP_SLOTS: usize = 8;
pub const ARP_TTL: u32 = 540;
pub const ARP_RETRY: u32 = 19;

#[derive(Clone, Copy)]
struct Entry {
    valid: bool,
    has_asked: bool,
    ip: [u8; 4],
    mac: [u8; 6],
    learned: u32,
    asked: u32,
}

impl Entry {
    const fn empty() -> Self {
        Self {
            valid: false,
            has_asked: false,
            ip: [0; 4],
            mac: [0; 6],
            learned: 0,
            asked: 0,
        }
    }
}

pub struct ArpCache {
    entries: [Entry; ARP_SLOTS],
}

impl ArpCache {
    pub const fn new() -> Self {
        Self {
            entries: [Entry::empty(); ARP_SLOTS],
        }
    }

    pub fn clear(&mut self) {
        self.entries = [Entry::empty(); ARP_SLOTS];
    }

    #[inline(never)]
    pub fn lookup(&self, ip: [u8; 4], now: u32) -> Option<[u8; 6]> {
        for e in &self.entries {
            if e.valid && e.ip == ip && elapsed(now, e.learned) < ARP_TTL {
                return Some(e.mac);
            }
        }
        None
    }

    pub fn should_ask(&mut self, ip: [u8; 4], now: u32) -> bool {
        if let Some(idx) = self
            .entries
            .iter()
            .position(|e| e.ip == ip && (e.valid || e.has_asked))
        {
            let e = &mut self.entries[idx];
            if e.has_asked && elapsed(now, e.asked) < ARP_RETRY {
                return false;
            }
            e.valid = false;
            e.has_asked = true;
            e.asked = now;
            return true;
        }
        let slot = self.pick_slot(now);
        self.entries[slot] = Entry {
            valid: false,
            has_asked: true,
            ip,
            mac: [0; 6],
            learned: 0,
            asked: now,
        };
        true
    }

    #[inline(never)]
    pub fn learn(&mut self, ip: [u8; 4], mac: [u8; 6], now: u32) {
        if ip == [0; 4] || !is_unicast_mac(&mac) {
            return;
        }
        let slot = self
            .entries
            .iter()
            .position(|e| (e.valid || e.has_asked) && e.ip == ip)
            .unwrap_or_else(|| self.pick_slot(now));
        self.entries[slot] = Entry {
            valid: true,
            has_asked: false,
            ip,
            mac,
            learned: now,
            asked: 0,
        };
    }

    /// Refreshes timestamp only when the validated traffic matches an already-learned mapping (0.4b).
    pub fn refresh(&mut self, ip: [u8; 4], mac: [u8; 6], now: u32) {
        for e in &mut self.entries {
            if e.valid && e.ip == ip && e.mac == mac {
                e.learned = now;
                return;
            }
        }
    }

    fn pick_slot(&self, now: u32) -> usize {
        if let Some(i) = self.entries.iter().position(|e| !e.valid && !e.has_asked) {
            return i;
        }
        if let Some(i) = self
            .entries
            .iter()
            .position(|e| !e.valid || elapsed(now, e.learned) >= ARP_TTL)
        {
            return i;
        }
        let mut oldest = 0usize;
        let mut oldest_age = 0u32;
        for (i, e) in self.entries.iter().enumerate() {
            let age = elapsed(now, e.learned);
            if age >= oldest_age {
                oldest_age = age;
                oldest = i;
            }
        }
        oldest
    }
}
