//! Piece movement tables.

use crate::{BISHOP, GOLD, KING, KNIGHT, LANCE, PAWN, ROOK, SHITATE, SILVER, rank_of};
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

