//! Checkpointed cooperative enumeration entry point.
//!
//! Usage: `CHECKPOINT=<path> cooperative <target-file>
//! <max-stages|-> <template,template,...>`. The checkpoint
//! gate refuses to start without `CHECKPOINT` outside the
//! repo and `/tmp`; the frontier and accumulators are saved
//! after every stage, and rerunning the same guide resumes
//! from the saved frontier, so an enumeration longer than
//! one slot spans slots instead of restarting. Templates
//! are comma-separated finishing stages (`|` alternatives
//! inside a stage need shell quoting).

use komaochi_test::{enumerate_sideways_guide_finish_checkpointed, require_checkpoint_or_exit};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        eprintln!("usage: cooperative <target-file> <max-stages|-> <template,template,...>");
        std::process::exit(2);
    }
    let target: u8 = args[0].parse().unwrap_or_else(|_| {
        eprintln!("bad target file: {}", args[0]);
        std::process::exit(2);
    });
    let max_stages = if args[1] == "-" {
        None
    } else {
        Some(args[1].parse().unwrap_or_else(|_| {
            eprintln!("bad max-stages: {}", args[1]);
            std::process::exit(2);
        }))
    };
    let finish: Vec<&str> = if args[2].is_empty() {
        Vec::new()
    } else {
        args[2].split(',').collect()
    };
    // Stage-boundary saves; the node interval is unused by
    // this entry point, so the gate default is 1.
    let checkpoint = require_checkpoint_or_exit(1);
    let started = std::time::Instant::now();
    // Rerun across spill boundaries: a call returning
    // incomplete with stages to spare saved a frontier
    // over the shard threshold, and the next call expands
    // it sharded from disk. Stage budget is honoured
    // across calls via stages_done.
    let mut remaining = max_stages;
    loop {
        match enumerate_sideways_guide_finish_checkpointed(
            target,
            &finish,
            &checkpoint.path,
            remaining,
        ) {
            Ok(outcome) => {
                if let Some(left) = remaining {
                    remaining = Some(left.saturating_sub(outcome.stages_done));
                }
                let done = outcome.complete || remaining == Some(0);
                println!(
                    "complete={} next_ply={} frontier_states={} stages_done={} elapsed_s={:.2}",
                    outcome.complete,
                    outcome.next_ply,
                    outcome.frontier_states,
                    outcome.stages_done,
                    started.elapsed().as_secs_f64()
                );
                if done {
                    println!("{:?}", outcome.enumeration);
                    break;
                }
                if outcome.stages_done == 0 {
                    eprintln!("cooperative enumeration made no progress");
                    std::process::exit(1);
                }
            }
            Err(error) => {
                eprintln!("cooperative enumeration failed: {error}");
                std::process::exit(1);
            }
        }
    }
}
