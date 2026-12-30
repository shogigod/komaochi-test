//! Formal benchmark: fixed positions, expected results from
//! rules and known values. Prints one row per case per run.
//! Checkpoint-gate exemption: cases are fixed in code and a
//! loaded checkpoint would contaminate node counts, so this
//! binary must never read CHECKPOINT or grow into a search
//! entry point; long work belongs in the gated solver.
use komaochi_test::{
    GOLD, KING, KNIGHT, MateSolver, Move, Position, ROOK, SHITATE, SearchOutcome, UWATE, cell,
    handicap, sq, verify_strategy_map,
};
use std::time::Instant;

fn run(name: &str, expected: SearchOutcome, f: impl Fn() -> (SearchOutcome, u64, usize)) {
    // Optional case filter and run count from argv, so one
    // technique can be measured without the long cases. A
    // leading `=` means exact match: substring alone cannot
    // select 19-exact-depth12 without its -cap256k sibling.
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        let filter = &args[1];
        let selected = match filter.strip_prefix('=') {
            Some(exact) => name == exact,
            None => name.contains(filter.as_str()),
        };
        if !selected {
            return;
        }
    }
    let runs: u32 = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(3);
    let mut times = Vec::new();
    let mut last = (expected, 0u64, 0usize);
    for i in 0..runs {
        let start = Instant::now();
        let (result, nodes, table) = f();
        let secs = start.elapsed().as_secs_f64();
        times.push(secs);
        last = (result, nodes, table);
        println!(
            "{name} run{i} expected={expected} result={result} ok={} nodes={nodes} table={table} secs={secs:.3} nps={:.0}",
            result == expected,
            nodes as f64 / secs
        );
    }
    // Median summary: the formal row value, so transcription
    // into BENCHMARKS.md needs no mental arithmetic.
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = times[times.len() / 2];
    println!(
        "{name} median expected={expected} result={} ok={} nodes={} table={} secs={median:.3} nps={:.0}",
        last.0,
        last.0 == expected,
        last.1,
        last.2,
        last.1 as f64 / median
    );
}

// Ablation toggles from the environment, shared by every
// search case so a technique adopted on one handicap is
// re-measured on the others by the same switch: AXIS=n,
// MATE1=0, NOSTORE1, BEST=0. THREADS is read separately
// because it changes the entry point, not a solver field.
fn apply_ablation(solver: &mut MateSolver) {
    if let Ok(v) = std::env::var("AXIS") {
        solver.axis_mode = v.parse().unwrap_or(3);
    }
    if std::env::var("MATE1").is_ok_and(|v| v == "0") {
        solver.mate1_analytic = false;
    }
    if std::env::var("NOSTORE1").is_ok() {
        solver.store_depth1 = false;
    }
    if std::env::var("BEST").is_ok_and(|v| v == "0") {
        solver.use_best = false;
    }
    if std::env::var("HAND_STATS").is_ok() {
        solver.hand_stats = true;
    }
}

// Serial or Lazy SMP by THREADS, same case either way.
fn prove(solver: &mut MateSolver, pos: &Position, depth: u32) -> SearchOutcome {
    let threads: usize = std::env::var("THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if threads >= 1 {
        solver.prove_within_smp(pos, depth, threads)
    } else {
        solver.prove_within(pos, depth)
    }
}

fn main() {
    // 19-piece exact disproof at depth 9, 12, and 14.
    // THREADS>=1 runs the same case by Lazy SMP over a
    // shared table; nodes then sum every thread's work.
    for depth in [9u32, 12, 14] {
        run(
            &format!("19-exact-depth{depth}"),
            SearchOutcome::Disproven,
            || {
                let mut solver = MateSolver::new();
                apply_ablation(&mut solver);
                let pos = handicap("19").unwrap();
                let result = prove(&mut solver, &pos, depth);
                eprintln!(
                    "stats depth{depth} rep_prunes={} dirty_dropped_ge4={} uwate_hand_nodes={} hand_variant_nodes={} hand_stats_nodes={} mate1={:?} smp_thread_nodes={:?}",
                    solver.rep_prunes,
                    solver.dirty_dropped_ge4,
                    solver.uwate_hand_nodes,
                    solver.hand_variant_nodes,
                    solver.hand_stats_nodes,
                    solver.mate1_stats,
                    solver.smp_thread_nodes
                );
                (result, solver.nodes, solver.table_len())
            },
        );
    }
    // Next handicaps, exact depth 12 disproofs: the formal
    // cases every later technique must keep identical on
    // 10-piece and fu-sanbyo, not only on 19-piece.
    for name in ["10", "fu-sanbyo"] {
        run(
            &format!("{name}-exact-depth12"),
            SearchOutcome::Disproven,
            || {
                let mut solver = MateSolver::new();
                apply_ablation(&mut solver);
                let pos = handicap(name).unwrap();
                let result = prove(&mut solver, &pos, 12);
                (result, solver.nodes, solver.table_len())
            },
        );
    }
    // Capacity-bound exact depth 12: table replacement under
    // pressure, where clear-all loses every bound at once.
    run("19-exact-depth12-cap256k", SearchOutcome::Disproven, || {
        let mut solver = MateSolver::new();
        solver.table_capacity = 262_144;
        let pos = handicap("19").unwrap();
        let result = solver.prove_within(&pos, 12);
        (result, solver.nodes, solver.table_len())
    });
    // Candidate strategy CAND=8 depth 16: known failure,
    // which is unknown, never a disproof.
    run("19-cand8-depth16", SearchOutcome::Unknown, || {
        let mut solver = MateSolver::new();
        apply_ablation(&mut solver);
        solver.candidate_limit = 8;
        let pos = handicap("19").unwrap();
        let result = prove(&mut solver, &pos, 16);
        (result, solver.nodes, solver.table_len())
    });
    // Restricted strategy depth 16: known failure (unknown).
    run("19-restrict-depth16", SearchOutcome::Unknown, || {
        let mut solver = MateSolver::new();
        solver.restrict_attacker = true;
        let pos = handicap("19").unwrap();
        let result = solver.prove_within(&pos, 16);
        (result, solver.nodes, solver.table_len())
    });
    // Guided exact depth 18: published sequence ordered
    // first, every move still tried, node cap 10M. Aborted
    // at the cap is unknown; a proof here would be DTM <= 18
    // and must change this expectation deliberately.
    run("19-guided-depth18-cap10m", SearchOutcome::Unknown, || {
        let mut solver = MateSolver::new();
        solver.node_limit = 10_000_000;
        solver.guide_moves = [
            "2h7h", "7g7f", "7f7e", "7e7d", "7d7c+", "7c7b", "7h7c+", "8h3c+",
        ]
        .iter()
        .map(|usi| Move::from_usi(usi).unwrap())
        .collect();
        let pos = handicap("19").unwrap();
        let result = solver.prove_within(&pos, 18);
        (result, solver.nodes, solver.table_len())
    });
    // Fixed-prefix class at depth 18, first five published
    // moves fixed, exact solver tail: the class fails (a
    // frontier root is exactly not mate in the tail), which
    // is unknown for DTM, never a disproof. Pins solver-tail
    // frontier probing and shitate-root guide alignment.
    run("19-fixed5-depth18", SearchOutcome::Unknown, || {
        let mut solver = MateSolver::new();
        let pos = handicap("19").unwrap();
        let fixed = ["2h7h", "7g7f", "7f7e", "7e7d", "7d7c+"];
        let guide = ["7c7b", "7h7c+", "8h3c+"];
        let probe = solver
            .probe_fixed_prefix(&pos, &fixed, &guide, 18)
            .expect("fixed prefix legal");
        assert!(probe.refuting.is_some(), "class failure is exact");
        (probe.outcome, solver.nodes, solver.table_len())
    });
    // 10-piece guide class at depth 28, node cap 2M:
    // cand2+guide_admit tries up to three shitate moves and
    // pays two-ply candidate ranking per shitate node;
    // guide-only tries the legal guide alone. Both are
    // limited classes: failure/abort is unknown, a proof
    // would be DTM <= 28 and must change the expectation.
    for (name, guide_only) in [
        ("10-guide-cand2-depth28-cap2m", false),
        ("10-guideonly-depth28-cap2m", true),
    ] {
        run(name, SearchOutcome::Unknown, || {
            let mut solver = MateSolver::new();
            apply_ablation(&mut solver);
            solver.node_limit = 2_000_000;
            solver.candidate_limit = 2;
            solver.guide_admit = !guide_only;
            solver.guide_only = guide_only;
            solver.guide_moves = [
                "2h7h", "7g7f", "7f7e", "7e7d", "7d7c+", "7c7b", "7h7c+", "8h3c+",
            ]
            .iter()
            .map(|usi| Move::from_usi(usi).unwrap())
            .collect();
            let pos = handicap("10").unwrap();
            let result = prove(&mut solver, &pos, 28);
            (result, solver.nodes, solver.table_len())
        });
    }
    // Mate in one: gold drop mates, from the uchifuzume fixture.
    run("mate1-gold-drop", SearchOutcome::Proven, || {
        let mut pos = Position::empty();
        pos.board[sq(8, 0)] = cell(KING, UWATE, false);
        pos.board[sq(7, 2)] = cell(GOLD, SHITATE, false);
        pos.board[sq(6, 2)] = cell(KNIGHT, SHITATE, false);
        pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
        pos.hands[SHITATE as usize][(GOLD - 1) as usize] = 1;
        let mut solver = MateSolver::new();
        let result = solver.prove_within(&pos, 1);
        (result, solver.nodes, solver.table_len())
    });
    // Strategy extraction plus independent verification on
    // the branching mate fixture (king 5a, rook 1b, gold in
    // hand, uwate to move): two king replies, gold-drop mate
    // against each. Proven only if the extracted strategy
    // verifies against every defence.
    run("strategy-extract-verify", SearchOutcome::Proven, || {
        let mut pos = Position::empty();
        pos.board[sq(4, 0)] = cell(KING, UWATE, false);
        pos.board[sq(8, 1)] = cell(ROOK, SHITATE, false);
        pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
        pos.hands[SHITATE as usize][(GOLD - 1) as usize] = 1;
        pos.turn = UWATE;
        let mut solver = MateSolver::new();
        solver.candidate_limit = 1;
        let result = match solver.extract_strategy(&pos, 2) {
            Some(strategy) if strategy.len() == 2 && verify_strategy_map(&pos, 2, &strategy) => {
                SearchOutcome::Proven
            }
            _ => SearchOutcome::Unknown,
        };
        (result, solver.nodes, solver.table_len())
    });
}
