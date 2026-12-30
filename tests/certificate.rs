//! The published 19-piece strategy certificate, pinned in
//! the test gate: `docs/strategy-20.json` must verify
//! against every uwate defence at depth 20, so the upper
//! half of DTM = 20 cannot rot while the code changes.
//! The independent verifier is tools/verify_strategy.py;
//! this test ties the same file to `cargo test`.

use komaochi_test::{
    Move, Position, SHITATE, Strategy, UWATE, apply, handicap, in_check, legal_moves,
    verify_strategy_map,
};
use std::collections::HashSet;

// Traverse the certificate tree: (checkmate terminals,
// stalemate terminals, strategy positions reached). Memoised
// on (position, plies) like the verifier, so counts are per
// distinct node of the 482-node DAG, matching the Python
// verifier's accounting.
fn traverse(
    pos: &Position,
    plies: u32,
    strategy: &Strategy,
    seen: &mut HashSet<(Position, u32)>,
    reached: &mut HashSet<Position>,
) -> (usize, usize) {
    if !seen.insert((*pos, plies)) {
        return (0, 0);
    }
    let moves = legal_moves(pos);
    if moves.is_empty() {
        // A terminal is a mate of uwate, never of shitate.
        assert_eq!(pos.turn, UWATE, "terminal is uwate to move");
        return if in_check(pos, UWATE) { (1, 0) } else { (0, 1) };
    }
    assert!(plies > 0, "strategy exceeds depth at {}", pos.to_sfen());
    if pos.turn == SHITATE {
        reached.insert(*pos);
        let mv = strategy[pos];
        traverse(&apply(pos, mv), plies - 1, strategy, seen, reached)
    } else {
        moves.iter().fold((0, 0), |(mate, stale), &mv| {
            let (m, s) = traverse(&apply(pos, mv), plies - 1, strategy, seen, reached);
            (mate + m, stale + s)
        })
    }
}

// Quoted strings of the strategy object, in file order:
// SFEN key, USI move, SFEN key, USI move, ...
fn strategy_entries(json: &str) -> Vec<String> {
    let object = json
        .split_once("\"strategy\": {")
        .expect("certificate has a strategy object")
        .1;
    let mut quoted = Vec::new();
    let mut rest = object;
    while let Some(open) = rest.find('"') {
        let after = &rest[open + 1..];
        let close = after.find('"').expect("quoted string closes");
        quoted.push(after[..close].to_string());
        rest = &after[close + 1..];
    }
    quoted
}

#[test]
fn strategy_20_certificate_verifies() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/strategy-20.json");
    let json = std::fs::read_to_string(path).unwrap();
    // Header claims stay the ones the proof was issued under.
    assert!(json.contains("\"handicap\": \"19\""), "handicap claim");
    assert!(json.contains("\"claim\": \"DTM <= 20\""), "DTM claim");
    // The certificate does not name its own starting
    // position or rule convention: both are pinned here and
    // in the Python verifier, so a certificate for an easier
    // position cannot pass either gate.
    assert!(
        json.contains("\"initial_sfen\": \"4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w -\""),
        "initial SFEN is the 19-piece standard form"
    );
    assert!(
        json.contains("\"stalemate_is_win\": true"),
        "stalemate convention"
    );
    assert!(
        json.contains("\"checkmate_terminals\": 21"),
        "checkmate terminal claim"
    );
    assert!(
        json.contains("\"stalemate_terminals\": 0"),
        "pure checkmate certificate"
    );
    let quoted = strategy_entries(&json);
    assert_eq!(quoted.len() % 2, 0, "SFEN/USI pairs");
    let mut strategy = Strategy::default();
    for pair in quoted.as_chunks::<2>().0 {
        let pos = Position::from_sfen(&pair[0])
            .unwrap_or_else(|| panic!("certificate SFEN parses: {}", pair[0]));
        // Round trip: the key is canonical SFEN, not a
        // near-miss the parser silently repaired.
        assert_eq!(pos.to_sfen(), pair[0], "canonical SFEN key");
        let parsed = Move::from_usi(&pair[1])
            .unwrap_or_else(|| panic!("certificate move parses: {}", pair[1]));
        // USI board moves carry no kind; resolve against the
        // legal moves of the position, which also proves the
        // certificate move is legal where it is prescribed.
        let legal: Vec<Move> = legal_moves(&pos)
            .into_iter()
            .filter(|m| {
                m.from() == parsed.from()
                    && m.to() == parsed.to()
                    && m.promote() == parsed.promote()
                    && (parsed.from().is_some() || m.kind() == parsed.kind())
            })
            .collect();
        assert_eq!(legal.len(), 1, "certificate move legal: {}", pair[1]);
        let mv = legal[0];
        assert!(
            strategy.insert(pos, mv).is_none(),
            "duplicate strategy position: {}",
            pair[0]
        );
    }
    assert_eq!(strategy.len(), 241, "certificate entry count");
    let root = handicap("19").unwrap();
    // Every uwate defence mates within 20 plies...
    assert!(
        verify_strategy_map(&root, 20, &strategy),
        "DTM <= 20 certificate"
    );
    // ...and this certificate alone proves no less: the
    // depth-18 half of DTM = 20 is the exact disproof, not
    // a shorter reading of the same strategy.
    assert!(
        !verify_strategy_map(&root, 18, &strategy),
        "certificate must not verify at depth 18"
    );
    // Header counts are recomputed, not trusted: every
    // terminal is a checkmate, none is a stalemate, and
    // every strategy entry is reached (no padding).
    let mut reached = HashSet::new();
    let (checkmate, stalemate) = traverse(&root, 20, &strategy, &mut HashSet::new(), &mut reached);
    assert_eq!((checkmate, stalemate), (21, 0), "terminal kinds");
    assert_eq!(reached.len(), strategy.len(), "all entries reached");
}
