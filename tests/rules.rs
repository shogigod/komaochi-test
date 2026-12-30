//! Formal tests: standard forms and move legality rules.

use komaochi_test::{
    BISHOP, GOLD, KING, KNIGHT, LANCE, Move, PAWN, Position, ROOK, SHITATE, UWATE, cell, handicap,
    legal_moves, sq,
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

// SFEN parses back exactly: standard forms, promoted pieces,
// two-digit hand counts, optional move number. Malformed
// SFEN is None, never a repaired position.
#[test]
fn sfen_round_trip() {
    for name in ["19", "10", "fu-sanbyo"] {
        let pos = handicap(name).unwrap();
        assert_eq!(Position::from_sfen(&pos.to_sfen()), Some(pos), "{name}");
    }
    let promoted = "4k4/9/2+P6/9/9/9/PP1PPPPPP/1BR6/LNSGKGSNL b -";
    assert_eq!(Position::from_sfen(promoted).unwrap().to_sfen(), promoted);
    let hands = "4k4/9/9/9/9/9/9/9/4K4 b 18P2r 1";
    assert_eq!(
        Position::from_sfen(hands).unwrap().to_sfen(),
        "4k4/9/9/9/9/9/9/9/4K4 b 18P2r"
    );
    for bad in [
        // Eight ranks, short rank, dangling promotion.
        "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1 w -",
        "4k4/9/9/9/9/9/PPPPPPPP/1B5R1/LNSGKGSNL w -",
        "4k4/9/9/9/9/9/PPPPPPPP+/1B5R1/LNSGKGSNL w -",
        // Promoted gold, missing king, two uwate kings.
        "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNS+GKGSNL w -",
        "9/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w -",
        "3k1k3/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w -",
        // King in hand, trailing hand count, bad turn.
        "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w K",
        "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w 3",
        "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w 0p",
        "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL x -",
    ] {
        assert!(Position::from_sfen(bad).is_none(), "{bad}");
    }
}

// Initial legal move counts from the rules: lone king has five
// moves; king plus nine pawns has nine pawn moves plus king moves
// not blocked by its own pawns (king on 5a, pawns on rank 3).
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
    // Uwate king 1a, shitate gold 2c covers 1b/2b, knight 3c covers 2a.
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

fn file_is(s: usize, file: usize) -> bool {
    s % 9 == file
}
fn rank_is(s: usize, rank: usize) -> bool {
    s / 9 == rank
}

// Pin: a gold shielding its king from a slider may move
// along the pin line but not off it. Expected from the
// rules: a move exposing the king to check is illegal.
// from_usi carries no kind for board moves, so compare
// from/to/promote, never the packed move itself.
#[test]
fn pinned_piece_moves() {
    let has = |pos: &Position, usi: &str| {
        let want = Move::from_usi(usi).unwrap();
        legal_moves(pos).iter().any(|mv| {
            mv.from() == want.from() && mv.to() == want.to() && mv.promote() == want.promote()
        })
    };
    let mut pos = Position::empty();
    pos.board[sq(8, 0)] = cell(KING, UWATE, false);
    pos.board[sq(4, 7)] = cell(GOLD, SHITATE, false);
    pos.board[sq(4, 8)] = cell(KING, SHITATE, false);
    // Rook and lance on the file pin the gold to the file.
    for kind in [ROOK, LANCE] {
        pos.board[sq(4, 0)] = cell(kind, UWATE, false);
        assert!(has(&pos, "5h5g"), "along the pin line stays shielding");
        assert!(!has(&pos, "5h6h"), "sideways exposes the king");
        assert!(!has(&pos, "5h4h"), "sideways exposes the king");
    }
    // No slider behind the gold: sideways is legal again.
    // A promoted lance moves as gold and does not pin; a
    // promoted bishop slides only diagonally, so on the
    // file it does not pin either.
    for (kind, promoted) in [(PAWN, false), (LANCE, true), (BISHOP, true)] {
        pos.board[sq(4, 0)] = cell(kind, UWATE, promoted);
        assert!(has(&pos, "5h6h"), "no pin from kind {kind}");
    }
    // Bishop on the diagonal pins the gold to the diagonal.
    pos.board[sq(4, 0)] = 0;
    pos.board[sq(4, 7)] = 0;
    pos.board[sq(3, 7)] = cell(GOLD, SHITATE, false);
    pos.board[sq(0, 4)] = cell(BISHOP, UWATE, false);
    assert!(has(&pos, "6h7g"), "along the diagonal stays shielding");
    assert!(!has(&pos, "6h6g"), "off the diagonal exposes the king");
    assert!(!has(&pos, "6h5h"), "off the diagonal exposes the king");
    // A lance pins only toward the king: an uwate lance
    // below the king attacks away from it, so no pin.
    let mut pos = Position::empty();
    pos.board[sq(8, 0)] = cell(KING, UWATE, false);
    pos.board[sq(4, 4)] = cell(KING, SHITATE, false);
    pos.board[sq(4, 5)] = cell(GOLD, SHITATE, false);
    pos.board[sq(4, 8)] = cell(LANCE, UWATE, false);
    assert!(has(&pos, "5f6f"), "lance attacking away does not pin");
}

// King legality: destination safety with the origin vacated.
// Expected from the rules: a king may not stay on a slider's
// ray, capture a defended piece, or step next to the other
// king; capturing an undefended checking piece is legal.
#[test]
fn king_move_legality() {
    let has = |pos: &Position, usi: &str| {
        let want = Move::from_usi(usi).unwrap();
        legal_moves(pos).iter().any(|mv| {
            mv.from() == want.from() && mv.to() == want.to() && mv.promote() == want.promote()
        })
    };
    // Rook on the file: sideways escapes, along the ray does not.
    let mut pos = Position::empty();
    pos.board[sq(4, 4)] = cell(KING, UWATE, false);
    pos.board[sq(4, 8)] = cell(ROOK, SHITATE, false);
    pos.board[sq(0, 0)] = cell(KING, SHITATE, false);
    pos.turn = UWATE;
    assert!(has(&pos, "5e6e"), "sideways leaves the ray");
    assert!(!has(&pos, "5e5d"), "origin vacated, ray still covers");
    assert!(!has(&pos, "5e5f"), "toward the rook stays on the ray");
    // Defended gold checking the king cannot be captured;
    // undefended, the same capture is legal.
    let mut pos = Position::empty();
    pos.board[sq(4, 4)] = cell(KING, UWATE, false);
    pos.board[sq(4, 3)] = cell(GOLD, SHITATE, false);
    pos.board[sq(3, 3)] = cell(GOLD, SHITATE, false);
    pos.board[sq(0, 0)] = cell(KING, SHITATE, false);
    pos.turn = UWATE;
    assert!(!has(&pos, "5e5d"), "defender covers the capture square");
    pos.board[sq(3, 3)] = 0;
    assert!(has(&pos, "5e5d"), "undefended checking piece falls");
    // Kings may not stand adjacent.
    let mut pos = Position::empty();
    pos.board[sq(4, 4)] = cell(KING, UWATE, false);
    pos.board[sq(4, 2)] = cell(KING, SHITATE, false);
    pos.turn = UWATE;
    assert!(!has(&pos, "5e5d"), "adjacent to the opposing king");
    assert!(has(&pos, "5e4e"), "knight distance from the king is safe");
}
