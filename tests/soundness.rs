//! Soundness regressions: limited failure is unknown, never
//! a disproof, in the outcome, the table, or a checkpoint.
//! Candidate failure memoises as a class-relative bound for
//! its exact class only.

use komaochi_test::{
    GOLD, KING, KNIGHT, MateSolver, PAWN, Position, ROOK, SHITATE, SearchOutcome, UWATE,
    allows_defender_capture, cell, handicap, legal_moves, sq, verify_strategy, verify_strategy_map,
};

// Parse (proven, disproven, limited, limited_class, best)
// out of a version-5 checkpoint file.
type CheckpointBounds = (Vec<u8>, Vec<(i32, i32, i32, u16, u16)>);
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
                u16::from_le_bytes(buf[at + 28..at + 30].try_into().unwrap()),
                u16::from_le_bytes(buf[at + 30..at + 32].try_into().unwrap()),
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
        assert_eq!(magic, b"KOMAOCHI5");
        assert!(bounds.iter().all(|&(_, disproven, ..)| disproven < 0));
        // Every limited search memoises class-relative bounds
        // with its class encoding (filters in bits 0-1,
        // candidate limit in bits 2+), never a disproof.
        let class_bounds: Vec<_> = bounds.iter().filter(|b| b.2 >= 0).collect();
        let expected_class = match limited {
            "restrict" => 1,
            "nocap" => 2,
            _ => 1 << 2,
        };
        assert!(!class_bounds.is_empty(), "{limited} stored no bound");
        assert!(class_bounds.iter().all(|b| b.3 == expected_class));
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
fn verify_strategy_checks_every_defence() {
    // Gold-drop mate in one (uchifuzume fixture).
    let mut pos = Position::empty();
    pos.board[sq(8, 0)] = cell(KING, UWATE, false);
    pos.board[sq(7, 2)] = cell(GOLD, SHITATE, false);
    pos.board[sq(6, 2)] = cell(KNIGHT, SHITATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    pos.hands[SHITATE as usize][(GOLD - 1) as usize] = 1;
    let mate = legal_moves(&pos)
        .into_iter()
        .find(|m| m.from().is_none() && m.kind() == GOLD && m.to() == sq(8, 1))
        .unwrap();
    assert!(verify_strategy(&pos, 1, &|_| Some(mate)));
    assert!(!verify_strategy(&pos, 0, &|_| Some(mate)));
    assert!(!verify_strategy(&pos, 1, &|_| None));
    // With uwate to move first, the same single move is no
    // strategy: some king reply makes it illegal or non-mating,
    // and the verifier checks every reply.
    let mut defended = pos;
    defended.board[sq(6, 2)] = 0;
    defended.turn = UWATE;
    assert!(!verify_strategy(&defended, 2, &|_| Some(mate)));
}

// Branching mate fixture from the rules: uwate king 5a, shitate
// rook 1b covering rank 2, shitate gold in hand, uwate to move.
// The king has exactly two replies (4a and 6a; rank-2 squares
// are rook-covered), and a gold drop beside the king (4b or
// 6b, rook-protected) mates each time: mate in two plies,
// and no mate in one because uwate moves first.
fn branching_mate() -> Position {
    let mut pos = Position::empty();
    pos.board[sq(4, 0)] = cell(KING, UWATE, false);
    pos.board[sq(8, 1)] = cell(ROOK, SHITATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    pos.hands[SHITATE as usize][(GOLD - 1) as usize] = 1;
    pos.turn = UWATE;
    pos
}

#[test]
fn extracted_strategy_verifies_against_every_defence() {
    let pos = branching_mate();
    assert_eq!(legal_moves(&pos).len(), 2);
    // Exact, candidate-limited, and restricted proofs all
    // extract the same complete strategy: one shitate move for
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
    // Uwate king 5a, undefended shitate pawn 5b: the king can
    // capture it, so a shitate move leaving this position is
    // outside the no-capture class.
    let mut pos = Position::empty();
    pos.board[sq(4, 0)] = cell(KING, UWATE, false);
    pos.board[sq(4, 1)] = cell(PAWN, SHITATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    pos.turn = UWATE;
    assert!(allows_defender_capture(&pos));
    // A rook on rank 2 defends the pawn: capturing it would
    // move into check, so no legal capture exists.
    pos.board[sq(0, 1)] = cell(ROOK, SHITATE, false);
    assert!(!allows_defender_capture(&pos));
    // No shitate piece within reach: no capture.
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

#[test]
fn candidate_bound_reused_only_in_identical_class() {
    // 19-piece with one shitate pawn advanced, uwate to move.
    // The mirror flips every square (bishop and rook swap
    // sides too; the initial array is not mirror-symmetric).
    // No mate in 4.
    let mut pos = handicap("19").unwrap();
    pos.board[sq(2, 6)] = 0;
    pos.board[sq(2, 5)] = cell(PAWN, SHITATE, false);
    let mut mirrored = pos;
    for s in 0..81 {
        mirrored.board[sq(8 - (s % 9) as i32, (s / 9) as i32)] = pos.board[s];
    }
    let mut solver = MateSolver::new();
    solver.no_defender_capture = true;
    solver.candidate_limit = 2;
    assert_eq!(solver.prove_within(&pos, 4), SearchOutcome::Unknown);
    // Identical class: root bound answers at once, for the
    // mirror too (candidate selection is mirror-canonical,
    // so the bound covers the mirror candidate set).
    for query in [&pos, &mirrored] {
        let before = solver.nodes;
        assert_eq!(solver.prove_within(query, 4), SearchOutcome::Unknown);
        assert_eq!(solver.nodes - before, 1);
    }
    // A different candidate limit is a different class: the
    // stored top-2 failure says nothing about top-3.
    solver.candidate_limit = 3;
    let before = solver.nodes;
    assert_eq!(solver.prove_within(&pos, 4), SearchOutcome::Unknown);
    assert!(solver.nodes - before > 1);
    // A limit above the encoding (16383) must not alias a
    // stored candidate bound either.
    solver.candidate_limit = 16384;
    let before = solver.nodes;
    assert_eq!(solver.prove_within(&pos, 4), SearchOutcome::Unknown);
    assert!(solver.nodes - before > 1);
    // Dropping the nocap filter also re-ranks candidates:
    // no reuse, and exact search never reads the bound.
    solver.candidate_limit = 2;
    solver.no_defender_capture = false;
    let before = solver.nodes;
    assert_eq!(solver.prove_within(&pos, 4), SearchOutcome::Unknown);
    assert!(solver.nodes - before > 1);
    solver.candidate_limit = 0;
    let before = solver.nodes;
    assert_eq!(solver.prove_within(&pos, 4), SearchOutcome::Disproven);
    assert!(solver.nodes - before > 1);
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
