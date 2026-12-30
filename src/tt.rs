// Fixed-length bucket transposition table, after YaneuraOu:
// four entries per bucket, depth-preferred replacement, never
// a whole-table clear. Eviction loses a bound, never
// soundness. Grows by doubling to the entry capacity, then
// replaces in place: memory is bounded by the capacity.
const BUCKET_SIZE: usize = 4;
const INITIAL_BUCKETS: usize = 1 << 12;
pub(crate) const DEFAULT_TABLE_CAPACITY: usize = 20_000_000;
// (proven, disproven, limited class bound) for one key.
pub(crate) type Bounds = (Option<u32>, Option<u32>, Option<(u32, u16)>);
// One bound entry; -1 means no bound on that side. The
// limited bound is class-relative (see strategy_class): not
// a disproof, and exact search must never read it.
#[derive(Clone, Copy)]
struct Entry {
    key: (u64, u64),
    proven: i32,
    disproven: i32,
    limited: i32,
    limited_class: u16,
    occupied: bool,
}
const EMPTY: Entry = Entry {
    key: (0, 0),
    proven: -1,
    disproven: -1,
    limited: -1,
    limited_class: 0,
    occupied: false,
};

// Replacement strength: recompute cost grows with bound
// depth on both sides. (The old form scored proven-0 at 48,
// letting costless leaves evict disproven-14 bounds.)
fn strength(entry: &Entry) -> i32 {
    entry.proven.max(entry.disproven).max(entry.limited)
}

// Can a limited bound stored for `stored` answer a query in
// class `current`? Encoding: bits 0-1 sente filters, bits 2+
// candidate limit. A filter-only bound covers every move
// passing its filters, so it answers any query whose filters
// include them (query move set is a subset). A candidate
// bound covers only its exact candidate set (adding a filter
// re-ranks; the new top-k need not subset the old), so it
// answers only the identical class. Exact (0) reads neither.
pub(crate) fn class_usable(stored: u16, current: u16) -> bool {
    if stored >> 2 == 0 {
        stored & 3 & !(current & 3) == 0 && stored != 0
    } else {
        stored == current
    }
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

    // Entry capacity, rounded down to whole buckets; shrinking
    // rebuilds, keeping the strongest bounds admitted.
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

    fn bucket_index(&self, key: (u64, u64)) -> usize {
        // Zobrist keys are uniform; xor needs no finaliser.
        ((key.0 ^ key.1.rotate_left(32)) as usize) & (self.buckets.len() - 1)
    }

    // Bounds for a key, if present.
    pub(crate) fn get(&self, key: (u64, u64)) -> Option<Bounds> {
        let bucket = &self.buckets[self.bucket_index(key)];
        bucket
            .iter()
            .find(|entry| entry.occupied && entry.key == key)
            .map(|entry| {
                (
                    (entry.proven >= 0).then_some(entry.proven as u32),
                    (entry.disproven >= 0).then_some(entry.disproven as u32),
                    (entry.limited >= 0).then_some((entry.limited as u32, entry.limited_class)),
                )
            })
    }

    // Grow before inserting a new key past half load, until
    // capacity: at three-quarter load, collisions evicted
    // bounds inside capacity, depth-12 nodes +5.3%.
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

    // Insert or merge one entry; a full bucket admits it only
    // over its weakest occupant. Returns whether held.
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
            if new.limited >= 0 {
                // A bound usable wherever the new one is, at
                // no less depth, dominates it; incomparable
                // classes keep the deeper bound. Dropping the
                // other is memo loss, never unsound.
                let dominated = entry.limited >= new.limited
                    && class_usable(entry.limited_class, new.limited_class);
                if entry.limited < 0 || (!dominated && new.limited >= entry.limited) {
                    entry.limited = new.limited;
                    entry.limited_class = new.limited_class;
                }
            }
            return true;
        }
        if let Some(slot) = bucket.iter_mut().find(|entry| !entry.occupied) {
            *slot = new;
            self.len += 1;
            return true;
        }
        // Three cost-preferred slots plus one always-replace
        // slot: pure depth-preference fills the bucket with
        // stale deep entries and starves the current subtree.
        let weakest = bucket[..BUCKET_SIZE - 1]
            .iter_mut()
            .min_by_key(|entry| strength(entry))
            .unwrap();
        if strength(&new) >= strength(weakest) {
            // Demote the displaced entry to the always-replace
            // slot instead of dropping it outright.
            let demoted = *weakest;
            *weakest = new;
            bucket[BUCKET_SIZE - 1] = demoted;
        } else {
            bucket[BUCKET_SIZE - 1] = new;
        }
        true
    }

    // Store one search bound. `limited_class` nonzero with a
    // failure stores a class-relative bound, not a disproof.
    pub(crate) fn store_bound(
        &mut self,
        key: (u64, u64),
        depth: u32,
        result: bool,
        limited_class: u16,
    ) {
        self.grow_for_new_key(key);
        self.insert_entry(Entry {
            key,
            proven: if result { depth as i32 } else { -1 },
            disproven: if !result && limited_class == 0 {
                depth as i32
            } else {
                -1
            },
            limited: if !result && limited_class != 0 {
                depth as i32
            } else {
                -1
            },
            limited_class: if result { 0 } else { limited_class },
            occupied: true,
        });
    }

    // Merge checkpoint bounds; returns whether the key is held.
    pub(crate) fn insert_bounds(
        &mut self,
        key: (u64, u64),
        proven: Option<u32>,
        disproven: Option<u32>,
        limited: Option<(u32, u16)>,
    ) -> bool {
        self.grow_for_new_key(key);
        self.insert_entry(Entry {
            key,
            proven: proven.map_or(-1, |d| d as i32),
            disproven: disproven.map_or(-1, |d| d as i32),
            limited: limited.map_or(-1, |(d, _)| d as i32),
            limited_class: limited.map_or(0, |(_, class)| class),
            occupied: true,
        })
    }

    // Every held entry, for checkpoint saving.
    pub(crate) fn iter(&self) -> impl Iterator<Item = ((u64, u64), Bounds)> + '_ {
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
                        (e.limited >= 0).then_some((e.limited as u32, e.limited_class)),
                    ),
                )
            })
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
            table.store_bound(
                (i.wrapping_mul(0x9e37_79b9_7f4a_7c15), i),
                i as u32,
                false,
                0,
            );
            assert!(table.len() <= 64);
        }
        assert_eq!(table.len(), 64);
        let last = (9_999u64.wrapping_mul(0x9e37_79b9_7f4a_7c15), 9_999);
        assert_eq!(table.get(last), Some((None, Some(9_999), None)));
        // Merging tightens both sides in place.
        table.store_bound(last, 3, true, 0);
        table.store_bound(last, 20_000, false, 0);
        assert_eq!(table.get(last), Some((Some(3), Some(20_000), None)));
        // Limited bound merges beside exact bounds; a smaller
        // class at no less depth dominates a larger class.
        table.store_bound(last, 10, false, 3);
        assert_eq!(table.get(last).unwrap().2, Some((10, 3)));
        table.store_bound(last, 9, false, 2);
        assert_eq!(table.get(last).unwrap().2, Some((10, 3)));
        table.store_bound(last, 12, false, 2);
        assert_eq!(table.get(last).unwrap().2, Some((12, 2)));
        assert_eq!(table.len(), 64);
    }
}
