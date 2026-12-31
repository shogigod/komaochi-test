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
// 72 bytes against 112 for the unpacked tuple key.
#[test]
fn packed_state_round_trips() {
    use super::State;
    assert_eq!(std::mem::size_of::<State>(), 72);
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
