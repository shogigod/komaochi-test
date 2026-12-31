//! Enumeration of every both-sides-optimal mate line.
//!
//! Definition, fixed before counting: at a position whose
//! exact DTM is `remaining`, a move is optimal iff the
//! successor's exact DTM is `remaining - 1`. Shitate moves
//! are therefore fastest and uwate moves longest-resisting
//! at every position on the line, not only in total length.
//! A successor is pinned to exactly `remaining - 1` by two
//! exact bounded searches: mate within `remaining - 1` and
//! no mate within `remaining - 3` (mate parity is fixed by
//! the side to move, so `remaining - 2` cannot be the DTM
//! of a mated successor). Bounds already in the table answer
//! either search without re-searching, so a checkpoint from
//! the depth-18 disproof is the resume state: re-running
//! re-walks only what the table cannot already decide.

use crate::ordering::same_move;
use crate::{
    FastBuildHasher, MateSolver, Move, Position, SearchOutcome, apply, canonical_key, legal_moves,
    position_hash,
};
use std::collections::HashMap;
use std::rc::Rc;

// Suffix lines from one position, shared across the DAG:
// king shuttles converge, and cloning suffixes per parent
// would multiply memory by the number of parents.
type Suffixes = Rc<Vec<Vec<Move>>>;

impl MateSolver {
    // Every optimal line of exactly `dtm` plies from `pos`,
    // whose exact DTM the caller asserts is `dtm`. None when
    // the search aborted (node cap) or a position on an
    // optimal path has no optimal move, which would refute
    // the asserted DTM; a partial enumeration is never
    // returned as if complete.
    pub fn optimal_lines(&mut self, pos: &Position, dtm: u32) -> Option<Vec<Vec<Move>>> {
        assert!(!self.is_limited(), "optimal lines are exact-only");
        self.sync_table_capacity();
        if let Err(e) = self.load_checkpoint() {
            eprintln!("checkpoint load failed, ignoring file: {e}");
        }
        // Lower bound is checked, not asserted: no mate
        // within dtm - 2. The upper bound (mate within dtm)
        // is the caller's assertion, e.g. the 20-ply
        // strategy certificate; re-proving it by search is
        // exactly what the certificate exists to avoid.
        if dtm >= 2 && self.prove_bound(pos, dtm - 2) != SearchOutcome::Disproven {
            if let Err(e) = self.save_checkpoint() {
                eprintln!("checkpoint save failed: {e}");
            }
            return None;
        }
        let mut memo: HashMap<(Position, u32), Suffixes, FastBuildHasher> = HashMap::default();
        let lines = self.optimal_suffixes(pos, dtm, &mut memo, true);
        if let Err(e) = self.save_checkpoint() {
            eprintln!("checkpoint save failed: {e}");
        }
        lines.map(|suffixes| (*suffixes).clone())
    }

    // Optimal suffixes from `pos` with exact DTM `remaining`.
    fn optimal_suffixes(
        &mut self,
        pos: &Position,
        remaining: u32,
        memo: &mut HashMap<(Position, u32), Suffixes, FastBuildHasher>,
        root: bool,
    ) -> Option<Suffixes> {
        if remaining == 0 {
            // Terminal: uwate to move with no legal move.
            return legal_moves(pos)
                .is_empty()
                .then(|| Rc::new(vec![Vec::new()]));
        }
        if let Some(hit) = memo.get(&(*pos, remaining)) {
            return Some(Rc::clone(hit));
        }
        // Pinned successors first, then the certificate
        // strategy hint for this exact position, then the
        // rest by lowest proven bound and highest disproven
        // bound. The hint move is not in the table as proven
        // (2h7h at remaining 19 after 5a5b: proven 99,
        // disproven -1), so bound ordering alone puts the
        // tie-or-escape candidates (disproven 16, proven 99,
        // e.g. 9g9f) first and spends the whole time box on
        // their expensive within-18 bound before ever
        // classifying the known strategy move. Ordering is
        // not filtering: every non-excluded successor is
        // still classified exactly.
        let mut ordered: Vec<(u8, i32, i32, Move)> = Vec::new();
        for mv in legal_moves(pos) {
            let next = apply(pos, mv);
            let (pinned, disproven, proven) = self.table_pinned(&next, remaining);
            if remaining >= 18 {
                eprintln!(
                    "optimal: successor-bounds remaining={} move {} pinned={:?} proven={} disproven={}",
                    remaining,
                    mv.to_usi(),
                    pinned,
                    proven,
                    disproven
                );
            }
            // same_move, not ==: a USI-parsed hint carries
            // kind 0, a legal board move carries its kind.
            let hinted = self
                .strategy_hint
                .get(pos)
                .is_some_and(|&hint| same_move(hint, mv));
            match pinned {
                Some(true) => ordered.push((0, -disproven, proven, mv)),
                Some(false) => {}
                None if hinted => ordered.push((1, -disproven, proven, mv)),
                None => ordered.push((2, -disproven, proven, mv)),
            }
        }
        ordered.sort_by_key(|&(class, neg_disproven, proven, _)| (class, proven, neg_disproven));
        let mut lines: Vec<Vec<Move>> = Vec::new();
        for (_, _, _, mv) in ordered {
            if remaining >= 12 {
                eprintln!(
                    "optimal: checking remaining={} move {} nodes={}",
                    remaining,
                    mv.to_usi(),
                    self.nodes
                );
            }
            let next = apply(pos, mv);
            if !self.successor_is_optimal(&next, remaining) {
                if self.aborted {
                    return None;
                }
                continue;
            }
            let suffixes = self.optimal_suffixes(&next, remaining - 1, memo, false)?;
            for suffix in suffixes.iter() {
                let mut line = Vec::with_capacity(remaining as usize);
                line.push(mv);
                line.extend_from_slice(suffix);
                lines.push(line);
            }
            if remaining >= 4 {
                eprintln!(
                    "optimal: remaining={} move {} lines_so_far={} nodes={}",
                    remaining,
                    mv.to_usi(),
                    lines.len(),
                    self.nodes
                );
            }
            if root {
                for suffix in suffixes.iter() {
                    let mut usi = vec![mv.to_usi()];
                    usi.extend(suffix.iter().map(|m| m.to_usi()));
                    eprintln!("optimal: line {}", usi.join(" "));
                }
            }
        }
        if lines.is_empty() {
            // Name the refuting position: an empty optimal
            // set refutes the asserted DTM, and without the
            // SFEN the slot cannot tell a table-bound error
            // from a wrong assertion.
            eprintln!(
                "optimal: no optimal move remaining={} sfen={}",
                remaining,
                pos.to_sfen()
            );
            return None;
        }
        let shared = Rc::new(lines);
        memo.insert((*pos, remaining), Rc::clone(&shared));
        Some(shared)
    }

    // One exact bound, by time-boxed Lazy SMP when threads
    // are configured and the bound is deep enough to repay
    // spawning them. SMP takes no node cap and no periodic
    // checkpoint, so the time box is the bound's budget and
    // the table is checkpointed right after it returns,
    // settled or Unknown; a serial node cap stays serial.
    fn prove_bound(&mut self, pos: &Position, depth: u32) -> SearchOutcome {
        if self.smp_threads <= 1 || depth < 10 || self.node_limit > 0 {
            return self.prove_within_loaded(pos, depth);
        }
        let interval = self.checkpoint_interval;
        self.checkpoint_interval = 0;
        let outcome = self.prove_within_smp(pos, depth, self.smp_threads);
        self.checkpoint_interval = interval;
        if let Err(e) = self.save_checkpoint() {
            eprintln!("checkpoint save failed: {e}");
        }
        eprintln!(
            "optimal: smp bound depth={} outcome={} nodes={} threads={:?}",
            depth, outcome, self.nodes, self.smp_thread_nodes
        );
        outcome
    }

    // What the table alone already decides about a successor,
    // with no search: Some(true) pins its DTM to exactly
    // `remaining - 1`, Some(false) excludes it, None needs a
    // bound search. Bounds are exact, so both answers are as
    // sound as the searches in successor_is_optimal.
    fn table_pinned(&self, next: &Position, remaining: u32) -> (Option<bool>, i32, i32) {
        if remaining == 0 {
            return (None, -1, 99);
        }
        let Some((proven, disproven, _, _)) = self.table.get(canonical_key(position_hash(next)))
        else {
            return (None, -1, 99);
        };
        let bounds = (
            disproven.map_or(-1, |d| d as i32),
            proven.map_or(99, |d| d as i32),
        );
        if proven.is_some_and(|d| d + 2 <= remaining) {
            return (Some(false), bounds.0, bounds.1); // Faster mate.
        }
        if disproven.is_some_and(|d| d + 1 >= remaining) {
            return (Some(false), bounds.0, bounds.1); // Escapes.
        }
        let upper = proven.is_some_and(|d| d < remaining);
        let lower = remaining < 3 || disproven.is_some_and(|d| d + 3 >= remaining);
        ((upper && lower).then_some(true), bounds.0, bounds.1)
    }

    // Successor exact DTM is `remaining - 1`: proven within
    // it, disproven within `remaining - 3`. The cheaper
    // refutation runs first for the side that usually fails
    // it: uwate successors are usually mated faster (proven
    // within `remaining - 3` excludes), shitate successors
    // usually escape (disproven within `remaining - 1`
    // excludes); either way both bounds are exact searches
    // against the shared table.
    fn successor_is_optimal(&mut self, next: &Position, remaining: u32) -> bool {
        // Name the bound being searched, so an aborted slot
        // records which exact search consumed it.
        if remaining >= 12 {
            eprintln!(
                "optimal: successor remaining={} turn={} nodes={}",
                remaining, next.turn, self.nodes
            );
        }
        // Unknown is never an exclusion: a time-boxed bound
        // that did not settle must abort the enumeration,
        // or a partial line set could pass as complete.
        if remaining >= 3 && next.turn == crate::SHITATE {
            // Uwate just moved: optimal only if no faster mate.
            match self.prove_bound(next, remaining - 3) {
                SearchOutcome::Proven => return false,
                SearchOutcome::Unknown => {
                    self.aborted = true;
                    return false;
                }
                SearchOutcome::Disproven => {}
            }
            if self.aborted {
                return false;
            }
        }
        match self.prove_bound(next, remaining - 1) {
            SearchOutcome::Proven => {}
            SearchOutcome::Disproven => return false,
            SearchOutcome::Unknown => {
                self.aborted = true;
                return false;
            }
        }
        if remaining < 3 {
            return true;
        }
        match self.prove_bound(next, remaining - 3) {
            SearchOutcome::Disproven => true,
            SearchOutcome::Proven => false,
            SearchOutcome::Unknown => {
                self.aborted = true;
                false
            }
        }
    }
}
