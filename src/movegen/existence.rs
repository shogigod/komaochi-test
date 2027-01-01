//! Early-exit move existence tests.

use super::{legal_moves_depth_into, pawn_drop_checks, pseudo_moves_into};
use crate::{
    KING, Move, PAWN, Position, apply, cell_kind, cell_owner, file_of, in_check_at,
    is_attacked_after_move, is_attacked_override, on_board, rank_of, sq,
};

// Does the king on `king` have a legal move? Early-exit
// existence test: depth-0 uwate nodes only need to know
// whether any legal move exists, and a king escape answers
// that without generating every move. A king move is legal
// iff the destination holds no own piece and no opposing
// king, and is not attacked after the move.
pub(crate) fn has_king_escape(pos: &Position, king: usize) -> bool {
    let owner = pos.turn;
    let (kf, kr) = (file_of(king), rank_of(king));
    for df in -1..=1 {
        for dr in -1..=1 {
            if df == 0 && dr == 0 {
                continue;
            }
            let (f, r) = (kf + df, kr + dr);
            if !on_board(f, r) {
                continue;
            }
            let to = sq(f, r);
            let dest = pos.board[to];
            if dest != 0 && (cell_owner(dest) == owner || cell_kind(dest) == KING) {
                continue;
            }
            if !is_attacked_override(pos, to, 1 - owner, Some((king, to))) {
                return true;
            }
        }
    }
    false
}

// Is one pseudo-legal move fully legal (king safety and
// uchifuzume)? Early-exit existence tests share this with
// legal_moves_depth_into's filter logic.
pub(crate) fn is_legal_move(pos: &Position, mv: Move, kings: [Option<usize>; 2]) -> bool {
    let king = kings[pos.turn as usize];
    let checked = king.is_some_and(|k| in_check_at(pos, pos.turn, k));
    let needs_check = checked
        || match (mv.from(), king) {
            (Some(from), Some(k)) => {
                from == k
                    || file_of(from) == file_of(k)
                    || rank_of(from) == rank_of(k)
                    || (file_of(from) - file_of(k)).abs() == (rank_of(from) - rank_of(k)).abs()
            }
            _ => false,
        };
    let pawn_drop = mv.from().is_none() && mv.kind() == PAWN && pawn_drop_checks(pos, mv, kings);
    if needs_check {
        // Board override, no apply() copy (A5p).
        let k = if mv.kind() == KING {
            mv.to()
        } else {
            king.unwrap()
        };
        if is_attacked_after_move(pos, k, 1 - pos.turn, mv) {
            return false;
        }
    }
    if !pawn_drop {
        return true;
    }
    let next = apply(pos, mv);
    if pawn_drop
        && kings[next.turn as usize]
            .is_some_and(|k| in_check_at(&next, next.turn, k) && !has_king_escape(&next, k))
    {
        let mut reply = Vec::new();
        let mut reply_scratch = Vec::new();
        legal_moves_depth_into(&next, 1, &mut reply, &mut reply_scratch, kings);
        if reply.is_empty() {
            return false;
        }
    }
    true
}

// Any legal non-king move for the side to move? Early exit on
// the first one; mate_in_1 needs only existence, and full
// legal_moves generation allocated two Vecs per survivor.
pub(crate) fn has_any_non_king_move(pos: &Position) -> bool {
    let kings = pos.king_squares();
    let mut pseudo = Vec::new();
    pseudo_moves_into(pos, &mut pseudo);
    pseudo
        .iter()
        .any(|&mv| mv.kind() != KING && is_legal_move(pos, mv, kings))
}

// Any legal capture by `owner` (to move in `pos`)? Drops never
// capture, so only board moves are tested, with early exit.
pub(crate) fn has_capture_by(pos: &Position, owner: u8) -> bool {
    debug_assert_eq!(pos.turn, owner);
    let kings = pos.king_squares();
    let mut pseudo = Vec::new();
    pseudo_moves_into(pos, &mut pseudo);
    pseudo
        .iter()
        .any(|&mv| mv.from().is_some() && pos.board[mv.to()] != 0 && is_legal_move(pos, mv, kings))
}

// Any legal move for the side to move? King escape first:
// most positions answer there without generating every move,
// which is all cooperative enumeration needs after a guide
// move (mate or stalemate versus play continues).
pub(crate) fn has_any_legal_move(pos: &Position) -> bool {
    let kings = pos.king_squares();
    if kings[pos.turn as usize].is_some_and(|k| has_king_escape(pos, k)) {
        return true;
    }
    let mut pseudo = Vec::new();
    pseudo_moves_into(pos, &mut pseudo);
    pseudo
        .iter()
        .any(|&mv| mv.kind() != KING && is_legal_move(pos, mv, kings))
}
