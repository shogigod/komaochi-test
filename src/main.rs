//! CLI: solve one standard handicap, or all of them in order.

use komaochi_test::{MateSolver, handicap, verify_dtm};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let names: Vec<&str> = match args.get(1).map(String::as_str) {
        Some("all") | None => vec!["19", "10", "fu-sanbyo"],
        Some(name) => vec![Box::leak(name.to_string().into_boxed_str())],
    };
    let max_depth: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(31);
    for name in names {
        let Some(pos) = handicap(name) else {
            eprintln!("unknown handicap: {name}");
            std::process::exit(2);
        };
        let start = Instant::now();
        let mut solver = MateSolver::new();
        let dtm = solver.solve(&pos, max_depth);
        let elapsed = start.elapsed().as_secs_f64();
        match dtm {
            Some(dtm) => {
                let pv = solver.principal_variation(&pos, dtm);
                let line: Vec<String> = pv.iter().map(|mv| mv.to_usi()).collect();
                let verified = verify_dtm(&pos, dtm);
                println!(
                    "handicap {name} sfen {} dtm {dtm} nodes {} time {elapsed:.3}s verified {verified} pv {}",
                    pos.to_sfen(),
                    solver.nodes,
                    line.join(" ")
                );
            }
            None => println!(
                "handicap {name} sfen {} dtm >{max_depth} nodes {} time {elapsed:.3}s",
                pos.to_sfen(),
                solver.nodes
            ),
        }
    }
}
