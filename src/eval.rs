//! Static evaluation: material base plus king confinement.

use crate::{
    BISHOP, GOLD, KING, PAWN, Position, ROOK, SHITATE, SILVER, UWATE, cell_kind, cell_owner,
    cell_promoted, file_of, in_check_at, is_attacked_override, on_board, rank_of, sq,
};
pub fn evaluate(pos: &Position) -> i32 {
    evaluate_with_uwate_king(pos, pos.king_square(UWATE))
}

// Piece values by kind, shitate perspective.
const PIECE_VALUES: [i32; 9] = [0, 100, 300, 300, 400, 500, 800, 1000, 0];

// Advancement bonus for a shitate piece on a square.
fn advancement(kind: u8, s: usize) -> i32 {
    if kind == KING {
        0
    } else {
        match rank_of(s) {
            0..=2 => 30,
            3..=5 => 10,
            _ => 0,
        }
    }
}

// King-independent part of the evaluation: material, hands,
// and shitate advancement. Candidate ranking scores every king
// reply to one shitate move; those replies share this part
// except for a captured piece, so it is computed once per
// pool entry instead of once per reply.
pub(crate) fn material_base(pos: &Position) -> i32 {
    let mut score = 0;
    for (s, &c) in pos.board.iter().enumerate() {
        if c == 0 {
            continue;
        }
        let kind = cell_kind(c);
        let mut value = PIECE_VALUES[kind as usize];
        if cell_promoted(c) {
            value += 400;
        }
        if cell_owner(c) == SHITATE {
            score += value + advancement(kind, s);
        } else {
            score -= value;
        }
    }
    for owner in [SHITATE, UWATE] {
        for kind in PAWN..=ROOK {
            let n = pos.hands[owner as usize][(kind - 1) as usize] as i32;
            let value = PIECE_VALUES[kind as usize] * 12 / 10;
            score += if owner == SHITATE {
                n * value
            } else {
                -n * value
            };
        }
    }
    score
}

// Material base after the uwate king captures a shitate piece:
// the piece leaves the board (value, promotion, advancement)
// and enters the uwate hand at hand value. A non-capturing
// king move leaves the base unchanged, so ranking needs no
// board scan per reply.
pub(crate) fn king_capture_base(base: i32, captured: u8, to: usize) -> i32 {
    let kind = cell_kind(captured);
    let mut value = PIECE_VALUES[kind as usize];
    if cell_promoted(captured) {
        value += 400;
    }
    base - value - advancement(kind, to) - PIECE_VALUES[kind as usize] * 12 / 10
}

// King neighbour directions in liberty-mask bit order.
const KING_DIRS: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

// King liberty mask: bit per KING_DIRS direction, set iff
// the king could legally move there now -- on board, not
// blocked by its own piece, and not attacked with the king
// origin vacated (a slider behind the king covers the far
// escape square once the king steps aside). An undefended
// attacker piece is a liberty (capture escape); a defended
// one is not. Exactly the legal king-move destination set.
fn king_liberty_mask(pos: &Position, owner: u8, king: usize) -> u8 {
    let (kf, kr) = (file_of(king), rank_of(king));
    let mut mask = 0u8;
    for (i, (df, dr)) in KING_DIRS.iter().enumerate() {
        let (f, r) = (kf + df, kr + dr);
        if !on_board(f, r) {
            continue;
        }
        let to = sq(f, r);
        let c = pos.board[to];
        if c != 0 && cell_owner(c) == owner {
            continue;
        }
        if !is_attacked_override(pos, to, 1 - owner, Some((king, to))) {
            mask |= 1 << i;
        }
    }
    mask
}

// King-dependent part: close-range confinement, edge
// proximity, neighbour coverage, and check. The close-range
// scan visits only the radius-4 diamond around the king.
pub(crate) fn king_confinement(pos: &Position, uwate_king: Option<usize>) -> i32 {
    let mut score = 0;
    if let Some(k) = uwate_king {
        let (kf, kr) = (file_of(k), rank_of(k));
        for df in -4i32..=4 {
            let rem = 4 - df.abs();
            for dr in -rem..=rem {
                let dist = df.abs() + dr.abs();
                let (f, r) = (kf + df, kr + dr);
                if dist == 0 || !on_board(f, r) {
                    continue;
                }
                let c = pos.board[sq(f, r)];
                if c == 0 || cell_owner(c) != SHITATE {
                    continue;
                }
                let kind = cell_kind(c);
                if kind == KING {
                    continue;
                }
                // Close-range pieces confine the king most.
                let weight = match kind {
                    SILVER | GOLD => 35,
                    BISHOP | ROOK => 25,
                    _ => 10,
                } + if cell_promoted(c) { 20 } else { 0 };
                score += (5 - dist) * weight;
            }
        }
        // Edge and corner proximity: fewer squares to flee to.
        score += match kr {
            0 => 120,
            1 => 40,
            _ => 0,
        };
        score += match kf {
            0 | 8 => 120,
            1 | 7 => 40,
            _ => 0,
        };
        // Neighbour squares by liberty mask: a liberty is an
        // escape hatch (empty or capturable, undefended with
        // the king origin vacated); off-board, own-piece and
        // defended-attacker squares confine, as does a covered
        // empty square. The old per-square attack test counted
        // own pieces as escapes and missed sliders behind the
        // king.
        let liberty = king_liberty_mask(pos, UWATE, k);
        for (i, (df, dr)) in KING_DIRS.iter().enumerate() {
            let (f, r) = (kf + df, kr + dr);
            if !on_board(f, r) {
                score += 60;
            } else if liberty & (1 << i) != 0 {
                score -= 90;
            } else if pos.board[sq(f, r)] != 0 {
                score += 40;
            } else {
                score += 70;
            }
        }
        if in_check_at(pos, UWATE, k) {
            score += 300;
        }
    }
    score
}

// Same score with the uwate king square supplied: candidate
// ranking evaluates every defender reply, and rescanning the
// board for the king per reply is pure waste there. Exactly
// material_base plus king_confinement; the split exists so
// ranking can reuse the base across king replies.
pub(crate) fn evaluate_with_uwate_king(pos: &Position, uwate_king: Option<usize>) -> i32 {
    material_base(pos) + king_confinement(pos, uwate_king)
}

#[cfg(test)]
mod tests {
    use super::{
        KING_DIRS, evaluate, king_capture_base, king_confinement, king_liberty_mask, material_base,
    };
    use crate::{KING, UWATE, apply, file_of, handicap, legal_moves, on_board, rank_of, sq};

    // Split evaluation and king-capture base delta agree with
    // the whole-board evaluation on a deterministic walk from
    // the 19-piece handicap, captures included when reached.
    #[test]
    fn split_evaluation_matches_whole() {
        let mut pos = handicap("19").unwrap();
        let mut state = 0x1234_5678_9abc_def0u64;
        for _ in 0..400 {
            let king = pos.king_square(UWATE);
            assert_eq!(
                evaluate(&pos),
                material_base(&pos) + king_confinement(&pos, king)
            );
            let moves = legal_moves(&pos);
            if moves.is_empty() {
                break;
            }
            if pos.turn == UWATE {
                let base = material_base(&pos);
                for &mv in &moves {
                    if mv.kind() != KING {
                        continue;
                    }
                    let captured = pos.board[mv.to()];
                    let expected = if captured != 0 {
                        king_capture_base(base, captured, mv.to())
                    } else {
                        base
                    };
                    assert_eq!(material_base(&apply(&pos, mv)), expected);
                }
            }
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            pos = apply(&pos, moves[(state % moves.len() as u64) as usize]);
        }
    }

    // Liberty mask equals the legal king-move destination
    // set on a deterministic walk from the 10-piece handicap
    // (uwate still has own pieces blocking escapes there).
    #[test]
    fn liberty_mask_matches_king_moves() {
        let mut pos = handicap("10").unwrap();
        let mut state = 0x0fed_cba9_8765_4321u64;
        for _ in 0..400 {
            let moves = legal_moves(&pos);
            if moves.is_empty() {
                break;
            }
            if let Some(king) = pos.king_square(pos.turn) {
                let mask = king_liberty_mask(&pos, pos.turn, king);
                let (kf, kr) = (file_of(king), rank_of(king));
                let mut from_mask: Vec<usize> = KING_DIRS
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .map(|(_, (df, dr))| {
                        assert!(on_board(kf + df, kr + dr));
                        sq(kf + df, kr + dr)
                    })
                    .collect();
                let mut from_moves: Vec<usize> = moves
                    .iter()
                    .filter(|mv| mv.kind() == KING)
                    .map(|mv| mv.to())
                    .collect();
                from_mask.sort_unstable();
                from_moves.sort_unstable();
                assert_eq!(from_mask, from_moves);
            }
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            pos = apply(&pos, moves[(state % moves.len() as u64) as usize]);
        }
    }
}

// Alpha-beta search with a transposition table and iterative
// deepening. Mate scores are near +/-1_000_000, preferring the
// faster mate. Attacker candidates are pruned to checks,
// promotions, captures, drops, major-piece moves, and advances
// toward the king; this is guidance only, and the exact proof
// search always uses every legal move.
