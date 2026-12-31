//! Checkpoint format regressions: contaminated pre-v6
//! files load proven bounds only, and best moves survive a
//! save/load round trip.

mod common;

use common::checkpoint_bounds;
use komaochi_test::{
    MAX_CHECKPOINT_INTERVAL, MateSolver, SearchOutcome, handicap, parse_checkpoint_env,
};

#[test]
fn contaminated_v2_checkpoint_drops_disproofs() {
    // Pre-v6 files may hold false disproofs: only proven
    // bounds may load from them.
    let dir = std::env::temp_dir().join(format!("komaochi-v2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old.ckpt");
    let mut buf = Vec::new();
    buf.extend_from_slice(b"KOMAOCHI2");
    buf.extend_from_slice(&2u64.to_le_bytes());
    for (key, proven, disproven) in [(1u64, -1i32, 6i32), (2, 5, 6)] {
        buf.extend_from_slice(&key.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf.extend_from_slice(&proven.to_le_bytes());
        buf.extend_from_slice(&disproven.to_le_bytes());
    }
    std::fs::write(&path, buf).unwrap();
    let mut solver = MateSolver::new();
    solver.checkpoint_path = Some(path.clone());
    assert_eq!(solver.load_checkpoint().unwrap(), 1);
    assert_eq!(solver.table_len(), 1);
    // Saving upgrades the file and keeps no disproof.
    solver.save_checkpoint().unwrap();
    let (magic, bounds) = checkpoint_bounds(&path);
    assert_eq!(magic, b"KOMAOCHI6");
    assert_eq!(bounds, vec![(5, -1, -1, 0, 0)]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn checkpoint_best_moves_round_trip() {
    // Resume keeps best-move ordering (v5 trailing u16).
    let dir = std::env::temp_dir().join(format!("komaochi-best-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("table.ckpt");
    let bests = |p: &std::path::Path| {
        let mut v: Vec<u16> = checkpoint_bounds(p).1.iter().map(|b| b.4).collect();
        v.sort_unstable();
        v
    };
    let pos = handicap("19").unwrap();
    let mut first = MateSolver::new();
    first.checkpoint_path = Some(path.clone());
    assert_eq!(first.prove_within(&pos, 6), SearchOutcome::Disproven);
    let saved = bests(&path);
    assert!(saved.iter().any(|&b| b != 0), "no best move saved");
    let mut second = MateSolver::new();
    second.checkpoint_path = Some(path.clone());
    assert!(second.load_checkpoint().unwrap() > 0);
    second.save_checkpoint().unwrap();
    assert_eq!(saved, bests(&path), "best moves lost on resume");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn checkpoint_gate_refuses_unconfigured_long_programs() {
    // Missing, empty, and whitespace CHECKPOINT are refused,
    // with or without an interval: no silent default path.
    for checkpoint in [None, Some(""), Some("  ")] {
        assert!(parse_checkpoint_env(checkpoint, None, 10).is_err());
        assert!(parse_checkpoint_env(checkpoint, Some("1000"), 10).is_err());
    }
    // A valid path takes the caller's default interval.
    let env = parse_checkpoint_env(Some("/home/u/ckpt/a.ckpt"), None, 10).unwrap();
    assert_eq!(env.interval, 10);
    assert!(env.path.ends_with("a.ckpt"));
    // Explicit interval is honoured at both bounds.
    for nodes in ["1", "50000000"] {
        let env = parse_checkpoint_env(Some("a.ckpt"), Some(nodes), 10).unwrap();
        assert_eq!(env.interval, nodes.parse::<u64>().unwrap());
    }
    // Zero, over-maximum, and non-numeric intervals are a
    // checkpoint in name only: refused, never repaired.
    for nodes in ["0", "50000001", "-1", "soon", ""] {
        assert!(
            parse_checkpoint_env(Some("a.ckpt"), Some(nodes), 10).is_err(),
            "interval {nodes:?} accepted"
        );
    }
    assert_eq!(MAX_CHECKPOINT_INTERVAL, 50_000_000);
}

#[test]
fn contaminated_v5_checkpoint_drops_disproofs_and_saves() {
    // Version-5 files predate the analytic mate-in-1 fix:
    // their disproven bounds may be false and must drop,
    // proven bounds load, and the shrink guard must not
    // refuse the first version-6 save over the dropped
    // entries.
    let dir = std::env::temp_dir().join(format!("komaochi-v5-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old.ckpt");
    let mut buf = Vec::new();
    buf.extend_from_slice(b"KOMAOCHI5");
    buf.extend_from_slice(&2u64.to_le_bytes());
    for (key, proven, disproven) in [(1u64, -1i32, 18i32), (2, 7, 18)] {
        buf.extend_from_slice(&key.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf.extend_from_slice(&proven.to_le_bytes());
        buf.extend_from_slice(&disproven.to_le_bytes());
        buf.extend_from_slice(&(-1i32).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
    }
    std::fs::write(&path, buf).unwrap();
    let mut solver = MateSolver::new();
    solver.checkpoint_path = Some(path.clone());
    assert_eq!(solver.load_checkpoint().unwrap(), 1);
    solver.save_checkpoint().unwrap();
    let (magic, bounds) = checkpoint_bounds(&path);
    assert_eq!(magic, b"KOMAOCHI6");
    assert_eq!(bounds, vec![(7, -1, -1, 0, 0)]);
    std::fs::remove_dir_all(&dir).unwrap();
}
