//! Bound table storage: local, or shared across Lazy SMP
//! threads behind shard mutexes.

use crate::{BoundTable, Bounds};
use std::sync::{Arc, Mutex};

// Shards enough that four threads rarely share a lock; each
// shard is an ordinary bucket table with its share of the
// entry capacity, so replacement policy is unchanged.
const SHARDS: usize = 1024;
const SHARD_INITIAL_BUCKETS: usize = 16;

pub(crate) struct SharedTable {
    shards: Vec<Mutex<BoundTable>>,
}

impl SharedTable {
    fn new(capacity: usize) -> SharedTable {
        SharedTable {
            shards: (0..SHARDS)
                .map(|_| {
                    Mutex::new(BoundTable::with_initial(
                        SHARD_INITIAL_BUCKETS,
                        capacity / SHARDS,
                    ))
                })
                .collect(),
        }
    }
    // High bits of the mixed key pick the shard; the bucket
    // index inside the shard uses the low bits.
    fn shard(&self, key: (u64, u64)) -> &Mutex<BoundTable> {
        let mixed = key.0 ^ key.1.rotate_left(32);
        &self.shards[(mixed >> 54) as usize & (SHARDS - 1)]
    }
    fn get(&self, key: (u64, u64)) -> Option<Bounds> {
        self.shard(key).lock().unwrap().get(key)
    }
    fn store_bound(&self, key: (u64, u64), depth: u32, result: bool, class: u16, best: u16) {
        self.shard(key)
            .lock()
            .unwrap()
            .store_bound(key, depth, result, class, best);
    }
    fn insert_bounds(
        &self,
        key: (u64, u64),
        proven: Option<u32>,
        disproven: Option<u32>,
        limited: Option<(u32, u16)>,
        best: u16,
    ) -> bool {
        self.shard(key)
            .lock()
            .unwrap()
            .insert_bounds(key, proven, disproven, limited, best)
    }
    fn len(&self) -> usize {
        self.shards.iter().map(|s| s.lock().unwrap().len()).sum()
    }
    fn set_capacity(&self, capacity: usize) {
        for shard in &self.shards {
            shard.lock().unwrap().set_capacity(capacity / SHARDS);
        }
    }
    fn max_entries(&self) -> usize {
        self.shards.iter().map(|s| s.lock().unwrap().max_entries()).sum()
    }
    fn for_each(&self, f: &mut dyn FnMut((u64, u64), Bounds)) {
        for shard in &self.shards {
            for entry in shard.lock().unwrap().iter() {
                f(entry.0, entry.1);
            }
        }
    }
}

// The solver's table: local for serial search, shared once a
// Lazy SMP search has run. One API, so store, checkpoint,
// and search code never branch on which form is held.
pub(crate) enum Table {
    Local(BoundTable),
    Shared(Arc<SharedTable>),
}

impl Table {
    pub(crate) fn local() -> Table {
        Table::Local(BoundTable::new())
    }
    pub(crate) fn get(&self, key: (u64, u64)) -> Option<Bounds> {
        match self {
            Table::Local(table) => table.get(key),
            Table::Shared(table) => table.get(key),
        }
    }
    pub(crate) fn store_bound(
        &mut self,
        key: (u64, u64),
        depth: u32,
        result: bool,
        class: u16,
        best: u16,
    ) {
        match self {
            Table::Local(table) => table.store_bound(key, depth, result, class, best),
            Table::Shared(table) => table.store_bound(key, depth, result, class, best),
        }
    }
    pub(crate) fn insert_bounds(
        &mut self,
        key: (u64, u64),
        proven: Option<u32>,
        disproven: Option<u32>,
        limited: Option<(u32, u16)>,
        best: u16,
    ) -> bool {
        match self {
            Table::Local(table) => table.insert_bounds(key, proven, disproven, limited, best),
            Table::Shared(table) => table.insert_bounds(key, proven, disproven, limited, best),
        }
    }
    pub(crate) fn len(&self) -> usize {
        match self {
            Table::Local(table) => table.len(),
            Table::Shared(table) => table.len(),
        }
    }
    pub(crate) fn set_capacity(&mut self, capacity: usize) {
        match self {
            Table::Local(table) => table.set_capacity(capacity),
            Table::Shared(table) => table.set_capacity(capacity),
        }
    }
    pub(crate) fn max_entries(&self) -> usize {
        match self {
            Table::Local(table) => table.max_entries(),
            Table::Shared(table) => table.max_entries(),
        }
    }
    pub(crate) fn for_each(&self, f: &mut dyn FnMut((u64, u64), Bounds)) {
        match self {
            Table::Local(table) => {
                for entry in table.iter() {
                    f(entry.0, entry.1);
                }
            }
            Table::Shared(table) => table.for_each(f),
        }
    }
    // Shared handle for a parallel search, migrating any
    // bounds already held (a loaded checkpoint) into it.
    pub(crate) fn shared(&mut self, capacity: usize) -> Arc<SharedTable> {
        if let Table::Shared(table) = self {
            table.set_capacity(capacity);
            return Arc::clone(table);
        }
        let shared = Arc::new(SharedTable::new(capacity));
        if let Table::Local(table) = self {
            for (key, (proven, disproven, limited, best)) in table.iter() {
                shared.insert_bounds(key, proven, disproven, limited, best);
            }
        }
        *self = Table::Shared(Arc::clone(&shared));
        shared
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // A bound stored through one shared handle is read
    // through another, and shard capacity bounds the total.
    #[test]
    fn shared_table_merges_and_bounds() {
        let shared = Arc::new(SharedTable::new(262_144));
        let other = Arc::clone(&shared);
        shared.store_bound((1, 2), 12, false, 0, 7);
        assert_eq!(other.get((1, 2)), Some((None, Some(12), None, 7)));
        for i in 0..1_000_000u64 {
            shared.store_bound(
                (i.wrapping_mul(0x9e37_79b9_7f4a_7c15), i),
                (i % 128) as u32,
                false,
                0,
                0,
            );
        }
        assert!(shared.len() <= 262_144);
    }
}
