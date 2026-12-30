//! Move ordering scores for both sides.

use crate::{
    KING, MateSolver, Move, PosHash, Position, SHITATE, UWATE, apply, attacker_relevant, cell_kind,
    cell_owner, file_of, is_attacked, on_board, piece_attacks, rank_of, sq,
};
// No-capture strategy class: after this shitate move the
// defender has no legal capture at all, so the defender hand
// stays empty and every defender reply is a king move (in the
// 19-piece handicap). A hard filter applied before candidate
// extraction; a proof inside the class is a complete upper
// bound, a failure inside it proves nothing outside it.
pub fn allows_defender_capture(next: &Position) -> bool {
    debug_assert_eq!(next.turn, UWATE);
    // Fast path, allocation-free: defender is a bare king.
    // A capture exists iff a shitate piece sits next to the king
    // on a square shitate does not defend (king may not move
    // into check). Drops never capture, and the defender hand
    // is empty inside the class, so no other capture exists.
    let mut king = None;
    let mut bare = true;
    for (sq_idx, &c) in next.board.iter().enumerate() {
        if c != 0 && cell_owner(c) == UWATE {
            if cell_kind(c) == KING {
                king = Some(sq_idx);
            } else {
                bare = false;
                break;
            }
        }
    }
    if bare {
        let Some(k) = king else { return false };
        let (kf, kr) = (file_of(k), rank_of(k));
        for df in -1..=1 {
            for dr in -1..=1 {
                if df == 0 && dr == 0 {
                    continue;
                }
                let (f, r) = (kf + df, kr + dr);
                if !on_board(f, r) {
                    continue;
                }
                let target = sq(f, r);
                let c = next.board[target];
                if c != 0 && cell_owner(c) == SHITATE && !is_attacked(next, target, SHITATE) {
                    return true;
                }
            }
        }
        return false;
    }
    crate::has_capture_by(next, UWATE)
}
// Attacker ordering score: checks, captures, promotions, and
// moves landing near the uwate king first. Check detection is
// moved-piece plus discovered attack through the vacated square;
// the uwate king is not in check before a legal shitate move.
pub(crate) fn attacker_score(
    pos: &Position,
    mv: Move,
    next: &Position,
    king: Option<usize>,
) -> i32 {
    let mut score = 0;
    if let Some(k) = king {
        let discovered = match mv.from() {
            Some(from) => {
                file_of(from) == file_of(k)
                    || rank_of(from) == rank_of(k)
                    || (file_of(from) - file_of(k)).abs() == (rank_of(from) - rank_of(k)).abs()
            }
            None => false,
        };
        if piece_attacks(next, mv.to(), k) || (discovered && is_attacked(next, k, SHITATE)) {
            score += 1000;
        }
        let dist = (file_of(mv.to()) - file_of(k)).abs() + (rank_of(mv.to()) - rank_of(k)).abs();
        score += (12 - dist) * 8;
    }
    if pos.board[mv.to()] != 0 {
        score += 200 + cell_kind(pos.board[mv.to()]) as i32 * 10;
    }
    if mv.promote() {
        score += 150;
    }
    if mv.from().is_none() {
        score += 80;
    }
    score
}
// Defender ordering score: captures, distance from shitate pieces,
// and king mobility first, so an escape is found early.
pub(crate) fn defender_score(
    pos: &Position,
    mv: Move,
    shitate_squares: &[(usize, i32, i32)],
    king: Option<usize>,
) -> i32 {
    let mut score = 0;
    if pos.board[mv.to()] != 0 {
        score += 500 + cell_kind(pos.board[mv.to()]) as i32 * 20;
    }
    if let Some(k0) = king {
        let k = if mv.kind() == KING { mv.to() } else { k0 };
        let (kf, kr) = (file_of(k), rank_of(k));
        let mut nearest = 18;
        for &(s, sf, sr) in shitate_squares {
            if s == mv.to() {
                continue;
            }
            let dist = (sf - kf).abs() + (sr - kr).abs();
            nearest = nearest.min(dist);
            if nearest == 1 {
                break;
            }
        }
        score += nearest * 20;
        // Neighbour squares on the board (mobility room).
        for df in -1..=1 {
            for dr in -1..=1 {
                if (df, dr) != (0, 0) && on_board(kf + df, kr + dr) {
                    score += 5;
                }
            }
        }
    }
    score
}
impl MateSolver {
    // Children with ordering scores, best first for the mover,
    // with the hard strategy-class filters (attacker
    // restriction, no defender capture) applied before any
    // candidate truncation.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn order_children(
        &self,
        pos: &Position,
        hash: PosHash,
        kings: [Option<usize>; 2],
        depth: u32,
        path: &[(u64, u64)],
        moves: &[Move],
        children: &mut Vec<(i32, Move)>,
        best: Option<Move>,
    ) {
        // Children with ordering scores, best first for the mover.
        let king = kings[UWATE as usize];
        // King and shitate coordinates once per node; scoring
        // loops over moves and shitate pieces would otherwise
        // repeat the same table lookups.
        let king_coords = king.map(|k| (file_of(k), rank_of(k)));
        let mut shitate_squares = [(0usize, 0i32, 0i32); 81];
        let mut n_shitate = 0;
        if pos.turn == UWATE {
            for (sq_idx, &c) in pos.board.iter().enumerate() {
                if c != 0 && cell_owner(c) == SHITATE {
                    shitate_squares[n_shitate] = (sq_idx, file_of(sq_idx), rank_of(sq_idx));
                    n_shitate += 1;
                }
            }
        }
        children.clear();
        if depth == 1
            && pos.turn == SHITATE
            && self.candidate_limit == 0
            && !self.restrict_attacker
            && !self.no_defender_capture
        {
            // Depth-1 children are leaves: order cannot change
            // the result or the node count, so skip scoring.
            children.extend(moves.iter().map(|&mv| (0, mv)));
        } else if pos.turn == SHITATE && self.candidate_limit > 0 {
            self.rank_candidates(pos, hash, kings, moves, children);
        } else {
            for &mv in moves {
                let score = if pos.turn == SHITATE {
                    // Exact disproof explores every attacker move,
                    // so ordering only needs to be cheap: capture,
                    // promotion, drop, and king distance. The full
                    // attacker score cost more than it saved.
                    let mut score = 0;
                    // Guide move for this shitate ply first: shitate
                    // move k sits at path 2k (uwate root) or 2k-1
                    // (shitate root); subtree re-searches may
                    // misalign it, still sound (ordering only).
                    let guide = if self.root_turn == SHITATE {
                        path.len().saturating_sub(1) / 2
                    } else {
                        path.len().saturating_sub(2) / 2
                    };
                    if self.guide_moves.get(guide).is_some_and(|&g| {
                        g.from() == mv.from()
                            && g.to() == mv.to()
                            && g.promote() == mv.promote()
                            && (g.from().is_some() || g.kind() == mv.kind())
                    }) {
                        score += 100_000;
                    }
                    if best.is_some_and(|b| {
                        b.from() == mv.from()
                            && b.to() == mv.to()
                            && b.promote() == mv.promote()
                            && (b.from().is_some() || b.kind() == mv.kind())
                    }) {
                        score += 50_000;
                    }
                    if pos.board[mv.to()] != 0 {
                        score += 200;
                    }
                    if mv.promote() {
                        score += 150;
                    }
                    if mv.from().is_none() {
                        score += 80;
                    }
                    if let Some((kf, kr)) = king_coords {
                        let dist = (file_of(mv.to()) - kf).abs() + (rank_of(mv.to()) - kr).abs();
                        score += (12 - dist) * 8;
                    }
                    score
                } else {
                    // Fixed-axis shuttle first: the king
                    // returns to the same squares regardless
                    // of shitate move order, so transpositions
                    // of commutative shitate sequences merge.
                    // AXIS=3 adds lower-priority anchors for
                    // when the primary shuttle is illegal or
                    // mated; AXIS=2 ({5b,5c} alone) lost to
                    // defender_score on the first move.
                    let anchors: &[(usize, usize, i32)] = match self.axis_mode {
                        1 => &[(sq(4, 0), sq(4, 1), 100_000)],
                        2 => &[(sq(4, 1), sq(4, 2), 100_000)],
                        3 => &[
                            (sq(4, 0), sq(4, 1), 100_000),
                            (sq(4, 1), sq(4, 2), 90_000),
                            (sq(4, 2), sq(4, 3), 80_000),
                        ],
                        _ => &[],
                    };
                    let anchor = if mv.kind() == KING {
                        anchors.iter().find(|&&(a, b, _)| {
                            (mv.from() == Some(a) && mv.to() == b)
                                || (mv.from() == Some(b) && mv.to() == a)
                        })
                    } else {
                        None
                    };
                    match anchor {
                        // Anchor first, but a TT best move on
                        // the axis must not be flattened by it:
                        // add the best bonus on top.
                        Some(&(_, _, bonus)) => {
                            bonus
                                + if best
                                    .is_some_and(|b| b.from() == mv.from() && b.to() == mv.to())
                                {
                                    50_000
                                } else {
                                    0
                                }
                        }
                        None => {
                            defender_score(pos, mv, &shitate_squares[..n_shitate], king)
                                + if best
                                    .is_some_and(|b| b.from() == mv.from() && b.to() == mv.to())
                                {
                                    50_000
                                } else {
                                    0
                                }
                        }
                    }
                };
                // Lazy SMP helper jitter: deterministic per
                // (seed, position, move), strong enough to
                // reorder near-ties, far below guide, best,
                // and axis bonuses. Seed 0 is serial order.
                let score = if self.order_seed == 0 {
                    score
                } else {
                    let mut z = self.order_seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)
                        ^ hash.normal.0
                        ^ (mv.packed() as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                    score + ((z ^ (z >> 31)) % 256) as i32
                };
                children.push((score, mv));
            }
            if pos.turn == SHITATE && self.restrict_attacker {
                children.retain(|&(_, mv)| attacker_relevant(pos, mv, king));
            }
            if pos.turn == SHITATE && self.no_defender_capture {
                children.retain(|&(_, mv)| !allows_defender_capture(&apply(pos, mv)));
            }
            children.sort_unstable_by_key(|c| -c.0);
        }
    }
}
