//! Near-root candidate bundling and certificate seeds.
use super::super::KingSet;
use super::super::enum_state::EnumState;
use super::super::tables::ADJ;
use crate::{Move, Position, SHITATE, UWATE, apply, attack_mask, bit, canonical_key, cell_kind, cell_owner, position_hash, KING};

impl KingSet {
    /// Seed a proven upper bound (mate within `ub`) for
    /// a position, e.g. from an audited strategy
    /// certificate. Applied to the enumeration state on
    /// entry; the caller is responsible for the audit.
    pub fn seed_bound(&mut self, pos: &Position, ub: u32) {
        self.seed_bounds.push((canonical_key(position_hash(pos)), ub));
    }
    /// Return-to-5a bundling: at a shitate node whose
    /// bare uwate king stands next to 5a, a candidate
    /// move M whose board B_M leaves 5a a legal king
    /// destination with w(B_M, remaining-2, {5a})
    /// disproven is non-optimal for every root king
    /// square at once (uwate simply returns to 5a, then
    /// mate within remaining-2 fails, so the child is
    /// disproven within remaining-1). B_M is identical
    /// across the five rem=19 nodes; the result is kept
    /// in the persisted EnumState bundle cache, not
    /// only in the TT, so eviction cannot force a
    /// recomputation between root squares. An aborted
    /// (deadline) probe caches nothing. Legality:
    /// 5a empty, unattacked on B_M (king removed, so
    /// slider lines through the vacated square are
    /// already accounted), not next to the shitate king.
    pub(super) fn bundle_escape(&mut self, st: Option<&mut EnumState>,
                                pos: &Position, mv: Move, remaining: u32) -> bool {
        if remaining < 3 || pos.turn != SHITATE { return false; }
        let Some(k) = pos.king_square(UWATE) else { return false };
        const HOME: usize = 4; // 5a
        if k == HOME || ADJ[k] & bit(HOME) == 0 { return false; }
        let bare = pos.hands[UWATE as usize].iter().all(|&n| n == 0)
            && pos.board.iter().all(|&c| c == 0 || cell_owner(c) == SHITATE || cell_kind(c) == KING);
        if !bare { return false; }
        let child = apply(pos, mv);
        if child.board[HOME] != 0 { return false; }
        // After the return move it is shitate to move
        // with remaining-2 plies: B_M must carry that
        // turn, not the child's uwate turn.
        let mut b = child; b.board[k] = 0; b.turn = SHITATE;
        if attack_mask(&b) & bit(HOME) != 0 { return false; }
        if let Some(sk) = b.king_square(SHITATE) {
            if ADJ[sk] & bit(HOME) != 0 || sk == HOME { return false; }
        }
        let key = (canonical_key(position_hash(&b)), remaining);
        if let Some(st) = st.as_deref() {
            if let Some(&escape) = st.bundle.get(&key) { return escape; }
        }
        let escape = self.w(&b, remaining - 2, bit(HOME)) & bit(HOME) == 0;
        if !self.aborted {
            if let Some(st) = st { st.bundle.insert(key, escape); }
        }
        escape
    }
}
