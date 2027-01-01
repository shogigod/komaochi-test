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

use crate::{MateSolver, Position, SearchOutcome, Table};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

// Per-thread counters: nodes, rep prunes, dirty drops,
// uwate-hand nodes, mate-in-1 stats.
type ThreadStats = (u64, u64, u64, u64, (u64, u64));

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
                // Certificate hint ordering must reach helpers:
                // without it SMP re-derives the strategy the
                // hint exists to supply (optimal-line bounds).
                solver.strategy_hint = self.strategy_hint.clone();
                solver.guide_admit = self.guide_admit;
                solver.guide_only = self.guide_only;
                solver.mate1_analytic = self.mate1_analytic;
                solver.store_depth1 = self.store_depth1;
                solver.attacker_order_mode = self.attacker_order_mode;
                solver.attacker_weights = self.attacker_weights;
                solver.attacker_check_weight = self.attacker_check_weight;
                solver.defender_weights = self.defender_weights;
                solver.table_capacity = self.table_capacity;
                solver.table = Table::Shared(Arc::clone(&shared));
                solver.stop = Some(Arc::clone(&stop));
                solver.axis_mode = self.axis_mode;
                solver.use_best = self.use_best;
                solver.order_seed = index as u64;
                solver
            })
            .collect();
        // Optional time box: a watcher sets the stop flag
        // after smp_millis, every helper unwinds aborted,
        // and the outcome is Unknown with the shared table
        // holding every bound stored so far. The caller
        // checkpoints that table, so a time-boxed SMP bound
        // is resumable exactly like a node-capped serial one.
        let done = Arc::new(AtomicBool::new(false));
        let time_box = self.smp_millis;
        let stats: Vec<ThreadStats> = std::thread::scope(|scope| {
            if time_box > 0 {
                let stop = Arc::clone(&stop);
                let done = Arc::clone(&done);
                scope.spawn(move || {
                    let start = std::time::Instant::now();
                    let limit = std::time::Duration::from_millis(time_box);
                    while !done.load(Ordering::Relaxed) && start.elapsed() < limit {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    if !done.load(Ordering::Relaxed) {
                        stop.store(true, Ordering::Relaxed);
                    }
                });
            }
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
            let stats: Vec<ThreadStats> = handles.into_iter().map(|h| h.join().unwrap()).collect();
            done.store(true, Ordering::Relaxed);
            stats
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
