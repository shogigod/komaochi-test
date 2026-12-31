//! Enumerate every both-sides-optimal line at a known DTM
//! (HANDICAP, DTM, NODES, TABLE_CAP; checkpoint-gated, the
//! table checkpoint is the resume state across slots).
//! STRATEGY=<path> loads a certificate strategy JSON as an
//! ordering hint only; GUIDE=usi,... orders a fixed sequence.

use komaochi_test::{MateSolver, Move, Position, handicap, require_checkpoint_or_exit};

fn env_num<T: std::str::FromStr>(k: &str) -> Option<T> {
    std::env::var(k).ok().and_then(|v| v.parse().ok())
}

// Quoted strings of the certificate JSON, in order. Strategy
// entries are "<sfen>": "<usi>"; an SFEN is the quoted string
// containing '/' and a side-to-move field, its move follows.
fn load_strategy_hint(solver: &mut MateSolver, path: &str) {
    let text = std::fs::read_to_string(path).expect("STRATEGY file readable");
    let quoted: Vec<&str> = text.split('"').skip(1).step_by(2).collect();
    let mut loaded = 0usize;
    for pair in quoted.windows(2) {
        let (sfen, usi) = (pair[0], pair[1]);
        if sfen.contains('/') && (sfen.contains(" b ") || sfen.contains(" w ")) {
            if let (Some(pos), Some(mv)) = (Position::from_sfen(sfen), Move::from_usi(usi)) {
                solver.strategy_hint.insert(pos, mv);
                loaded += 1;
            }
        }
    }
    eprintln!("strategy hint: {loaded} entries from {path}");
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
    if let Some(threads) = env_num("THREADS") {
        solver.smp_threads = threads;
    }
    if let Some(seconds) = env_num::<u64>("SMP_SECONDS") {
        solver.smp_millis = seconds * 1000;
    }
    if let Some(cap) = env_num("TABLE_CAP") {
        solver.table_capacity = cap;
    }
    if let Ok(guide) = std::env::var("GUIDE") {
        solver.guide_moves = guide
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|usi| Move::from_usi(usi).expect("GUIDE move must be USI"))
            .collect();
    }
    if let Ok(path) = std::env::var("STRATEGY") {
        load_strategy_hint(&mut solver, &path);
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
