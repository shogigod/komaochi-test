// Fast non-cryptographic hasher for position keys.
#[derive(Default)]
pub struct FastHasher(u64);
impl std::hash::Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u8(b);
        }
    }
    fn write_u8(&mut self, n: u8) {
        self.0 = (self.0 ^ n as u64).wrapping_mul(0x100000001b3);
        self.0 ^= self.0 >> 29;
    }
    fn write_usize(&mut self, n: usize) {
        self.0 = (self.0 ^ n as u64).wrapping_mul(0x100000001b3);
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0 ^ n).wrapping_mul(0x100000001b3);
        self.0 ^= self.0 >> 29;
    }
}
pub type FastBuildHasher = std::hash::BuildHasherDefault<FastHasher>;

// Proven and disproven depth bounds by canonical position key.
pub(crate) type BoundTable =
    std::collections::HashMap<(u64, u64), (Option<u32>, Option<u32>), FastBuildHasher>;

use crate::MateSolver;
impl MateSolver {
    // Record a bound; disproofs using repetition pruning are
    // path-dependent and are not stored.
    pub(crate) fn store(&mut self, key: (u64, u64), depth: u32, result: bool, clean: bool) {
        if self.aborted || (!result && !clean) {
            return;
        }
        // Bounded table: depth-14 search OOM-killed at 6 GB with an
        // unbounded table. Clearing loses bounds, never soundness.
        if self.table.len() >= 20_000_000 && !self.table.contains_key(&key) {
            self.table.clear();
        }
        let entry = self.table.entry(key).or_insert((None, None));
        if result {
            entry.0 = Some(entry.0.map_or(depth, |d| d.min(depth)));
        } else {
            entry.1 = Some(entry.1.map_or(depth, |d| d.max(depth)));
        }
    }
}
