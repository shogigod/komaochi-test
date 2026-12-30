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
                if self.mate_within_root(&next, depth - 1)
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

// Fixed-prefix strategy class: the first shitate moves are
// fixed USI, every defender reply is expanded, and the tail
// is exact search (guide moves ordered first) from each
// resulting shitate position. Proven means a complete verified
// strategy (DTM <= target). Unknown with `refuting` set is an
// exact failure of this class only: that frontier position is
// not mate within the tail, which says nothing about DTM
// outside the class. Unknown without it is an abort.
pub struct FixedPrefixProbe {
    pub outcome: SearchOutcome,
    pub strategy: Option<Strategy>,
    pub refuting: Option<Position>,
    pub frontier: usize,
}

impl MateSolver {
    // None when a fixed move is illegal against some defender
    // reply, or the target parity cannot end on a shitate move.
    pub fn probe_fixed_prefix(
        &mut self,
        start: &Position,
        fixed: &[&str],
        guide: &[&str],
        target: u32,
    ) -> Option<FixedPrefixProbe> {
        if start.turn != UWATE {
            return None;
        }
        let tail = target.checked_sub(2 * fixed.len() as u32 + 1)?;
        if tail % 2 == 0 {
            return None;
        }
        self.guide_moves = guide
            .iter()
            .map(|usi| Move::from_usi(usi))
            .collect::<Option<Vec<_>>>()?;
        // Expand every defender reply through the fixed moves.
        let mut strategy = Strategy::default();
        let mut frontier = vec![*start];
        for usi in fixed {
            let mut next = Vec::new();
            for pos in &frontier {
                for reply in legal_moves(pos) {
                    let after = apply(pos, reply);
                    let mv = legal_moves(&after)
                        .into_iter()
                        .find(|mv| mv.to_usi() == *usi)?;
                    strategy.insert(after, mv);
                    next.push(apply(&after, mv));
                }
            }
            frontier = dedup(next);
        }
        // One more defender reply: shitate to move, tail to mate.
        // A defender with no reply is already mated: no entry.
        let mut roots = Vec::new();
        for pos in &frontier {
            for reply in legal_moves(pos) {
                roots.push(apply(pos, reply));
            }
        }
        let mut roots = dedup(roots);
        // Hardest first: king farthest from any sente piece is
        // the likeliest refutation, so a failing class stops
        // early instead of proving easy branches first.
        roots.sort_by_key(|pos| -king_isolation(pos));
        let probe = |outcome, strategy, refuting| FixedPrefixProbe {
            outcome,
            strategy,
            refuting,
            frontier: roots.len(),
        };
        self.sync_table_capacity();
        if let Err(e) = self.load_checkpoint() {
            eprintln!("checkpoint load failed, ignoring file: {e}");
        }
        for (i, pos) in roots.iter().enumerate() {
            let outcome = self.prove_within_loaded(pos, tail);
            eprintln!(
                "frontier {}/{} tail {tail} {outcome} nodes {} {}",
                i + 1,
                roots.len(),
                self.nodes,
                pos.to_sfen()
            );
            if outcome != SearchOutcome::Proven {
                let _ = self.save_checkpoint();
                let refuting = (outcome == SearchOutcome::Disproven).then_some(*pos);
                return Some(probe(SearchOutcome::Unknown, None, refuting));
            }
        }
        // All roots proven: read back the complete strategy.
        for pos in &roots {
            match self.extract_strategy_loaded(pos, tail) {
                Some(map) => strategy.extend(map),
                None => return Some(probe(SearchOutcome::Unknown, None, None)),
            }
        }
        let _ = self.save_checkpoint();
        if verify_strategy_map(start, target, &strategy) {
            Some(probe(SearchOutcome::Proven, Some(strategy), None))
        } else {
            Some(probe(SearchOutcome::Unknown, None, None))
        }
    }
}

// Deduplicate positions, first occurrence wins.
fn dedup(positions: Vec<Position>) -> Vec<Position> {
    let mut seen = std::collections::HashSet::with_hasher(FastBuildHasher::default());
    positions
        .into_iter()
        .filter(|pos| seen.insert(*pos))
        .collect()
}

// Manhattan distance from the gote king to the nearest sente
// piece: the fixed-prefix frontier ordering heuristic.
fn king_isolation(pos: &Position) -> i32 {
    let Some(king) = pos.king_square(GOTE) else {
        return 0;
    };
    let (kf, kr) = (file_of(king), rank_of(king));
    pos.board
        .iter()
        .enumerate()
        .filter(|&(_, &c)| c != 0 && cell_owner(c) == SENTE)
        .map(|(s, _)| (file_of(s) - kf).abs() + (rank_of(s) - kr).abs())
        .min()
        .unwrap_or(0)
}
