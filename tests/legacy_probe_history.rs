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
//! A5s ablation (arms weight[:flags], a/d/k/pN):
//! probes 1-4: 400 exact 6,549,332; a-only 8,335,120,
//! d-only 8,048,809, kind 5,496,839, p0 6,457,746,
//! p1 5,669,214, p3 5,361,089, kind+p3 4,582,684
//! (-30.0%); 600:kp3 4,564,735 but held-out 9-16
//! 9,064,890 vs 400:kp3 7,933,854 (400: 8,124,571),
//! probes 5-8 400:kp3 8,454,229 (400: 9,112,527).
//! Combined 16: 20,970,767 vs 23,786,430 (-11.8%).
//! Defaults: kind key, power 3, weight 400, both sides.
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
    // Arms: weight[:flags], flags a/d = attacker-/
    // defender-only, k = kind key, pN = power N.
    let arms: Vec<String> = std::env::var("LEGACY_PROBE_HISTORY")
        .unwrap_or_else(|_| "0,400".into())
        .split(',').map(str::to_string).collect();
    for arm in arms {
        let (weight, flags) = match arm.split_once(':') {
            Some((w, f)) => (w.parse().unwrap_or(0), f.to_string()),
            None => (arm.parse().unwrap_or(0), String::new()),
        };
        let mut solver = MateSolver::new();
        solver.table_capacity = 4_194_304;
        solver.history_weight = weight;
        if flags.contains('a') { solver.history_sides = 1; }
        if flags.contains('d') { solver.history_sides = 2; }
        if flags.contains('k') { solver.history_kind = true; }
        if let Some(i) = flags.find('p') {
            solver.history_power =
                flags[i + 1..].parse().unwrap_or(2);
        }
        let t = Instant::now();
        for (i, sfen) in SFENS.iter().skip(offset).take(n).enumerate() {
            let pos = Position::from_sfen(sfen).expect("sfen");
            let before = solver.nodes;
            let out = solver.prove_within(&pos, 10);
            assert_eq!(out, SearchOutcome::Disproven, "probe {i}");
            eprintln!("  history={arm} probe={i} nodes={}",
                solver.nodes - before);
        }
        eprintln!("arm history={arm} n={n} offset={offset} \
            nodes={} table_len={} secs={:.2}",
            solver.nodes, solver.table_len(),
            t.elapsed().as_secs_f64());
    }
}
