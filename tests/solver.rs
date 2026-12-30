//! Formal tests: standard forms, rules, exact DTM fixed point.

use komaochi_test::{
    BISHOP, GOLD, KING, KNIGHT, MateSolver, Move, PAWN, Position, ROOK, SHITATE, SearchOutcome,
    UWATE, apply, canonical_key, cell, handicap, hash_after, is_attacked, legal_moves,
    position_hash, sq, verify_strategy_map,
};

// Standard handicap forms, uwate to move.
#[test]
fn standard_forms() {
    assert_eq!(
        handicap("19").unwrap().to_sfen(),
        "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w -"
    );
    assert_eq!(
        handicap("10").unwrap().to_sfen(),
        "4k4/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w -"
    );
    assert_eq!(
        handicap("fu-sanbyo").unwrap().to_sfen(),
        "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w 3p"
    );
    assert!(handicap("invented").is_none());
}

// Initial legal move counts from the rules: lone king has five
// moves; king plus nine pawns has nine pawn moves plus king moves
// not blocked by its own pawns (king on 5一, pawns on rank 3).
#[test]
fn initial_move_counts() {
    assert_eq!(legal_moves(&handicap("19").unwrap()).len(), 5);
    assert_eq!(legal_moves(&handicap("10").unwrap()).len(), 14);
    // Fu-sanbyo: five king moves plus pawn drops on ranks 1..8
    // except the eleven occupied shitate squares there: 72-11-1
    // (the uwate king square) = 60 drops.
    assert_eq!(legal_moves(&handicap("fu-sanbyo").unwrap()).len(), 65);
}

// Uchifuzume: pawn-drop mate is illegal, gold-drop mate is legal.
#[test]
fn uchifuzume() {
    let mut pos = Position::empty();
    // Uwate king 1一, shitate gold 2三 covers 1二/2二, knight 3三 covers 2一.
    pos.board[sq(8, 0)] = cell(KING, UWATE, false);
    pos.board[sq(7, 2)] = cell(GOLD, SHITATE, false);
    pos.board[sq(6, 2)] = cell(KNIGHT, SHITATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    pos.hands[SHITATE as usize][(PAWN - 1) as usize] = 1;
    pos.hands[SHITATE as usize][(GOLD - 1) as usize] = 1;
    let moves = legal_moves(&pos);
    assert!(
        !moves
            .iter()
            .any(|m| m.from().is_none() && m.kind() == PAWN && m.to() == sq(8, 1))
    );
    assert!(
        moves
            .iter()
            .any(|m| m.from().is_none() && m.kind() == GOLD && m.to() == sq(8, 1))
    );
}

// Nifu and dead drops.
#[test]
fn nifu_and_dead_drops() {
    let mut pos = Position::empty();
    pos.board[sq(4, 0)] = cell(KING, UWATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    pos.board[sq(4, 6)] = cell(PAWN, SHITATE, false);
    pos.hands[SHITATE as usize][(PAWN - 1) as usize] = 1;
    pos.hands[SHITATE as usize][(KNIGHT - 1) as usize] = 1;
    let moves = legal_moves(&pos);
    assert!(
        !moves
            .iter()
            .any(|m| m.from().is_none() && m.kind() == PAWN && file_is(m.to(), 4))
    );
    assert!(
        !moves
            .iter()
            .any(|m| m.from().is_none() && m.kind() == KNIGHT && rank_is(m.to(), 0))
    );
}

// Direct-depth proof and node-cap abort: gold drop mates in
// one ply in the uchifuzume fixture, and a capped search on
// the 19-piece handicap aborts without claiming a result.
#[test]
fn prove_within_and_node_cap() {
    let mut pos = Position::empty();
    pos.board[sq(8, 0)] = cell(KING, UWATE, false);
    pos.board[sq(7, 2)] = cell(GOLD, SHITATE, false);
    pos.board[sq(6, 2)] = cell(KNIGHT, SHITATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    pos.hands[SHITATE as usize][(GOLD - 1) as usize] = 1;
    let mut solver = MateSolver::new();
    assert_eq!(solver.prove_within(&pos, 0), SearchOutcome::Disproven);
    assert_eq!(solver.prove_within(&pos, 1), SearchOutcome::Proven);
    // A candidate-limited proof is a strategy: the mating gold
    // drop ranks first, so a limit of one still proves mate.
    let mut limited = MateSolver::new();
    limited.candidate_limit = 1;
    assert_eq!(limited.prove_within(&pos, 1), SearchOutcome::Proven);
    let mut capped = MateSolver::new();
    capped.node_limit = 10;
    assert_eq!(
        capped.prove_within(&handicap("19").unwrap(), 18),
        SearchOutcome::Unknown
    );
    assert!(capped.aborted);
    assert_eq!(capped.table_len(), 0);
}

fn file_is(s: usize, file: usize) -> bool {
    s % 9 == file
}
fn rank_is(s: usize, rank: usize) -> bool {
    s / 9 == rank
}

#[test]
fn checkpoint_resume() {
    // Bounds saved by one solver resume in another: a mate
    // proven before the checkpoint is known after loading,
    // with no re-search of the proven subtree.
    let dir = std::env::temp_dir().join(format!("komaochi-ckpt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("table.ckpt");
    let _ = std::fs::remove_file(&path);
    let pos = handicap("19").unwrap();
    let mut first = MateSolver::new();
    first.checkpoint_path = Some(path.clone());
    first.checkpoint_interval = 1_000;
    assert_eq!(first.prove_within(&pos, 6), SearchOutcome::Disproven);
    assert!(path.exists());
    let mut second = MateSolver::new();
    second.checkpoint_path = Some(path.clone());
    let loaded = second.load_checkpoint().unwrap();
    assert!(loaded > 0);
    assert_eq!(second.table_len(), loaded);
    // Resumed solver agrees and needs far fewer nodes.
    assert_eq!(second.prove_within(&pos, 6), SearchOutcome::Disproven);
    assert!(second.nodes < first.nodes / 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn file_line_limits() {
    // Architecture pin: no Rust source file over 300 lines.
    for dir in ["src", "src/bin", "tests"] {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "rs") {
                let lines = std::fs::read_to_string(&path).unwrap().lines().count();
                assert!(lines <= 300, "{} has {lines} lines", path.display());
            }
        }
    }
}

// Incremental hash equals from-scratch hash after every legal
// move (board moves, drops, captures, promotions), and a
// mirrored position shares the canonical key.
#[test]
fn zobrist_incremental_and_mirror() {
    let mut starts = vec![
        handicap("19").unwrap(),
        handicap("10").unwrap(),
        handicap("fu-sanbyo").unwrap(),
    ];
    // Capture and promotion fixture: shitate bishop can capture
    // the uwate pawn and promote; uwate king beside it.
    let mut pos = Position::empty();
    pos.board[sq(4, 0)] = cell(KING, UWATE, false);
    pos.board[sq(3, 1)] = cell(PAWN, UWATE, false);
    pos.board[sq(1, 3)] = cell(BISHOP, SHITATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    starts.push(pos);
    for start in &starts {
        let hash = position_hash(start);
        for mv in legal_moves(start) {
            assert_eq!(
                hash_after(start, mv, hash),
                position_hash(&apply(start, mv)),
                "move {} from {}",
                mv.to_usi(),
                start.to_sfen()
            );
        }
        // Mirror image shares the canonical key.
        let mut flipped = *start;
        for rank in 0..9 {
            for file in 0..9 {
                flipped.board[sq(8 - file, rank)] = start.board[sq(file, rank)];
            }
        }
        assert_eq!(
            canonical_key(position_hash(start)),
            canonical_key(position_hash(&flipped))
        );
    }
}

// Outward attack test against hand-derived squares: blocked
// rook ray, uwate knight direction, promoted bishop step+slide.
#[test]
fn is_attacked_fixtures() {
    // Shitate rook on 5五 attacks its file and rank until blocked.
    let mut pos = Position::empty();
    pos.board[sq(4, 4)] = cell(ROOK, SHITATE, false);
    pos.board[sq(4, 1)] = cell(PAWN, UWATE, false);
    pos.board[sq(4, 0)] = cell(KING, UWATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    assert!(is_attacked(&pos, sq(4, 1), SHITATE));
    assert!(!is_attacked(&pos, sq(4, 0), SHITATE));
    assert!(is_attacked(&pos, sq(0, 4), SHITATE));
    assert!(!is_attacked(&pos, sq(0, 0), SHITATE));
    // Uwate knight attacks two ranks toward shitate (downward).
    let mut pos = Position::empty();
    pos.board[sq(4, 2)] = cell(KNIGHT, UWATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    pos.board[sq(4, 0)] = cell(KING, UWATE, false);
    assert!(is_attacked(&pos, sq(3, 4), UWATE));
    assert!(is_attacked(&pos, sq(5, 4), UWATE));
    assert!(!is_attacked(&pos, sq(2, 0), UWATE));
    // Promoted bishop steps orthogonally and slides diagonally.
    let mut pos = Position::empty();
    pos.board[sq(4, 4)] = cell(BISHOP, SHITATE, true);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    pos.board[sq(4, 0)] = cell(KING, UWATE, false);
    assert!(is_attacked(&pos, sq(4, 3), SHITATE));
    assert!(!is_attacked(&pos, sq(4, 2), SHITATE));
    assert!(is_attacked(&pos, sq(1, 1), SHITATE));
}

// Packed move round-trips and stays four bytes.
#[test]
fn packed_move() {
    assert_eq!(std::mem::size_of::<Move>(), 4);
    let mv = Move::new(Some(sq(1, 7)), sq(2, 2), BISHOP, true);
    assert_eq!(mv.from(), Some(sq(1, 7)));
    assert_eq!(mv.to(), sq(2, 2));
    assert_eq!(mv.kind(), BISHOP);
    assert!(mv.promote());
    assert_eq!(mv.to_usi(), "8h7c+");
    let drop = Move::new(None, sq(4, 1), GOLD, false);
    assert_eq!(drop.from(), None);
    assert_eq!(drop.to_usi(), "G*5b");
    // USI parsing for guide sequences: board move kind is
    // absent from the notation, drop kind is present.
    let parsed = Move::from_usi("8h7c+").unwrap();
    assert_eq!(parsed.from(), mv.from());
    assert_eq!(parsed.to(), mv.to());
    assert!(parsed.promote());
    assert_eq!(Move::from_usi("G*5b").unwrap(), drop);
    assert!(Move::from_usi("zz").is_none());
}

// Fixed-prefix probe: proven class yields a verified strategy,
// illegal fixed move is None, class failure is unknown with an
// exact refuting frontier position (never a DTM disproof).
#[test]
fn fixed_prefix_probe() {
    // King 5a, rook 1b, gold in hand, gote to move: mate in 2
    // against every reply, no fixed prefix needed.
    let mut pos = Position::empty();
    pos.board[sq(4, 0)] = cell(KING, GOTE, false);
    pos.board[sq(8, 1)] = cell(ROOK, SENTE, false);
    pos.board[sq(4, 8)] = cell(KING, SENTE, false);
    pos.hands[SENTE as usize][(GOLD - 1) as usize] = 1;
    pos.turn = GOTE;
    let mut solver = MateSolver::new();
    let probe = solver.probe_fixed_prefix(&pos, &[], &[], 2).unwrap();
    assert_eq!(probe.outcome, SearchOutcome::Proven);
    assert!(verify_strategy_map(&pos, 2, &probe.strategy.unwrap()));
    // A fixed move illegal against some reply: no probe.
    // (5i5h would be legal: the sente king steps to empty 5h,
    // and the probe would search a 15-ply tail.)
    let start = handicap("19").unwrap();
    assert!(
        solver
            .probe_fixed_prefix(&start, &["5i5g"], &[], 18)
            .is_none()
    );
    // Class failure: lone gold in hand cannot mate a central
    // king in the 1-ply tail, so unknown with a refuting root.
    let mut bare = Position::empty();
    bare.board[sq(4, 4)] = cell(KING, GOTE, false);
    bare.board[sq(4, 8)] = cell(KING, SENTE, false);
    bare.hands[SENTE as usize][(GOLD - 1) as usize] = 1;
    bare.turn = GOTE;
    let probe = solver.probe_fixed_prefix(&bare, &[], &[], 2).unwrap();
    assert_eq!(probe.outcome, SearchOutcome::Unknown);
    assert!(probe.refuting.is_some());
    assert!(probe.strategy.is_none());
}
