//! Drop-target bitboards: 81 squares in one u128, bit s
//! for square s. File masks exclude nifu files, dead masks
//! the ranks where a dropped piece could never move; the
//! drop loop then iterates only legal target bits, in the
//! same ascending-square order as an empty-square list.

use crate::{KNIGHT, LANCE, PAWN, SHITATE};

pub(super) const FILE_MASKS: [u128; 9] = {
    let mut masks = [0u128; 9];
    let mut s = 0;
    while s < 81 {
        masks[s % 9] |= 1u128 << s;
        s += 1;
    }
    masks
};

// Squares where dropping `kind` for `owner` is dead.
pub(super) const fn dead_mask(kind: u8, owner: u8) -> u128 {
    let mut mask = 0u128;
    let mut s = 0;
    while s < 81 {
        let rank = s / 9;
        let dead = match (kind, owner) {
            (PAWN | LANCE, SHITATE) => rank == 0,
            (PAWN | LANCE, _) => rank == 8,
            (KNIGHT, SHITATE) => rank <= 1,
            (KNIGHT, _) => rank >= 7,
            _ => false,
        };
        if dead {
            mask |= 1u128 << s;
        }
        s += 1;
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::{FILE_MASKS, dead_mask};
    use crate::{PAWN, ROOK, SHITATE, UWATE, file_of, is_dead};

    // Masks pinned against the rule predicates they replace.
    #[test]
    fn drop_masks_match_rules() {
        for kind in PAWN..=ROOK {
            for owner in [SHITATE, UWATE] {
                for s in 0..81 {
                    assert_eq!(
                        dead_mask(kind, owner) >> s & 1 == 1,
                        is_dead(kind, owner, s)
                    );
                    assert_eq!(FILE_MASKS[file_of(s) as usize] >> s & 1, 1);
                }
            }
        }
    }
}
