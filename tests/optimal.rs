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
