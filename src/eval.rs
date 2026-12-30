use crate::*;
pub fn evaluate(pos: &Position) -> i32 {
    evaluate_with_gote_king(pos, pos.king_square(GOTE))
}

// Same score with the gote king square supplied: candidate
// ranking evaluates every defender reply, and rescanning the
// board for the king per reply is pure waste there.
pub(crate) fn evaluate_with_gote_king(pos: &Position, gote_king: Option<usize>) -> i32 {
    let values = [0, 100, 300, 300, 400, 500, 800, 1000, 0];
    let mut score = 0;
    for (s, &c) in pos.board.iter().enumerate() {
        if c == 0 {
            continue;
        }
        let kind = cell_kind(c);
        let mut value = values[kind as usize];
        if cell_promoted(c) {
            value += 400;
        }
        if cell_owner(c) == SENTE {
            score += value;
            // Advancement into or toward the promotion zone.
            if kind != KING {
                score += match rank_of(s) {
                    0..=2 => 30,
                    3..=5 => 10,
                    _ => 0,
                };
            }
            if let Some(k) = gote_king {
                let dist = (file_of(s) - file_of(k)).abs() + (rank_of(s) - rank_of(k)).abs();
                if dist <= 4 && kind != KING {
                    // Close-range pieces confine the king most.
                    let weight = match kind {
                        SILVER | GOLD => 35,
                        BISHOP | ROOK => 25,
                        _ => 10,
                    } + if cell_promoted(c) { 20 } else { 0 };
                    score += (5 - dist) * weight;
                }
            }
        } else {
            score -= value;
        }
    }
    for owner in [SENTE, GOTE] {
        for kind in PAWN..=ROOK {
            let n = pos.hands[owner as usize][(kind - 1) as usize] as i32;
            let value = values[kind as usize] * 12 / 10;
            score += if owner == SENTE {
                n * value
            } else {
                -n * value
            };
        }
    }
    if let Some(k) = gote_king {
        // Edge and corner proximity: fewer squares to flee to.
        let (kf, kr) = (file_of(k), rank_of(k));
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
        // Neighbour squares: covered or off-board confines, an
        // uncovered empty square is an escape hatch.
        for df in -1..=1 {
            for dr in -1..=1 {
                if (df, dr) == (0, 0) {
                    continue;
                }
                let (f, r) = (kf + df, kr + dr);
                if !on_board(f, r) {
                    score += 60;
                } else {
                    let s = sq(f, r);
                    if pos.board[s] != 0 && cell_owner(pos.board[s]) == SENTE {
                        score += 40;
                    } else if is_attacked(pos, s, SENTE) {
                        score += 70;
                    } else {
                        score -= 90;
                    }
                }
            }
        }
        if in_check_at(pos, GOTE, k) {
            score += 300;
        }
    }
    score
}

// Alpha-beta search with a transposition table and iterative
// deepening. Mate scores are near +/-1_000_000, preferring the
// faster mate. Attacker candidates are pruned to checks,
// promotions, captures, drops, major-piece moves, and advances
// toward the king; this is guidance only, and the exact proof
// search always uses every legal move.
