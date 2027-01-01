//! Killer-move arms (2027-01-01 16:10 JST, A5u):
//! last two settling moves per remaining depth get
//! weight / weight/2 ordering bonus, on top of the
//! A5s history defaults (kind, power 3, weight 400).
//! History is global popularity; killers add recency
//! and depth specificity. Same logged d=10 SFENs and
//! shared cap-4M table per arm as legacy_probe.rs.
//! Weight 0 reproduces 4,582,684 nodes probes 1-4
//! (A5s exact). Result (16:10 JST run): 500/750/1000/
//! 1250/1500/2000/4000 = 4,563,600/4,602,069/4,527,238
//! (-1.2%)/5,669,226/4,718,464/6,523,517/6,184,470;
//! cliff above 1000. Held-out probes 9-12: 1000 =
//! 5,715,249 vs 0 = 5,343,118 (+7.0%). Combined
//! 1-4+9-12 +3.2%: rejected, default stays 0.
//! Run: LEGACY_PROBE_KILLER=0,1000 cargo test
//! --release --test legacy_probe_killer --
//! --ignored --nocapture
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
fn legacy_probe_killer() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let offset: usize = std::env::var("LEGACY_PROBE_OFFSET")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let arms: Vec<i32> = std::env::var("LEGACY_PROBE_KILLER")
        .unwrap_or_else(|_| "0,1000".into())
        .split(',').map(|v| v.parse().unwrap_or(0)).collect();
    for weight in arms {
        let mut solver = MateSolver::new();
        solver.table_capacity = 4_194_304;
        solver.killer_weight = weight;
        let t = Instant::now();
        for (i, sfen) in SFENS.iter().skip(offset).take(n).enumerate() {
            let pos = Position::from_sfen(sfen).expect("sfen");
            let before = solver.nodes;
            let out = solver.prove_within(&pos, 10);
            assert_eq!(out, SearchOutcome::Disproven, "probe {i}");
            eprintln!("  killer={weight} probe={i} nodes={}",
                solver.nodes - before);
        }
        eprintln!("arm killer={weight} n={n} offset={offset} \
            nodes={} table_len={} secs={:.2}",
            solver.nodes, solver.table_len(),
            t.elapsed().as_secs_f64());
    }
}
