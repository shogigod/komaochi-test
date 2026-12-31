//! Strategy extraction and every-defence verification.

use crate::{
    FastBuildHasher, MateSolver, Move, Position, SHITATE, UWATE, allows_defender_capture, apply,
    attacker_score, legal_moves,
};

// A complete attacker strategy: the shitate move at every shitate
// position the defender can reach. This, not a rollout line,
// is what proves an upper bound (DTM <= depth).
pub type Strategy = std::collections::HashMap<Position, Move, FastBuildHasher>;

// Complete upper-bound verification of a candidate strategy:
// `choose` names the attacker move at every shitate node, and
// every legal defender reply is checked, so success proves
// mate within `depth` plies (DTM <= depth) independently of
// the search, its table, and any candidate restriction used
// to find the strategy. A single rollout line is not a
// strategy and verifies nothing here.
pub fn verify_strategy(
    pos: &Position,
    depth: u32,
    choose: &dyn Fn(&Position) -> Option<Move>,
) -> bool {
    // Memoised on (position, depth): defender replies
    // converge (king shuttles), and `choose` is a function
    // of the position alone, so a revisited node has the
    // same verdict. Without this the 20-ply certificate
    // re-expands its 482-node DAG into a tree.
    let mut memo: std::collections::HashMap<(Position, u32), bool, FastBuildHasher> =
        std::collections::HashMap::default();
    verify_memoised(pos, depth, choose, &mut memo)
}

// One verification node, memoised by the caller.
fn verify_memoised(
    pos: &Position,
    depth: u32,
    choose: &dyn Fn(&Position) -> Option<Move>,
    memo: &mut std::collections::HashMap<(Position, u32), bool, FastBuildHasher>,
) -> bool {
    if let Some(&verdict) = memo.get(&(*pos, depth)) {
        return verdict;
    }
    let moves = legal_moves(pos);
    let verdict = if moves.is_empty() {
        pos.turn == UWATE
    } else if depth == 0 {
        false
    } else if pos.turn == SHITATE {
        match choose(pos) {
            Some(mv) => {
                moves.contains(&mv) && verify_memoised(&apply(pos, mv), depth - 1, choose, memo)
            }
            None => false,
        }
    } else {
        moves
            .iter()
            .all(|&mv| verify_memoised(&apply(pos, mv), depth - 1, choose, memo))
    };
    memo.insert((*pos, depth), verdict);
    verdict
}

// Verify an extracted strategy map against every defence.
pub fn verify_strategy_map(pos: &Position, depth: u32, strategy: &Strategy) -> bool {
    verify_strategy(pos, depth, &|p| strategy.get(p).copied())
}

impl MateSolver {
    // Extract the complete strategy behind a proof at `depth`,
    // or None if this solver cannot prove mate within `depth`
    // (exact failure, limited failure, or abort alike: none of
    // them yields a strategy). Shitate moves are read back by
    // re-proving each child, which the table makes cheap after
    // a proof; every defender reply is expanded. A returned
    // strategy is verified against every defence before it
    // leaves, so Some is an upper-bound proof (DTM <= depth)
    // that no longer trusts the search that found it.
    pub fn extract_strategy(&mut self, pos: &Position, depth: u32) -> Option<Strategy> {
        self.sync_table_capacity();
        if let Err(e) = self.load_checkpoint() {
            eprintln!("checkpoint load failed, ignoring file: {e}");
        }
        let extracted = self.extract_strategy_loaded(pos, depth);
        if let Err(e) = self.save_checkpoint() {
            eprintln!("checkpoint save failed: {e}");
        }
        extracted
    }

    // Extraction with the checkpoint already loaded.
    pub fn extract_strategy_loaded(&mut self, pos: &Position, depth: u32) -> Option<Strategy> {
        if !self.mate_within_root(pos, depth) || self.aborted {
            return None;
        }
        let mut strategy = Strategy::default();
        // Smallest remaining depth each position was fully
        // expanded at; a revisit with at least that much depth
        // left is already covered, a tighter revisit
        // re-expands and overwrites with the tighter move.
        let mut expanded: std::collections::HashMap<Position, u32, FastBuildHasher> =
            std::collections::HashMap::default();
        if !self.collect_strategy(pos, depth, 0, &mut strategy, &mut expanded) {
            return None;
        }
        // One move per position must serve every depth the
        // position is reached at; only the independent
        // verifier can certify that, so it gates the result.
        verify_strategy_map(pos, depth, &strategy).then_some(strategy)
    }

    // Expand one strategy node; false if any defender reply
    // escapes the proof. A position enters `expanded` only
    // after its whole subtree succeeded: recording it before
    // the children would let a failed expansion masquerade as
    // covered when another branch reaches the same position.
    fn collect_strategy(
        &mut self,
        pos: &Position,
        depth: u32,
        guide_idx: usize,
        strategy: &mut Strategy,
        expanded: &mut std::collections::HashMap<Position, u32, FastBuildHasher>,
    ) -> bool {
        if expanded.get(pos).is_some_and(|&seen| seen <= depth) {
            return true;
        }
        let moves = legal_moves(pos);
        if moves.is_empty() {
            return pos.turn == UWATE;
        }
        if depth == 0 {
            return false;
        }
        let done = if pos.turn == UWATE {
            // Every legal defender reply stays in the strategy.
            moves.iter().all(|&mv| {
                self.collect_strategy(&apply(pos, mv), depth - 1, guide_idx, strategy, expanded)
            })
        } else {
            // Best-scoring shitate moves first: under a candidate
            // limit or restriction a failing child is unknown
            // and its re-search is the expensive kind, so the
            // proving child must be tried early. A proving
            // child is a complete sub-strategy; a failing one
            // is simply not chosen.
            let king = pos.king_square(UWATE);
            let mut scored: Vec<(i32, Move)> = moves
                .iter()
                .map(|&mv| {
                    // Guide move first: it is the move the
                    // proof search actually visited, so its
                    // child bound is in the table; unvisited
                    // moves would each need a fresh subproof.
                    let guide = self.guide_moves.get(guide_idx).is_some_and(|&g| {
                        g.from() == mv.from()
                            && g.to() == mv.to()
                            && g.promote() == mv.promote()
                            && (g.from().is_some() || g.kind() == mv.kind())
                    });
                    let bonus = if guide { 100_000 } else { 0 };
                    (bonus + attacker_score(pos, mv, &apply(pos, mv), king), mv)
                })
                .collect();
            scored.sort_unstable_by_key(|c| -c.0);
            let mut chosen = false;
            for &(_, mv) in &scored {
                let next = apply(pos, mv);
                // The chosen move itself must stay in the
                // no-capture class, not only its successors:
                // the child proof cannot see this move.
                if self.no_defender_capture && allows_defender_capture(&next) {
                    continue;
                }
                // Child re-proof starts at the next guide ply;
                // without the offset guide_admit would admit
                // the wrong ply's move and miss the proof.
                let saved_offset = self.guide_offset;
                self.guide_offset = guide_idx + 1;
                let child_proven = self.mate_within_root(&next, depth - 1);
                self.guide_offset = saved_offset;
                if child_proven
                    && !self.aborted
                    && self.collect_strategy(&next, depth - 1, guide_idx + 1, strategy, expanded)
                {
                    strategy.insert(*pos, mv);
                    chosen = true;
                    break;
                }
                if self.aborted {
                    break;
                }
            }
            chosen
        };
        if done {
            let seen = expanded.entry(*pos).or_insert(depth);
            *seen = (*seen).min(depth);
        }
        done
    }
}

// Every line under a fixed shitate strategy against every
// legal uwate reply: shitate never branches, uwate always
// does. Lines end at uwate to move with no legal move;
// branches the strategy does not cover (undefined or illegal
// shitate move) and branches still alive at `depth` are
// counted, never silently dropped, so a complete certificate
// shows undefined = unfinished = 0 and every line length is
// the exact resistance of that uwate defence against the
// known strategy. Suffixes are memoised on the DAG, as in
// optimal-line enumeration, because king shuttles converge.
pub struct StrategyLines {
    pub lines: Vec<Vec<Move>>,
    pub undefined: usize,
    pub unfinished: usize,
}

// Enumerate strategy lines from `pos` within `depth` plies.
pub fn enumerate_strategy_lines(pos: &Position, depth: u32, strategy: &Strategy) -> StrategyLines {
    type Suffixes = std::rc::Rc<Vec<Vec<Move>>>;
    fn walk(
        pos: &Position,
        depth: u32,
        strategy: &Strategy,
        memo: &mut std::collections::HashMap<(Position, u32), Suffixes, FastBuildHasher>,
        undefined: &mut usize,
        unfinished: &mut usize,
    ) -> Suffixes {
        let moves = legal_moves(pos);
        if moves.is_empty() {
            // Terminal only counts for uwate to move; shitate
            // with no move is a failed branch, not a mate.
            if pos.turn == UWATE {
                return std::rc::Rc::new(vec![Vec::new()]);
            }
            *unfinished += 1;
            return std::rc::Rc::new(Vec::new());
        }
        if depth == 0 {
            *unfinished += 1;
            return std::rc::Rc::new(Vec::new());
        }
        if let Some(hit) = memo.get(&(*pos, depth)) {
            return std::rc::Rc::clone(hit);
        }
        let branches: Vec<Move> = if pos.turn == SHITATE {
            // Strategy moves may come from USI text, where a
            // board move carries no piece kind; resolve
            // against the legal list instead of equality.
            match strategy.get(pos).and_then(|want| {
                moves.iter().copied().find(|mv| {
                    mv.from() == want.from()
                        && mv.to() == want.to()
                        && mv.promote() == want.promote()
                        && (want.from().is_some() || mv.kind() == want.kind())
                })
            }) {
                Some(mv) => vec![mv],
                _ => {
                    *undefined += 1;
                    Vec::new()
                }
            }
        } else {
            moves
        };
        let mut lines = Vec::new();
        for mv in branches {
            let suffixes = walk(
                &apply(pos, mv),
                depth - 1,
                strategy,
                memo,
                undefined,
                unfinished,
            );
            for suffix in suffixes.iter() {
                let mut line = Vec::with_capacity(suffix.len() + 1);
                line.push(mv);
                line.extend_from_slice(suffix);
                lines.push(line);
            }
        }
        let shared = std::rc::Rc::new(lines);
        memo.insert((*pos, depth), std::rc::Rc::clone(&shared));
        shared
    }
    let (mut undefined, mut unfinished) = (0, 0);
    let mut memo = std::collections::HashMap::default();
    let lines = walk(
        pos,
        depth,
        strategy,
        &mut memo,
        &mut undefined,
        &mut unfinished,
    );
    StrategyLines {
        lines: (*lines).clone(),
        undefined,
        unfinished,
    }
}
