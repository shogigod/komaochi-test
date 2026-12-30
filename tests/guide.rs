//! Quoted conditional guide: branch behaviour from the
//! quotation and the rules, not from search results.

use komaochi_test::{
    GuideDecision, apply, handicap, legal_moves, quoted_guide_frontier, quoted_guide_move,
};

// Play one uwate reply by USI, then the guide move.
fn uwate_then_guide(
    pos: &komaochi_test::Position,
    reply: &str,
    stage: usize,
    reached: bool,
) -> (komaochi_test::Position, GuideDecision) {
    let mv = legal_moves(pos)
        .into_iter()
        .find(|mv| mv.to_usi() == reply)
        .unwrap_or_else(|| panic!("uwate reply {reply} legal"));
    let reached = reached || (mv.kind() == 1 && mv.to() / 9 >= 5);
    let after = apply(pos, mv);
    let decision = quoted_guide_move(&after, stage, reached);
    let next = match decision {
        GuideDecision::Play(guide) => apply(&after, guide),
        _ => after,
    };
    (next, decision)
}

#[test]
fn quoted_guide_branches() {
    let start = handicap("10").unwrap();
    // King-only defence: capture never triggers, guide
    // completes through 76R and is then undefined.
    let (pos, _) = uwate_then_guide(&start, "5a4a", 0, false);
    let (pos, _) = uwate_then_guide(&pos, "4a5a", 1, false);
    let (pos, _) = uwate_then_guide(&pos, "5a4a", 2, false);
    let (pos, decision) = uwate_then_guide(&pos, "4a5a", 3, false);
    assert_eq!(decision, GuideDecision::SkipCapture);
    // Skip consumes no turn: rook guide is shitate's move.
    match quoted_guide_move(&pos, 4, false) {
        GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), "7h7f"),
        other => panic!("76R expected, got {other:?}"),
    }
    assert_eq!(quoted_guide_move(&pos, 5, false), GuideDecision::Undefined);

    // Straight 1-file pawn: reaches 1f before 75P, waits
    // through a king move, then the quoted capture 1g1f.
    let (pos, _) = uwate_then_guide(&start, "1c1d", 0, false);
    let (pos, _) = uwate_then_guide(&pos, "1d1e", 1, false);
    let (pos, _) = uwate_then_guide(&pos, "1e1f", 2, false);
    let (_, decision) = uwate_then_guide(&pos, "5a4a", 3, true);
    match decision {
        GuideDecision::Play(mv) => assert_eq!(mv.to_usi(), "1g1f"),
        other => panic!("capture expected, got {other:?}"),
    }
    // Same pawn pushed once more captures 1g first: the
    // quoted capture is unavailable, not skipped.
    let (_, decision) = uwate_then_guide(&pos, "1f1g", 3, true);
    assert_eq!(decision, GuideDecision::CaptureUnavailable);

    // Straight 7-file pawn captures the guide pawn on 7f:
    // 75P itself is illegal in that branch.
    let (pos, _) = uwate_then_guide(&start, "7c7d", 0, false);
    let (pos, _) = uwate_then_guide(&pos, "7d7e", 1, false);
    let (_, decision) = uwate_then_guide(&pos, "7e7f", 2, false);
    assert_eq!(decision, GuideDecision::Illegal { stage: 2 });
}

#[test]
fn quoted_guide_frontier_all_uwate_replies() {
    let frontier = quoted_guide_frontier();
    eprintln!("quoted guide frontier: {frontier:?}");
    assert_eq!(
        frontier.completed_paths,
        frontier.completed_with_capture + frontier.completed_without_capture
    );
    assert!(frontier.completed_with_capture > 0);
    assert!(frontier.completed_without_capture > 0);
    assert!(frontier.completed_positions > 0);
    assert!(frontier.completed_positions <= frontier.completed_paths);
    // 78R and 76P are always legal; 75P fails only in the
    // straight 7-file pawn branch above.
    assert_eq!(frontier.illegal_by_stage[0], 0);
    assert_eq!(frontier.illegal_by_stage[1], 0);
    // Exact exhaustive frontier over all uwate replies.
    assert_eq!(frontier.illegal_by_stage, [0, 0, 1, 0, 0]);
    assert_eq!(frontier.capture_unavailable, 16);
    assert_eq!(frontier.completed_paths, 44_083);
    assert_eq!(frontier.completed_with_capture, 5_436);
    assert_eq!(frontier.completed_without_capture, 38_647);
    assert_eq!(frontier.completed_positions, 2_614);
    assert_eq!(frontier.total_paths(), 44_100);
}
