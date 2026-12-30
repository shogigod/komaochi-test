//! Disabled df-pn reference; see RESEARCH.md.

use crate::{Move, Position, SHITATE, UWATE, apply, legal_moves, mirror_canonical};
// Plain df-pn, kept for reference only: unfit for the bare
// king as written. The graph is unbounded and cyclic (king
// shuttles repeat positions; in-progress nodes are unmarked,
// so search can recurse through a cycle), pn/dn initialise
// to (1, 1) with no confinement heuristic, and there is no
// brinkmate attacker restriction, non-checking-move cost, or
// defender-pass threat test. Do not run it on a handicap
// position; the CLI refuses. A usable proof search needs a
// depth bound in the key plus df-pn+ initialisation and the
// brinkmate formulation in RESEARCH.md first.
pub struct ProofSearch {
    pub nodes: u64,
    pub(crate) table: std::collections::HashMap<Position, (u64, u64)>,
}

const INF: u64 = 1_000_000_000;

impl ProofSearch {
    pub fn new() -> ProofSearch {
        ProofSearch {
            nodes: 0,
            table: std::collections::HashMap::new(),
        }
    }

    // Proof and disproof numbers of a position.
    fn numbers(&mut self, pos: &Position) -> (u64, u64) {
        let moves = legal_moves(pos);
        if moves.is_empty() {
            return if pos.turn == UWATE {
                (0, INF)
            } else {
                (INF, 0)
            };
        }
        if let Some(&pair) = self.table.get(&mirror_canonical(pos)) {
            return pair;
        }
        (1, 1)
    }

    // Depth-first proof-number search with thresholds.
    fn search(&mut self, pos: &Position, pn_limit: u64, dn_limit: u64) -> (u64, u64) {
        self.nodes += 1;
        let (mut pn, mut dn) = self.numbers(pos);
        if pn == 0 || dn == 0 || pn >= pn_limit || dn >= dn_limit {
            return (pn, dn);
        }
        let moves = legal_moves(pos);
        loop {
            // Expand the most promising child.
            let mut children: Vec<(Move, Position, u64, u64)> = moves
                .iter()
                .map(|&mv| {
                    let next = apply(pos, mv);
                    let (cpn, cdn) = self.numbers(&next);
                    (mv, next, cpn, cdn)
                })
                .collect();
            if pos.turn == SHITATE {
                // OR node: pn = min child pn, dn = sum child dn.
                children.sort_unstable_by_key(|c| c.2);
                pn = children.iter().map(|c| c.2).min().unwrap_or(INF);
                dn = children.iter().map(|c| c.3).sum::<u64>().min(INF);
                if pn == 0 || dn == 0 || pn >= pn_limit || dn >= dn_limit {
                    break;
                }
                let second = children.get(1).map(|c| c.2).unwrap_or(INF);
                let child_pn_limit = pn_limit.min(second.saturating_add(1));
                let child_dn_limit = dn_limit.saturating_sub(dn - children[0].3);
                let next = children[0].1;
                self.search(&next, child_pn_limit, child_dn_limit);
            } else {
                // AND node: pn = sum child pn, dn = min child dn.
                children.sort_unstable_by_key(|c| c.3);
                pn = children.iter().map(|c| c.2).sum::<u64>().min(INF);
                dn = children.iter().map(|c| c.3).min().unwrap_or(INF);
                if pn == 0 || dn == 0 || pn >= pn_limit || dn >= dn_limit {
                    break;
                }
                let second = children.get(1).map(|c| c.3).unwrap_or(INF);
                let child_dn_limit = dn_limit.min(second.saturating_add(1));
                let child_pn_limit = pn_limit.saturating_sub(pn - children[0].2);
                let next = children[0].1;
                self.search(&next, child_pn_limit, child_dn_limit);
            }
        }
        self.table.insert(mirror_canonical(pos), (pn, dn));
        (pn, dn)
    }

    // Mate exists? Returns proof numbers at the root.
    pub fn prove(&mut self, pos: &Position) -> bool {
        let (pn, _dn) = self.search(pos, INF, INF);
        pn == 0
    }
}

impl Default for ProofSearch {
    fn default() -> Self {
        Self::new()
    }
}

// Heuristic evaluation from shitate's perspective: material, uwate
// king confinement (covered or off-board neighbour squares, edge
// and corner proximity), and attacker pieces near the uwate king.
// Guidance for finding a mate line; exactness comes from the
// bounded proof search, never from this score.
