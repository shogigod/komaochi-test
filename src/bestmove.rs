//! Packed best-move encoding for table entries.

use crate::{Move, file_of, rank_of, sq};

// Best-move u16 encoding, in mirror-canonical orientation:
// board move from7|to7<<7|promote<<14; drop flag15|kind<<11|to7.
pub(crate) fn encode_best(mv: Move, mirrored: bool) -> u16 {
    let flip = |s: usize| {
        if mirrored {
            sq(8 - file_of(s), rank_of(s))
        } else {
            s
        }
    };
    match mv.from() {
        Some(from) => {
            flip(from) as u16 | ((flip(mv.to()) as u16) << 7) | ((mv.promote() as u16) << 14)
        }
        None => 0x8000 | ((mv.kind() as u16) << 11) | flip(mv.to()) as u16,
    }
}
pub(crate) fn decode_best(code: u16, mirrored: bool) -> Option<Move> {
    if code == 0 {
        return None;
    }
    let flip = |s: usize| {
        if mirrored {
            sq(8 - file_of(s), rank_of(s))
        } else {
            s
        }
    };
    if code & 0x8000 != 0 {
        Some(Move::new(
            None,
            flip((code & 0x7f) as usize),
            ((code >> 11) & 0xf) as u8,
            false,
        ))
    } else {
        Some(Move::new(
            Some(flip((code & 0x7f) as usize)),
            flip(((code >> 7) & 0x7f) as usize),
            0,
            code & 0x4000 != 0,
        ))
    }
}
