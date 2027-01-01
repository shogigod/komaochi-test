//! Legacy-probe table-cap benchmark (ignored; run
//! explicitly). Production enumeration (2027-01-01
//! 13:15 JST) hit back-to-back non-bare d=10 leaves
//! solved by the legacy solver: 42 probes, avg 893k
//! legacy nodes, ~1.9s each, sharing one table capped
//! at 4,194,304 entries (3.16M held, 75% load, bucket
//! collisions evict). This replays the logged SFEN
//! sequence in order, one shared table per arm, at
//! several caps, plus a fresh-table-per-probe arm to
//! price sharing itself. Nodes primary; outcomes must
//! agree across arms (all disproven in production).
//! Fresh replay differs from production (its table was
//! warm with earlier bounds), so only arm ratios
//! transfer. Memory: cap 8M = 201MB buckets, 16M =
//! 403MB; do not run large caps beside production.
//! Run: LEGACY_PROBE_N=8 cargo test --release --test
//! legacy_probe -- --ignored --nocapture
#[path = "legacy_probe/common.rs"]
mod common;
use common::{arm, arm_cfg, arm_check, arm_defender};

#[test]
#[ignore]
fn legacy_probe_cap_scaling() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(8);
    let caps: Vec<usize> = std::env::var("LEGACY_PROBE_CAPS")
        .unwrap_or_else(|_| "4194304,8388608".into())
        .split(',').filter_map(|v| v.parse().ok()).collect();
    for &cap in &caps {
        arm(n, cap, true);
    }
    if std::env::var("LEGACY_PROBE_FRESH").is_ok() {
        arm(n, caps[0], false);
    }
}

// Ordering arms (2027-01-01 13:30 JST, A5e): these
// probes are uwate-to-move d=10 disproofs, so defender
// ordering decides how fast an escape is found. The
// axis anchors sit on 5a-5d while probe kings sit near
// 5f, so axis_mode=3 may be inert here or worse than
// defender_score; TT best-move ordering is the other
// lever. Same SFEN prefix, fresh shared table per arm.
#[test]
#[ignore]
fn legacy_probe_ordering_arms() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    for (axis, best) in [(3u8, true), (0, true), (3, false), (0, false)] {
        arm_cfg(n, 4_194_304, true, axis, best, true, 0, [200, 150, 80, 8]);
    }
}

// store_depth1 arm (2027-01-01 14:10 JST, A5i): depth<=1
// entries are the most numerous and least reusable; at
// 75% table load they may evict useful deep bounds and
// cost store time. Production default is true (bench.rs
// disables it). Same SFEN prefix, fresh shared cap-4M
// table per arm; nodes primary, secs secondary.
#[test]
#[ignore]
fn legacy_probe_store_depth1() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    for depth1 in [true, false] {
        arm_cfg(n, 4_194_304, true, 3, true, depth1, 0, [200, 150, 80, 8]);
    }
}

// Attacker ordering arms (2027-01-01 14:30 JST, A5k):
// exact disproof explores every attacker move, so the
// scored sort at shitate nodes may be pure wall cost.
// Mode 1 keeps hint/guide/best promotion only, mode 2
// is raw legal order. Nodes primary, secs secondary;
// a mode wins only if node growth does not eat the
// per-node saving.
#[test]
#[ignore]
fn legacy_probe_attacker_order() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    for attacker in [0u8, 1, 2] {
        arm_cfg(n, 4_194_304, true, 3, true, true, attacker, [200, 150, 80, 8]);
    }
}

// Attacker score-weight arms (2027-01-01 14:40 JST,
// A5l): scored ordering halves the tree (A5k), so the
// weights themselves are a candidate lever. Isolate
// the king-distance term first: base must reproduce
// 9,274,988 nodes, then distance off, distance x4,
// and distance alone. Nodes primary.
#[test]
#[ignore]
fn legacy_probe_attacker_weights() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    // N=4 result: base 9,274,988, dist0 20,035,355,
    // dist32 8,852,623, distance-only 8,345,890. The
    // distance term carries the ordering; capture/
    // promote/drop bonuses hurt. Validate distance-
    // only and one small-bonus hybrid at N=8 before
    // any production default change (tuning-set
    // overfit check on probes 5-8).
    // N=8: base 20,631,416, distance-only 22,694,998
    // (+10.0%, tuning-set overfit, rejected), hybrid
    // [40,30,15,8] 19,921,275 (-3.4%). Ratio scan on
    // held-out probes 9-16 (LEGACY_PROBE_OFFSET=8):
    // bonus/dist-step ratios 25 (base), 10, 5, 2.5.
    // Held-out: 13,256,272 / 13,233,402 / 13,025,941 /
    // 12,895,104; but ratio 2.5 on probes 1-8 is
    // 22,269,335 (+7.9%), rejected. Ratio 5 is the
    // only arm negative on both sets (-2.8% combined)
    // and is the production default from A5l.
    for weights in [
        [200, 150, 80, 8],
        [80, 60, 30, 8],
        [40, 30, 15, 8],
        [20, 15, 8, 8],
    ] {
        arm_cfg(n, 4_194_304, true, 3, true, true, 0, weights);
    }
}

// Attacker check-term arms (2027-01-01 14:50 JST,
// A5m): full attacker_score gives check +1000, exact
// ordering omitted it. Check bonuses of 5 and 20
// distance steps (40/160 at step 8) on ratio-5
// weights; apply() per shitate move is the cost, so
// secs matter alongside nodes. Validate any winner
// on held-out probes 9-16 before a default change.
#[test]
#[ignore]
fn legacy_probe_attacker_check() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let checks: Vec<i32> = std::env::var("LEGACY_PROBE_CHECKS")
        .unwrap_or_else(|_| "0,40,160".into())
        .split(',').filter_map(|v| v.parse().ok()).collect();
    for check in checks {
        arm_check(n, 4_194_304, true, 3, true, true, 0, [40, 30, 15, 8], check);
    }
}

// Defender score-weight arms (2027-01-01 15:00 JST,
// A5n): defender_score was never tuned (capture 500,
// kind/nearest steps 20, mobility step 5) while the
// attacker side gained ~14% from A5l+A5m. These probes
// are uwate-to-move disproofs, so defender ordering
// decides escape speed. Baseline must reproduce the
// A5m check40 total 7,711,287 nodes on probes 1-4.
// Result: baseline exact; capture100 identical,
// nearest5 7,710,920, nearest80 7,711,304,
// mobility50 7,710,989, kind200 7,711,281 (all
// within 0.01%), but all-zero 8,671,052 (+12.4%):
// defender ordering matters, current weights sit on
// a plateau. Default unchanged.
#[test]
#[ignore]
fn legacy_probe_defender_weights() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let arms: Vec<[i32; 4]> = match std::env::var("LEGACY_PROBE_DEFENDERS") {
        Ok(v) => v.split(';').filter_map(|a| {
            let w: Vec<i32> = a.split(',').filter_map(|x| x.parse().ok()).collect();
            (w.len() == 4).then(|| [w[0], w[1], w[2], w[3]])
        }).collect(),
        Err(_) => vec![
            [500, 20, 20, 5],
            [100, 20, 20, 5],
            [500, 20, 5, 5],
            [500, 20, 80, 5],
        ],
    };
    for defender in arms {
        arm_defender(n, 4_194_304, true, 3, true, true, 0,
            [40, 30, 15, 8], 40, defender);
    }
}

// Lazy SMP arm (A5q): total nodes over threads is
// the metric (wall beside production is noise);
// serial probes 1-4 = 7,711,287. LEGACY_PROBE_SMP=2.
#[test]
#[ignore]
fn legacy_probe_smp() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    arm_check(n, 4_194_304, true, 3, true, true, 0, [40, 30, 15, 8], 40);
}

// Counter-move history arms (A5v): LEGACY_PROBE_COUNTER
// sets the weight for every arm in this file; run this
// test once per weight. Baseline (0) must reproduce
// the A5s probes 1-4 total 4,582,684 nodes.
#[test]
#[ignore]
fn legacy_probe_counter() {
    let n: usize = std::env::var("LEGACY_PROBE_N")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    arm_check(n, 4_194_304, true, 3, true, true, 0, [40, 30, 15, 8], 40);
}
