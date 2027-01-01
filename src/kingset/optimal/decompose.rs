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
use crate::{Position, UWATE, apply, legal_moves};

impl KingSet {
    pub(crate) fn mate_decomposed(
        &mut self, st: &mut EnumState, pos: &Position, d: u32,
    ) -> bool {
        let mut moves = legal_moves(pos);
        if moves.is_empty() {
            // No legal move loses for the mover: uwate to
            // move is mated/stalemated (proven), shitate
            // to move cannot mate (disproven).
            return pos.turn == UWATE;
        }
        if pos.turn == UWATE {
            // Disproof needs one escaping reply; captures
            // (hand piece for drop defence) escape most
            // often, so try them first.
            moves.sort_by_key(|mv| pos.board[mv.to()] == 0);
            moves.iter().all(|&mv| {
                self.mate_within_bounded(st, &apply(pos, mv), d - 1)
            })
        } else {
            // Proof needs one mating move; moves leaving
            // uwate fewest replies first (checks and
            // near-mates), the cheap analogue of the
            // attack-coverage ordering inside w().
            moves.sort_by_cached_key(|&mv| {
                legal_moves(&apply(pos, mv)).len()
            });
            moves.iter().any(|&mv| {
                self.mate_within_bounded(st, &apply(pos, mv), d - 1)
            })
        }
    }
}
