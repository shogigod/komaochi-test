//! Line enumeration under a fixed shitate strategy.

use crate::{FastBuildHasher, Move, Position, SHITATE, UWATE, Strategy, apply, legal_moves};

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
