//! Search measurement counters that are not search logic.

use crate::{MateSolver, Position, board_hash};

impl MateSolver {
    // Same-board/different-hands frequency: count nodes whose
    // board was first seen with different hands. A Pareto
    // hand-dominance table is considered only if this is
    // frequent; the count itself proves nothing.
    pub(crate) fn note_hand_variant(&mut self, pos: &Position) {
        self.hand_stats_nodes += 1;
        // Hand counts packed five bits each, both owners.
        let mut code: u128 = 0;
        for (i, hand) in pos.hands.iter().enumerate() {
            for (j, &n) in hand.iter().enumerate() {
                code |= (n as u128) << (5 * (i * 7 + j));
            }
        }
        let key = board_hash(pos);
        match self.board_hands_seen.get(&key) {
            Some(&seen) if seen != code => self.hand_variant_nodes += 1,
            Some(_) => {}
            None => {
                self.board_hands_seen.insert(key, code);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{GOLD, MateSolver, SHITATE, UWATE, handicap};

    // Positive control for the hand-variant counter: the same
    // board with the same hands counts nothing, the same board
    // with different hands counts once per such node. Without
    // this, a measured zero could be a dead counter.
    #[test]
    fn hand_variant_counter_counts_only_different_hands() {
        let mut solver = MateSolver::new();
        let pos = handicap("19").unwrap();
        solver.note_hand_variant(&pos);
        solver.note_hand_variant(&pos);
        assert_eq!(solver.hand_variant_nodes, 0);
        let mut variant = pos;
        variant.hands[UWATE as usize][(GOLD - 1) as usize] = 1;
        solver.note_hand_variant(&variant);
        assert_eq!(solver.hand_variant_nodes, 1);
        // Owner matters: the gold in the other hand is another
        // variant of the same board.
        let mut other_owner = pos;
        other_owner.hands[SHITATE as usize][(GOLD - 1) as usize] = 1;
        solver.note_hand_variant(&other_owner);
        assert_eq!(solver.hand_variant_nodes, 2);
        assert_eq!(solver.hand_stats_nodes, 4);
    }
}
