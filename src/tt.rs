// Fixed-length bucket transposition table, after YaneuraOu:
// four entries per bucket, depth-preferred replacement within
// the bucket, never a whole-table clear. Eviction loses a
// bound, never soundness. The table grows by doubling until
// the entry capacity is reached, then replaces in place, so
// memory is bounded by the capacity, not by the search.
const BUCKET_SIZE: usize = 4;
const INITIAL_BUCKETS: usize = 1 << 12;
pub(crate) const DEFAULT_TABLE_CAPACITY: usize = 20_000_000;

// One bound entry; -1 means no bound on that side.
#[derive(Clone, Copy)]
struct Entry {
    key: (u64, u64),
    proven: i32,
    disproven: i32,
    occupied: bool,
}
const EMPTY: Entry = Entry {
    key: (0, 0),
    proven: -1,
    disproven: -1,
    occupied: false,
};

// Replacement strength: a large disproven depth and a small
// proven depth are the expensive bounds to recompute.
fn strength(proven: i32, disproven: i32) -> i32 {
    let proven_strength = if proven >= 0 { (48 - proven).max(1) } else { 0 };
    proven_strength.max(disproven)
}

pub(crate) struct BoundTable {
    buckets: Vec<[Entry; BUCKET_SIZE]>,
    len: usize,
    // Largest bucket count the entry capacity allows.
    max_buckets: usize,
}

impl BoundTable {
    pub(crate) fn new() -> BoundTable {
        let mut table = BoundTable {
            buckets: vec![[EMPTY; BUCKET_SIZE]; INITIAL_BUCKETS],
            len: 0,
            max_buckets: INITIAL_BUCKETS,
        };
        table.set_capacity(DEFAULT_TABLE_CAPACITY);
        table
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    // Entry capacity, rounded down to whole buckets. Shrinking
    // below the current size rebuilds, keeping the strongest
    // bounds the smaller table admits.
    pub(crate) fn set_capacity(&mut self, capacity: usize) {
        let max_buckets = (capacity / BUCKET_SIZE)
            .checked_ilog2()
            .map_or(1, |log| 1usize << log);
        if max_buckets == self.max_buckets {
            return;
        }
        self.max_buckets = max_buckets;
        if self.buckets.len() > max_buckets {
            let old = std::mem::replace(&mut self.buckets, vec![[EMPTY; BUCKET_SIZE]; max_buckets]);
            self.len = 0;
            for entry in old.into_iter().flatten() {
                if entry.occupied {
                    self.insert_entry(entry);
                }
            }
        }
    }

    // Bucket index from the canonical key, mixed so the low
    // bits are usable as the mask.
    fn bucket_index(&self, key: (u64, u64)) -> usize {
        let mut hash = key.0 ^ key.1.rotate_left(32);
        hash ^= hash >> 33;
        hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
        hash ^= hash >> 33;
        (hash as usize) & (self.buckets.len() - 1)
    }

    // Bounds for a key, if present.
    pub(crate) fn get(&self, key: (u64, u64)) -> Option<(Option<u32>, Option<u32>)> {
        let bucket = &self.buckets[self.bucket_index(key)];
        bucket
            .iter()
            .find(|entry| entry.occupied && entry.key == key)
            .map(|entry| {
                (
                    (entry.proven >= 0).then_some(entry.proven as u32),
                    (entry.disproven >= 0).then_some(entry.disproven as u32),
                )
            })
    }

    // Grow before inserting a new key past half load, until
    // the capacity bound is reached: at three-quarter load,
    // bucket collisions evicted bounds well inside capacity
    // and depth-12 nodes rose 5.3% over the hash table.
    fn grow_for_new_key(&mut self, key: (u64, u64)) {
        if self.get(key).is_some()
            || self.len < self.buckets.len() * (BUCKET_SIZE - 2)
            || self.buckets.len() >= self.max_buckets
        {
            return;
        }
        let doubled = (self.buckets.len() * 2).min(self.max_buckets);
        let old = std::mem::replace(&mut self.buckets, vec![[EMPTY; BUCKET_SIZE]; doubled]);
        self.len = 0;
        for entry in old.into_iter().flatten() {
            if entry.occupied {
                self.insert_entry(entry);
            }
        }
    }

    // Insert or merge one entry. A full bucket admits the new
    // entry only over its weakest occupant; a rejected entry
    // is simply not stored. Returns whether the key is held.
    fn insert_entry(&mut self, new: Entry) -> bool {
        let index = self.bucket_index(new.key);
        let bucket = &mut self.buckets[index];
        if let Some(entry) = bucket
            .iter_mut()
            .find(|entry| entry.occupied && entry.key == new.key)
        {
            if new.proven >= 0 {
                entry.proven = if entry.proven >= 0 {
                    entry.proven.min(new.proven)
                } else {
                    new.proven
                };
            }
            if new.disproven >= 0 {
                entry.disproven = entry.disproven.max(new.disproven);
            }
            return true;
        }
        if let Some(slot) = bucket.iter_mut().find(|entry| !entry.occupied) {
            *slot = new;
            self.len += 1;
            return true;
        }
        let weakest = bucket
            .iter_mut()
            .min_by_key(|entry| strength(entry.proven, entry.disproven))
            .unwrap();
        if strength(new.proven, new.disproven) >= strength(weakest.proven, weakest.disproven) {
            *weakest = new;
            true
        } else {
            false
        }
    }

    // Store one search bound.
    pub(crate) fn store_bound(&mut self, key: (u64, u64), depth: u32, result: bool) {
        self.grow_for_new_key(key);
        self.insert_entry(Entry {
            key,
            proven: if result { depth as i32 } else { -1 },
            disproven: if result { -1 } else { depth as i32 },
            occupied: true,
        });
    }

    // Merge checkpoint bounds; returns whether the key is held.
    pub(crate) fn insert_bounds(
        &mut self,
        key: (u64, u64),
        proven: Option<u32>,
        disproven: Option<u32>,
    ) -> bool {
        self.grow_for_new_key(key);
        self.insert_entry(Entry {
            key,
            proven: proven.map_or(-1, |d| d as i32),
            disproven: disproven.map_or(-1, |d| d as i32),
            occupied: true,
        })
    }

    // Every held entry, for checkpoint saving.
    pub(crate) fn iter(
        &self,
    ) -> impl Iterator<Item = ((u64, u64), (Option<u32>, Option<u32>))> + '_ {
        self.buckets
            .iter()
            .flatten()
            .filter(|e| e.occupied)
            .map(|e| {
                (
                    e.key,
                    (
                        (e.proven >= 0).then_some(e.proven as u32),
                        (e.disproven >= 0).then_some(e.disproven as u32),
                    ),
                )
            })
    }
}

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

    // Apply the configured entry capacity to the table.
    pub(crate) fn sync_table_capacity(&mut self) {
        self.table.set_capacity(self.table_capacity);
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
        self.table.store_bound(key, depth, result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Capacity is a hard bound, replacement keeps the table
    // full instead of clearing it, and the strongest bound
    // survives pressure.
    #[test]
    fn bucket_replacement_never_clears() {
        let mut table = BoundTable::new();
        table.set_capacity(64);
        for i in 0..10_000u64 {
            // Increasing disproven depth: later bounds are
            // stronger and must displace weaker occupants.
            table.store_bound((i.wrapping_mul(0x9e37_79b9_7f4a_7c15), i), i as u32, false);
            assert!(table.len() <= 64);
        }
        assert_eq!(table.len(), 64);
        let last = (9_999u64.wrapping_mul(0x9e37_79b9_7f4a_7c15), 9_999);
        assert_eq!(table.get(last), Some((None, Some(9_999))));
        // Merging tightens both sides in place.
        table.store_bound(last, 3, true);
        table.store_bound(last, 20_000, false);
        assert_eq!(table.get(last), Some((Some(3), Some(20_000))));
        assert_eq!(table.len(), 64);
    }
}
