//! Legal-move enumeration for differential checking:
//! SFEN lines on stdin, sorted USI moves on stdout, one
//! line per position. The independent Python move generator
//! (tools/verify_strategy.py) is compared against this by
//! tools/differential_movegen.py, so a movegen defect shared
//! by solver and certificate test cannot hide.

use komaochi_test::{Position, legal_moves};
use std::io::BufRead;

fn main() {
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.expect("read stdin");
        let sfen = line.trim();
        if sfen.is_empty() {
            continue;
        }
        // Strict parse: a malformed SFEN is an error, never a
        // silently repaired position with plausible moves.
        let Some(pos) = Position::from_sfen(sfen) else {
            eprintln!("bad SFEN: {sfen}");
            std::process::exit(2);
        };
        let mut usi: Vec<String> = legal_moves(&pos).iter().map(|mv| mv.to_usi()).collect();
        usi.sort();
        println!("{}", usi.join(" "));
    }
}
