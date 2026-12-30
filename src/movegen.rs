//! Legal move generation.

use crate::{
    KING, Move, PAWN, Position, ROOK, SHITATE, apply, cell_kind, cell_owner, cell_promoted,
    file_of, in_check_at, in_zone, is_attacked_override, is_dead, on_board, promotable, rank_of,
    slides, sq,
    steps,
};
pub(crate) fn pseudo_moves_into(pos: &Position, moves: &mut Vec<Move>) {
    let owner = pos.turn;
    let dir = if owner == SHITATE { 1 } else { -1 };
    moves.clear();
    // Empty squares and nifu files, collected in the board
    // scan so drop generation iterates empties per kind
    // instead of all 81 squares per kind.
    let mut empties = [0usize; 81];
    let mut n_empties = 0;
    let mut pawn_files = [false; 9];
    let pawn_in_hand = pos.hands[owner as usize][(PAWN - 1) as usize] > 0;
    for (s, &c) in pos.board.iter().enumerate() {
        if c == 0 {
            empties[n_empties] = s;
            n_empties += 1;
            continue;
        }
        if pawn_in_hand && cell_kind(c) == PAWN && !cell_promoted(c) && cell_owner(c) == owner {
            pawn_files[file_of(s) as usize] = true;
        }
        if cell_owner(c) != owner {
            continue;
        }
        let (kind, promoted) = (cell_kind(c), cell_promoted(c));
        // Stack target buffer; a piece has at most 32 targets.
        let mut targets = [0usize; 32];
        let mut n_targets = 0;
        for &(df, dr) in steps(kind, promoted) {
            let (f, r) = (file_of(s) + df, rank_of(s) + dr * dir);
            if on_board(f, r) {
                targets[n_targets] = sq(f, r);
                n_targets += 1;
            }
        }
        for &(df, dr) in slides(kind, promoted) {
            let (mut f, mut r) = (file_of(s), rank_of(s));
            loop {
                f += df;
                r += dr * dir;
                if !on_board(f, r) {
                    break;
                }
                targets[n_targets] = sq(f, r);
                n_targets += 1;
                if pos.board[sq(f, r)] != 0 {
                    break;
                }
            }
        }
        for &to in &targets[..n_targets] {
            let dest = pos.board[to];
            if dest != 0 && cell_owner(dest) == owner {
                continue;
            }
            if dest != 0 && cell_kind(dest) == KING {
                continue;
            }
            let can_promote =
                !promoted && promotable(kind) && (in_zone(owner, s) || in_zone(owner, to));
            if can_promote {
                moves.push(Move::new(Some(s), to, kind, true));
                if !is_dead(kind, owner, to) {
                    moves.push(Move::new(Some(s), to, kind, false));
                }
            } else if promoted || !is_dead(kind, owner, to) {
                moves.push(Move::new(Some(s), to, kind, false));
            }
        }
    }
    // Drops, over the empty squares collected above.
    for kind in PAWN..=ROOK {
        if pos.hands[owner as usize][(kind - 1) as usize] == 0 {
            continue;
        }
        for &to in &empties[..n_empties] {
            if is_dead(kind, owner, to) {
                continue;
            }
            if kind == PAWN && pawn_files[file_of(to) as usize] {
                continue;
            }
            moves.push(Move::new(None, to, kind, false));
        }
    }
}

// Full legal moves, including king safety and uchifuzume.
pub fn legal_moves(pos: &Position) -> Vec<Move> {
    let mut out = Vec::new();
    let mut scratch = Vec::new();
    legal_moves_into(pos, &mut out, &mut scratch, pos.king_squares());
    out
}

// Legal moves into reusable buffers (search hot path).
pub(crate) fn legal_moves_into(
    pos: &Position,
    out: &mut Vec<Move>,
    scratch: &mut Vec<Move>,
    kings: [Option<usize>; 2],
) {
    legal_moves_depth_into(pos, 0, out, scratch, kings)
}

pub(crate) fn legal_moves_depth_into(
    pos: &Position,
    depth: u32,
    out: &mut Vec<Move>,
    scratch: &mut Vec<Move>,
    kings: [Option<usize>; 2],
) {
    // King safety needs a full check only when in check, moving
    // the king, or moving a piece aligned with the king (the only
    // pieces that can be shielding it from a sliding attacker).
    let king = kings[pos.turn as usize];
    let checked = king.is_some_and(|k| in_check_at(pos, pos.turn, k));
    // King coordinates once, not per pseudo-legal move.
    let king_coords = king.map(|k| (file_of(k), rank_of(k)));
    pseudo_moves_into(pos, scratch);
    out.clear();
    for &mv in scratch.iter() {
        let needs_check = checked
            || match (mv.from(), king, king_coords) {
                (Some(from), Some(k), Some((kf, kr))) => {
                    from == k
                        || file_of(from) == kf
                        || rank_of(from) == kr
                        || (file_of(from) - kf).abs() == (rank_of(from) - kr).abs()
                }
                _ => false,
            };
        // depth < 1 is exact: a reply to a pawn-drop check
        // cannot itself be a pawn drop (the checking pawn's
        // square is occupied and adjacent, so no drop captures
        // or interposes), hence no nested uchifuzume arises.
        let pawn_drop = mv.from().is_none() && mv.kind() == PAWN && depth < 1;
        if needs_check || pawn_drop {
            let next = apply(pos, mv);
            if needs_check {
                // King square after the move; needs_check
                // implies a king exists.
                let k = if mv.kind() == KING {
                    mv.to()
                } else {
                    king.unwrap()
                };
                if in_check_at(&next, pos.turn, k) {
                    continue;
                }
            }
            // Uchifuzume: a pawn drop that checkmates is illegal.
            if pawn_drop
                && kings[next.turn as usize]
                    .is_some_and(|k| in_check_at(&next, next.turn, k) && !has_king_escape(&next, k))
            {
                let mut reply = Vec::new();
                let mut reply_scratch = Vec::new();
                legal_moves_depth_into(&next, depth + 1, &mut reply, &mut reply_scratch, kings);
                if reply.is_empty() {
                    continue;
                }
            }
        }
        out.push(mv);
    }
}

// Exact mate search: shitate (shitate) mates uwate (uwate).
// Iterative deepening over plies; attacker nodes take the minimum,
// defender nodes the maximum, so the first depth that proves mate
// is the exact DTM. A transposition table records proven bounds.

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
    let pawn_drop = mv.from().is_none() && mv.kind() == PAWN;
    if !needs_check && !pawn_drop {
        return true;
    }
    let next = apply(pos, mv);
    if needs_check {
        let k = if mv.kind() == KING {
            mv.to()
        } else {
            king.unwrap()
        };
        if in_check_at(&next, pos.turn, k) {
            return false;
        }
    }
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
