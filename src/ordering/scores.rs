//! Ordering scores and the no-capture class test.

use crate::{
    KING, Move, Position, SHITATE, UWATE, cell_kind, cell_owner, file_of, is_attacked, on_board,
    piece_attacks, rank_of, sq,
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
// Per-node defender-score constants at the king's current
// square: nearest/second-nearest shitate distance (so a
// capture excluding the nearest piece still resolves) and
// mobility. Non-king defender moves (pawn pushes/drops in
// the hand-pawn subtree) all share these; recomputing the
// shitate-squares loop per move was pure repetition.
pub(crate) struct DefenderBase {
    nearest: i32,
    nearest_sq: usize,
    second: i32,
    mobility: i32,
}
pub(crate) fn defender_base(
    shitate_squares: &[(usize, i32, i32)],
    king: Option<usize>,
) -> Option<DefenderBase> {
    let k = king?;
    let (kf, kr) = (file_of(k), rank_of(k));
    let (mut nearest, mut nearest_sq, mut second) = (18, usize::MAX, 18);
    for &(s, sf, sr) in shitate_squares {
        let dist = (sf - kf).abs() + (sr - kr).abs();
        if dist < nearest {
            second = nearest;
            nearest = dist;
            nearest_sq = s;
        } else if dist < second {
            second = dist;
        }
    }
    let mut mobility = 0;
    for df in -1..=1 {
        for dr in -1..=1 {
            if (df, dr) != (0, 0) && on_board(kf + df, kr + dr) {
                mobility += 5;
            }
        }
    }
    Some(DefenderBase {
        nearest,
        nearest_sq,
        second,
        mobility,
    })
}
// defender_score with the per-node base for non-king moves;
// identical values, king moves fall through to the full form.
pub(crate) fn defender_score_cached(
    pos: &Position,
    mv: Move,
    shitate_squares: &[(usize, i32, i32)],
    king: Option<usize>,
    base: Option<&DefenderBase>,
) -> i32 {
    let Some(base) = base.filter(|_| mv.kind() != KING) else {
        return defender_score(pos, mv, shitate_squares, king);
    };
    let mut score = 0;
    if pos.board[mv.to()] != 0 {
        score += 500 + cell_kind(pos.board[mv.to()]) as i32 * 20;
    }
    let nearest = if mv.to() == base.nearest_sq {
        base.second
    } else {
        base.nearest
    };
    score + nearest * 20 + base.mobility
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
