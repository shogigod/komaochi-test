//! Shitate move-ordering probe benchmark (ignored; run
//! explicitly). optimal_moves probes every legal move, so
//! ordering can only matter through TT sharing between
//! sibling probes: the first probe warms the table for the
//! rest. This measures total calls to probe all shitate
//! moves of the first rem19 node at a shallower depth, in
//! legal order versus attack-coverage order (coverage =
//! attacked squares in the uwate king neighbourhood after
//! the move), fresh TT per arm, same table sizes.
//! Run: ORDER_PROBE_D=10 cargo test --release --test
//! order_probe -- --ignored --nocapture
use komaochi_test::{KingSet, KingSetConfig, Move, Position, UWATE,
    adj_mask, apply, attack_mask, bit, legal_moves};
use std::time::Instant;

fn cfg() -> KingSetConfig {
    KingSetConfig {
        main_tt_bytes: 128 << 20,
        d2_tt_bytes: 32 << 20,
        legacy_table_capacity: 1_048_576,
        fallback_cache_cap: 500_000,
        checkpoint_secs: 120,
    }
}

fn coverage(pos: &Position, mv: Move) -> u32 {
    let child = apply(pos, mv);
    let k = child.king_square(UWATE).expect("uwate king");
    (attack_mask(&child) & (adj_mask(k) | bit(k))).count_ones()
}

/// Chebyshev distance from move destination to uwate king.
/// (Attack coverage of the king neighbourhood is 0 for
/// every move at this node: king is far from all pieces.)
fn dist(pos: &Position, mv: Move) -> u32 {
    let k = pos.king_square(UWATE).expect("uwate king") as i32;
    let to = mv.to() as i32;
    let (kf, kr) = (k % 9, k / 9);
    let (tf, tr) = (to % 9, to / 9);
    (kf - tf).abs().max((kr - tr).abs()) as u32
}

fn probe_all(pos: &Position, moves: &[Move], d: u32) -> Vec<bool> {
    let mut ks = KingSet::with_config(cfg());
    let t = Instant::now();
    let mut out = Vec::new();
    for &mv in moves {
        let child = apply(pos, mv);
        let k = child.king_square(UWATE).expect("uwate king");
        let mut b = child;
        b.board[k] = 0;
        let before = ks.stats.calls;
        let proven = ks.w(&b, d, bit(k)) & bit(k) != 0;
        eprintln!("  {} cov={} dist={} proven={} calls={}", mv.to_usi(),
            coverage(pos, mv), dist(pos, mv), proven, ks.stats.calls - before);
        out.push(proven);
    }
    eprintln!("arm d={d} proven={} calls={} fallbacks={} \
        fallback_secs={:.2} evictions={} secs={:.3}",
        out.iter().filter(|&&p| p).count(), ks.stats.calls,
        ks.stats.fallbacks, ks.stats.fallback_secs,
        ks.tt_evictions(), t.elapsed().as_secs_f64());
    out
}

#[test]
#[ignore]
fn shitate_move_ordering_probe_cost() {
    // First rem19 shitate node: uwate king on 6b, shitate
    // to move (parent of production enum-probe 6, 9g9f).
    let pos = Position::from_sfen(
        "9/3k5/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b -").expect("sfen");
    let d: u32 = std::env::var("ORDER_PROBE_D")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(10);
    let legal = legal_moves(&pos);
    eprintln!("legal moves={} d={d}", legal.len());

    eprintln!("A legal order:");
    let a = probe_all(&pos, &legal, d);

    let mut desc = legal.clone();
    desc.sort_by_key(|&mv| dist(&pos, mv));
    eprintln!("B distance ascending (closest first):");
    let b = probe_all(&pos, &desc, d);

    let mut asc = legal.clone();
    asc.sort_by_key(|&mv| std::cmp::Reverse(dist(&pos, mv)));
    eprintln!("C distance descending (farthest first):");
    let c = probe_all(&pos, &asc, d);

    // Same moves, possibly permuted: proven counts must agree.
    let n = |v: &[bool]| v.iter().filter(|&&p| p).count();
    assert_eq!(n(&a), n(&b));
    assert_eq!(n(&a), n(&c));
}
