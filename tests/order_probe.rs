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
        main_tt_bytes: 128 << 20, deep_tt_bytes: 16 << 20,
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

    // D oracle order: moves proven in arm A first (stable).
    // Upper bound on any strategy-hint ordering benefit:
    // a real hint (e.g. strategy-20) can at best put the
    // optimal moves first, never know the full proven set.
    let mut oracle: Vec<Move> = legal.clone();
    oracle.sort_by_key(|mv| {
        let i = legal.iter().position(|m| m == mv).expect("legal");
        !a[i]
    });
    // Degenerate when no move (or every move) is proven
    // at this depth: oracle order equals legal order.
    // At the rem19 node that is every d < 18 (optimal
    // child DTM is 18), so this arm only bites at nodes
    // whose remaining depth is close to the probe depth.
    let proven_n = a.iter().filter(|&&p| p).count();
    let dres = if proven_n == 0 || proven_n == a.len() {
        eprintln!("D oracle skipped: proven={proven_n}/{}", a.len());
        a.clone()
    } else {
        eprintln!("D oracle proven-first:");
        probe_all(&pos, &oracle, d)
    };

    // Same moves, possibly permuted: proven counts must agree.
    let n = |v: &[bool]| v.iter().filter(|&&p| p).count();
    assert_eq!(n(&a), n(&b));
    assert_eq!(n(&a), n(&c));
    assert_eq!(n(&a), n(&dres));
}
