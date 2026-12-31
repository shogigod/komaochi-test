//! Shortest cooperative mate lines, stored as procedures.
//!
//! Counts alone do not record a mate: these are all 14
//! distinct 12-ply cooperative lines of the 10-piece
//! handicap under the 6-file sideways guide (shitate:
//! 2h7h, 7g7f, 7f7e, 7h7f, 7f6f, 6f6c+), uwate moving
//! first. Each line is replayed against the legal moves
//! of its position and must end in checkmate, not
//! stalemate. Distinctness plus the enumeration totals
//! below (14 mate paths, all at ply 12, same first-move
//! distribution) make this the complete set for that
//! guide, not a sample. No line is a strategy: uwate
//! cooperates on every move.

use std::collections::{BTreeMap, BTreeSet};

use komaochi_test::{UWATE, apply, enumerate_sideways_guide, handicap, in_check, legal_moves};

const LINES_12_PLY: [&str; 14] = [
    "5a5b 2h7h 4c4d 7g7f 5b4c 7f7e 4c5d 7h7f 4d4e 7f6f 5d5e 6f6c+",
    "5a5b 2h7h 4c4d 7g7f 5b4c 7f7e 4d4e 7h7f 4c5d 7f6f 5d5e 6f6c+",
    "5a5b 2h7h 4c4d 7g7f 4d4e 7f7e 5b4c 7h7f 4c5d 7f6f 5d5e 6f6c+",
    "5a4b 2h7h 4c4d 7g7f 4b4c 7f7e 4c5d 7h7f 4d4e 7f6f 5d5e 6f6c+",
    "5a4b 2h7h 4c4d 7g7f 4b4c 7f7e 4d4e 7h7f 4c5d 7f6f 5d5e 6f6c+",
    "5a4b 2h7h 4c4d 7g7f 4d4e 7f7e 4b4c 7h7f 4c5d 7f6f 5d5e 6f6c+",
    "4c4d 2h7h 5a5b 7g7f 5b4c 7f7e 4c5d 7h7f 4d4e 7f6f 5d5e 6f6c+",
    "4c4d 2h7h 5a5b 7g7f 5b4c 7f7e 4d4e 7h7f 4c5d 7f6f 5d5e 6f6c+",
    "4c4d 2h7h 5a5b 7g7f 4d4e 7f7e 5b4c 7h7f 4c5d 7f6f 5d5e 6f6c+",
    "4c4d 2h7h 5a4b 7g7f 4b4c 7f7e 4c5d 7h7f 4d4e 7f6f 5d5e 6f6c+",
    "4c4d 2h7h 5a4b 7g7f 4b4c 7f7e 4d4e 7h7f 4c5d 7f6f 5d5e 6f6c+",
    "4c4d 2h7h 5a4b 7g7f 4d4e 7f7e 4b4c 7h7f 4c5d 7f6f 5d5e 6f6c+",
    "4c4d 2h7h 4d4e 7g7f 5a5b 7f7e 5b4c 7h7f 4c5d 7f6f 5d5e 6f6c+",
    "4c4d 2h7h 4d4e 7g7f 5a4b 7f7e 4b4c 7h7f 4c5d 7f6f 5d5e 6f6c+",
];

// Shitate moves shared by every line: rook to 7h, pawn
// 7g-7f-7e opens the rook file, rook up to 7f, sideways
// to 6f (a file the uwate king is not on in these lines),
// then promotion 6f6c+.
const SHITATE_MOVES: [&str; 6] = ["2h7h", "7g7f", "7f7e", "7h7f", "7f6f", "6f6c+"];

#[test]
fn shortest_cooperative_lines_all_mate_in_12() {
    let distinct: BTreeSet<&str> = LINES_12_PLY.iter().copied().collect();
    assert_eq!(distinct.len(), 14, "lines are pairwise distinct");

    let mut by_first: BTreeMap<&str, u128> = BTreeMap::new();
    for line in LINES_12_PLY {
        let moves: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(moves.len(), 12, "{line}");
        *by_first.entry(moves[0]).or_default() += 1;
        for (index, shitate_move) in SHITATE_MOVES.iter().enumerate() {
            assert_eq!(moves[2 * index + 1], *shitate_move, "{line}");
        }

        let mut pos = handicap("10").unwrap();
        assert_eq!(pos.turn, UWATE);
        for usi in &moves {
            let mv = legal_moves(&pos)
                .into_iter()
                .find(|mv| mv.to_usi() == *usi)
                .unwrap_or_else(|| panic!("{usi} legal in {} ({line})", pos.to_sfen()));
            pos = apply(&pos, mv);
        }
        assert_eq!(pos.turn, UWATE, "{line}");
        assert!(in_check(&pos, UWATE), "mate, not stalemate: {line}");
        assert!(legal_moves(&pos).is_empty(), "no reply: {line}");
    }

    // Representative line, first of the set, for readers
    // who need one procedure rather than the whole set.
    assert_eq!(
        LINES_12_PLY[0],
        "5a5b 2h7h 4c4d 7g7f 5b4c 7f7e 4c5d 7h7f 4d4e 7f6f 5d5e 6f6c+"
    );

    // Pages data is the same set, not a second copy that
    // can drift: every stored line appears verbatim in
    // docs/cooperative-12.json, which the page lists and
    // replays.
    let pages = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/docs/cooperative-12.json"
    ))
    .unwrap();
    assert!(pages.contains("\"count\": 14"), "{pages}");
    for line in LINES_12_PLY {
        assert!(pages.contains(&format!("\"{line}\"")), "{line}");
    }

    // Completeness for this guide: the exhaustive
    // enumeration over every uwate reply counts exactly
    // these 14 mate paths, all at ply 12, with the same
    // first-move distribution as the stored lines.
    let e = enumerate_sideways_guide(6);
    assert_eq!(e.mate_paths, 14);
    assert_eq!(e.mate_by_ply.len(), 1);
    assert_eq!(e.mate_by_ply.get(&12), Some(&14));
    assert_eq!(e.mate_by_first.len(), by_first.len());
    for (first, count) in &by_first {
        assert_eq!(e.mate_by_first.get(*first), Some(count), "first {first}");
    }
}

// Representative 14-ply line: the target-1 guide with one
// finishing stage mates 241,002 paths at ply 14 (pinned
// counts in tests/cooperative.rs); extraction must return
// a concrete procedure, replayed here to checkmate.
#[test]
fn representative_14_ply_line_replays_to_mate() {
    let line = komaochi_test::representative_mate_line(1, &["TcKb|TcKc|TcTr"], 14)
        .expect("241,002 mate paths at ply 14, so a line exists");
    assert_eq!(line.len(), 14, "{line:?}");
    let mut pos = handicap("10").unwrap();
    for usi in &line {
        let mv = legal_moves(&pos)
            .into_iter()
            .find(|mv| &mv.to_usi() == usi)
            .unwrap_or_else(|| panic!("illegal move {usi} in {line:?}"));
        pos = apply(&pos, mv);
    }
    assert!(in_check(&pos, UWATE), "final position in check: {line:?}");
    assert!(
        legal_moves(&pos).is_empty(),
        "checkmate, not stalemate: {line:?}"
    );
    println!("representative 14-ply line: {}", line.join(" "));
}
