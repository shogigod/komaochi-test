//! CLI: solve one standard handicap, or all of them in order.

use komaochi_test::{
    Engine, MateSolver, ProofSearch, apply, handicap, legal_moves, mate_within_parallel, rollout,
    verify_dtm,
};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let names: Vec<&str> = match args.get(1).map(String::as_str) {
        Some("all") | None => vec!["19", "10", "fu-sanbyo"],
        Some(name) => vec![Box::leak(name.to_string().into_boxed_str())],
    };
    let max_depth: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(31);
    for name in names {
        let Some(mut pos) = handicap(name) else {
            eprintln!("unknown handicap: {name}");
            std::process::exit(2);
        };
        if let Ok(root) = std::env::var("ROOT_MOVE") {
            // Split search by the defender's first move.
            let mv = legal_moves(&pos)
                .into_iter()
                .find(|m| m.to_usi() == root)
                .expect("ROOT_MOVE must be legal");
            pos = apply(&pos, mv);
        }
        if std::env::var("ROLLOUT").is_ok() {
            let seeds: u64 = std::env::var("SEEDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(200);
            let start = Instant::now();
            let mut best: Option<Vec<komaochi_test::Move>> = None;
            let mut successes = 0u64;
            for seed in 0..seeds {
                if let Some(line) = rollout(&pos, seed, max_depth) {
                    successes += 1;
                    if best.as_ref().is_none_or(|b| line.len() < b.len()) {
                        best = Some(line);
                    }
                }
            }
            match best {
                Some(line) => {
                    let moves: Vec<String> = line.iter().map(|mv| mv.to_usi()).collect();
                    println!(
                        "handicap {name} rollout mate {} plies successes {successes}/{seeds} time {:.3}s pv {}",
                        line.len(),
                        start.elapsed().as_secs_f64(),
                        moves.join(" ")
                    );
                }
                None => println!(
                    "handicap {name} rollout no mate successes 0/{seeds} time {:.3}s",
                    start.elapsed().as_secs_f64()
                ),
            }
            continue;
        }
        if std::env::var("ENGINE").is_ok() {
            let start = Instant::now();
            let mut engine = Engine::new();
            let (score, pv) = engine.analyse(&pos, max_depth);
            let line: Vec<String> = pv.iter().map(|mv| mv.to_usi()).collect();
            println!(
                "handicap {name} score {score} nodes {} time {:.3}s pv {}",
                engine.nodes,
                start.elapsed().as_secs_f64(),
                line.join(" ")
            );
            continue;
        }
        if std::env::var("PROVE").is_ok() {
            let start = Instant::now();
            let mut proof = ProofSearch::new();
            let proven = proof.prove(&pos);
            println!(
                "handicap {name} proven {proven} nodes {} time {:.3}s",
                proof.nodes,
                start.elapsed().as_secs_f64()
            );
            continue;
        }
        if std::env::var("PAR").is_ok() {
            let start = Instant::now();
            let (mate, nodes) = mate_within_parallel(&pos, max_depth);
            println!(
                "handicap {name} mate_within {max_depth} {mate} nodes {nodes} time {:.3}s",
                start.elapsed().as_secs_f64()
            );
            continue;
        }
        let start = Instant::now();
        let mut solver = MateSolver::new();
        if std::env::var("RESTRICT").is_ok() {
            solver.restrict_attacker = true;
        }
        if let Ok(cand) = std::env::var("CAND") {
            solver.candidate_limit = cand.parse().unwrap_or(0);
        }
        if let Ok(path) = std::env::var("CHECKPOINT") {
            solver.checkpoint_path = Some(path.into());
            solver.checkpoint_interval = std::env::var("CHECKPOINT_NODES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(50_000_000);
        }
        if let Ok(nodes) = std::env::var("NODES") {
            solver.node_limit = nodes.parse().unwrap_or(0);
        }
        // ONLY=1 seeks a proof directly at the target depth,
        // the only sane mode under a candidate limit.
        let dtm = if std::env::var("ONLY").is_ok() {
            solver.prove_within(&pos, max_depth).then_some(max_depth)
        } else {
            solver.solve(&pos, max_depth)
        };
        let elapsed = start.elapsed().as_secs_f64();
        match dtm {
            Some(dtm) => {
                // PV extraction re-searches; the node cap was
                // for the proof attempt, not for reading it back.
                solver.node_limit = 0;
                solver.aborted = false;
                let pv = solver.principal_variation(&pos, dtm);
                let line: Vec<String> = pv.iter().map(|mv| mv.to_usi()).collect();
                // A candidate-limited proof is a strategy upper
                // bound; exact verification is a separate search.
                let verified = if solver.candidate_limit > 0 {
                    "candidate-strategy".to_string()
                } else {
                    verify_dtm(&pos, dtm).to_string()
                };
                println!(
                    "handicap {name} sfen {} dtm {dtm} nodes {} time {elapsed:.3}s verified {verified} pv {}",
                    pos.to_sfen(),
                    solver.nodes,
                    line.join(" ")
                );
            }
            None => println!(
                "handicap {name} sfen {} dtm >{max_depth} nodes {} table {} aborted {} time {elapsed:.3}s",
                pos.to_sfen(),
                solver.nodes,
                solver.table_len(),
                solver.aborted
            ),
        }
    }
}
