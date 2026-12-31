//! Guide-template substitution tests.

use super::guide_decision;
use crate::Position;
use crate::guide::GuideDecision;

// King on rank d, dragon on 1c: `TcTr` names 1c1d, the
// king's rank. Substitution must be simultaneous: the
// sequential `replace` chain this replaced rewrote the
// `r` result `d` again as the dragon-rank placeholder,
// yielding the illegal 1c1c and falling through to the
// next alternative, which silently changed every count
// for templates containing `r`.
#[test]
fn king_rank_d_is_not_rewritten_as_dragon_rank() {
    let pos = Position::from_sfen("9/9/8+R/4k4/9/9/9/9/4K4 b -").expect("valid SFEN");
    let mut scratch = Vec::new();
    match guide_decision(&pos, 7, false, 1, &["TcTr"], &mut scratch) {
        GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), "1c1d"),
        other => panic!("expected 1c1d, got {other:?}"),
    }
}

// Packed frontier key round-trips exactly, including the
// no-first-move sentinel and maximal hand counts, and is
// 48 bytes against 112 for the unpacked tuple key.
#[test]
fn packed_state_round_trips() {
    use super::State;
    assert_eq!(std::mem::size_of::<State>(), 48);
    let mut pos = crate::handicap("10").expect("10-piece handicap");
    pos.hands = [[18, 4, 4, 4, 4, 2, 2], [0, 1, 2, 3, 4, 1, 0]];
    for (stage, reached, first) in [(0, false, u32::MAX), (14, true, 0), (7, true, 0x4_3210)] {
        let (back, stage_back, reached_back, first_back) =
            State::pack(&pos, stage, reached, first).unpack();
        assert_eq!(back, pos);
        assert_eq!(
            (stage_back, reached_back, first_back),
            (stage, reached, first)
        );
    }
}

// King-file-conditional sideways targets: code 0 is the
// far edge from the king, code 10 the king's own file;
// from stage 6, T follows the rook's actual file.
#[test]
fn conditional_sideways_targets_follow_king_file() {
    let mut scratch = Vec::new();
    // King on 8a, rook on 7f: far edge is file 9, king
    // file is 8.
    let pos = Position::from_sfen("1k7/9/9/9/9/2R6/9/9/4K4 b -").expect("valid SFEN");
    for (code, want) in [(0, "7f9f"), (10, "7f8f")] {
        match guide_decision(&pos, 5, false, code, &[], &mut scratch) {
            GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), want),
            other => panic!("expected {want}, got {other:?}"),
        }
    }
    // King on 2a: far edge is file 1, king file is 2.
    let pos = Position::from_sfen("7k1/9/9/9/9/2R6/9/9/4K4 b -").expect("valid SFEN");
    for (code, want) in [(0, "7f1f"), (10, "7f2f")] {
        match guide_decision(&pos, 5, false, code, &[], &mut scratch) {
            GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), want),
            other => panic!("expected {want}, got {other:?}"),
        }
    }
    // Rook already sideways on 9f: promotion names file 9
    // under either conditional code.
    let pos = Position::from_sfen("7k1/9/9/9/9/R8/9/9/4K4 b -").expect("valid SFEN");
    for code in [0, 10] {
        match guide_decision(&pos, 6, false, code, &[], &mut scratch) {
            GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), "9f9c+"),
            other => panic!("expected 9f9c+, got {other:?}"),
        }
    }
}

// Version-1 checkpoint keys (dense 6-bit board in nine
// words, stage/flag/turn/first in word 7 spare bits, hands
// in word 8) convert to the sparse key without loss, so a
// frontier saved before the shrink resumes in place. The
// legacy words here are built from the version-1 layout
// directly, not by the current packer.
#[test]
fn legacy_packed_state_converts() {
    use super::State;
    let mut pos = crate::handicap("10").expect("10-piece handicap");
    pos.hands = [[3, 0, 1, 0, 2, 0, 0], [5, 1, 0, 0, 0, 1, 0]];
    let mut words = [0u64; 9];
    for (square, &cell) in pos.board.iter().enumerate() {
        let bit = 6 * square;
        words[bit / 64] |= (cell as u64) << (bit % 64);
        if bit % 64 > 58 {
            words[bit / 64 + 1] |= (cell as u64) >> (64 - bit % 64);
        }
    }
    words[7] |= (11u64 << 38) | (1u64 << 42) | ((pos.turn as u64) << 43) | (0x12345u64 << 44);
    let widths = [5u32, 3, 3, 3, 3, 2, 2];
    let mut shift = 0;
    for hand in &pos.hands {
        for (kind, &count) in hand.iter().enumerate() {
            words[8] |= (count as u64) << shift;
            shift += widths[kind];
        }
    }
    let (back, stage, reached, first) = State::from_legacy_words(words).unpack();
    assert_eq!(back, pos);
    assert_eq!((stage, reached, first), (11, true, 0x12345));
    assert_eq!(
        State::from_legacy_words(words),
        State::pack(&pos, 11, true, 0x12345)
    );
}

// Per-position undefendable sideways target (code 11):
// nearest file to the king that the king is not on and
// from which no king reply defends the promotion square.
#[test]
fn undefendable_sideways_target_follows_king() {
    let mut scratch = Vec::new();
    // King on 8b: files 6 and 9 are within one king step
    // of defending their promotion square, file 5 is the
    // nearest undefendable file (representative 7f5f).
    let pos = Position::from_sfen("9/1k7/9/9/9/2R6/9/9/4K4 b -").expect("valid SFEN");
    match guide_decision(&pos, 5, false, 11, &[], &mut scratch) {
        GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), "7f5f"),
        other => panic!("expected 7f5f, got {other:?}"),
    }
    // King on 6b: files 3 and 9 are equally near and
    // undefendable; the smaller file wins (7f3f).
    let pos = Position::from_sfen("9/3k5/9/9/9/2R6/9/9/4K4 b -").expect("valid SFEN");
    match guide_decision(&pos, 5, false, 11, &[], &mut scratch) {
        GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), "7f3f"),
        other => panic!("expected 7f3f, got {other:?}"),
    }
    // King on 8b with own pawns on 7b and 7c closing every
    // approach to 6c: file 6 is exactly undefendable at
    // Chebyshev distance 2 and nearer than file 5.
    let pos = Position::from_sfen("9/1kp6/2p6/9/9/2R6/9/9/4K4 b -").expect("valid SFEN");
    match guide_decision(&pos, 5, false, 11, &[], &mut scratch) {
        GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), "7f6f"),
        other => panic!("expected 7f6f, got {other:?}"),
    }
    // Own pawns on 8f and 6f block every sideways move:
    // no undefendable file exists, so the stage is illegal
    // rather than falling back to a defendable file.
    let pos = Position::from_sfen("4k4/9/9/9/9/1PRP5/9/9/4K4 b -").expect("valid SFEN");
    match guide_decision(&pos, 5, false, 11, &[], &mut scratch) {
        GuideDecision::Illegal { stage: 5 } => {}
        other => panic!("expected illegal stage 5, got {other:?}"),
    }
    // Rook already sideways on 5f: promotion names file 5
    // under code 11, following the rook's actual file.
    let pos = Position::from_sfen("9/1k7/9/9/9/4R4/9/9/4K4 b -").expect("valid SFEN");
    match guide_decision(&pos, 6, false, 11, &[], &mut scratch) {
        GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), "5f5c+"),
        other => panic!("expected 5f5c+, got {other:?}"),
    }
}

// Fresh-run spill pin: with the threshold lowered to one
// state, a brand-new checkpointed enumeration must stop
// at the first saved boundary over threshold (not expand
// in memory), resume sharded, and still reach the exact
// known target-6 counts. This is the new-run path; the
// resume-only sharding it replaced OOMed fresh runs.
#[test]
fn fresh_run_spills_to_shards_and_matches_known_counts() {
    use super::checkpoint::run_enumeration_with_threshold;
    let path =
        std::env::temp_dir().join(format!("komaochi-fresh-spill-{}.ckpt", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let first =
        run_enumeration_with_threshold(6, &[], Some((&path, None)), 1).expect("fresh stage");
    assert!(!first.complete, "spill boundary returns incomplete");
    assert_eq!(first.next_ply, 2);
    assert!(first.frontier_states > 1);
    assert_eq!(first.stages_done, 1);
    assert!(std::fs::metadata(&path).expect("checkpoint").len() > 0);
    let mut outcome = first;
    for _ in 0..20 {
        if outcome.complete {
            break;
        }
        outcome =
            run_enumeration_with_threshold(6, &[], Some((&path, None)), 1).expect("resumed stage");
    }
    assert!(outcome.complete, "enumeration completes via shards");
    // Exact exhaustive counts, as pinned independently in
    // tests/cooperative.rs for the in-memory enumeration.
    assert_eq!(outcome.enumeration.mate_paths, 14);
    assert_eq!(outcome.enumeration.mate_by_ply.get(&12), Some(&14));
    assert_eq!(outcome.enumeration.undefined_paths, 5_658_138);
    assert_eq!(outcome.enumeration.illegal_paths, 3_102_491);
    assert_eq!(outcome.enumeration.total_paths(), 8_760_659);
    let _ = std::fs::remove_file(&path);
}
