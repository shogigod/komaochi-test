//! Grouped-need probe benchmark (ignored; run explicitly).
//! Enumeration probes each rem19 shitate move per uwate king
//! square with need = {k} (singleton). Sibling nodes share the
//! same board B with the king removed, so one w(B, d, need)
//! call with need = all occurring king squares may replace
//! several singleton probes. This measures that ratio on the
//! first rem19 move (9g9f) at a shallower depth: singleton
//! sequential (shared TT, as enumeration does today) versus
//! one grouped call (fresh TT), same table sizes.
//! Run: GROUP_PROBE_D=12 cargo test --release --test
//! group_probe -- --ignored --nocapture
use komaochi_test::{KingSet, KingSetConfig, Position, UWATE, bit};
use std::time::Instant;

fn cfg() -> KingSetConfig {
    KingSetConfig {
        main_tt_bytes: std::env::var("GROUP_PROBE_TT_MB").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(128) << 20, deep_tt_bytes: 16 << 20,
        d2_tt_bytes: 32 << 20,
        legacy_table_capacity: 1_048_576,
        fallback_cache_cap: 500_000,
        checkpoint_secs: 120,
    }
}

#[test]
#[ignore]
fn grouped_need_vs_singleton_probes() {
    // Rem19 siblings after uwate king move + shitate 9g9f:
    // king on 6a, 6b, 5b (canonical representatives).
    let sfens = [
        "3k5/9/9/9/9/P8/1PPPPPPPP/1B5R1/LNSGKGSNL w -",
        "9/3k5/9/9/9/P8/1PPPPPPPP/1B5R1/LNSGKGSNL w -",
        "9/4k4/9/9/9/P8/1PPPPPPPP/1B5R1/LNSGKGSNL w -",
    ];
    let d: u32 = std::env::var("GROUP_PROBE_D")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(12);
    let mut boards = Vec::new();
    let mut squares = Vec::new();
    for s in sfens {
        let pos = Position::from_sfen(s).expect("sfen");
        let k = pos.king_square(UWATE).expect("uwate king");
        let mut b = pos;
        b.board[k] = 0;
        boards.push(b);
        squares.push(k);
    }
    assert!(boards.windows(2).all(|w| w[0] == w[1]),
        "siblings must share board B");
    let b = boards[0];
    let need: u128 = squares.iter().fold(0, |m, &k| m | bit(k));

    // A: singleton probes, shared TT (current enumeration).
    let t = Instant::now();
    let mut ks = KingSet::with_config(cfg());
    let mut mask_a = 0u128;
    for &k in &squares {
        let before = ks.stats.calls;
        let m = ks.w(&b, d, bit(k));
        eprintln!("singleton k={k} proven={} calls={}",
            m & bit(k) != 0, ks.stats.calls - before);
        mask_a |= m & bit(k);
    }
    eprintln!("A singleton-shared d={d} mask={mask_a:x} calls={} \
        fallbacks={} fallback_secs={:.2} evictions={} secs={:.3}",
        ks.stats.calls, ks.stats.fallbacks, ks.stats.fallback_secs,
        ks.tt_evictions(), t.elapsed().as_secs_f64());
    drop(ks);

    // B: one grouped call, fresh TT.
    let t = Instant::now();
    let mut ks = KingSet::with_config(cfg());
    let mask_b = ks.w(&b, d, need) & need;
    eprintln!("B grouped d={d} mask={mask_b:x} calls={} \
        fallbacks={} fallback_secs={:.2} evictions={} secs={:.3}",
        ks.stats.calls, ks.stats.fallbacks, ks.stats.fallback_secs,
        ks.tt_evictions(), t.elapsed().as_secs_f64());
    assert_eq!(mask_a, mask_b, "grouped mask must equal singletons");
}
