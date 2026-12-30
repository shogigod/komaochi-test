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
