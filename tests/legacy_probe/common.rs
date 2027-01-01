use komaochi_test::{MateSolver, Position, SearchOutcome};
use std::time::Instant;

pub const SFENS: &[&str] = &[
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
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/2G4R1/LNS1KGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/6GR1/LNSGK1SNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/6SR1/LNSGKG1NL w p",
    "9/7B1/9/9/9/P3k4/1PPP1PPPP/7R1/LNSGKGSNL w p",
    "9/9/8B/9/9/P3k4/1PPP1PPPP/7R1/LNSGKGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/5R3/LNSGKGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/3R5/LNSGKGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/L6R1/1NSGKGSNL w p",
    "6B2/9/9/9/9/P3k4/LPPP1PPPP/7R1/1NSGKGSNL w p",
    "6B2/9/9/9/9/P3k4/NPPP1PPPP/7R1/L1SGKGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/1S5R1/LN1GKGSNL w p",
    "6B2/9/9/9/9/P3k4/1PPP1PPPP/7RL/LNSGKGSN1 w p",
    "6B2/9/9/9/9/PP2k4/2PP1PPPP/7R1/LNSGKGSNL w p",
    "6B2/9/9/9/9/P1P1k4/1P1P1PPPP/7R1/LNSGKGSNL w p",
    "6B2/9/9/9/9/P3kP3/1PPP2PPP/7R1/LNSGKGSNL w p",
    "6B2/9/9/9/9/P3k1P2/1PPP1P1PP/7R1/LNSGKGSNL w p",
    "6B2/9/9/9/9/P3k2P1/1PPP1PP1P/7R1/LNSGKGSNL w p",
    "6B2/9/9/9/9/P3k3P/1PPP1PPP1/7R1/LNSGKGSNL w p",
    "9/9/9/9/9/P3kP3/BPPP2PPP/4R4/LNSGKGSNL w p",
    "9/9/9/9/9/P3kP3/BPPP2PPP/4G2R1/LNS1KGSNL w p",
    "9/9/9/9/9/P3kP3/BPPP2PPP/4K2R1/LNSG1GSNL w p",
    "9/9/9/9/9/P3kP3/BPPP2PPP/4G2R1/LNSGK1SNL w p",
    "9/9/9/9/9/P3kP3/BPPP2PPP/3S3R1/LN1GKGSNL w p",
    "9/9/9/9/9/P3kP3/BPPP2PPP/3G3R1/LNS1KGSNL w p",
    "9/9/9/9/9/P3kP3/BPPP2PPP/3K3R1/LNSG1GSNL w p",
    "9/9/9/9/9/P3kP3/BPPP2PPP/5S1R1/LNSGKG1NL w p",
];

pub fn arm(n: usize, cap: usize, shared: bool) -> (u64, usize) {
    arm_cfg(n, cap, shared, 3, true, true, 0, [200, 150, 80, 8])
}

pub fn arm_cfg(n: usize, cap: usize, shared: bool, axis: u8, best: bool, depth1: bool, attacker: u8, weights: [i32; 4]) -> (u64, usize) {
    arm_check(n, cap, shared, axis, best, depth1, attacker, weights, 0)
}
#[allow(clippy::too_many_arguments)]
pub fn arm_check(n: usize, cap: usize, shared: bool, axis: u8, best: bool, depth1: bool, attacker: u8, weights: [i32; 4], check: i32) -> (u64, usize) {
    arm_defender(n, cap, shared, axis, best, depth1, attacker, weights, check, [500, 20, 20, 5])
}
#[allow(clippy::too_many_arguments)]
pub fn arm_defender(n: usize, cap: usize, shared: bool, axis: u8, best: bool, depth1: bool, attacker: u8, weights: [i32; 4], check: i32, defender: [i32; 4]) -> (u64, usize) {
    let mut solver = MateSolver::new();
    solver.table_capacity = cap;
    solver.axis_mode = axis;
    solver.use_best = best;
    solver.store_depth1 = depth1;
    solver.attacker_order_mode = attacker;
    solver.attacker_weights = weights;
    solver.attacker_check_weight = check;
    solver.defender_weights = defender;
    solver.counter_weight = std::env::var("LEGACY_PROBE_COUNTER")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let t = Instant::now();
    let mut proven = 0usize;
    let offset: usize = std::env::var("LEGACY_PROBE_OFFSET")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    for (i, sfen) in SFENS.iter().skip(offset).take(n).enumerate() {
        if !shared {
            solver = MateSolver::new();
            solver.table_capacity = cap;
            solver.axis_mode = axis;
            solver.use_best = best;
            solver.store_depth1 = depth1;
            solver.attacker_order_mode = attacker;
            solver.attacker_weights = weights;
            solver.attacker_check_weight = check;
            solver.defender_weights = defender;
    solver.counter_weight = std::env::var("LEGACY_PROBE_COUNTER")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
        let pos = Position::from_sfen(sfen).expect("sfen");
        let before = solver.nodes;
        // prove_within, not prove_within_loaded: only the
        // former syncs table_capacity into the table
        // (checkpoint path is None, so no IO happens).
        // LEGACY_PROBE_SMP>1: Lazy SMP arm (A5q).
        let smp: usize = std::env::var("LEGACY_PROBE_SMP")
            .ok().and_then(|v| v.parse().ok()).unwrap_or(1);
        let out = if smp > 1 {
            solver.prove_within_smp(&pos, 10, smp)
        } else {
            solver.prove_within(&pos, 10)
        };
        assert_eq!(out, SearchOutcome::Disproven, "probe {i}");
        assert!(solver.table_len() <= cap, "cap not applied");
        proven += usize::from(out.is_proven());
        eprintln!("  cap={cap} shared={shared} probe={i} \
            nodes={} table_len={}",
            solver.nodes - before, solver.table_len());
    }
    eprintln!("arm cap={cap} shared={shared} axis={axis} best={best} depth1={depth1} attacker={attacker} weights={weights:?} check={check} defender={defender:?} n={n} \
        nodes={} table_len={} secs={:.2}",
        solver.nodes, solver.table_len(),
        t.elapsed().as_secs_f64());
    (solver.nodes, proven)
}

