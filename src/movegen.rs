//! Legal move generation.

use crate::{
    BISHOP, KING, LANCE, Move, PAWN, Position, ROOK, SHITATE, UWATE, apply, cell_kind, cell_owner,
    cell_promoted, file_of, in_check_at, in_zone, is_attacked_override, is_dead, on_board,
    promotable, rank_of, slides, sq, steps,
};

mod existence;
pub(crate) use existence::{has_any_non_king_move, has_capture_by, has_king_escape};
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
    // the king, or moving a pinned piece. Not in check, moving
    // any other piece cannot expose the king: the vacated
    // square opens a ray only for the first own piece on it
    // with an enemy slider behind (the pin), the landing square
    // only blocks, and step/knight attacks ignore blockers, so
    // they would already be check. The old aligned-with-king
    // test sent every aligned move through apply + in_check
    // (apply ran 11.3M times at depth 12, mostly here).
    let king = kings[pos.turn as usize];
    let checked = king.is_some_and(|k| in_check_at(pos, pos.turn, k));
    let pinned = match (checked, king) {
        (false, Some(k)) => pinned_squares(pos, k),
        _ => [false; 81],
    };
    pseudo_moves_into(pos, scratch);
    out.clear();
    for &mv in scratch.iter() {
        if mv.kind() == KING {
            // King move legality is destination safety with
            // the origin vacated; the override attack test
            // answers it without apply()'s board copy. Pseudo
            // generation already excluded own pieces and the
            // opposing king as destinations.
            let from = mv.from().unwrap();
            if !is_attacked_override(pos, mv.to(), 1 - pos.turn, Some((from, mv.to()))) {
                out.push(mv);
            }
            continue;
        }
        let needs_check = checked
            || match mv.from() {
                Some(from) => pinned[from],
                None => false,
            };
        // depth < 1 is exact: a reply to a pawn-drop check
        // cannot itself be a pawn drop (the checking pawn's
        // square is occupied and adjacent, so no drop captures
        // or interposes), hence no nested uchifuzume arises.
        let pawn_drop = mv.from().is_none() && mv.kind() == PAWN && depth < 1;
        if needs_check || pawn_drop {
            let next = apply(pos, mv);
            if needs_check {
                // Non-king move: king square unchanged, and
                // needs_check implies a king exists.
                if in_check_at(&next, pos.turn, king.unwrap()) {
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

// Squares of own pieces pinned to the king on `king`: first
// own piece on a ray from the king with an enemy slider
// behind it that slides along that ray (bishop diagonal,
// rook straight, lance down its file toward the king).
fn pinned_squares(pos: &Position, king: usize) -> [bool; 81] {
    let owner = pos.turn;
    let (kf, kr) = (file_of(king), rank_of(king));
    let mut pinned = [false; 81];
    for (df, dr) in [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ] {
        let mut shield: Option<usize> = None;
        let (mut f, mut r) = (kf + df, kr + dr);
        while on_board(f, r) {
            let s = sq(f, r);
            let c = pos.board[s];
            if c != 0 {
                if shield.is_none() && cell_owner(c) == owner {
                    shield = Some(s);
                } else {
                    // Second piece on the ray: pin iff an enemy
                    // slider matching the ray direction. A lance
                    // pins only from the side it attacks toward:
                    // uwate lance above the king (dr = -1 from
                    // the king), shitate lance below (dr = 1),
                    // since shitate forward is rank -1.
                    let diag = df != 0 && dr != 0;
                    let lance = df == 0
                        && cell_kind(c) == LANCE
                        && !cell_promoted(c)
                        && ((owner == SHITATE && dr == -1) || (owner == UWATE && dr == 1));
                    if let Some(shield) = shield
                        && cell_owner(c) != owner
                        && ((diag && cell_kind(c) == BISHOP)
                            || (!diag && cell_kind(c) == ROOK)
                            || lance)
                    {
                        pinned[shield] = true;
                    }
                    break;
                }
            }
            f += df;
            r += dr;
        }
    }
    pinned
}
