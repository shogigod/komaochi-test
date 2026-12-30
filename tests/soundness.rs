//! Soundness regressions: limited failure is unknown, never
//! a disproof, in the outcome, the table, or a checkpoint.

use komaochi_test::*;

// Parse (proven, disproven, limited, limited_class) out of
// a version-4 checkpoint file.
type CheckpointBounds = (Vec<u8>, Vec<(i32, i32, i32, u8)>);
fn checkpoint_bounds(path: &std::path::Path) -> CheckpointBounds {
    let buf = std::fs::read(path).unwrap();
    let count = u64::from_le_bytes(buf[9..17].try_into().unwrap()) as usize;
    let bounds = (0..count)
        .map(|i| {
            let at = 17 + i * 32;
            (
                i32::from_le_bytes(buf[at + 16..at + 20].try_into().unwrap()),
                i32::from_le_bytes(buf[at + 20..at + 24].try_into().unwrap()),
                i32::from_le_bytes(buf[at + 24..at + 28].try_into().unwrap()),
                buf[at + 28],
            )
        })
        .collect();
    (buf[..9].to_vec(), bounds)
}

#[test]
fn limited_failure_stores_no_disproof() {
    let pos = handicap("19").unwrap();
    for limited in ["candidate", "restrict", "nocap"] {
        let dir =
            std::env::temp_dir().join(format!("komaochi-sound-{limited}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("table.ckpt");
        let _ = std::fs::remove_file(&path);
        let mut solver = MateSolver::new();
        match limited {
            "candidate" => solver.candidate_limit = 1,
            "restrict" => solver.restrict_attacker = true,
            "nocap" => solver.no_defender_capture = true,
            _ => solver.no_defender_capture = true,
        }
        solver.checkpoint_path = Some(path.clone());
        // Failure under a limit is unknown, and no disproven
        // bound may reach the checkpoint.
        assert_eq!(solver.prove_within(&pos, 4), SearchOutcome::Unknown);
        let (magic, bounds) = checkpoint_bounds(&path);
        assert_eq!(magic, b"KOMAOCHI4");
        assert!(bounds.iter().all(|&(_, disproven, _, _)| disproven < 0));
        // Class searches memoise class-relative bounds with
        // their class byte; candidate truncation memoises no
        // failure at all.
        let class_bounds: Vec<_> = bounds.iter().filter(|b| b.2 >= 0).collect();
        let expected_class = match limited {
            "restrict" => 1,
            "nocap" => 2,
            _ => 0,
        };
        if expected_class == 0 {
            assert!(class_bounds.is_empty(), "candidate failure stored");
        } else {
            assert!(!class_bounds.is_empty(), "{limited} stored no bound");
            assert!(class_bounds.iter().all(|b| b.3 == expected_class));
        }
        // Reusing the same table exactly must really search:
        // a poisoned root disproof would answer in one node.
        solver.candidate_limit = 0;
        solver.restrict_attacker = false;
        solver.no_defender_capture = false;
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
    assert_eq!(magic, b"KOMAOCHI4");
    assert_eq!(bounds, vec![(3, -1, -1, 0)]);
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

// Branching mate fixture from the rules: gote king 5a, sente
// rook 1b covering rank 2, sente gold in hand, gote to move.
// The king has exactly two replies (4a and 6a; rank-2 squares
// are rook-covered), and a gold drop beside the king (4b or
// 6b, rook-protected) mates each time: mate in two plies,
// and no mate in one because gote moves first.
fn branching_mate() -> Position {
    let mut pos = Position::empty();
    pos.board[sq(4, 0)] = cell(KING, GOTE, false);
    pos.board[sq(8, 1)] = cell(ROOK, SENTE, false);
    pos.board[sq(4, 8)] = cell(KING, SENTE, false);
    pos.hands[SENTE as usize][(GOLD - 1) as usize] = 1;
    pos.turn = GOTE;
    pos
}

#[test]
fn extracted_strategy_verifies_against_every_defence() {
    let pos = branching_mate();
    assert_eq!(legal_moves(&pos).len(), 2);
    // Exact, candidate-limited, and restricted proofs all
    // extract the same complete strategy: one sente move for
    // each of the two king replies.
    for limited in ["exact", "candidate", "restrict", "nocap"] {
        let mut solver = MateSolver::new();
        match limited {
            "candidate" => solver.candidate_limit = 1,
            "restrict" => solver.restrict_attacker = true,
            _ => {}
        }
        let strategy = solver
            .extract_strategy(&pos, 2)
            .unwrap_or_else(|| panic!("{limited} proof must extract"));
        assert_eq!(strategy.len(), 2, "{limited}");
        assert!(verify_strategy_map(&pos, 2, &strategy), "{limited}");
        assert!(!verify_strategy_map(&pos, 1, &strategy), "{limited}");
        // Dropping either reply's move breaks verification:
        // the verifier really checks every defence.
        let mut broken = strategy.clone();
        let dropped = *broken.keys().next().unwrap();
        broken.remove(&dropped);
        assert!(!verify_strategy_map(&pos, 2, &broken), "{limited}");
    }
    // No proof, no strategy: depth 1 is disproven exactly,
    // and a node-capped search aborts without one.
    let mut solver = MateSolver::new();
    assert!(solver.extract_strategy(&pos, 1).is_none());
    let mut capped = MateSolver::new();
    capped.node_limit = 1;
    assert!(capped.extract_strategy(&pos, 2).is_none());
    assert!(capped.aborted);
}

#[test]
fn defender_capture_predicate_is_legal_capture() {
    // Gote king 5a, undefended sente pawn 5b: the king can
    // capture it, so a sente move leaving this position is
    // outside the no-capture class.
    let mut pos = Position::empty();
    pos.board[sq(4, 0)] = cell(KING, GOTE, false);
    pos.board[sq(4, 1)] = cell(PAWN, SENTE, false);
    pos.board[sq(4, 8)] = cell(KING, SENTE, false);
    pos.turn = GOTE;
    assert!(allows_defender_capture(&pos));
    // A rook on rank 2 defends the pawn: capturing it would
    // move into check, so no legal capture exists.
    pos.board[sq(0, 1)] = cell(ROOK, SENTE, false);
    assert!(!allows_defender_capture(&pos));
    // No sente piece within reach: no capture.
    pos.board[sq(4, 1)] = 0;
    assert!(!allows_defender_capture(&pos));
}

#[test]
fn class_bound_reused_only_inside_class() {
    let pos = handicap("19").unwrap();
    let mut solver = MateSolver::new();
    solver.no_defender_capture = true;
    assert_eq!(solver.prove_within(&pos, 6), SearchOutcome::Unknown);
    // Same class, same depth: the root bound answers at once.
    let before = solver.nodes;
    assert_eq!(solver.prove_within(&pos, 6), SearchOutcome::Unknown);
    assert_eq!(solver.nodes - before, 1);
    // Subclass (restrict + nocap) may reuse the nocap bound.
    solver.restrict_attacker = true;
    let before = solver.nodes;
    assert_eq!(solver.prove_within(&pos, 6), SearchOutcome::Unknown);
    assert_eq!(solver.nodes - before, 1);
    // Exact search must not read it: it really searches and
    // only then disproves.
    solver.restrict_attacker = false;
    solver.no_defender_capture = false;
    let before = solver.nodes;
    assert_eq!(solver.prove_within(&pos, 6), SearchOutcome::Disproven);
    assert!(solver.nodes - before > 10);
}
