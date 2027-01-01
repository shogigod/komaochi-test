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

// Ring-scan defender scores equal the brute-force list
// form on every legal move of several positions (hand-
// pawn probe, both handicap starts, king far from any
// shitate piece): the scan removal must not reorder.
#[test]
fn defender_score_cached_matches_plain() {
    use crate::ordering::scores::{defender_base, defender_score, defender_score_cached};
    use crate::{KING, Position, SHITATE, UWATE, cell_kind, cell_owner, file_of, on_board, rank_of};
    // Brute-force oracle: nearest shitate distance and
    // mobility by full board scan, as the old list form.
    let oracle = |pos: &Position, mv: crate::Move| {
        let mut score = 0;
        if pos.board[mv.to()] != 0 {
            score += 500 + cell_kind(pos.board[mv.to()]) as i32 * 20;
        }
        if let Some(k0) = pos.king_squares()[UWATE as usize] {
            let k = if mv.kind() == KING { mv.to() } else { k0 };
            let (kf, kr) = (file_of(k), rank_of(k));
            let mut nearest = 18;
            for (s, &c) in pos.board.iter().enumerate() {
                if c != 0 && cell_owner(c) == SHITATE && s != mv.to() {
                    nearest = nearest.min((file_of(s) - kf).abs() + (rank_of(s) - kr).abs());
                }
            }
            score += nearest * 20;
            for df in -1..=1 {
                for dr in -1..=1 {
                    if (df, dr) != (0, 0) && on_board(kf + df, kr + dr) {
                        score += 5;
                    }
                }
            }
        }
        score
    };
    let positions = [
        Position::from_sfen("6+B2/9/9/9/9/P3k4/1PPP1PPPP/7RL/LNSGKGSN1 w p").unwrap(),
        Position::from_sfen("9/9/9/9/P8/2k6/1P1PPPPPP/1B5R1/LNSGKGSNL w p").unwrap(),
        handicap("19").unwrap(),
        handicap("10").unwrap(),
        Position::from_sfen("8k/9/9/9/9/9/9/9/K8 w -").unwrap(),
        Position::from_sfen("9/9/4k4/9/3PPP3/9/9/9/K8 w p").unwrap(),
    ];
    for pos in &positions {
        let king = pos.king_squares()[UWATE as usize];
        let base = defender_base(pos, king);
        for mv in legal_moves(pos) {
            assert_eq!(defender_score(pos, mv, king), oracle(pos, mv), "move {}", mv.to_usi());
            assert_eq!(
                defender_score_cached(pos, mv, king, base.as_ref(), [500, 20, 20, 5]),
                oracle(pos, mv),
                "cached move {}",
                mv.to_usi()
            );
        }
    }

    // Random playouts from both handicap starts: cached
    // and ring scores against the oracle at every uwate
    // node reached (captures, drops, ties included).
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 33) as usize
    };
    for start in ["19", "10"] {
        for _ in 0..120 {
            let mut pos = handicap(start).unwrap();
            for _ in 0..80 {
                let moves = legal_moves(&pos);
                if moves.is_empty() {
                    break;
                }
                if pos.turn == UWATE {
                    let king = pos.king_squares()[UWATE as usize];
                    let base = defender_base(&pos, king);
                    for mv in &moves {
                        assert_eq!(defender_score(&pos, *mv, king), oracle(&pos, *mv));
                        assert_eq!(
                            defender_score_cached(&pos, *mv, king, base.as_ref(), [500, 20, 20, 5]),
                            oracle(&pos, *mv),
                            "cached {} at {}",
                            mv.to_usi(),
                            pos.to_sfen()
                        );
                    }
                }
                pos = apply(&pos, moves[next() % moves.len()]);
            }
        }
    }
}

// Attacker promotion-only / raw modes: same move set as
// scored ordering; mode 1 promotes the guide first and
// keeps raw order otherwise, mode 2 is raw legal order.
#[test]
fn attacker_order_modes_keep_move_set() {
    let start = handicap("19").unwrap();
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
            18,
            &path,
            &moves,
            &mut children,
            None,
        );
        children.into_iter().map(|(_, mv)| mv).collect::<Vec<_>>()
    };
    let mut solver = MateSolver::new();
    solver.guide_moves = vec![*moves.last().unwrap()];
    solver.attacker_order_mode = 1;
    let promoted = order(&solver);
    assert_eq!(promoted[0], *moves.last().unwrap());
    assert_eq!(&promoted[1..], &moves[..moves.len() - 1]);
    solver.attacker_order_mode = 2;
    assert_eq!(order(&solver), moves);
}

// Attacker weights parameterise the scored ordering:
// zero weights score every move 0 (no guide/best here),
// default weights score some move above 0, and the
// move set is unchanged either way.
#[test]
fn attacker_weights_parameterise_scores() {
    let start = handicap("19").unwrap();
    let reply = legal_moves(&start)
        .into_iter()
        .find(|mv| mv.to_usi() == "5a5b")
        .unwrap();
    let pos = apply(&start, reply);
    let moves = legal_moves(&pos);
    let path = [(0, 0), (1, 1)];
    let scored = |solver: &MateSolver| {
        let mut children = Vec::new();
        solver.order_children(
            &pos,
            position_hash(&pos),
            pos.king_squares(),
            18,
            &path,
            &moves,
            &mut children,
            None,
        );
        children
    };
    let mut solver = MateSolver::new();
    assert!(scored(&solver).iter().any(|&(score, _)| score > 0));
    solver.attacker_weights = [0, 0, 0, 0];
    solver.attacker_check_weight = 0;
    let zero = scored(&solver);
    assert!(zero.iter().all(|&(score, _)| score == 0));
    assert_eq!(zero.len(), moves.len());
    // Check weight alone scores only checking moves:
    // pawn 5c-5b checks the king on 5a, king moves do
    // not, so scores are exactly {77, 0} with both seen.
    let pos = crate::Position::from_sfen("4k4/9/4P4/9/9/9/9/9/4K4 b -").unwrap();
    let moves = legal_moves(&pos);
    solver.attacker_check_weight = 77;
    let mut checked = Vec::new();
    solver.order_children(
        &pos,
        position_hash(&pos),
        pos.king_squares(),
        18,
        &path,
        &moves,
        &mut checked,
        None,
    );
    assert_eq!(checked.len(), moves.len());
    assert!(checked.iter().all(|&(score, _)| score == 0 || score == 77));
    assert!(checked.iter().any(|&(score, _)| score == 77));
    assert!(checked.iter().any(|&(score, _)| score == 0));
}

// Defender weights parameterise the scored ordering:
// zero weights (axis anchors off) score every move 0,
// default weights score some move above 0.
#[test]
fn defender_weights_parameterise_scores() {
    let pos = handicap("19").unwrap();
    let moves = legal_moves(&pos);
    let scored = |solver: &MateSolver| {
        let mut children = Vec::new();
        solver.order_children(
            &pos,
            position_hash(&pos),
            pos.king_squares(),
            18,
            &[],
            &moves,
            &mut children,
            None,
        );
        children
    };
    let mut solver = MateSolver::new();
    solver.axis_mode = 0;
    assert!(scored(&solver).iter().any(|&(score, _)| score > 0));
    solver.defender_weights = [0, 0, 0, 0];
    let zero = scored(&solver);
    assert!(zero.iter().all(|&(score, _)| score == 0));
    assert_eq!(zero.len(), moves.len());
}

