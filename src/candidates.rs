use crate::*;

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
    // Candidate sente moves, best first, hard class filters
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
        king: Option<usize>,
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
                king.map(mirror_square),
                &flipped_moves,
                children,
            );
            for entry in children.iter_mut() {
                entry.1 = mirror_move(entry.1);
            }
            return;
        }
        self.rank_candidates_canonical(pos, king, moves, children);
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
        king: Option<usize>,
        moves: &[Move],
        children: &mut Vec<(i32, Move)>,
    ) {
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
        for entry in children.iter_mut() {
            let next = apply(pos, entry.1);
            let replies = legal_moves(&next);
            entry.0 = if replies.is_empty() {
                1_000_000
            } else {
                let worst = replies
                    .iter()
                    .map(|&reply| evaluate(&apply(&next, reply)))
                    .min()
                    .unwrap_or(0);
                worst + evaluate(&next) / 2 + entry.0 / 10
            };
        }
        children.sort_unstable_by_key(|c| (-c.0, c.1.packed()));
        children.truncate(self.candidate_limit);
    }
}
