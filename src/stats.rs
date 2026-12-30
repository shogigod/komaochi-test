//! Search measurement counters that are not search logic.

use crate::{MateSolver, Position, board_hash};

impl MateSolver {
    // Same-board/different-hands frequency: count nodes whose
    // board was first seen with different hands. A Pareto
    // hand-dominance table is considered only if this is
    // frequent; the count itself proves nothing.
    pub(crate) fn note_hand_variant(&mut self, pos: &Position) {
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
