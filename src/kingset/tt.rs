//! King-set transposition table: fixed capacity, 4-entry
//! buckets, d-priority always-replace eviction, no grow.
//! Packed 40-byte slot: key128, proven/disproven 81 bits
//! each, depth and used flag in the spare high word.
//! Eviction loses memo only, never soundness.
use std::io::{self, Read, Write};
#[derive(Clone, Copy)]
struct Slot { w: [u64; 5] }
impl Slot {
    const EMPTY: Slot = Slot { w: [0; 5] };
    fn used(&self) -> bool { self.w[4] >> 42 & 1 == 1 }
    fn d(&self) -> u8 { (self.w[4] >> 34 & 0xff) as u8 }
    fn masks(&self) -> (u128, u128) {
        (self.w[2] as u128 | ((self.w[4] & 0x1_ffff) as u128) << 64,
         self.w[3] as u128 | ((self.w[4] >> 17 & 0x1_ffff) as u128) << 64)
    }
    fn set_masks(&mut self, proven: u128, disproven: u128) {
        self.w[2] = proven as u64; self.w[3] = disproven as u64;
        self.w[4] = (self.w[4] & !0x3_ffff_ffff)
            | ((proven >> 64) as u64 & 0x1_ffff)
            | (((disproven >> 64) as u64 & 0x1_ffff) << 17);
    }
}
pub(crate) struct KingTt {
    slots: Vec<Slot>, pub(crate) len: usize, pub(crate) evictions: u64,
    cross_depth: bool,
}
impl KingTt {
    /// Fixed table of at most `bytes` (power-of-two buckets).
    pub(crate) fn with_bytes(bytes: usize, cross_depth: bool) -> Self {
        let buckets = (bytes / 160).max(16);
        Self { slots: vec![Slot::EMPTY; buckets * 4], len: 0, evictions: 0, cross_depth }
    }
    pub(crate) fn capacity_bytes(&self) -> usize { self.slots.len() * 40 }
    fn bucket(&self, key: (u64, u64), d: u8) -> usize {
        // Cross-depth tables bucket by key alone so every
        // depth entry for one board shares a bucket and a
        // single probe sees all monotonic bounds.
        let dmix = if self.cross_depth { 0 } else { (d as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) };
        let mut h = key.0 ^ key.1.rotate_left(23) ^ dmix;
        h ^= h >> 33; ((h as u128 * (self.slots.len() / 4) as u128) >> 64) as usize * 4
    }
    pub(crate) fn get(&self, key: (u64, u64), d: u8) -> Option<(u128, u128)> {
        let b = self.bucket(key, d);
        self.slots[b..b + 4].iter()
            .find(|s| s.used() && s.w[0] == key.0 && s.w[1] == key.1 && s.d() == d)
            .map(|s| s.masks())
    }
    /// All depth entries for one key (cross-depth bucket).
    pub(crate) fn get_all(&self, key: (u64, u64)) -> [(u8, u128, u128); 4] {
        let b = self.bucket(key, 0);
        let mut out = [(0u8, 0u128, 0u128); 4];
        for (i, s) in self.slots[b..b + 4].iter().enumerate() {
            if s.used() && s.w[0] == key.0 && s.w[1] == key.1 {
                let (p, dis) = s.masks();
                out[i] = (s.d(), p, dis);
            }
        }
        out
    }
    pub(crate) fn store(&mut self, key: (u64, u64), d: u8, proven: u128, disproven: u128) {
        let b = self.bucket(key, d);
        for s in &mut self.slots[b..b + 4] {
            if s.used() && s.w[0] == key.0 && s.w[1] == key.1 && s.d() == d {
                let (p, dis) = s.masks(); s.set_masks(p | proven, dis | disproven); return;
            }
        }
        // Empty slot first; else 3 depth-preferred + 1
        // always-replace: slot b+3 is always-replace, the
        // other three keep the deepest entries. A new entry
        // deeper than the shallowest preferred slot takes it,
        // otherwise it goes to the always-replace slot.
        let mut victim = b + 3;
        for i in b..b + 4 {
            if !self.slots[i].used() { victim = i; break; }
        }
        if self.slots[victim].used() {
            let mut shallow = b;
            for i in b + 1..b + 3 {
                if self.slots[i].d() < self.slots[shallow].d() { shallow = i; }
            }
            if d > self.slots[shallow].d() { victim = shallow; }
        }
        if self.slots[victim].used() { self.evictions += 1; } else { self.len += 1; }
        let s = &mut self.slots[victim];
        *s = Slot::EMPTY; s.w[0] = key.0; s.w[1] = key.1;
        s.w[4] = (d as u64) << 34 | 1 << 42;
        s.set_masks(proven, disproven);
    }
    /// Stream raw slots out in 1 MiB chunks (no extra copy).
    pub(crate) fn save<W: Write>(&self, out: &mut W) -> io::Result<()> {
        let mut buf = Vec::with_capacity(1 << 20);
        for s in &self.slots {
            for w in s.w { buf.extend_from_slice(&w.to_le_bytes()); }
            if buf.len() >= (1 << 20) { out.write_all(&buf)?; buf.clear(); }
        }
        out.write_all(&buf)
    }
    /// Stream slots in; slot count must match this table.
    pub(crate) fn load<R: Read>(&mut self, inp: &mut R) -> io::Result<()> {
        let mut buf = vec![0u8; 1 << 20]; let mut filled = 0usize; let mut idx = 0usize;
        let mut remaining = self.slots.len() * 40;
        while remaining > 0 {
            let want = (buf.len() - filled).min(remaining);
            let n = inp.read(&mut buf[filled..filled + want])?;
            remaining -= n;
            if n == 0 { break; }
            filled += n;
            let whole = filled / 40 * 40;
            for chunk in buf[..whole].chunks_exact(40) {
                if idx >= self.slots.len() { return Err(io::Error::new(io::ErrorKind::InvalidData, "tt checkpoint too large")); }
                let mut s = Slot::EMPTY;
                for (j, w) in s.w.iter_mut().enumerate() {
                    *w = u64::from_le_bytes(chunk[j * 8..j * 8 + 8].try_into().unwrap());
                }
                self.slots[idx] = s; idx += 1;
            }
            buf.copy_within(whole..filled, 0); filled -= whole;
        }
        if filled != 0 || idx != self.slots.len() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "tt checkpoint size mismatch"));
        }
        self.len = self.slots.iter().filter(|s| s.used()).count();
        Ok(())
    }
}
