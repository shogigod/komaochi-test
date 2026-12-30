//! Cooperative mate line: one legal line, uwate helping.
//! This is a seed for reverse analysis, never a strategy:
//! it proves nothing against any other uwate reply.

use komaochi_test::{UWATE, apply, handicap, in_check, legal_moves};

// The 18-ply line found by rollout (286/2000 seeds at
// depth 32): uwate cooperates, walking the king 5a-5b-6a-5a-6a
// into the promoted bishop and promoted pawn net. Every move
// is resolved against the legal moves of its position, so the
// line is verified by the rules, not trusted from the search.
#[test]
fn ten_piece_cooperative_mate_within_32() {
    let line = [
        "5a5b", "5g5f", "4c4d", "5f5e", "5c5d", "5e5d", "6c6d", "7g7f", "2c2d", "8h4d", "9c9d",
        "4d5c+", "5b6a", "5c6c", "6a5a", "5d5c+", "5a6a", "6c6b",
    ];
    assert!(line.len() <= 32);
    let mut pos = handicap("10").unwrap();
    assert_eq!(pos.turn, UWATE);
    for usi in line {
        let mv = legal_moves(&pos)
            .into_iter()
            .find(|mv| mv.to_usi() == usi)
            .unwrap_or_else(|| panic!("{usi} legal in {}", pos.to_sfen()));
        pos = apply(&pos, mv);
    }
    // Mate, not stalemate: uwate to move, in check, no reply.
    assert_eq!(pos.turn, UWATE);
    assert!(in_check(&pos, UWATE), "final {}", pos.to_sfen());
    assert!(legal_moves(&pos).is_empty(), "final {}", pos.to_sfen());
}
