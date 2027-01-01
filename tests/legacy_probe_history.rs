//! History-heuristic arms (2027-01-01 15:40 JST,
//! A5r): settling moves (attacker proof, defender
//! escape) accumulate depth^2 counts; ordering bonus
//! is weight * log2(count). Defender weights plateau
//! (A5n) and TT best is per-position only, so cross-
//! position move popularity is untested information.
//! Same logged d=10 SFEN prefix as legacy_probe.rs,
//! shared cap-4M table per arm, current defaults
//! (weights [40,30,15,8], check 40). Weight 0 must
//! reproduce 7,711,287 nodes on probes 1-4.
//! Result: weight 400 nodes 6,549,332 (probes 1-4,
//! -15.1%), 9,112,527 (5-8, -22.5% vs 11,763,693),
//! 8,124,571 (held-out 9-16, -33.3% vs 12,175,440);
//! 300/600/800 worse on scanned sets. Default 400.
//! Run: LEGACY_PROBE_N=4 cargo test --release --test
//! legacy_probe_history -- --ignored --nocapture
use komaochi_test::{MateSolver, Position, SearchOutcome};
use std::time::Instant;

const SFENS: &[&str] = &[
    "6+B2/9/9/9/9/P3k4/1PPP1PPPP/7RL/LNSGKGSN1 w p",
    "6+B2/9/9/9/9/PP2k4/2PP1PPPP/7R1/LNSGKGSNL w p",
    "6+B2/9/9/9/9/P1P1k4/1P1P1PPPP/7R1/LNSGKGSNL w p",
    "6+B2/9/9/9/9/P3kP3/1PPP2PPP/7R1/LNSGKGSNL w p",
    "6+B2/9/9/9/9/P3k1P2/1PPP1P1PP/7R1/LNSGKGSNL w p",
    "6+B2/9/9/9/9/P3k2P1/1PPP1PP1P/7R1/LNSGKGSNL w p",
    "6+B2/9/9/9/9/P3k3P/1PPP1PPP1/7R1/LNSGKGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/4R4/LNSGKGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/4K2R1/LNSG1GSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/3S3R1/LN1GKGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/3G3R1/LNS1KGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/3K3R1/LNSG1GSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/5K1R1/LNSG1GSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/5G1R1/LNSGK1SNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/5S1R1/LNSGKG1NL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/2S4R1/LN1GKGSNL w p",
];

#[test]
#[ignore]
fn legacy_probe_history() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let offset: usize = std::env::var("LEGACY_PROBE_OFFSET")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let weights: Vec<i32> = std::env::var("LEGACY_PROBE_HISTORY")
        .unwrap_or_else(|_| "0,10,30,100".into())
        .split(',').filter_map(|v| v.parse().ok()).collect();
    for weight in weights {
        let mut solver = MateSolver::new();
        solver.table_capacity = 4_194_304;
        solver.history_weight = weight;
        let t = Instant::now();
        for (i, sfen) in SFENS.iter().skip(offset).take(n).enumerate() {
            let pos = Position::from_sfen(sfen).expect("sfen");
            let before = solver.nodes;
            let out = solver.prove_within(&pos, 10);
            assert_eq!(out, SearchOutcome::Disproven, "probe {i}");
            eprintln!("  history={weight} probe={i} nodes={}",
                solver.nodes - before);
        }
        eprintln!("arm history={weight} n={n} offset={offset} \
            nodes={} table_len={} secs={:.2}",
            solver.nodes, solver.table_len(),
            t.elapsed().as_secs_f64());
    }
}
