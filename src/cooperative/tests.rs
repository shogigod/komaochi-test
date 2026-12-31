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
