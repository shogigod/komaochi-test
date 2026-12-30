//! Checkpoint format regressions: contaminated version-2
//! files load proven bounds only, and version-5 best moves
//! survive a save/load round trip.

mod common;

use common::checkpoint_bounds;
use komaochi_test::{MateSolver, SearchOutcome, handicap};

#[test]
fn contaminated_v2_checkpoint_drops_disproofs() {
    // Version-2 files may hold limited-search failures stored
    // as disproofs: only proven bounds may load from them.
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
    assert_eq!(magic, b"KOMAOCHI5");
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
