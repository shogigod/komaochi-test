//! Attack tests and king-escape detection.

use crate::{
    BISHOP, GOLD, KING, KNIGHT, LANCE, Move, PAWN, Position, ROOK, SHITATE, SILVER, UWATE, cell,
    cell_kind, cell_owner, cell_promoted, file_of, on_board, rank_of, sq,
};
pub(crate) fn steps(kind: u8, promoted: bool) -> &'static [(i32, i32)] {
    if promoted && matches!(kind, PAWN | LANCE | KNIGHT | SILVER) {
        return &GOLD_STEPS;
    }
    match kind {
        PAWN => &[(0, -1)],
        KNIGHT => &[(-1, -2), (1, -2)],
        SILVER => &[(-1, -1), (0, -1), (1, -1), (-1, 1), (1, 1)],
        GOLD => &GOLD_STEPS,
        KING => &[
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ],
        BISHOP if promoted => &[(-1, 0), (1, 0), (0, -1), (0, 1)],
        ROOK if promoted => &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
        _ => &[],
    }
}
const GOLD_STEPS: [(i32, i32); 6] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (0, 1)];

// Sliding directions per kind, shitate perspective. A promoted
// lance moves as gold and no longer slides.
pub(crate) fn slides(kind: u8, promoted: bool) -> &'static [(i32, i32)] {
    match (kind, promoted) {
        (LANCE, false) => &[(0, -1)],
        (BISHOP, _) => &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
        (ROOK, _) => &[(-1, 0), (1, 0), (0, -1), (0, 1)],
        _ => &[],
    }
}

pub(crate) fn promotable(kind: u8) -> bool {
    matches!(kind, PAWN | LANCE | KNIGHT | SILVER | BISHOP | ROOK)
}
pub(crate) fn in_zone(owner: u8, s: usize) -> bool {
    if owner == SHITATE {
        rank_of(s) <= 2
    } else {
        rank_of(s) >= 6
    }
}
pub(crate) fn is_dead(kind: u8, owner: u8, s: usize) -> bool {
    let rank = rank_of(s);
    match (kind, owner) {
        (PAWN | LANCE, SHITATE) => rank == 0,
        (PAWN | LANCE, _) => rank == 8,
        (KNIGHT, SHITATE) => rank <= 1,
        (KNIGHT, _) => rank >= 7,
        _ => false,
    }
}

// Does the piece on `s` attack `target`? Direct piece-to-target
// test: step patterns by delta, sliding patterns with clear path.
pub(crate) fn piece_attacks(pos: &Position, s: usize, target: usize) -> bool {
    piece_attacks_override(pos, s, target, None)
}

pub(crate) fn piece_attacks_override(
    pos: &Position,
    s: usize,
    target: usize,
    king_move: Option<(usize, usize)>,
) -> bool {
    let cell_at = |x: usize| -> u8 {
        match king_move {
            Some((from, _)) if x == from => 0,
            Some((_, to)) if x == to => cell(KING, 1 - cell_owner(pos.board[s]), false),
            _ => pos.board[x],
        }
    };
    let c = cell_at(s);
    let by = cell_owner(c);
    let (tf, tr) = (file_of(target), rank_of(target));
    {
        if c == 0 || s == target {
            return false;
        }
        let (f, r) = (file_of(s), rank_of(s));
        let df = tf - f;
        // Forward distance in the attacker's direction.
        let fwd = if by == SHITATE { r - tr } else { tr - r };
        let dr = tr - r;
        let (kind, promoted) = (cell_kind(c), cell_promoted(c));
        let step_hit = if promoted && matches!(kind, PAWN | LANCE | KNIGHT | SILVER) {
            // Gold movement.
            (fwd == 1 && df.abs() <= 1) || (fwd == 0 && df.abs() == 1) || (fwd == -1 && df == 0)
        } else {
            match kind {
                PAWN => df == 0 && fwd == 1,
                KNIGHT => df.abs() == 1 && fwd == 2,
                SILVER => (fwd == 1 && df.abs() <= 1) || (fwd == -1 && df.abs() == 1),
                GOLD => {
                    (fwd == 1 && df.abs() <= 1)
                        || (fwd == 0 && df.abs() == 1)
                        || (fwd == -1 && df == 0)
                }
                KING => df.abs() <= 1 && dr.abs() <= 1,
                BISHOP if promoted => (df == 0 && dr.abs() == 1) || (dr == 0 && df.abs() == 1),
                ROOK if promoted => df.abs() == 1 && dr.abs() == 1,
                _ => false,
            }
        };
        if step_hit {
            return true;
        }
        // Sliding hit: direction matches and path is clear.
        let slide_dir = match (kind, promoted) {
            (LANCE, false) => df == 0 && fwd > 0,
            (BISHOP, _) => df.abs() == dr.abs() && df != 0,
            (ROOK, _) => (df == 0) != (dr == 0),
            _ => false,
        };
        if slide_dir {
            let (sf, sr) = (df.signum(), dr.signum());
            let (mut cf, mut cr) = (f + sf, r + sr);
            let mut clear = true;
            while (cf, cr) != (tf, tr) {
                if cell_at(sq(cf, cr)) != 0 {
                    clear = false;
                    break;
                }
                cf += sf;
                cr += sr;
            }
            if clear {
                return true;
            }
        }
    }
    false
}

// Is a square attacked by an owner? Outward from the target:
// step attackers sit on a neighbouring or knight square, and a
// sliding attacker is the first piece on its ray. Equivalent
// to scanning every attacker piece, at a fraction of the cost.
pub fn is_attacked(pos: &Position, target: usize, by: u8) -> bool {
    is_attacked_override(pos, target, by, None)
}

// Attack test with one square vacated and one occupied by the
// moving king, without copying the board (has_king_escape
// called apply() up to eight times per node).
pub(crate) fn is_attacked_override(
    pos: &Position,
    target: usize,
    by: u8,
    king_move: Option<(usize, usize)>,
) -> bool {
    let cell_at = |s: usize| -> u8 {
        match king_move {
            Some((from, _)) if s == from => 0,
            Some((_, to)) if s == to => cell(KING, 1 - by, false),
            _ => pos.board[s],
        }
    };
    let (tf, tr) = (file_of(target), rank_of(target));
    // Neighbour and knight squares: step attackers.
    for (df, dr) in [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
        (-1, -2),
        (1, -2),
        (-1, 2),
        (1, 2),
    ] {
        let (f, r) = (tf + df, tr + dr);
        if on_board(f, r) {
            let s = sq(f, r);
            let c = cell_at(s);
            if c != 0 && cell_owner(c) == by && piece_attacks_override(pos, s, target, king_move) {
                return true;
            }
        }
    }
    // Rays: the first piece met is the only sliding candidate.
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
        let (mut f, mut r) = (tf + df, tr + dr);
        while on_board(f, r) {
            let s = sq(f, r);
            let c = cell_at(s);
            if c != 0 {
                // First piece on the ray: kind alone decides
                // (path is clear by construction); rescanning
                // the ray via piece_attacks was pure waste.
                if cell_owner(c) == by {
                    let (kind, promoted) = (cell_kind(c), cell_promoted(c));
                    let diag = df != 0 && dr != 0;
                    let lance = df == 0
                        && kind == LANCE
                        && !promoted
                        && ((by == SHITATE && dr == 1) || (by == UWATE && dr == -1));
                    if (diag && kind == BISHOP) || (!diag && kind == ROOK) || lance {
                        return true;
                    }
                }
                break;
            }
            f += df;
            r += dr;
        }
    }
    false
}

pub fn in_check(pos: &Position, owner: u8) -> bool {
    match pos.king_square(owner) {
        Some(k) => is_attacked(pos, k, 1 - owner),
        None => false,
    }
}

// Check test with a known king square (search hot path, where
// king squares are threaded through the recursion instead of
// rescanning the board at every node).
pub fn in_check_at(pos: &Position, owner: u8, king: usize) -> bool {
    is_attacked(pos, king, 1 - owner)
}

// Apply a move, returning the new position.
pub fn apply(pos: &Position, mv: Move) -> Position {
    let mut next = *pos;
    let owner = pos.turn;
    if let Some(from) = mv.from() {
        next.board[from] = 0;
    } else {
        next.hands[owner as usize][(mv.kind() - 1) as usize] -= 1;
    }
    let captured = pos.board[mv.to()];
    if captured != 0 {
        next.hands[owner as usize][(cell_kind(captured) - 1) as usize] += 1;
    }
    let was_promoted = mv
        .from()
        .map(|f| cell_promoted(pos.board[f]))
        .unwrap_or(false);
    next.board[mv.to()] = cell(mv.kind(), owner, was_promoted || mv.promote());
    next.turn = 1 - owner;
    next
}

// Pseudo-legal moves: movement, drops, nifu, dead squares, but not
// king safety or uchifuzume.
