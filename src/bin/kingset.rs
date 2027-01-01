//! King-Set exact search: bench / exact18 re-proof / optimal.
//! Usage: kingset <depth> [optimal|count-dag|rem19-bench]
//! Env: KINGSET_TT_MB shallow d=3..4 (default 1792),
//! KINGSET_DEEP_MB d>=5 (512), KINGSET_D2_MB (384),
//! CHECKPOINT (required, streaming TT save/load/resume). KINGSET_LEGACY_CAP entries.
//! rem19-bench: KINGSET_BENCH_CANDIDATES (default
//! 9g9f,8g8f,2h7h), KINGSET_BENCH_TOTAL_SECS (300),
//! KINGSET_BENCH_CANDIDATE_SECS (180),
//! KINGSET_BENCH_BUNDLE_DEPTH (17),
//! KINGSET_BENCH_SKIP_BUNDLE (0), STRATEGY_JSON seed.
use komaochi_test::{KingSet, KingSetConfig, Position, Rem19BenchConfig, apply, audit_strategy, bit, handicap, legal_moves, parse_strategy_json, require_checkpoint_or_exit};
use std::io::{BufWriter, Write};
use std::time::Instant;
fn env_mb(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}
fn report(tag: &str, ks: &KingSet, t: Instant) {
    let (main, deep, d2) = ks.tt_capacity_bytes();
    let (ev_main, ev_deep, ev_d2) = ks.tt_evictions_split();
    eprintln!("{tag} calls={} tt_main={}/{}MiB tt_deep={}/{}MiB tt_d2={}/{}MiB evictions={} evictions_main={} evictions_deep={} evictions_d2={} tt_hits={} fallbacks={} fallback_secs={:.3} fallback_ratio={:.3} legacy_max={} fallback_cache={} dominance={}/{} safe_d1_skips={} calls_by_d={:?} secs={:.3}",
        ks.stats.calls, ks.tt_len(), main >> 20, ks.tt_deep_len(), deep >> 20,
        ks.tt_d2_len(), d2 >> 20,
        ks.tt_evictions(), ev_main, ev_deep, ev_d2, ks.stats.tt_hits,
        ks.stats.fallbacks, ks.stats.fallback_secs,
        ks.stats.fallback_secs / t.elapsed().as_secs_f64().max(1e-9),
        ks.legacy_table_max_entries(), ks.fallback_cache_len(), ks.stats.dominance_skips, ks.stats.dominance_checks, ks.stats.safe_d1_skips,
        &ks.stats.calls_by_d[..21], t.elapsed().as_secs_f64());
}
fn env_secs(name: &str, default: f64) -> f64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}
/// Optional audited strategy certificate seeds the
/// strategy reply at each rem=19 node with ub=18, so
/// enumeration never re-proves that candidate.
fn seed_strategy(ks: &mut KingSet, start: &Position) {
    if let Ok(path) = std::env::var("STRATEGY_JSON") {
        let text = std::fs::read_to_string(&path).expect("strategy json read");
        let strategy = parse_strategy_json(&text).expect("strategy json parse");
        let audit = audit_strategy(start, 20, &strategy)
            .expect("strategy certificate audit failed");
        eprintln!("strategy seeded: entries={} checkmate_terminals={} stalemate_terminals={}",
            strategy.len(), audit.checkmate_terminals, audit.stalemate_terminals);
        for mv in legal_moves(start) {
            let node = apply(start, mv);
            if let Some(&reply) = strategy.get(&node) {
                ks.seed_bound(&apply(&node, reply), 18);
            }
        }
    }
}
fn main() {
    let checkpoint = require_checkpoint_or_exit(50_000_000);
    let depth: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(12);
    let mode = std::env::args().nth(2); let optimal = mode.as_deref() == Some("optimal"); let count_dag = mode.as_deref() == Some("count-dag"); let rem19_bench = mode.as_deref() == Some("rem19-bench");
    let start = handicap("19").unwrap();
    let cfg = KingSetConfig {
        main_tt_bytes: env_mb("KINGSET_TT_MB", 1792) << 20,
        deep_tt_bytes: env_mb("KINGSET_DEEP_MB", 512) << 20,
        d2_tt_bytes: env_mb("KINGSET_D2_MB", 384) << 20,
        legacy_table_capacity: env_mb("KINGSET_LEGACY_CAP", 16_777_216),
        fallback_cache_cap: env_mb("KINGSET_FALLBACK_CAP", usize::MAX),
        checkpoint_secs: env_mb("KINGSET_CKPT_SECS", 120) as u64,
        ..KingSetConfig::production()
    };
    let t = Instant::now();
    let mut ks = KingSet::with_config(cfg);
    ks.set_checkpoint(checkpoint.path.clone(), checkpoint.interval);
    match ks.load_checkpoint() {
        Ok(true) => eprintln!("kingset checkpoint loaded: {}", checkpoint.path.display()),
        Ok(false) => eprintln!("kingset checkpoint fresh: {}", checkpoint.path.display()),
        Err(e) => { eprintln!("kingset checkpoint load failed: {e}"); std::process::exit(2); }
    }
    let k = start.king_square(komaochi_test::UWATE).unwrap();
    let mut b = start; b.board[k] = 0;
    if optimal || count_dag {
        // exact18 disproof + strategy-20 upper bound => DTM=20;
        // no exact20 search needed (AIS gate Step 1).
        let m18 = ks.w(&b, 18, bit(k));
        println!("exact18 proven={}", m18 & bit(k) != 0);
        report("exact18", &ks, t);
        ks.save_checkpoint().expect("checkpoint save");
        if m18 & bit(k) != 0 { eprintln!("exact18 proven: DTM<20, abort enumeration"); std::process::exit(3); }
        seed_strategy(&mut ks, &start);
        if count_dag {
            let path = std::env::args().nth(3).unwrap_or_else(|| "optimal-dag.json".into());
            // Write to <path>.tmp, rename on success: a kill
            // during the long enumeration/write never leaves
            // a truncated file at the real path.
            let tmp = format!("{path}.tmp");
            let mut out = BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp).expect("dag tmp file"));
            let (lines, nodes, edges) = ks.write_optimal_dag_json(&start, 20, &mut out).expect("dag");
            out.flush().expect("flush");
            drop(out);
            std::fs::rename(&tmp, &path).expect("dag rename");
            eprintln!("optimal lines={lines} dag_nodes={nodes} dag_edges={edges} dag_file={path}");
            report("count-dag", &ks, t);
            ks.save_checkpoint().expect("checkpoint save");
            return;
        }
        // Step 2 only: count first, then stream.
        let count = ks.count_optimal_lines(&start, 20);
        eprintln!("optimal lines counted: {count}");
        let stdout = std::io::stdout();
        let mut out = BufWriter::with_capacity(1 << 20, stdout.lock());
        let streamed = ks.stream_optimal_lines(&start, 20, &mut out).expect("stream lines");
        out.flush().expect("flush");
        assert_eq!(count, streamed);
        report("optimal", &ks, t);
        ks.save_checkpoint().expect("checkpoint save");
        return;
    }
    if rem19_bench {
        // Formal candidate bench: no exact18, no root
        // probes; deadline-bounded, unknown on expiry.
        seed_strategy(&mut ks, &start);
        let candidates = std::env::var("KINGSET_BENCH_CANDIDATES")
            .unwrap_or_else(|_| "9g9f,8g8f,2h7h".into())
            .split(',').map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()).collect();
        let cfg = Rem19BenchConfig {
            candidates,
            total_secs: env_secs("KINGSET_BENCH_TOTAL_SECS", 300.0),
            candidate_secs: env_secs("KINGSET_BENCH_CANDIDATE_SECS", 180.0),
            bundle_depth: env_mb("KINGSET_BENCH_BUNDLE_DEPTH", 17) as u32,
            skip_bundle: env_mb("KINGSET_BENCH_SKIP_BUNDLE", 0) != 0,
        };
        println!("rem19-bench total_secs={} candidate_secs={} bundle_depth={} skip_bundle={} candidates={:?}",
            cfg.total_secs, cfg.candidate_secs, cfg.bundle_depth, cfg.skip_bundle, cfg.candidates);
        for row in ks.rem19_bench(&start, &cfg) {
            println!("rem19-bench root={} candidate={} bundle={} bundle_secs={:.3} bundle_calls={} bundle_fallbacks={} seeded_ub={} main={} main_secs={:.3} main_calls={} main_fallbacks={} total_secs={:.3}",
                row.root_move, row.candidate, row.bundle, row.bundle_secs,
                row.bundle_calls, row.bundle_fallbacks,
                row.seeded_ub.map_or("-".to_string(), |ub| ub.to_string()),
                row.main, row.main_secs, row.main_calls,
                row.main_fallbacks, row.total_secs);
        }
        report("rem19-bench", &ks, t);
        // Only exact completed bounds were stored, so
        // saving after an unknown row is still sound.
        ks.save_checkpoint().expect("checkpoint save");
        return;
    }
    let mask = ks.w(&b, depth, bit(k));
    let replies: Vec<_> = legal_moves(&start).iter().map(|m| m.to()).collect();
    let need5 = replies.iter().fold(0u128, |a, &s| a | bit(s));
    let mut b2 = b; b2.turn = komaochi_test::SHITATE;
    let mask5 = if depth >= 1 { ks.w(&b2, depth - 1, need5) } else { 0 };
    let _ = apply;
    println!("kingset depth={depth} proven={} mask5={mask5:#x} need5={need5:#x}",
        mask & bit(k) != 0);
    report("kingset", &ks, t);
    ks.save_checkpoint().expect("checkpoint save");
}
