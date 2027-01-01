//! Fixed-bucket transposition table.

// Four entries per bucket, depth-preferred replacement, never a whole-table clear; eviction loses a bound, never soundness.
const BUCKET_SIZE: usize = 4;
const INITIAL_BUCKETS: usize = 1 << 12;
pub(crate) const DEFAULT_TABLE_CAPACITY: usize = 20_000_000;
// (proven, disproven, limited class bound, best move u16, 0=none).
pub(crate) type Bounds = (Option<u32>, Option<u32>, Option<(u32, u16)>, u16);
// One bound entry, 24 bytes: depths are i8 (clamped at 127,
// far beyond any searched depth), occupied is derivable
// (every stored entry carries a bound), best move u16.
// The limited bound is class-relative (see strategy_class):
// not a disproof, and exact search must never read it.
#[derive(Clone, Copy)]
struct Entry {
    key: (u64, u64),
    proven: i8,
    disproven: i8,
    limited: i8,
    limited_class: u16,
    best: u16,
}
const EMPTY: Entry = Entry {
    key: (0, 0),
    proven: -1,
    disproven: -1,
    limited: -1,
    limited_class: 0,
    best: 0,
};
impl Entry {
    fn occupied(&self) -> bool {
        self.proven >= 0 || self.disproven >= 0 || self.limited >= 0
    }
    fn bounds(&self) -> Bounds {
        (
            (self.proven >= 0).then_some(self.proven as u32),
            (self.disproven >= 0).then_some(self.disproven as u32),
            (self.limited >= 0).then_some((self.limited as u32, self.limited_class)),
            self.best,
        )
    }
}
fn clamp_depth(depth: u32) -> i8 {
    depth.min(127) as i8
}
// Replacement strength: recompute cost grows with bound
// depth on both sides. (The old form scored proven-0 at 48,
// letting costless leaves evict disproven-14 bounds.)
fn strength(entry: &Entry) -> i8 {
    entry.proven.max(entry.disproven).max(entry.limited)
}
// Can a limited bound for `stored` answer class `current`?
// Bits 0-1 filters, bits 2+ candidate limit. Filter bounds
// answer queries whose filters include theirs; candidate
// bounds only the identical class. Exact (0) reads neither.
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
        Self::with_initial(INITIAL_BUCKETS, DEFAULT_TABLE_CAPACITY)
    }
    // Small initial buckets for sharded tables: many shards
    // must not each preallocate the full initial table.
    pub(crate) fn with_initial(initial: usize, capacity: usize) -> BoundTable {
        let mut table = BoundTable {
            buckets: vec![[EMPTY; BUCKET_SIZE]; initial],
            len: 0,
            max_buckets: initial,
        };
        table.set_capacity(capacity);
        table
    }
    pub(crate) fn len(&self) -> usize {
        self.len
    }
    pub(crate) fn max_entries(&self) -> usize { self.max_buckets * BUCKET_SIZE }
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
                if entry.occupied() {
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
            .find(|entry| entry.occupied() && entry.key == key)
            .map(|entry| entry.bounds())
    }
    // Grow before inserting a new key past half load, until
    // capacity: at three-quarter load, collisions evicted
    // bounds inside capacity, depth-12 nodes +5.3%.
    // Insert with growth: one bucket scan decides whether
    // the key is new (the old grow-then-insert scanned the
    // bucket twice on every store).
    fn upsert(&mut self, new: Entry) -> bool {
        // The presence scan only decides growth; when the
        // table cannot grow (at capacity, as in production
        // legacy search, or below half load) it is a second
        // bucket scan per store for nothing, since
        // insert_entry scans the bucket again anyway.
        let can_grow = self.len >= self.buckets.len() * (BUCKET_SIZE - 2)
            && self.buckets.len() < self.max_buckets;
        let present = can_grow && {
            let index = self.bucket_index(new.key);
            self.buckets[index]
                .iter()
                .any(|entry| entry.occupied() && entry.key == new.key)
        };
        if can_grow && !present {
            let doubled = (self.buckets.len() * 2).min(self.max_buckets);
            let old = std::mem::replace(&mut self.buckets, vec![[EMPTY; BUCKET_SIZE]; doubled]);
            self.len = 0;
            for entry in old.into_iter().flatten() {
                if entry.occupied() {
                    self.insert_entry(entry);
                }
            }
        }
        self.insert_entry(new)
    }
    // Insert or merge one entry; a full bucket admits it only
    // over its weakest occupant. Returns whether held.
    fn insert_entry(&mut self, new: Entry) -> bool {
        let index = self.bucket_index(new.key);
        let bucket = &mut self.buckets[index];
        if let Some(entry) = bucket
            .iter_mut()
            .find(|entry| entry.occupied() && entry.key == new.key)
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
            if new.best != 0 {
                entry.best = new.best;
            }
            return true;
        }
        if let Some(slot) = bucket.iter_mut().find(|entry| !entry.occupied()) {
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
        best: u16,
    ) {
        self.upsert(Entry {
            key,
            proven: if result { clamp_depth(depth) } else { -1 },
            disproven: if !result && limited_class == 0 {
                clamp_depth(depth)
            } else {
                -1
            },
            limited: if !result && limited_class != 0 {
                clamp_depth(depth)
            } else {
                -1
            },
            limited_class: if result { 0 } else { limited_class },
            best,
        });
    }
    // Merge checkpoint bounds; returns whether the key is held.
    pub(crate) fn insert_bounds(
        &mut self,
        key: (u64, u64),
        proven: Option<u32>,
        disproven: Option<u32>,
        limited: Option<(u32, u16)>,
        best: u16,
    ) -> bool {
        self.upsert(Entry {
            key,
            proven: proven.map_or(-1, clamp_depth),
            disproven: disproven.map_or(-1, clamp_depth),
            limited: limited.map_or(-1, |(d, _)| clamp_depth(d)),
            limited_class: limited.map_or(0, |(_, class)| class),
            best,
        })
    }
    // Every held entry, for checkpoint saving.
    pub(crate) fn iter(&self) -> impl Iterator<Item = ((u64, u64), Bounds)> + '_ {
        self.buckets
            .iter()
            .flatten()
            .filter(|e| e.occupied())
            .map(|e| (e.key, e.bounds()))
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
        assert_eq!(std::mem::size_of::<Entry>(), 24);
        let mut table = BoundTable::new();
        table.set_capacity(64);
        for i in 0..10_000u64 {
            // Increasing disproven depth: later bounds are
            // stronger and must displace weaker occupants.
            table.store_bound(
                (i.wrapping_mul(0x9e37_79b9_7f4a_7c15), i),
                (i % 128) as u32,
                false,
                0,
                0,
            );
            assert!(table.len() <= 64);
        }
        assert_eq!(table.len(), 64);
        let last = (9_999u64.wrapping_mul(0x9e37_79b9_7f4a_7c15), 9_999);
        assert_eq!(table.get(last), Some((None, Some(9_999 % 128), None, 0)));
        // Merging tightens both sides in place.
        table.store_bound(last, 3, true, 0, 0);
        table.store_bound(last, 120, false, 0, 0);
        assert_eq!(table.get(last), Some((Some(3), Some(120), None, 0)));
        // Limited bound merges beside exact bounds; a smaller
        // class at no less depth dominates a larger class.
        table.store_bound(last, 10, false, 3, 0);
        assert_eq!(table.get(last).unwrap().2, Some((10, 3)));
        table.store_bound(last, 9, false, 2, 0);
        assert_eq!(table.get(last).unwrap().2, Some((10, 3)));
        table.store_bound(last, 12, false, 2, 0);
        assert_eq!(table.get(last).unwrap().2, Some((12, 2)));
        assert_eq!(table.len(), 64);
    }
    // Growth from a small initial table: new keys past half
    // load double the buckets (presence scan path), merges
    // of held keys do not, and every bound stays readable
    // until capacity pressure evicts it.
    #[test]
    fn table_grows_from_small_initial() {
        let mut table = BoundTable::with_initial(4, 1 << 20);
        for i in 0..10_000u64 {
            table.store_bound(
                (i.wrapping_mul(0x9e37_79b9_7f4a_7c15), i ^ 0x5a5a),
                7,
                false,
                0,
                0,
            );
        }
        // Bucket collisions evict some entries even below
        // capacity, so len is near but not exactly 10,000.
        assert!(table.len() > 9_000, "len {}", table.len());
        assert!(table.buckets.len() >= 4096);
        let held = (0..10_000u64)
            .filter(|&i| {
                table
                    .get((i.wrapping_mul(0x9e37_79b9_7f4a_7c15), i ^ 0x5a5a))
                    .is_some()
            })
            .count();
        assert_eq!(held, table.len());
        // Merging a held key tightens in place.
        let key = (0, 0x5a5a);
        table.store_bound(key, 3, true, 0, 0);
        assert_eq!(table.get(key).unwrap().0, Some(3));
    }
}
