use crate::*;
// Brinkmate attacker relevance: check, attack on the king
// 15-neighbourhood (5x3 around the king), major-piece
// promotion or approach, capture near the king.
pub(crate) fn attacker_relevant(pos: &Position, mv: Move, king: Option<usize>) -> bool {
    let Some(k) = king else { return true };
    let next = apply(pos, mv);
    if in_check(&next, GOTE) {
        return true;
    }
    let (kf, kr) = (file_of(k), rank_of(k));
    let near = |s: usize| (file_of(s) - kf).abs() <= 2 && (rank_of(s) - kr).abs() <= 1;
    if near(mv.to()) && pos.board[mv.to()] != 0 {
        return true;
    }
    if (mv.kind() == BISHOP || mv.kind() == ROOK) && (mv.promote() || near(mv.to())) {
        return true;
    }
    // Approach moves for the opening phase: pawn or lance
    // advance near the king file, major-piece development,
    // silver/gold advance into the king half. Brinkmate
    // restriction alone admits no first move here.
    let advance = mv
        .from()
        .is_some_and(|from| rank_of(mv.to()) < rank_of(from));
    if advance && matches!(mv.kind(), PAWN | LANCE) {
        return true;
    }
    if matches!(mv.kind(), BISHOP | ROOK) && rank_of(mv.to()) <= 5 {
        return true;
    }
    if advance && matches!(mv.kind(), SILVER | GOLD | KNIGHT) && rank_of(mv.to()) <= 6 {
        return true;
    }
    if mv.from().is_none() && near(mv.to()) {
        return true;
    }
    // Attack on any square of the 15-neighbourhood.
    for df in -2..=2 {
        for dr in -1..=1 {
            let (f, r) = (kf + df, kr + dr);
            if on_board(f, r) && piece_attacks(&next, mv.to(), sq(f, r)) {
                return true;
            }
        }
    }
    false
}
// No-capture strategy class: after this sente move the
// defender has no legal capture at all, so the defender hand
// stays empty and every defender reply is a king move (in the
// 19-piece handicap). A hard filter applied before candidate
// extraction; a proof inside the class is a complete upper
// bound, a failure inside it proves nothing outside it.
pub fn allows_defender_capture(next: &Position) -> bool {
    debug_assert_eq!(next.turn, GOTE);
    // Fast path, allocation-free: defender is a bare king.
    // A capture exists iff a sente piece sits next to the king
    // on a square sente does not defend (king may not move
    // into check). Drops never capture, and the defender hand
    // is empty inside the class, so no other capture exists.
    let mut king = None;
    let mut bare = true;
    for (sq_idx, &c) in next.board.iter().enumerate() {
        if c != 0 && cell_owner(c) == GOTE {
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
                if c != 0 && cell_owner(c) == SENTE && !is_attacked(next, target, SENTE) {
                    return true;
                }
            }
        }
        return false;
    }
    legal_moves(next).iter().any(|mv| next.board[mv.to()] != 0)
}

// Attacker ordering score: checks, captures, promotions, and
// moves landing near the gote king first. Check detection is
// moved-piece plus discovered attack through the vacated square;
// the gote king is not in check before a legal sente move.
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
        if piece_attacks(next, mv.to(), k) || (discovered && is_attacked(next, k, SENTE)) {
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

// Defender ordering score: captures, distance from sente pieces,
// and king mobility first, so an escape is found early.
pub(crate) fn defender_score(
    pos: &Position,
    mv: Move,
    sente_squares: &[(usize, i32, i32)],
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
        for &(s, sf, sr) in sente_squares {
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
    ) {
        // Children with ordering scores, best first for the mover.
        let king = kings[GOTE as usize];
        // King and sente coordinates once per node; scoring
        // loops over moves and sente pieces would otherwise
        // repeat the same table lookups.
        let king_coords = king.map(|k| (file_of(k), rank_of(k)));
        let mut sente_squares = [(0usize, 0i32, 0i32); 81];
        let mut n_sente = 0;
        if pos.turn == GOTE {
            for (sq_idx, &c) in pos.board.iter().enumerate() {
                if c != 0 && cell_owner(c) == SENTE {
                    sente_squares[n_sente] = (sq_idx, file_of(sq_idx), rank_of(sq_idx));
                    n_sente += 1;
                }
            }
        }
        children.clear();
        if depth == 1
            && pos.turn == SENTE
            && self.candidate_limit == 0
            && !self.restrict_attacker
            && !self.no_defender_capture
        {
            // Depth-1 children are leaves: order cannot change
            // the result or the node count, so skip scoring.
            children.extend(moves.iter().map(|&mv| (0, mv)));
        } else if pos.turn == SENTE && self.candidate_limit > 0 {
            self.rank_candidates(pos, hash, kings, moves, children);
        } else {
            for &mv in moves {
                let score = if pos.turn == SENTE {
                    // Exact disproof explores every attacker move,
                    // so ordering only needs to be cheap: capture,
                    // promotion, drop, and king distance. The full
                    // attacker score cost more than it saved.
                    let mut score = 0;
                    // Guide move for this sente ply first.
                    // Path includes this node: sente move k sits
                    // at path 2k (gote root) or 2k-1 (sente
                    // root). Ordering only; subtree re-searches
                    // reset the path, so the guide may misalign
                    // there: still sound.
                    let guide = if self.root_turn == SENTE {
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
                    // of sente move order, so transpositions
                    // of commutative sente sequences merge.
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
                        // Anchor score dominates; skip the
                        // defender_score scan entirely.
                        Some(&(_, _, bonus)) => bonus,
                        None => defender_score(pos, mv, &sente_squares[..n_sente], king),
                    }
                };
                children.push((score, mv));
            }
            if pos.turn == SENTE && self.restrict_attacker {
                children.retain(|&(_, mv)| attacker_relevant(pos, mv, king));
            }
            if pos.turn == SENTE && self.no_defender_capture {
                children.retain(|&(_, mv)| !allows_defender_capture(&apply(pos, mv)));
            }
            children.sort_unstable_by_key(|c| -c.0);
        }
    }
}
