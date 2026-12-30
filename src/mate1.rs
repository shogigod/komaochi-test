//! Analytic mate-in-one by escape-square coverage.

use crate::{
    KING, Move, Position, SHITATE, UWATE, apply, cell_kind, cell_owner, cell_promoted, file_of,
    has_king_escape, is_attacked, legal_moves, on_board, piece_attacks, rank_of, slides, sq, steps,
};

// Exact mate-in-1 test without recursing into depth-0
// children (78% of depth-12 nodes were those leaves).
// U = the uwate king's currently legal escape squares. A
// shitate move mates only if every u in U stops being an
// escape: u is not attacked now, so new coverage comes only
// from the moved piece, a discovered sliding attack through
// the vacated square, or landing on u defended (landing
// undefended lets the king capture; the landing piece's
// defence must survive the move, including when its sole
// defender was the moving piece's origin square). Moves
// failing coverage are rejected without a child node;
// survivors get the full legal-reply test, which also
// covers stalemate (no legal move loses, check or not),
// defender drops/other pieces, and squares that were
// defended only by the vacated piece.
pub(crate) fn mate_in_1(
    pos: &Position,
    king: usize,
    moves: &[Move],
    stats: &mut (u64, u64),
) -> bool {
    stats.0 += 1;
    let (kf, kr) = (file_of(king), rank_of(king));
    let mut escapes = [0usize; 8];
    let mut n_escapes = 0;
    for df in -1..=1 {
        for dr in -1..=1 {
            if (df, dr) == (0, 0) || !on_board(kf + df, kr + dr) {
                continue;
            }
            let u = sq(kf + df, kr + dr);
            let dest = pos.board[u];
            if dest != 0 && (cell_owner(dest) == UWATE || cell_kind(dest) == KING) {
                continue;
            }
            if !is_attacked(pos, u, SHITATE) {
                escapes[n_escapes] = u;
                n_escapes += 1;
            }
        }
    }
    'moves: for &mv in moves {
        // Geometric prefilter (over-approximate, no apply):
        // every escape must be landable-on, attackable from
        // the landing square by this piece kind, or aligned
        // with the vacated square for a discovered attack.
        let promoted = mv.promote() || mv.from().is_some_and(|f| cell_promoted(pos.board[f]));
        for &u in &escapes[..n_escapes] {
            if u == mv.to() || can_attack(mv.kind(), promoted, mv.to(), u) {
                continue;
            }
            if mv.from().is_some_and(|from| {
                file_of(from) == file_of(u)
                    || rank_of(from) == rank_of(u)
                    || (file_of(from) - file_of(u)).abs() == (rank_of(from) - rank_of(u)).abs()
            }) {
                continue;
            }
            continue 'moves;
        }
        stats.1 += 1;
        let next = apply(pos, mv);
        for &u in &escapes[..n_escapes] {
            if u == mv.to() {
                // King captures the landing piece unless defended.
                if !is_attacked(&next, u, SHITATE) {
                    continue 'moves;
                }
            } else if piece_attacks(&next, mv.to(), u) {
                // Covered by the moved piece.
            } else if mv.from().is_some_and(|from| {
                file_of(from) == file_of(u)
                    || rank_of(from) == rank_of(u)
                    || (file_of(from) - file_of(u)).abs() == (rank_of(from) - rank_of(u)).abs()
            }) && is_attacked(&next, u, SHITATE)
            {
                // Covered by a discovered attack.
            } else {
                continue 'moves;
            }
        }
        // Cheap verify first: king escape early-exits. Full
        // reply generation only when the king is trapped but
        // other defender pieces or drops might still move.
        if !has_king_escape(&next, king) && (bare_defender(&next) || legal_moves(&next).is_empty())
        {
            return true;
        }
    }
    false
}

// Uwate has only the king and an empty hand: no non-king reply.
fn bare_defender(pos: &Position) -> bool {
    pos.hands[UWATE as usize].iter().all(|&n| n == 0)
        && pos
            .board
            .iter()
            .all(|&c| c == 0 || cell_owner(c) != UWATE || cell_kind(c) == KING)
}

// Could a shitate piece of this kind on `from` attack `to`,
// ignoring blockers? Over-approximation for prefiltering.
fn can_attack(kind: u8, promoted: bool, from: usize, to: usize) -> bool {
    let df = file_of(to) - file_of(from);
    let dr = rank_of(to) - rank_of(from);
    if steps(kind, promoted).contains(&(df, dr)) {
        return true;
    }
    slides(kind, promoted).iter().any(|&(sf, sr)| {
        df.signum() == sf && dr.signum() == sr && (sf == 0 || sr == 0 || df.abs() == dr.abs())
    })
}
