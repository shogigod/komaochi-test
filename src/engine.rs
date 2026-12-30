//! Heuristic alpha-beta search for candidate lines.

use crate::{
    BISHOP, FastBuildHasher, GOLD, KNIGHT, LANCE, Move, PAWN, Position, ROOK, SHITATE, SILVER,
    UWATE, apply, attacker_score, cell_owner, defender_score, evaluate, file_of, legal_moves,
    mirror_canonical, rank_of,
};
pub struct Engine {
    pub nodes: u64,
    // Depth, score, bound flag (0 exact, 1 lower, 2 upper), and
    // the best move in the orientation that stored the entry.
    pub(crate) table:
        std::collections::HashMap<Position, (u32, i32, u8, Option<Move>), FastBuildHasher>,
    pub(crate) path: Vec<Position>,
}

impl Engine {
    pub fn new() -> Engine {
        Engine {
            nodes: 0,
            table: std::collections::HashMap::default(),
            path: Vec::new(),
        }
    }

    // Ordered candidate moves, best first for the mover.
    fn candidates(&self, pos: &Position, moves: &[Move]) -> Vec<Move> {
        let king = pos.king_square(UWATE);
        let mut shitate_squares = [(0usize, 0i32, 0i32); 81];
        let mut n_shitate = 0;
        if pos.turn == UWATE {
            for (sq_idx, &c) in pos.board.iter().enumerate() {
                if c != 0 && cell_owner(c) == SHITATE {
                    shitate_squares[n_shitate] = (sq_idx, file_of(sq_idx), rank_of(sq_idx));
                    n_shitate += 1;
                }
            }
        }
        let mut scored: Vec<(i32, Move)> = moves
            .iter()
            .filter_map(|&mv| {
                if pos.turn == UWATE {
                    let score = defender_score(pos, mv, &shitate_squares[..n_shitate], king);
                    return Some((score, mv));
                }
                let next = apply(pos, mv);
                let score = attacker_score(pos, mv, &next, king);
                // Attacker pruning: keep forcing and advancing
                // moves, drop shuffling far from the king.
                let northward = mv
                    .from()
                    .is_some_and(|from| rank_of(mv.to()) < rank_of(from));
                let near_king = king.is_some_and(|k| {
                    (file_of(mv.to()) - file_of(k)).abs() + (rank_of(mv.to()) - rank_of(k)).abs()
                        <= 4
                });
                let opening_pawn = mv.kind() == PAWN
                    && mv.from().is_some_and(|from| rank_of(from) == 6)
                    && matches!(file_of(mv.to()), 2 | 7);
                let keep = score >= 1000
                    || mv.promote()
                    || mv.from().is_none()
                    || pos.board[mv.to()] != 0
                    || matches!(mv.kind(), BISHOP | ROOK)
                    || rank_of(mv.to()) <= 5
                    || (northward && matches!(mv.kind(), SILVER | GOLD | KNIGHT | LANCE))
                    || (northward && near_king)
                    || opening_pawn;
                keep.then_some((score, mv))
            })
            .collect();
        if scored.is_empty() {
            scored = moves.iter().map(|&mv| (0, mv)).collect();
        }
        scored.sort_unstable_by_key(|c| -c.0);
        scored.into_iter().map(|c| c.1).collect()
    }

    fn search(
        &mut self,
        pos: &Position,
        depth: u32,
        mut alpha: i32,
        mut beta: i32,
        ply: u32,
    ) -> i32 {
        self.nodes += 1;
        let key = mirror_canonical(pos);
        // A repeated position is not progress toward mate.
        if self.path.contains(&key) {
            return 0;
        }
        if let Some(&(stored_depth, stored_score, flag, _)) = self.table.get(&key)
            && stored_depth >= depth
        {
            match flag {
                0 => return stored_score,
                1 => alpha = alpha.max(stored_score),
                _ => beta = beta.min(stored_score),
            }
            if alpha >= beta {
                return stored_score;
            }
        }
        let moves = legal_moves(pos);
        if moves.is_empty() {
            return if pos.turn == UWATE {
                1_000_000 - ply as i32
            } else {
                -1_000_000 + ply as i32
            };
        }
        if depth == 0 {
            return evaluate(pos);
        }
        let (alpha0, beta0) = (alpha, beta);
        let candidates = self.candidates(pos, &moves);
        self.path.push(key);
        let mut best_move = None;
        let best = if pos.turn == SHITATE {
            let mut best = -2_000_000;
            for mv in candidates {
                let score = self.search(&apply(pos, mv), depth - 1, alpha, beta, ply + 1);
                if score > best {
                    best = score;
                    best_move = Some(mv);
                }
                alpha = alpha.max(best);
                if alpha >= beta {
                    break;
                }
            }
            best
        } else {
            let mut best = 2_000_000;
            for mv in candidates {
                let score = self.search(&apply(pos, mv), depth - 1, alpha, beta, ply + 1);
                if score < best {
                    best = score;
                    best_move = Some(mv);
                }
                beta = beta.min(best);
                if alpha >= beta {
                    break;
                }
            }
            best
        };
        self.path.pop();
        let flag = if best <= alpha0 {
            2
        } else if best >= beta0 {
            1
        } else {
            0
        };
        self.table.insert(key, (depth, best, flag, best_move));
        best
    }

    // Iterative deepening to the given depth, then principal
    // variation extraction by re-scoring children with a warm
    // table (stored best moves may be in mirrored orientation).
    pub fn analyse(&mut self, pos: &Position, depth: u32) -> (i32, Vec<Move>) {
        let mut score = evaluate(pos);
        let mut reached = 0;
        for d in 1..=depth {
            score = self.search(pos, d, -2_000_000, 2_000_000, 0);
            reached = d;
            if score.abs() > 900_000 {
                break;
            }
        }
        let mut pv = Vec::new();
        let mut current = *pos;
        let mut remaining = reached;
        while remaining > 0 {
            let legal = legal_moves(&current);
            let candidates = self.candidates(&current, &legal);
            if candidates.is_empty() {
                break;
            }
            let mut chosen = None;
            let mut chosen_score = if current.turn == SHITATE {
                -2_000_000
            } else {
                2_000_000
            };
            for mv in candidates {
                let child = self.search(
                    &apply(&current, mv),
                    remaining - 1,
                    -2_000_000,
                    2_000_000,
                    reached - remaining + 1,
                );
                let better = if current.turn == SHITATE {
                    child > chosen_score
                } else {
                    child < chosen_score
                };
                if better {
                    chosen_score = child;
                    chosen = Some(mv);
                }
            }
            let Some(mv) = chosen else { break };
            pv.push(mv);
            current = apply(&current, mv);
            remaining -= 1;
            if legal_moves(&current).is_empty() {
                break;
            }
        }
        (score, pv)
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

// Guided rollout: shitate picks the move whose worst king reply
// evaluates best (two-ply greedy confinement), the king picks a
// near-best escape, both with seeded exploration. Finds mate
// lines (upper bounds) cheaply; a line is not a proof, and the
// exact solver must still verify a strategy against every
// defence. Returns the move line if uwate is mated.
