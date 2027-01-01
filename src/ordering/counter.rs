//! Counter-move (continuation) history: hashed
//! (previous move, settling reply) pairs, ordering
//! only; collisions merely blur the bonus.

use crate::Move;

pub(crate) fn counter_index(prev: Move, mv: Move) -> usize {
    let z = (prev.packed() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (mv.packed() as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    ((z ^ (z >> 29)) & 262_143) as usize
}

// weight * floor(log2(count)), saturating like the
// plain history bonus; no previous move, no bonus.
pub(crate) fn counter_bonus(
    table: &[u32; 262_144],
    prev: Option<Move>,
    mv: Move,
    weight: i32,
) -> i32 {
    if weight == 0 {
        return 0;
    }
    let Some(prev) = prev else { return 0 };
    let count = table[counter_index(prev, mv)];
    weight * (31 - count.leading_zeros() as i32).max(0)
}
