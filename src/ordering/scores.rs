//! Ordering scores and the no-capture class test.

use crate::{
    KING, Move, Position, SHITATE, UWATE, cell_kind, cell_owner, file_of, is_attacked,
    is_attacked_after_move, on_board, piece_attacks, piece_attacks_after_move, rank_of, sq,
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
        if gives_check(mv, next, k) {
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
// Moved-piece plus discovered check on the uwate king
// (not in check before a legal shitate move).
pub(crate) fn gives_check(mv: Move, next: &Position, k: usize) -> bool {
    let discovered = mv.from().is_some_and(|from| {
        file_of(from) == file_of(k)
            || rank_of(from) == rank_of(k)
            || (file_of(from) - file_of(k)).abs() == (rank_of(from) - rank_of(k)).abs()
    });
    piece_attacks(next, mv.to(), k) || (discovered && is_attacked(next, k, SHITATE))
}
// gives_check without apply(): override attack tests on
// the pre-move board (A5o). Equivalence with the apply
// form is unit-tested over random playouts.
pub(crate) fn gives_check_pos(pos: &Position, mv: Move, k: usize) -> bool {
    let discovered = mv.from().is_some_and(|from| {
        file_of(from) == file_of(k)
            || rank_of(from) == rank_of(k)
            || (file_of(from) - file_of(k)).abs() == (rank_of(from) - rank_of(k)).abs()
    });
    piece_attacks_after_move(pos, mv.to(), k, mv)
        || (discovered && is_attacked_after_move(pos, k, SHITATE, mv))
}
// Exact-ordering attacker bonus: capture, promotion,
// drop, king distance, optional check term (A5m).
pub(crate) fn exact_attacker_score(
    pos: &Position,
    mv: Move,
    king: Option<usize>,
    weights: [i32; 4],
    check_weight: i32,
) -> i32 {
    let mut score = 0;
    if pos.board[mv.to()] != 0 {
        score += weights[0];
    }
    if mv.promote() {
        score += weights[1];
    }
    if mv.from().is_none() {
        score += weights[2];
    }
    if let Some(k) = king {
        let dist = (file_of(mv.to()) - file_of(k)).abs() + (rank_of(mv.to()) - rank_of(k)).abs();
        score += (12 - dist) * weights[3];
        if check_weight != 0 && gives_check_pos(pos, mv, k) {
            score += check_weight;
        }
    }
    score
}
// Nearest shitate-piece Manhattan distance from a square
// (18 = none), by expanding rings: in the hand-pawn
// subtree the king sits next to the shitate army, so the
// first ring or two settles it, where building the full
// shitate-squares list scanned all 81 cells per uwate
// node and each king move then looped over ~20 squares.
// The excluded square is the move destination, whose
// captured piece must not count. Identical values to the
// list form (test oracle).
fn nearest_shitate(pos: &Position, center: usize, exclude: usize) -> i32 {
    let (kf, kr) = (file_of(center), rank_of(center));
    for d in 1..=16i32 {
        for df in -d..=d {
            let rest = d - df.abs();
            for (i, dr) in [rest, -rest].into_iter().enumerate() {
                if rest == 0 && i == 1 {
                    continue;
                }
                let (f, r) = (kf + df, kr + dr);
                if on_board(f, r) {
                    let s = sq(f, r);
                    let c = pos.board[s];
                    if s != exclude && c != 0 && cell_owner(c) == SHITATE {
                        return d;
                    }
                }
            }
        }
    }
    18
}
// On-board neighbour count of a square (the mobility
// term before its weight), by edge position instead of
// a 3x3 loop.
fn mobility(center: usize) -> i32 {
    let (f, r) = (file_of(center), rank_of(center));
    let files = 3 - i32::from(f == 0 || f == 8);
    let ranks = 3 - i32::from(r == 0 || r == 8);
    files * ranks - 1
}
// Per-node defender-score constants at the king's current
// square: nearest/second-nearest shitate distance (so a
// capture excluding the nearest piece still resolves) and
// mobility. Non-king defender moves (pawn pushes/drops in
// the hand-pawn subtree) all share these. Ring scan
// collecting the first two shitate pieces by distance.
pub(crate) struct DefenderBase {
    nearest: i32,
    nearest_sq: usize,
    second: i32,
    mobility: i32,
}
pub(crate) fn defender_base(pos: &Position, king: Option<usize>) -> Option<DefenderBase> {
    let k = king?;
    let (kf, kr) = (file_of(k), rank_of(k));
    let (mut nearest, mut nearest_sq, mut second) = (18, usize::MAX, 18);
    for d in 1..=16i32 {
        for df in -d..=d {
            let rest = d - df.abs();
            for (i, dr) in [rest, -rest].into_iter().enumerate() {
                if rest == 0 && i == 1 {
                    continue;
                }
                let (f, r) = (kf + df, kr + dr);
                if on_board(f, r) {
                    let s = sq(f, r);
                    let c = pos.board[s];
                    if c != 0 && cell_owner(c) == SHITATE {
                        if nearest == 18 {
                            nearest = d;
                            nearest_sq = s;
                        } else {
                            second = d;
                            return Some(DefenderBase {
                                nearest,
                                nearest_sq,
                                second,
                                mobility: mobility(k),
                            });
                        }
                    }
                }
            }
        }
    }
    Some(DefenderBase {
        nearest,
        nearest_sq,
        second,
        mobility: mobility(k),
    })
}
// defender_score with the per-node base for non-king moves;
// identical values, king moves fall through to the full form.
pub(crate) fn defender_score_cached(
    pos: &Position,
    mv: Move,
    king: Option<usize>,
    base: Option<&DefenderBase>,
    weights: [i32; 4],
) -> i32 {
    let Some(base) = base.filter(|_| mv.kind() != KING) else {
        return defender_score_weighted(pos, mv, king, weights);
    };
    let mut score = 0;
    if pos.board[mv.to()] != 0 {
        score += weights[0] + cell_kind(pos.board[mv.to()]) as i32 * weights[1];
    }
    let nearest = if mv.to() == base.nearest_sq {
        base.second
    } else {
        base.nearest
    };
    score + nearest * weights[2] + base.mobility * weights[3]
}
// History bonus: weight * floor(log2(count)) for count
// >= 1, else 0. Saturating, so a very popular settling
// move cannot flatten guide/best/anchor bonuses.
pub(crate) fn history_slot(mv: Move, kind_key: bool) -> usize {
    if kind_key {
        mv.kind() as usize * 2 + usize::from(mv.promote())
    } else {
        0
    }
}
pub(crate) fn history_bonus(
    history: &[[[u32; 81]; 82]; 18],
    mv: Move,
    weight: i32,
    kind_key: bool,
) -> i32 {
    if weight == 0 {
        return 0;
    }
    let count = history[history_slot(mv, kind_key)][mv.from().unwrap_or(81)][mv.to()];
    weight * (31 - count.leading_zeros() as i32).max(0)
}
// Killer bonus: full for the latest settling move at
// this remaining depth, half for the previous one.
pub(crate) fn killer_bonus(k: &[[Option<Move>; 2]; 64],
    depth: u32, mv: Move, weight: i32) -> i32 {
    let k = &k[(depth as usize).min(63)];
    if k[0] == Some(mv) { weight }
    else if k[1] == Some(mv) { weight / 2 } else { 0 }
}
// Defender ordering score: captures, distance from shitate pieces,
// and king mobility first, so an escape is found early.
pub(crate) fn defender_score(pos: &Position, mv: Move, king: Option<usize>) -> i32 {
    defender_score_weighted(pos, mv, king, [500, 20, 20, 5])
}
pub(crate) fn defender_score_weighted(
    pos: &Position,
    mv: Move,
    king: Option<usize>,
    weights: [i32; 4],
) -> i32 {
    let mut score = 0;
    if pos.board[mv.to()] != 0 {
        score += weights[0] + cell_kind(pos.board[mv.to()]) as i32 * weights[1];
    }
    if let Some(k0) = king {
        let k = if mv.kind() == KING { mv.to() } else { k0 };
        score += nearest_shitate(pos, k, mv.to()) * weights[2] + mobility(k) * weights[3];
    }
    score
}
