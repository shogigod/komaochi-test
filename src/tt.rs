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

// Outcome of a bounded mate search. Only an unrestricted,
// unaborted failure is a disproof; a candidate-limited or
// attacker-restricted failure, and any aborted search, is
// unknown. A restricted success is still a complete strategy
// proof (upper bound), because the defender kept every move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOutcome {
    Proven,
    Disproven,
    Unknown,
}
impl SearchOutcome {
    pub fn is_proven(self) -> bool {
        self == SearchOutcome::Proven
    }
}
impl std::fmt::Display for SearchOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SearchOutcome::Proven => "proven",
            SearchOutcome::Disproven => "disproven",
            SearchOutcome::Unknown => "unknown",
        })
    }
}

use crate::MateSolver;
impl MateSolver {
    // Attacker moves truncated or restricted: success proves,
    // failure proves nothing.
    pub fn is_limited(&self) -> bool {
        self.candidate_limit > 0 || self.restrict_attacker
    }

    // Record a bound; disproofs using repetition pruning are
    // path-dependent and are not stored. Failures under a
    // candidate limit or attacker restriction are unknown, not
    // disproofs, and must never enter the table or a checkpoint:
    // they would poison later exact searches reusing the table.
    pub(crate) fn store(&mut self, key: (u64, u64), depth: u32, result: bool, clean: bool) {
        if self.aborted || (!result && (!clean || self.is_limited())) {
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
