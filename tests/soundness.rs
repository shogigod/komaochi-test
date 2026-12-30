//! Soundness regressions: limited failure is unknown, never
//! a disproof, in the outcome, the table, or a checkpoint.

use komaochi_test::*;

// Parse (proven, disproven) pairs out of a checkpoint file.
fn checkpoint_bounds(path: &std::path::Path) -> (Vec<u8>, Vec<(i32, i32)>) {
    let buf = std::fs::read(path).unwrap();
    let count = u64::from_le_bytes(buf[9..17].try_into().unwrap()) as usize;
    let bounds = (0..count)
        .map(|i| {
            let at = 17 + i * 24;
            (
                i32::from_le_bytes(buf[at + 16..at + 20].try_into().unwrap()),
                i32::from_le_bytes(buf[at + 20..at + 24].try_into().unwrap()),
            )
        })
        .collect();
    (buf[..9].to_vec(), bounds)
}

#[test]
fn limited_failure_stores_no_disproof() {
    let pos = handicap("19").unwrap();
    for limited in ["candidate", "restrict"] {
        let dir =
            std::env::temp_dir().join(format!("komaochi-sound-{limited}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("table.ckpt");
        let _ = std::fs::remove_file(&path);
        let mut solver = MateSolver::new();
        if limited == "candidate" {
            solver.candidate_limit = 1;
        } else {
            solver.restrict_attacker = true;
        }
        solver.checkpoint_path = Some(path.clone());
        // Failure under a limit is unknown, and no disproven
        // bound may reach the checkpoint.
        assert_eq!(solver.prove_within(&pos, 4), SearchOutcome::Unknown);
        let (magic, bounds) = checkpoint_bounds(&path);
        assert_eq!(magic, b"KOMAOCHI3");
        assert!(bounds.iter().all(|&(_, disproven)| disproven < 0));
        // Reusing the same table exactly must really search:
        // a poisoned root disproof would answer in one node.
        solver.candidate_limit = 0;
        solver.restrict_attacker = false;
        solver.checkpoint_path = None;
        let before = solver.nodes;
        assert_eq!(solver.prove_within(&pos, 4), SearchOutcome::Disproven);
        assert!(solver.nodes - before > 10, "{limited} table poisoned");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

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
    for (key, proven, disproven) in [(1u64, -1i32, 6i32), (2, 3, 6)] {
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
    assert_eq!(magic, b"KOMAOCHI3");
    assert_eq!(bounds, vec![(3, -1)]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn verify_strategy_checks_every_defence() {
    // Gold-drop mate in one (uchifuzume fixture).
    let mut pos = Position::empty();
    pos.board[sq(8, 0)] = cell(KING, GOTE, false);
    pos.board[sq(7, 2)] = cell(GOLD, SENTE, false);
    pos.board[sq(6, 2)] = cell(KNIGHT, SENTE, false);
    pos.board[sq(4, 8)] = cell(KING, SENTE, false);
    pos.hands[SENTE as usize][(GOLD - 1) as usize] = 1;
    let mate = legal_moves(&pos)
        .into_iter()
        .find(|m| m.from().is_none() && m.kind() == GOLD && m.to() == sq(8, 1))
        .unwrap();
    assert!(verify_strategy(&pos, 1, &|_| Some(mate)));
    assert!(!verify_strategy(&pos, 0, &|_| Some(mate)));
    assert!(!verify_strategy(&pos, 1, &|_| None));
    // With gote to move first, the same single move is no
    // strategy: some king reply makes it illegal or non-mating,
    // and the verifier checks every reply.
    let mut defended = pos;
    defended.board[sq(6, 2)] = 0;
    defended.turn = GOTE;
    assert!(!verify_strategy(&defended, 2, &|_| Some(mate)));
}
