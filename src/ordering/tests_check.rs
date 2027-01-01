//! A5o gives_check equivalence test.

use crate::{MateSolver, SHITATE, UWATE, apply, handicap, legal_moves, position_hash};
use super::scores::{gives_check, gives_check_pos};

// A5o: gives_check_pos (override, no apply copy) must
// equal gives_check on the applied position for every
// legal shitate move along random playouts, including
// discovered checks (counted, must be nonzero).
#[test]
fn gives_check_pos_matches_apply() {
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let (mut checked, mut checks) = (0u64, 0u64);
    for name in ["19", "10", "fu-sanbyo"] {
        for _ in 0..30 {
            let mut pos = handicap(name).unwrap();
            for _ in 0..80 {
                let moves = legal_moves(&pos);
                if moves.is_empty() {
                    break;
                }
                if pos.turn == SHITATE
                    && let Some(k) = pos.king_square(UWATE)
                {
                    for &mv in &moves {
                        let want = gives_check(mv, &apply(&pos, mv), k);
                        assert_eq!(gives_check_pos(&pos, mv, k), want, "{mv:?}");
                        checked += 1;
                        checks += u64::from(want);
                    }
                }
                pos = apply(&pos, moves[(next() as usize) % moves.len()]);
            }
        }
    }
    assert!(checked > 10_000 && checks > 100, "{checked} {checks}");
}

// History bonus is ordering only: weight 0 scores as
// before, a recorded settling move outranks its peers
// at positive weight, and the bonus saturates in log2.
#[test]
fn history_bonus_orders_settling_move_first() {
    let pos = handicap("19").unwrap();
    let moves = legal_moves(&pos);
    let mut solver = MateSolver::new();
    solver.axis_mode = 0;
    solver.history_weight = 0;
    solver.defender_weights = [0, 0, 0, 0];
    let target = moves[0];
    for _ in 0..16 {
        solver.note_history(target, 4);
    }
    let scored = |solver: &MateSolver| {
        let mut children = Vec::new();
        solver.order_children(&pos, position_hash(&pos), pos.king_squares(),
            18, &[], &moves, &mut children, None);
        children
    };
    assert!(scored(&solver).iter().all(|&(s, _)| s == 0));
    solver.history_weight = 10;
    let children = scored(&solver);
    assert_eq!(children[0].1, target);
    // count = 16 * 16 = 256, log2 = 8, bonus = 80.
    assert_eq!(children[0].0, 80);
}
