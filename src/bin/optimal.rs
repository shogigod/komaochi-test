//! Enumerate every both-sides-optimal line at a known DTM
//! (HANDICAP, DTM, NODES, TABLE_CAP; checkpoint-gated, the
//! table checkpoint is the resume state across slots).

use komaochi_test::{MateSolver, handicap, require_checkpoint_or_exit};

fn env_num<T: std::str::FromStr>(k: &str) -> Option<T> {
    std::env::var(k).ok().and_then(|v| v.parse().ok())
}

fn main() {
    let checkpoint = require_checkpoint_or_exit(5_000_000);
    let name = std::env::var("HANDICAP").unwrap_or_else(|_| "19".to_string());
    let dtm: u32 = env_num("DTM").unwrap_or(20);
    let start = handicap(&name).expect("known handicap");
    let mut solver = MateSolver::new();
    solver.checkpoint_path = Some(checkpoint.path);
    solver.checkpoint_interval = checkpoint.interval;
    solver.node_limit = env_num("NODES").unwrap_or(0);
    if let Some(cap) = env_num("TABLE_CAP") {
        solver.table_capacity = cap;
    }
    match solver.optimal_lines(&start, dtm) {
        Some(lines) => {
            eprintln!(
                "optimal lines: {} nodes={} table={}",
                lines.len(),
                solver.nodes,
                solver.table_len()
            );
            for line in &lines {
                let usi: Vec<String> = line.iter().map(|mv| mv.to_usi()).collect();
                println!("{}", usi.join(" "));
            }
        }
        None => {
            eprintln!(
                "optimal enumeration incomplete: aborted={} nodes={} table={}",
                solver.aborted,
                solver.nodes,
                solver.table_len()
            );
            std::process::exit(1);
        }
    }
}
