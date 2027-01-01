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
    solver.history_power = 2;
    solver.history_kind = false;
    solver.defender_weights = [0, 0, 0, 0];
    let target = moves[0];
    for _ in 0..16 {
        solver.note_history(target, 4, UWATE);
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

// A5s ablation knobs: sides mask gates recording,
// power sets the increment, kind key separates drops
// of different kinds to the same square (conflated
// slot 0 shares them, the A5r form).
#[test]
fn history_ablation_knobs() {
    use crate::{GOLD, Move, PAWN};
    use super::scores::history_bonus;
    let pawn_drop = Move::new(None, 40, PAWN, false);
    let gold_drop = Move::new(None, 40, GOLD, false);
    let mut solver = MateSolver::new();
    solver.history_power = 2;
    solver.history_kind = false;
    solver.history_sides = 1; // attacker only
    solver.note_history(pawn_drop, 4, UWATE);
    assert_eq!(history_bonus(&solver.move_history, pawn_drop, 10, false), 0);
    solver.note_history(pawn_drop, 4, SHITATE);
    // increment 4^2 = 16, log2 = 4, bonus 40.
    assert_eq!(history_bonus(&solver.move_history, pawn_drop, 10, false), 40);
    // Conflated key: gold drop inherits the pawn count.
    assert_eq!(history_bonus(&solver.move_history, gold_drop, 10, false), 40);
    solver.history_kind = true;
    solver.note_history(pawn_drop, 4, SHITATE);
    assert_eq!(history_bonus(&solver.move_history, pawn_drop, 10, true), 40);
    assert_eq!(history_bonus(&solver.move_history, gold_drop, 10, true), 0);
    solver.history_power = 0;
    solver.note_history(gold_drop, 9, SHITATE);
    // increment 9^0 = 1, log2 = 0, bonus 0 but recorded:
    solver.note_history(gold_drop, 9, SHITATE);
    assert_eq!(history_bonus(&solver.move_history, gold_drop, 10, true), 10);
}

#[test]
fn killer_bonus_latest_full_previous_half() {
    use super::scores::killer_bonus;
    use crate::{Move, PAWN, SHITATE};
    let mut solver = MateSolver::new();
    let a = Move::new(None, 40, PAWN, false);
    let b = Move::new(None, 41, PAWN, false);
    solver.note_history(a, 6, SHITATE);
    solver.note_history(b, 6, SHITATE);
    solver.note_history(b, 6, SHITATE); // no self-shift
    assert_eq!(killer_bonus(&solver.killers, 6, b, 1000), 1000);
    assert_eq!(killer_bonus(&solver.killers, 6, a, 1000), 500);
    assert_eq!(killer_bonus(&solver.killers, 5, b, 1000), 0);
    assert_eq!(killer_bonus(&solver.killers, 6, b, 0), 0);
}

#[test]
fn counter_bonus_keyed_by_previous_move() {
    use super::counter::counter_bonus;
    use crate::{Move, PAWN, SHITATE};
    let prev = Move::new(None, 40, PAWN, false);
    let reply = Move::new(None, 41, PAWN, false);
    let mut solver = MateSolver::new();
    solver.history_power = 2;
    solver.prev_moves.push(prev);
    solver.note_history(reply, 4, SHITATE);
    // increment 4^2 = 16, log2 = 4, bonus 40 at weight 10.
    assert_eq!(counter_bonus(&solver.counter_history, Some(prev), reply, 10), 40);
    assert_eq!(counter_bonus(&solver.counter_history, None, reply, 10), 0);
    assert_eq!(counter_bonus(&solver.counter_history, Some(prev), reply, 0), 0);
}
