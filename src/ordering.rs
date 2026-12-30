//! Move ordering for both sides.

use crate::{
    KING, MateSolver, Move, PosHash, Position, SHITATE, UWATE, apply, attacker_relevant,
    cell_owner, file_of, rank_of, sq,
};

mod scores;
pub use scores::allows_defender_capture;
pub(crate) use scores::{attacker_score, defender_score};
// Same move for guide/best matching: origin, destination,
// promotion, and kind for drops (origin fixes the kind).
pub(crate) fn same_move(a: Move, b: Move) -> bool {
    a.from() == b.from()
        && a.to() == b.to()
        && a.promote() == b.promote()
        && (a.from().is_some() || a.kind() == b.kind())
}
impl MateSolver {
    // Guide move for this shitate ply: shitate move k sits at
    // path 2k (uwate root) or 2k-1 (shitate root); subtree
    // re-searches may misalign it, still sound (ordering only).
    pub(crate) fn guide_move(&self, path: &[(u64, u64)]) -> Option<Move> {
        let guide = if self.root_turn == SHITATE {
            path.len().saturating_sub(1) / 2
        } else {
            path.len().saturating_sub(2) / 2
        };
        self.guide_moves.get(guide + self.guide_offset).copied()
    }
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
        children.clear();
        // Axis-anchor shortcut: when a shuttle move is legal
        // it is tried first and usually escapes, so scoring
        // every other defender move (defender_score over all
        // shitate squares, then a sort) is work spent on
        // children never searched. Anchor first, rest in raw
        // order; ordering only, so sound for any rest order.
        // Measured nodes identical on fu-sanbyo, -1 at depth12.
        if pos.turn == UWATE && self.axis_mode == 3 && self.order_seed == 0 {
            let anchors = [
                (sq(4, 0), sq(4, 1)),
                (sq(4, 1), sq(4, 2)),
                (sq(4, 2), sq(4, 3)),
            ];
            let anchor_idx = anchors.iter().find_map(|&(a, b)| {
                moves.iter().position(|mv| {
                    mv.kind() == KING
                        && ((mv.from() == Some(a) && mv.to() == b)
                            || (mv.from() == Some(b) && mv.to() == a))
                })
            });
            if let Some(idx) = anchor_idx {
                children.push((100_000, moves[idx]));
                for (i, &mv) in moves.iter().enumerate() {
                    if i != idx {
                        children.push((0, mv));
                    }
                }
                return;
            }
        }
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
            // Guide first. By default ordering only, after
            // truncation, so the set stays a function of the
            // position alone and the class bound stays sound.
            // With guide_admit the guide move joins the set
            // even when ranking truncates it (the 10-piece
            // opening guide ranks outside cand8: rook swing
            // and pawn advances score below pawn pushes and
            // bishop promotion). Admission is path input, so
            // store/read of class bounds is disabled then
            // (store.rs, solver.rs); success still proves,
            // because the defender keeps every legal move.
            if let Some(guide) = self.guide_move(path) {
                if let Some(idx) = children.iter().position(|&(_, mv)| same_move(guide, mv)) {
                    let entry = children.remove(idx);
                    children.insert(0, entry);
                } else if self.guide_admit
                    && let Some(&mv) = moves.iter().find(|&&mv| same_move(guide, mv))
                {
                    children.insert(0, (0, mv));
                }
            }
        } else {
            for &mv in moves {
                let score = if pos.turn == SHITATE {
                    // Exact disproof explores every attacker move,
                    // so ordering only needs to be cheap: capture,
                    // promotion, drop, and king distance. The full
                    // attacker score cost more than it saved.
                    let mut score = 0;
                    // Guide move for this shitate ply first.
                    if self.guide_move(path).is_some_and(|g| same_move(g, mv)) {
                        score += 100_000;
                    }
                    if best.is_some_and(|b| same_move(b, mv)) {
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
#[cfg(test)]
mod tests {
    use crate::{MateSolver, apply, handicap, legal_moves, position_hash};

    // Guide under a candidate limit is ordering only: the
    // candidate set is unchanged (class-bound soundness) and
    // a guide inside the set is tried first.
    #[test]
    fn guide_orders_inside_candidate_set() {
        let start = handicap("10").unwrap();
        let reply = legal_moves(&start)
            .into_iter()
            .find(|mv| mv.to_usi() == "5a5b")
            .unwrap();
        let pos = apply(&start, reply);
        let moves = legal_moves(&pos);
        let path = [(0, 0), (1, 1)];
        let order = |solver: &MateSolver| {
            let mut children = Vec::new();
            solver.order_children(
                &pos,
                position_hash(&pos),
                pos.king_squares(),
                32,
                &path,
                &moves,
                &mut children,
                None,
            );
            children.into_iter().map(|(_, mv)| mv).collect::<Vec<_>>()
        };
        let mut solver = MateSolver::new();
        solver.candidate_limit = 4;
        let plain = order(&solver);
        assert_eq!(plain.len(), 4);
        // Guide on the last-ranked candidate: set must not
        // change, order must put the guide first.
        solver.guide_moves = vec![*plain.last().unwrap()];
        let guided = order(&solver);
        assert_eq!(guided[0], *plain.last().unwrap());
        let mut a: Vec<u32> = plain.iter().map(|mv| mv.packed()).collect();
        let mut b: Vec<u32> = guided.iter().map(|mv| mv.packed()).collect();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b);
        // Guide outside the set is not admitted by default,
        // and is admitted first (set grows by exactly the
        // guide) only under guide_admit.
        let outside = moves.iter().find(|mv| !plain.contains(mv)).unwrap();
        solver.guide_moves = vec![*outside];
        assert_eq!(order(&solver), plain);
        solver.guide_admit = true;
        let admitted = order(&solver);
        assert_eq!(admitted.len(), plain.len() + 1);
        assert_eq!(admitted[0], *outside);
        assert_eq!(&admitted[1..], &plain[..]);
        // An illegal guide admits nothing.
        solver.guide_moves = vec![crate::Move::from_usi("1a1b").unwrap()];
        assert_eq!(order(&solver), plain);
    }
}
