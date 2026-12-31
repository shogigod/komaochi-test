//! Optimal-line enumeration: definition pinned on a fixture
//! whose mate-in-one moves are known from the rules.

use komaochi_test::{GOLD, KING, KNIGHT, MateSolver, Position, SHITATE, UWATE, cell, sq};

// Uchifuzume fixture (tests/solver.rs): gold in hand mates
// in one. Every enumerated line is one ply, ends with uwate
// to move and no legal move, and the gold drop is among
// them; no line is longer, so no non-fastest shitate move
// can appear.
#[test]
fn optimal_lines_mate_in_one() {
    let mut pos = Position::empty();
    pos.board[sq(8, 0)] = cell(KING, UWATE, false);
    pos.board[sq(7, 2)] = cell(GOLD, SHITATE, false);
    pos.board[sq(6, 2)] = cell(KNIGHT, SHITATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    pos.hands[SHITATE as usize][(GOLD - 1) as usize] = 1;
    let mut solver = MateSolver::new();
    let lines = solver.optimal_lines(&pos, 1).expect("mate in one");
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|line| line.len() == 1));
    let usi: Vec<String> = lines.iter().map(|line| line[0].to_usi()).collect();
    assert!(usi.iter().any(|mv| mv.starts_with("G*")), "{usi:?}");
    // A wrong asserted DTM yields no enumeration, not a
    // partial one: mate in one is not mate in three optimal
    // play, because the successor DTM would have to be two.
    let mut solver = MateSolver::new();
    assert!(solver.optimal_lines(&pos, 3).is_none());
}

// Time-boxed SMP bound: a deep bound that cannot settle in
// the box returns no enumeration (Unknown, aborted), never
// a partial line set; the shared table keeps stored bounds.
#[test]
fn optimal_lines_smp_time_box_aborts_cleanly() {
    let pos = komaochi_test::handicap("19").unwrap();
    let mut solver = MateSolver::new();
    solver.smp_threads = 4;
    solver.smp_millis = 50;
    assert!(solver.optimal_lines(&pos, 20).is_none());
    assert!(solver.aborted);
}

// Strategy-fixed enumeration: shitate plays the published
// 241-entry certificate strategy, uwate branches over every
// legal reply. Every branch mates within 20 (undefined and
// unfinished are zero, as the certificate requires), and the
// line-length distribution is pinned: most defences last the
// full 20 plies against this strategy, none ends at 14 or 16.
// A 20-ply line here is longest resistance against the known
// strategy; both-sides-optimal in the exact per-position DTM
// sense is the separate optimal_lines definition above.
#[test]
fn strategy_lines_19_piece_distribution() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/strategy-20.json");
    let json = std::fs::read_to_string(path).unwrap();
    let quoted: Vec<&str> = json.split('"').skip(1).step_by(2).collect();
    let mut strategy = komaochi_test::Strategy::default();
    for pair in quoted.windows(2) {
        if pair[0].contains('/') && (pair[0].contains(" b ") || pair[0].contains(" w ")) {
            let pos = Position::from_sfen(pair[0]).expect("certificate SFEN");
            // The header initial_sfen is followed by a key,
            // not a move; only SFEN/USI pairs are entries.
            if let Some(mv) = komaochi_test::Move::from_usi(pair[1]) {
                strategy.insert(pos, mv);
            }
        }
    }
    assert_eq!(strategy.len(), 241);
    let start = komaochi_test::handicap("19").unwrap();
    let result = komaochi_test::enumerate_strategy_lines(&start, 20, &strategy);
    assert_eq!(result.undefined, 0);
    assert_eq!(result.unfinished, 0);
    let mut by_len = std::collections::BTreeMap::new();
    for line in &result.lines {
        *by_len.entry(line.len()).or_insert(0usize) += 1;
    }
    assert_eq!(
        by_len,
        std::collections::BTreeMap::from([(12, 1_944), (18, 38_478), (20, 1_619_897)])
    );
}
