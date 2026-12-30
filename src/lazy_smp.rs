//! Lazy SMP: parallel exact search over a shared table.
//!
//! Every thread searches the same root at the same depth;
//! thread 0 keeps the serial ordering, helpers diversify by
//! a deterministic ordering jitter alone: axis or best-move
//! diversity duplicated work (+20% total nodes at 4 threads,
//! BENCHMARKS.md). The only shared state is the table,
//! sharded behind `Mutex`es (no `unsafe` anywhere): stored
//! bounds are path-independent by the store policy, so a
//! bound one thread writes is sound for every other thread.
//! The first thread to finish the full depth sets the stop
//! flag; the rest unwind as aborted and store nothing more.
//! Candidate ranking is never jittered (class-bound soundness).

use crate::{BoundTable, Bounds, MateSolver, Position, SearchOutcome};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

// Shards enough that four threads rarely share a lock; each
// shard is an ordinary bucket table with its share of the
// entry capacity, so replacement policy is unchanged.
const SHARDS: usize = 1024;
const SHARD_INITIAL_BUCKETS: usize = 16;
// Per-thread counters: nodes, rep prunes, dirty drops,
// uwate-hand nodes, mate-in-1 stats.
type ThreadStats = (u64, u64, u64, u64, (u64, u64));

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
    fn shared(&mut self, capacity: usize) -> Arc<SharedTable> {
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

impl MateSolver {
    // Stop flag set by the Lazy SMP winner; serial search
    // holds none and never pays for the check beyond a branch.
    pub(crate) fn stop_requested(&self) -> bool {
        self.stop
            .as_ref()
            .is_some_and(|stop| stop.load(Ordering::Relaxed))
    }

    // Mate within `depth` plies by Lazy SMP over `threads`
    // threads sharing this solver's table. No node cap and
    // no periodic checkpoint: caps and checkpoint files are
    // serial concepts, and a capped or checkpointing helper
    // could neither settle the outcome nor write the file
    // safely. Load before and save after, as with
    // prove_within_loaded. `nodes` grows by the summed work
    // of every thread; per-thread counts land in
    // `smp_thread_nodes`, winner first is not guaranteed.
    pub fn prove_within_smp(
        &mut self,
        pos: &Position,
        depth: u32,
        threads: usize,
    ) -> SearchOutcome {
        assert!(threads >= 1, "Lazy SMP needs at least one thread");
        assert_eq!(self.node_limit, 0, "Lazy SMP takes no node cap");
        assert_eq!(
            self.checkpoint_interval, 0,
            "Lazy SMP takes no periodic checkpoint"
        );
        self.sync_table_capacity();
        let shared = self.table.shared(self.table_capacity);
        let stop = Arc::new(AtomicBool::new(false));
        let winner: Arc<Mutex<Option<bool>>> = Arc::new(Mutex::new(None));
        // Helper diversity is ordering jitter seeded by
        // index alone (see ordering); every other option
        // matches the serial template.
        let solvers: Vec<MateSolver> = (0..threads)
            .map(|index| {
                let mut solver = MateSolver::new();
                solver.candidate_limit = self.candidate_limit;
                solver.restrict_attacker = self.restrict_attacker;
                solver.no_defender_capture = self.no_defender_capture;
                solver.guide_moves = self.guide_moves.clone();
                solver.guide_admit = self.guide_admit;
                solver.guide_only = self.guide_only;
                solver.mate1_analytic = self.mate1_analytic;
                solver.store_depth1 = self.store_depth1;
                solver.table_capacity = self.table_capacity;
                solver.table = Table::Shared(Arc::clone(&shared));
                solver.stop = Some(Arc::clone(&stop));
                solver.axis_mode = self.axis_mode;
                solver.use_best = self.use_best;
                solver.order_seed = index as u64;
                solver
            })
            .collect();
        let stats: Vec<ThreadStats> = std::thread::scope(|scope| {
            let handles: Vec<_> = solvers
                .into_iter()
                .map(|mut solver| {
                    let stop = Arc::clone(&stop);
                    let winner = Arc::clone(&winner);
                    scope.spawn(move || {
                        let result = solver.mate_within_root(pos, depth);
                        if !solver.aborted {
                            let mut slot = winner.lock().unwrap();
                            if slot.is_none() {
                                *slot = Some(result);
                            }
                            drop(slot);
                            stop.store(true, Ordering::Relaxed);
                        }
                        (
                            solver.nodes,
                            solver.rep_prunes,
                            solver.dirty_dropped_ge4,
                            solver.uwate_hand_nodes,
                            solver.mate1_stats,
                        )
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        self.smp_thread_nodes = stats.iter().map(|s| s.0).collect();
        self.nodes += stats.iter().map(|s| s.0).sum::<u64>();
        self.rep_prunes += stats.iter().map(|s| s.1).sum::<u64>();
        self.dirty_dropped_ge4 += stats.iter().map(|s| s.2).sum::<u64>();
        self.uwate_hand_nodes += stats.iter().map(|s| s.3).sum::<u64>();
        self.mate1_stats.0 += stats.iter().map(|s| s.4.0).sum::<u64>();
        self.mate1_stats.1 += stats.iter().map(|s| s.4.1).sum::<u64>();
        match *winner.lock().unwrap() {
            Some(true) => SearchOutcome::Proven,
            Some(false) if !self.is_limited() => SearchOutcome::Disproven,
            Some(false) => SearchOutcome::Unknown,
            None => {
                self.aborted = true;
                SearchOutcome::Unknown
            }
        }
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
