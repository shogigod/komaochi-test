//! Resumable probe decomposition: a single d=18
//! mate_within_bounded probe is one w() call whose
//! partial progress is only TT bounds; under periodic
//! process death (cron turn-end / VM restart) each
//! restart retraverses the whole probe tree, so the
//! frontier asymptotes below completion. Decomposing
//! probes above a depth threshold ply by ply turns
//! them into bounds-cached units: every completed
//! sub-probe is recorded in EnumState.bounds and the
//! enum checkpoint is saved (throttled), so a death
//! loses at most one leaf probe (d <= threshold).
use super::super::KingSet;
use super::super::enum_state::EnumState;
use crate::{Position, SearchOutcome, UWATE, apply, legal_moves};

impl KingSet {
    pub(crate) fn mate_decomposed(
        &mut self, st: &mut EnumState, pos: &Position, d: u32,
    ) -> SearchOutcome {
        let mut moves = legal_moves(pos);
        if moves.is_empty() {
            // No legal move loses for the mover: uwate to
            // move is mated/stalemated (proven), shitate
            // to move cannot mate (disproven).
            return if pos.turn == UWATE {
                SearchOutcome::Proven
            } else {
                SearchOutcome::Disproven
            };
        }
        // Tri-state all/any: one settling child decides,
        // an unknown child only taints the aggregate.
        let mut unknown = false;
        if pos.turn == UWATE {
            // Disproof needs one escaping reply; captures
            // (hand piece for drop defence) escape most
            // often, so try them first.
            moves.sort_by_key(|mv| pos.board[mv.to()] == 0);
            for &mv in &moves {
                match self.mate_within_outcome(st, &apply(pos, mv), d - 1) {
                    SearchOutcome::Disproven => return SearchOutcome::Disproven,
                    SearchOutcome::Unknown => unknown = true,
                    SearchOutcome::Proven => {}
                }
                if self.aborted { break; }
            }
            if unknown { SearchOutcome::Unknown } else { SearchOutcome::Proven }
        } else {
            // Proof needs one mating move; moves leaving
            // uwate fewest replies first (checks and
            // near-mates), the cheap analogue of the
            // attack-coverage ordering inside w().
            moves.sort_by_cached_key(|&mv| {
                legal_moves(&apply(pos, mv)).len()
            });
            for &mv in &moves {
                match self.mate_within_outcome(st, &apply(pos, mv), d - 1) {
                    SearchOutcome::Proven => return SearchOutcome::Proven,
                    SearchOutcome::Unknown => unknown = true,
                    SearchOutcome::Disproven => {}
                }
                if self.aborted { break; }
            }
            if unknown { SearchOutcome::Unknown } else { SearchOutcome::Disproven }
        }
    }
}
