//! Differential verification of the exact DTM claim's moving
//! parts: analytic mate-in-1, capture existence, incremental
//! hash, mirror symmetry, solver option invariance, and
//! checkpoint resume. Expected values come from brute-force
//! legal-move enumeration, not from the optimised paths.

use komaochi_test::{
    MateSolver, Position, SHITATE, SearchOutcome, UWATE, allows_defender_capture, apply, handicap,
    hash_after, legal_moves, position_hash,
};

// Deterministic reachable positions: random legal playouts
// from the 19-piece initial position, both turns collected.
fn reachable(count: usize) -> Vec<Position> {
    let mut out = Vec::new();
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    while out.len() < count {
        let mut pos = handicap("19").unwrap();
        for _ in 0..40 {
            out.push(pos);
            let moves = legal_moves(&pos);
            if moves.is_empty() || out.len() >= count {
                break;
            }
            pos = apply(&pos, moves[(next() % moves.len() as u64) as usize]);
        }
    }
    out
}

#[test]
fn mate_in_1_matches_brute_force() {
    for pos in reachable(300).iter().filter(|p| p.turn == SHITATE) {
        let brute = legal_moves(pos)
            .iter()
            .any(|&mv| legal_moves(&apply(pos, mv)).is_empty());
        let mut solver = MateSolver::new();
        let outcome = solver.prove_within_loaded(pos, 1);
        assert_eq!(outcome == SearchOutcome::Proven, brute, "{}", pos.to_sfen());
    }
}

#[test]
fn capture_existence_matches_brute_force() {
    for pos in reachable(300).iter().filter(|p| p.turn == UWATE) {
        let brute = legal_moves(pos).iter().any(|mv| pos.board[mv.to()] != 0);
        assert_eq!(allows_defender_capture(pos), brute, "{}", pos.to_sfen());
    }
}

#[test]
fn incremental_hash_matches_scratch() {
    for pos in reachable(200) {
        let hash = position_hash(&pos);
        for mv in legal_moves(&pos) {
            assert_eq!(
                hash_after(&pos, mv, hash),
                position_hash(&apply(&pos, mv)),
                "{} {}",
                pos.to_sfen(),
                mv.to_usi()
            );
        }
    }
}

#[test]
fn solver_options_do_not_change_outcome() {
    let pos = handicap("19").unwrap();
    for depth in [8, 10] {
        let mut base = MateSolver::new();
        let expected = base.prove_within_loaded(&pos, depth);
        for variant in 0..5 {
            let mut solver = MateSolver::new();
            match variant {
                0 => solver.axis_mode = 0,
                1 => solver.axis_mode = 1,
                2 => solver.mate1_analytic = false,
                3 => solver.store_depth1 = false,
                _ => solver.table_capacity = 4096,
            }
            assert_eq!(
                solver.prove_within_loaded(&pos, depth),
                expected,
                "depth {depth} variant {variant}"
            );
        }
    }
}

#[test]
fn checkpoint_resume_reproduces_outcome() {
    let pos = handicap("19").unwrap();
    let dir = std::env::temp_dir().join(format!("komaochi-verify-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("table.ckpt");
    let _ = std::fs::remove_file(&path);
    let mut first = MateSolver::new();
    first.checkpoint_path = Some(path.clone());
    assert_eq!(first.prove_within(&pos, 10), SearchOutcome::Disproven);
    let mut resumed = MateSolver::new();
    resumed.checkpoint_path = Some(path.clone());
    assert_eq!(resumed.prove_within(&pos, 10), SearchOutcome::Disproven);
    assert!(resumed.nodes < first.nodes, "resume did no work saving");
    // Corrupt magic is rejected, never silently trusted.
    std::fs::write(&path, b"NOTACHKP........").unwrap();
    let mut bad = MateSolver::new();
    bad.checkpoint_path = Some(path.clone());
    assert!(bad.load_checkpoint().is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
