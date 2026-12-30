//! Formal tests: standard forms and move legality rules.

use komaochi_test::{
    GOLD, KING, KNIGHT, PAWN, Position, SHITATE, UWATE, cell, handicap, legal_moves, sq,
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
