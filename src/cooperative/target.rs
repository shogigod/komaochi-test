//! Per-position sideways target choice (code 11).

use crate::position::{KING, UWATE, file_of, rank_of};
use crate::{Move, Position, apply, legal_moves};

// Sideways rook move for target code 11: nearest file to
// the uwate king (smaller file on a tie) that the king is
// not on, whose sideways move is legal, and from which
// the king cannot defend the promotion square. Defence
// means standing next to Tc after uwate's reply to the
// sideways move (ready to capture the dragon), including
// staying put while another piece moves, so the king's
// current square counts too. Chebyshev distance at least
// 3 from Tc is undefendable by geometry (one king step
// leaves distance at least 2); distance 2 is checked
// exactly against every legal king reply, since blockers
// can close the approach; distance at most 1 defends.
pub(crate) fn undefendable_sideways(
    pos: &Position,
    find_legal: &dyn Fn(&[u8]) -> Option<Move>,
) -> Option<Move> {
    let king = pos.king_square(UWATE)?;
    let king_file = 9 - file_of(king);
    let mut files: Vec<i32> = (1..=9).filter(|&f| f != 7 && f != king_file).collect();
    files.sort_by_key(|&f| ((f - king_file).abs(), f));
    for file in files {
        let digit = b'0' + file as u8;
        let Some(mv) = find_legal(&[b'7', b'f', digit, b'f']) else {
            continue;
        };
        // Promotion square Tc in board coordinates.
        let (promo_file, promo_rank) = (9 - file, 2);
        let chebyshev = |square: usize| {
            (file_of(square) - promo_file)
                .abs()
                .max((rank_of(square) - promo_rank).abs())
        };
        let defended = match chebyshev(king) {
            0 | 1 => true,
            2 => {
                let after = apply(pos, mv);
                legal_moves(&after)
                    .iter()
                    .any(|reply| reply.kind() == KING && chebyshev(reply.to()) <= 1)
            }
            _ => false,
        };
        if !defended {
            return Some(mv);
        }
    }
    None
}
