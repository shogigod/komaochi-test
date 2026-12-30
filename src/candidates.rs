//! Candidate restriction and strategy classes.

use crate::{
    BISHOP, GOLD, KING, KNIGHT, LANCE, MateSolver, Move, PAWN, PosHash, Position, ROOK, SHITATE,
    SILVER, UWATE, allows_defender_capture, apply, attacker_score, evaluate_with_uwate_king,
    file_of, in_check, king_capture_base, king_confinement, legal_moves_into, material_base,
    on_board, piece_attacks, rank_of, sq,
};

// Left-right mirror of a square, move, and position. The
// transposition key is mirror-canonical, so the candidate
// set must be too: a class bound stored for a position is
// read back for its mirror, and the bound is sound only if
// both orientations search mirror-image candidate sets.
fn mirror_square(s: usize) -> usize {
    sq(8 - file_of(s), rank_of(s))
}
fn mirror_move(mv: Move) -> Move {
    Move::new(
        mv.from().map(mirror_square),
        mirror_square(mv.to()),
        mv.kind(),
        mv.promote(),
    )
}
fn mirror_position(pos: &Position) -> Position {
    let mut flipped = *pos;
    for s in 0..81 {
        flipped.board[mirror_square(s)] = pos.board[s];
    }
    flipped
}

impl MateSolver {
    // Candidate shitate moves, best first, hard class filters
    // applied before truncation. The set is a deterministic
    // function of the position alone: selection runs in the
    // mirror-canonical orientation (the one whose hash is
    // the transposition key), scores are mirror-invariant,
    // ties break by packed move in a total order, and no
    // path input enters. That is what licenses storing a
    // candidate failure as a class-relative bound.
    pub(crate) fn rank_candidates(
        &self,
        pos: &Position,
        hash: PosHash,
        kings: [Option<usize>; 2],
        moves: &[Move],
        children: &mut Vec<(i32, Move)>,
    ) {
        if hash.mirror < hash.normal {
            // Non-canonical orientation: rank the mirror
            // image and mirror the chosen moves back.
            let flipped = mirror_position(pos);
            let flipped_moves: Vec<Move> = moves.iter().map(|&mv| mirror_move(mv)).collect();
            self.rank_candidates_canonical(
                &flipped,
                kings.map(|k| k.map(mirror_square)),
                &flipped_moves,
                children,
            );
            for entry in children.iter_mut() {
                entry.1 = mirror_move(entry.1);
            }
            return;
        }
        self.rank_candidates_canonical(pos, kings, moves, children);
    }

    // Two-stage ranking in canonical orientation. Stage one
    // is the cheap attacker score (check, capture,
    // promotion, king distance); only its leading pool
    // earns the two-ply greedy confinement score, the
    // rollout policy that finds 18-ply mate lines: the
    // worst king reply dominates. Scoring every legal move
    // two plies deep cost ~70us per node and starved the
    // proof search of nodes.
    fn rank_candidates_canonical(
        &self,
        pos: &Position,
        kings: [Option<usize>; 2],
        moves: &[Move],
        children: &mut Vec<(i32, Move)>,
    ) {
        let king = kings[UWATE as usize];
        for &mv in moves {
            if self.restrict_attacker && !attacker_relevant(pos, mv, king) {
                continue;
            }
            let next = apply(pos, mv);
            if self.no_defender_capture && allows_defender_capture(&next) {
                continue;
            }
            children.push((attacker_score(pos, mv, &next, king), mv));
        }
        children.sort_unstable_by_key(|c| (-c.0, c.1.packed()));
        children.truncate(self.candidate_limit.saturating_mul(3).max(24));
        // Stage two reuses two reply buffers across the pool
        // and threads king squares into move generation and
        // evaluation, instead of allocating two Vecs and
        // rescanning for both kings per pool entry and per
        // reply. Scores are unchanged; only the plumbing is.
        let mut replies: Vec<Move> = Vec::new();
        let mut scratch: Vec<Move> = Vec::new();
        for entry in children.iter_mut() {
            let next = apply(pos, entry.1);
            let mut next_kings = kings;
            if entry.1.kind() == KING {
                next_kings[SHITATE as usize] = Some(entry.1.to());
            }
            legal_moves_into(&next, &mut replies, &mut scratch, next_kings);
            // Material base once per pool entry: king replies
            // share it except for a captured piece, so only
            // the king-dependent part is scored per reply.
            // Non-king replies (drops, other pieces) take the
            // whole-board evaluation. Scores are unchanged.
            let base = material_base(&next);
            entry.0 = if replies.is_empty() {
                1_000_000
            } else {
                let worst = replies
                    .iter()
                    .map(|&reply| {
                        let child = apply(&next, reply);
                        if reply.kind() == KING {
                            let captured = next.board[reply.to()];
                            let child_base = if captured != 0 {
                                king_capture_base(base, captured, reply.to())
                            } else {
                                base
                            };
                            child_base + king_confinement(&child, Some(reply.to()))
                        } else {
                            evaluate_with_uwate_king(&child, king)
                        }
                    })
                    .min()
                    .unwrap_or(0);
                worst + (base + king_confinement(&next, king)) / 2 + entry.0 / 10
            };
        }
        children.sort_unstable_by_key(|c| (-c.0, c.1.packed()));
        children.truncate(self.candidate_limit);
    }
}

// Brinkmate attacker relevance: check, attack on the king
// 15-neighbourhood (5x3 around the king), major-piece
// promotion or approach, capture near the king.
pub(crate) fn attacker_relevant(pos: &Position, mv: Move, king: Option<usize>) -> bool {
    let Some(k) = king else { return true };
    let next = apply(pos, mv);
    if in_check(&next, UWATE) {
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
