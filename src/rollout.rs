//! Randomised rollout lines and parallel mate search.

use crate::{
    FastBuildHasher, MateSolver, Move, Position, UWATE, apply, attacker_score, evaluate,
    legal_moves, mirror_canonical,
};
pub fn rollout(pos: &Position, seed: u64, max_plies: u32) -> Option<Vec<Move>> {
    // Xorshift64* deterministic generator.
    let mut state = seed.wrapping_add(0x9e3779b97f4a7c15);
    let mut next_rand = move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545f4914f6cdd1d)
    };
    let mut current = *pos;
    let mut line = Vec::new();
    let mut visited: std::collections::HashSet<Position, FastBuildHasher> =
        std::collections::HashSet::default();
    visited.insert(mirror_canonical(&current));
    for _ in 0..max_plies {
        let moves = legal_moves(&current);
        if moves.is_empty() {
            return (current.turn == UWATE).then_some(line);
        }
        let chosen = if current.turn == UWATE {
            // King escape: minimise shitate's evaluation, exploring
            // among replies within a small margin of the best.
            let scored: Vec<(i32, Move)> = moves
                .iter()
                .map(|&mv| {
                    let child = apply(&current, mv);
                    let mut score = evaluate(&child);
                    if visited.contains(&mirror_canonical(&child)) {
                        score -= 400;
                    }
                    (score, mv)
                })
                .collect();
            let best = scored.iter().map(|c| c.0).min().unwrap_or(0);
            let pool: Vec<Move> = scored
                .iter()
                .filter(|c| c.0 <= best + 60)
                .map(|c| c.1)
                .collect();
            pool[(next_rand() % pool.len() as u64) as usize]
        } else {
            // Attacker: worst king reply dominates, immediate
            // confinement and forcing character break ties.
            let king = current.king_square(UWATE);
            let mut scored: Vec<(i32, Move)> = moves
                .iter()
                .map(|&mv| {
                    let child = apply(&current, mv);
                    let replies = legal_moves(&child);
                    let score = if replies.is_empty() {
                        1_000_000
                    } else {
                        let worst = replies
                            .iter()
                            .map(|&reply| evaluate(&apply(&child, reply)))
                            .min()
                            .unwrap_or(0);
                        worst
                            + evaluate(&child) / 2
                            + attacker_score(&current, mv, &child, king) / 10
                    };
                    let score = if visited.contains(&mirror_canonical(&child)) {
                        score - 400
                    } else {
                        score
                    };
                    (score, mv)
                })
                .collect();
            scored.sort_unstable_by_key(|c| -c.0);
            if next_rand() % 100 < 15 && scored.len() > 1 {
                // Exploration among the leading candidates.
                let pool = scored.len().min(8);
                scored[(next_rand() % pool as u64) as usize].1
            } else {
                scored[0].1
            }
        };
        line.push(chosen);
        current = apply(&current, chosen);
        visited.insert(mirror_canonical(&current));
    }
    // Mate exactly on the final ply still counts.
    (legal_moves(&current).is_empty() && current.turn == UWATE).then_some(line)
}

// Parallel exact-depth check: root defender moves split across
// threads, each with its own transposition table (shared-TT
// design is recorded in RESEARCH.md; separate tables lose
// transposition merging, so this is a fallback, not the main
// exact path). Returns Some(mate) or None when a node cap
// aborted a thread: an aborted thread proves nothing, and
// reporting it as disproven was a bug. Mirror-duplicate root
// moves are checked once. Solver options are honoured.
pub struct ParallelConfig {
    pub axis_mode: u8,
    pub table_capacity: usize,
    pub guide_moves: Vec<Move>,
    // Limited-search options: failure is unknown, never a
    // disproof, in parallel exactly as in serial search.
    pub candidate_limit: usize,
    pub guide_admit: bool,
    pub guide_only: bool,
    pub restrict_attacker: bool,
    pub no_defender_capture: bool,
    pub node_limit: u64,
    pub checkpoint_path: Option<std::path::PathBuf>,
    pub checkpoint_interval: u64,
}
pub fn mate_within_parallel(
    pos: &Position,
    depth: u32,
    config: &ParallelConfig,
) -> (Option<bool>, u64) {
    let make_solver = |index: usize| {
        let mut solver = MateSolver::new();
        solver.axis_mode = config.axis_mode;
        solver.table_capacity = config.table_capacity;
        solver.guide_moves = config.guide_moves.clone();
        solver.candidate_limit = config.candidate_limit;
        solver.guide_admit = config.guide_admit;
        solver.guide_only = config.guide_only;
        solver.restrict_attacker = config.restrict_attacker;
        solver.no_defender_capture = config.no_defender_capture;
        solver.node_limit = config.node_limit;
        if let Some(path) = &config.checkpoint_path {
            let mut p = path.clone().into_os_string();
            p.push(format!(".par{index}"));
            solver.checkpoint_path = Some(p.into());
            solver.checkpoint_interval = config.checkpoint_interval;
        }
        solver
    };
    if pos.turn != UWATE || depth == 0 {
        let mut solver = make_solver(0);
        let result = solver.mate_within_root(pos, depth);
        return ((!solver.aborted).then_some(result), solver.nodes);
    }
    let mut seen: Vec<Position> = Vec::new();
    let mut children: Vec<Position> = Vec::new();
    for mv in legal_moves(pos) {
        let next = apply(pos, mv);
        let key = mirror_canonical(&next);
        if !seen.contains(&key) {
            seen.push(key);
            children.push(next);
        }
    }
    if children.is_empty() {
        return (Some(true), 1);
    }
    let results: Vec<(Option<bool>, u64)> = std::thread::scope(|scope| {
        let handles: Vec<_> = children
            .iter()
            .enumerate()
            .map(|(index, child)| {
                scope.spawn(move || {
                    let mut solver = make_solver(index);
                    if let Err(e) = solver.load_checkpoint() {
                        eprintln!("checkpoint load failed, ignoring file: {e}");
                    }
                    // Exact: iterative deepening fills the table
                    // with bounds pruning the exact-depth pass.
                    // Limited: one direct attempt at the target
                    // depth; solve_loaded is exact-only.
                    let result = if solver.is_limited() {
                        solver.mate_within_root(child, depth - 1)
                    } else {
                        solver.solve_loaded(child, depth - 1).is_some()
                    };
                    if let Err(e) = solver.save_checkpoint() {
                        eprintln!("checkpoint save failed: {e}");
                    }
                    ((!solver.aborted).then_some(result), solver.nodes)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let nodes = results.iter().map(|&(_, n)| n).sum();
    if results.iter().any(|&(r, _)| r == Some(false)) {
        (Some(false), nodes)
    } else if results.iter().all(|&(r, _)| r == Some(true)) {
        (Some(true), nodes)
    } else {
        (None, nodes)
    }
}
