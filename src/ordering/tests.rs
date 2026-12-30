//! Ordering tests: guide admission and guide-only class.

use crate::{MateSolver, apply, handicap, legal_moves, position_hash};

// Guide under a candidate limit is ordering only: the
// candidate set is unchanged (class-bound soundness) and
// a guide inside the set is tried first.
#[test]
fn guide_orders_inside_candidate_set() {
    let start = handicap("10").unwrap();
    let reply = legal_moves(&start)
        .into_iter()
        .find(|mv| mv.to_usi() == "5a5b")
        .unwrap();
    let pos = apply(&start, reply);
    let moves = legal_moves(&pos);
    let path = [(0, 0), (1, 1)];
    let order = |solver: &MateSolver| {
        let mut children = Vec::new();
        solver.order_children(
            &pos,
            position_hash(&pos),
            pos.king_squares(),
            32,
            &path,
            &moves,
            &mut children,
            None,
        );
        children.into_iter().map(|(_, mv)| mv).collect::<Vec<_>>()
    };
    let mut solver = MateSolver::new();
    solver.candidate_limit = 4;
    let plain = order(&solver);
    assert_eq!(plain.len(), 4);
    // Guide on the last-ranked candidate: set must not
    // change, order must put the guide first.
    solver.guide_moves = vec![*plain.last().unwrap()];
    let guided = order(&solver);
    assert_eq!(guided[0], *plain.last().unwrap());
    let mut a: Vec<u32> = plain.iter().map(|mv| mv.packed()).collect();
    let mut b: Vec<u32> = guided.iter().map(|mv| mv.packed()).collect();
    a.sort_unstable();
    b.sort_unstable();
    assert_eq!(a, b);
    // Guide outside the set is not admitted by default,
    // and is admitted first (set grows by exactly the
    // guide) only under guide_admit.
    let outside = moves.iter().find(|mv| !plain.contains(mv)).unwrap();
    solver.guide_moves = vec![*outside];
    assert_eq!(order(&solver), plain);
    solver.guide_admit = true;
    let admitted = order(&solver);
    assert_eq!(admitted.len(), plain.len() + 1);
    assert_eq!(admitted[0], *outside);
    assert_eq!(&admitted[1..], &plain[..]);
    // Guide-only: legal guide is the sole child, and
    // an illegal guide falls through to the candidate set.
    solver.guide_admit = false;
    solver.guide_only = true;
    solver.guide_moves = vec![plain[0]];
    assert_eq!(order(&solver), vec![plain[0]]);
    solver.guide_moves = vec![crate::Move::from_usi("1a1b").unwrap()];
    assert_eq!(order(&solver), plain);
    solver.guide_only = false;
    // An illegal guide admits nothing.
    solver.guide_moves = vec![crate::Move::from_usi("1a1b").unwrap()];
    assert_eq!(order(&solver), plain);
}
