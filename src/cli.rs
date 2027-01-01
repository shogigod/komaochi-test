//! Command-line interface: argument and environment parsing,
//! mode dispatch, result printing. Logic lives in the solver.

use crate::{
    Certificate, Engine, MateSolver, Move, ParallelConfig, SearchOutcome, apply, audit_strategy,
    certificate_json, handicap, legal_moves, mate_within_parallel, require_checkpoint_or_exit,
    rollout, verify_dtm,
};
use std::time::Instant;

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let names: Vec<&str> = match args.get(1).map(String::as_str) {
        Some("all") | None => vec!["19", "10", "fu-sanbyo"],
        Some(name) => vec![Box::leak(name.to_string().into_boxed_str())],
    };
    let max_depth: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(31);
    // Checkpoint gate: exact search is a long program and
    // refuses to start without CHECKPOINT (see
    // checkpoint_env.rs). ROLLOUT/ENGINE are heuristic short
    // probes with no resumable state, capped below instead;
    // PROVE already refuses outright.
    let heuristic = std::env::var("ROLLOUT").is_ok() || std::env::var("ENGINE").is_ok();
    let checkpoint = if heuristic || std::env::var("PROVE").is_ok() {
        None
    } else {
        Some(require_checkpoint_or_exit(50_000_000))
    };
    for name in names {
        let Some(mut pos) = handicap(name) else {
            eprintln!("unknown handicap: {name}");
            std::process::exit(2);
        };
        let root_move = std::env::var("ROOT_MOVE").ok();
        if let Some(root) = &root_move {
            // Split search by the defender's first move.
            let mv = legal_moves(&pos)
                .into_iter()
                .find(|m| m.to_usi() == *root)
                .expect("ROOT_MOVE must be legal");
            pos = apply(&pos, mv);
        }
        if std::env::var("ROLLOUT").is_ok() {
            let seeds: u64 = std::env::var("SEEDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(200);
            // Short-probe cap: rollout state cannot resume, so
            // a long rollout is refused, not run checkpoint-free.
            if seeds > 2_000 {
                eprintln!("refusing to start: ROLLOUT SEEDS capped at 2000, got {seeds}");
                std::process::exit(2);
            }
            let start = Instant::now();
            let mut best: Option<Vec<Move>> = None;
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
            // Short-probe cap, as for ROLLOUT above.
            if max_depth > 12 {
                eprintln!(
                    "refusing to start: ENGINE depth capped at 12, got {max_depth}; \
                     long work uses the checkpointed exact solver"
                );
                std::process::exit(2);
            }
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
            // Plain df-pn is unfit for the bare king (see
            // proof.rs): unbounded cyclic graph, no heuristic
            // pn/dn, no attacker restriction or cost. Refuse
            // rather than rotate a toy search.
            eprintln!("PROVE disabled: plain df-pn unfit for bare king; see src/proof.rs");
            std::process::exit(2);
        }
        let start = Instant::now();
        let mut solver = MateSolver::new();
        if std::env::var("RESTRICT").is_ok() {
            solver.restrict_attacker = true;
        }
        if std::env::var("NOCAP").is_ok() {
            solver.no_defender_capture = true;
        }
        if let Ok(cand) = std::env::var("CAND") {
            solver.candidate_limit = cand.parse().unwrap_or(0);
        }
        if let Ok(axis) = std::env::var("AXIS") {
            solver.axis_mode = axis.parse().unwrap_or(1);
        }
        // TABLE_CAP is rounded down to a power-of-two bucket
        // count: the 20,000,000 default holds 16,777,216.
        if let Ok(cap) = std::env::var("TABLE_CAP") {
            solver.table_capacity = cap.parse().unwrap_or(solver.table_capacity);
        }
        // Guaranteed present by the gate above: this branch is
        // exact search, never a heuristic short probe.
        let checkpoint = checkpoint.as_ref().expect("checkpoint gate");
        solver.checkpoint_path = Some(checkpoint.path.clone());
        solver.checkpoint_interval = checkpoint.interval;
        if std::env::var("BEST").is_ok_and(|v| v == "0") {
            solver.use_best = false;
        }
        if std::env::var("HAND_STATS").is_ok() {
            solver.hand_stats = true;
        }
        if let Ok(nodes) = std::env::var("NODES") {
            solver.node_limit = nodes.parse().unwrap_or(0);
        }
        // GUIDE=usi,... orders the guide first per shitate ply.
        let guide_usi: Vec<String> = std::env::var("GUIDE")
            .map(|v| {
                v.split(',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        solver.guide_moves = guide_usi
            .iter()
            .map(|usi| Move::from_usi(usi).expect("GUIDE move must be USI"))
            .collect();
        solver.guide_admit = std::env::var("GUIDE_ADMIT").is_ok();
        solver.guide_only = std::env::var("GUIDE_ONLY").is_ok();
        if std::env::var("PAR").is_ok() {
            // Parallel root split with the same options as the
            // serial path; aborted threads report unknown,
            // never disproven.
            let config = ParallelConfig {
                axis_mode: solver.axis_mode,
                table_capacity: solver.table_capacity,
                guide_moves: solver.guide_moves.clone(),
                candidate_limit: solver.candidate_limit,
                guide_admit: solver.guide_admit,
                guide_only: solver.guide_only,
                restrict_attacker: solver.restrict_attacker,
                no_defender_capture: solver.no_defender_capture,
                node_limit: solver.node_limit,
                checkpoint_path: solver.checkpoint_path.clone(),
                checkpoint_interval: solver.checkpoint_interval,
            };
            let (mate, nodes) = mate_within_parallel(&pos, max_depth, &config);
            // Limited failure is unknown, never a disproof.
            let outcome = match mate {
                Some(true) => SearchOutcome::Proven,
                Some(false) if !solver.is_limited() => SearchOutcome::Disproven,
                _ => SearchOutcome::Unknown,
            };
            println!(
                "handicap {name} mate_within {max_depth} outcome {outcome} nodes {nodes} time {:.3}s",
                start.elapsed().as_secs_f64()
            );
            continue;
        }
        // ONLY=1 seeks a proof directly at the target depth,
        // the only sane mode under a candidate limit or
        // restriction; limited searches never deepen, because
        // their failures are unknown, not disproofs.
        let only_mode = std::env::var("ONLY").is_ok();
        let (dtm, outcome) = if only_mode || solver.is_limited() {
            let outcome = solver.prove_within(&pos, max_depth);
            (outcome.is_proven().then_some(max_depth), outcome)
        } else {
            match solver.solve(&pos, max_depth) {
                Some(dtm) => (Some(dtm), SearchOutcome::Proven),
                None if solver.aborted => (None, SearchOutcome::Unknown),
                None => (None, SearchOutcome::Disproven),
            }
        };
        let elapsed = start.elapsed().as_secs_f64();
        match dtm {
            Some(dtm) => {
                // PV extraction re-searches; the node cap was
                // for the proof attempt, not for reading it back.
                solver.node_limit = 0;
                solver.aborted = false;
                // Acceptance evidence for the proof: the
                // complete strategy, extracted and verified
                // against every defender reply. A proof that
                // cannot produce one is reported, not hidden.
                let strategy = solver.extract_strategy(&pos, dtm);
                let (strategy_entries, strategy_verified) = match &strategy {
                    Some(map) => (map.len(), true),
                    None => (0, false),
                };
                // STRATEGY_JSON=path writes the verified
                // strategy as a certificate for the independent
                // verifier (tools/verify_strategy.py).
                if let (Some(map), Ok(path)) = (&strategy, std::env::var("STRATEGY_JSON")) {
                    // A certificate names the handicap initial
                    // position; a ROOT_MOVE subtree is not one,
                    // and issuing it under the handicap name
                    // would be a false certificate.
                    if root_move.is_some() {
                        eprintln!("STRATEGY_JSON skipped: ROOT_MOVE is not the initial");
                    } else if let Some(audit) = audit_strategy(&pos, dtm, map) {
                        // Prune unreached entries: the verifier
                        // rejects padding.
                        let entries: Vec<(String, String)> = map
                            .iter()
                            .filter(|(p, _)| audit.reachable.contains(p))
                            .map(|(p, mv)| (p.to_sfen(), mv.to_usi()))
                            .collect();
                        let initial_sfen = pos.to_sfen();
                        let out = certificate_json(&Certificate {
                            handicap: name,
                            depth: dtm,
                            initial_sfen: &initial_sfen,
                            moves_label: "guide_shitate_moves",
                            moves: &guide_usi,
                            checkmate_terminals: audit.checkmate_terminals,
                            stalemate_terminals: audit.stalemate_terminals,
                            entries: &entries,
                        });
                        std::fs::write(&path, out).expect("write STRATEGY_JSON");
                    } else {
                        eprintln!("STRATEGY_JSON skipped: strategy audit failed");
                    }
                }
                // ONLY mode claims DTM <= dtm, not exact DTM:
                // the verified strategy is the acceptance
                // evidence, and PV/verify_dtm would re-search
                // exact subproblems (slowest defence, mate in
                // dtm-2) that the claim does not need.
                let pv = if only_mode {
                    Vec::new()
                } else {
                    solver.principal_variation(&pos, dtm)
                };
                let line: Vec<String> = pv.iter().map(|mv| mv.to_usi()).collect();
                // A limited proof is a strategy upper bound
                // (DTM <= dtm), not an exact DTM; exact
                // verification is a separate search.
                let verified = if solver.is_limited() {
                    "limited-strategy-upper-bound".to_string()
                } else if only_mode {
                    "strategy-upper-bound".to_string()
                } else {
                    verify_dtm(&pos, dtm).to_string()
                };
                println!(
                    "handicap {name} sfen {} outcome {outcome} dtm {dtm} nodes {} time {elapsed:.3}s verified {verified} strategy_entries {strategy_entries} strategy_verified {strategy_verified} pv {}",
                    pos.to_sfen(),
                    solver.nodes,
                    line.join(" ")
                );
            }
            // Only a disproven outcome licenses "dtm > depth";
            // unknown (limited failure or abort) says nothing.
            None => println!(
                "handicap {name} sfen {} outcome {outcome} depth {max_depth} nodes {} table {} aborted {} uwate_hand_nodes {} hand_variant_nodes {} hand_stats_nodes {} time {elapsed:.3}s",
                pos.to_sfen(),
                solver.nodes,
                solver.table_len(),
                solver.aborted,
                solver.uwate_hand_nodes,
                solver.hand_variant_nodes,
                solver.hand_stats_nodes
            ),
        }
    }
}
