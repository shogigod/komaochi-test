//! Packed move representation and USI notation.

use crate::{file_of, rank_of, sq};

// Packed move in one u32: from (7 bits, 127 = drop), to
// (7 bits), kind (4 bits), promote (1 bit). Move lists are
// built, scored, and sorted at every node, so the packed form
// keeps those copies and swaps cheap.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move(u32);

impl Move {
    pub fn new(from: Option<usize>, to: usize, kind: u8, promote: bool) -> Move {
        let from_bits = from.map_or(127, |f| f as u32);
        Move(from_bits | (to as u32) << 7 | (kind as u32) << 14 | (promote as u32) << 18)
    }
    // Packed bits, for total-order tie-breaks.
    pub(crate) fn packed(self) -> u32 {
        self.0
    }
    // Rebuild from packed bits (first-move interning).
    pub(crate) fn from_packed(bits: u32) -> Move {
        Move(bits)
    }
    // Origin square, None for a drop.
    pub fn from(self) -> Option<usize> {
        match self.0 & 127 {
            127 => None,
            f => Some(f as usize),
        }
    }
    pub fn to(self) -> usize {
        ((self.0 >> 7) & 127) as usize
    }
    pub fn kind(self) -> u8 {
        ((self.0 >> 14) & 15) as u8
    }
    pub fn promote(self) -> bool {
        self.0 >> 18 & 1 == 1
    }
    // Parse USI notation. A board move's kind is not in the
    // notation, so kind is 0 there; compare from/to/promote
    // (and kind for drops) against legal moves.
    pub fn from_usi(usi: &str) -> Option<Move> {
        let b = usi.as_bytes();
        let square = |i: usize| -> Option<usize> {
            // Validate before subtracting: bytes below '0'/'a'
            // underflowed u8 in debug and wrapped in release.
            let digit = *b.get(i)?;
            let letter = *b.get(i + 1)?;
            if !(b'1'..=b'9').contains(&digit) || !(b'a'..=b'i').contains(&letter) {
                return None;
            }
            Some(sq(9 - (digit - b'0') as i32, (letter - b'a') as i32))
        };
        if b.get(1) == Some(&b'*') {
            let kind = b" PLNSGBR".iter().position(|&c| c == b[0])? as u8;
            if kind == 0 {
                return None;
            }
            Some(Move::new(None, square(2)?, kind, false))
        } else {
            Some(Move::new(
                Some(square(0)?),
                square(2)?,
                0,
                b.get(4) == Some(&b'+'),
            ))
        }
    }
    // USI notation.
    pub fn to_usi(&self) -> String {
        let dest = format!(
            "{}{}",
            9 - file_of(self.to()),
            (b'a' + rank_of(self.to()) as u8) as char
        );
        match self.from() {
            None => format!("{}*{}", b" PLNSGBR"[self.kind() as usize] as char, dest),
            Some(from) => format!(
                "{}{}{}{}",
                9 - file_of(from),
                (b'a' + rank_of(from) as u8) as char,
                dest,
                if self.promote() { "+" } else { "" }
            ),
        }
    }
}

// Step directions per kind, shitate perspective (forward = -rank).
