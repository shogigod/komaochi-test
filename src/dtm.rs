//! DTM solving entry points over the checkpointed table.

use crate::{
    MateSolver, Move, Position, SHITATE, SearchOutcome, UWATE, allows_defender_capture, apply,
    legal_moves,
};

impl MateSolver {
    // Mate within exactly this depth bound, no iterative
    // deepening. Candidate-limited proofs are upper bounds and
    // must be sought directly at the target depth: deepening
    // through smaller depths first wastes the whole budget on
    // failures that prove nothing.
    pub fn prove_within(&mut self, pos: &Position, depth: u32) -> SearchOutcome {
        self.sync_table_capacity();
        if let Err(e) = self.load_checkpoint() {
            eprintln!("checkpoint load failed, ignoring file: {e}");
        }
        let outcome = self.prove_within_loaded(pos, depth);
        if let Err(e) = self.save_checkpoint() {
            eprintln!("checkpoint save failed: {e}");
        }
        outcome
    }

    // prove_within without checkpoint load/save, for callers
    // proving many roots against one loaded table (periodic
    // saves inside the search still apply).
    pub fn prove_within_loaded(&mut self, pos: &Position, depth: u32) -> SearchOutcome {
        let result = self.mate_within_root(pos, depth);
        if result && !self.aborted {
            SearchOutcome::Proven
        } else if !result && !self.aborted && !self.is_limited() {
            SearchOutcome::Disproven
        } else {
            SearchOutcome::Unknown
        }
    }

    // Exact DTM in plies, searching up to `max_depth`. Mate lands
    // on a shitate move, so DTM parity is fixed by the side to move.
    // Exact only: a limited search proves an upper bound at one
    // depth (prove_within), never an exact DTM by deepening.
    pub fn solve(&mut self, pos: &Position, max_depth: u32) -> Option<u32> {
        self.sync_table_capacity();
        if let Err(e) = self.load_checkpoint() {
            eprintln!("checkpoint load failed, ignoring file: {e}");
        }
        let found = self.solve_loaded(pos, max_depth);
        if let Err(e) = self.save_checkpoint() {
            eprintln!("checkpoint save failed: {e}");
        }
        found
    }

    // solve without checkpoint IO: principal_variation calls
    // this per defender reply, and reloading/saving the whole
    // table each time was pure waste (and reset nothing).
    pub fn solve_loaded(&mut self, pos: &Position, max_depth: u32) -> Option<u32> {
        assert!(!self.is_limited(), "solve is exact-only; use prove_within");
        let start = if pos.turn == UWATE { 0 } else { 1 };
        let found = (start..=max_depth).step_by(2).find(|&depth| {
            let result = self.mate_within_root(pos, depth);
            result && !self.aborted
        });
        if self.aborted { None } else { found }
    }

    // One optimal line: attacker minimises, defender maximises.
    pub fn principal_variation(&mut self, pos: &Position, dtm: u32) -> Vec<Move> {
        let mut line = Vec::new();
        let mut current = *pos;
        let mut remaining = dtm;
        while remaining > 0 {
            let moves = legal_moves(&current);
            if moves.is_empty() {
                break;
            }
            let chosen = if current.turn == SHITATE {
                moves.iter().copied().find(|&mv| {
                    let next = apply(&current, mv);
                    !(self.no_defender_capture && allows_defender_capture(&next))
                        && self.mate_within_root(&next, remaining - 1)
                })
            } else if self.is_limited() {
                // Sample defence under a limited proof:
                // any reply the strategy still mates against.
                moves
                    .iter()
                    .copied()
                    .find(|&mv| self.mate_within_root(&apply(&current, mv), remaining - 1))
            } else {
                // Slowest defence: largest exact DTM successor.
                moves.iter().copied().max_by_key(|&mv| {
                    let next = apply(&current, mv);
                    self.solve_loaded(&next, remaining - 1).unwrap_or(0)
                })
            };
            let Some(mv) = chosen else { break };
            line.push(mv);
            current = apply(&current, mv);
            remaining -= 1;
        }
        line
    }
}

// Fixed-point verification of a claimed exact DTM, independent of
// the search order: mate in dtm, and not in dtm - 1 (fresh solver).
pub fn verify_dtm(pos: &Position, dtm: u32) -> bool {
    let mut solver = MateSolver::new();
    solver.solve(pos, dtm) == Some(dtm)
}
