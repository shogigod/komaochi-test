//! Fixed-prefix strategy-class probing.

use crate::{
    FastBuildHasher, MateSolver, Move, Position, SHITATE, SearchOutcome, Strategy, UWATE, apply,
    cell_owner, file_of, legal_moves, rank_of, verify_strategy_map,
};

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
        // Hardest first: king farthest from any shitate piece is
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

// Manhattan distance from the uwate king to the nearest shitate
// piece: the fixed-prefix frontier ordering heuristic.
fn king_isolation(pos: &Position) -> i32 {
    let Some(king) = pos.king_square(UWATE) else {
        return 0;
    };
    let (kf, kr) = (file_of(king), rank_of(king));
    pos.board
        .iter()
        .enumerate()
        .filter(|&(_, &c)| c != 0 && cell_owner(c) == SHITATE)
        .map(|(s, _)| (file_of(s) - kf).abs() + (rank_of(s) - kr).abs())
        .min()
        .unwrap_or(0)
}
