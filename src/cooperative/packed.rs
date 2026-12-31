//! Packed frontier key for cooperative enumeration.
//!
//! The eighth finishing stage peaked near 3.8 GiB with a
//! 96-byte `Position` plus stage, flag and first move in
//! every hash-map key; a ninth repetition roughly doubles
//! the frontier and does not fit. Cells are under 64
//! (kind + 16*promoted + 32*owner), so the board packs at
//! 6 bits per square: 81*6 = 486 bits in eight words. The
//! 26 spare bits of the eighth word hold stage (4),
//! reached-rank-6 (1), turn (1) and the first move's
//! packed bits (19; all ones is the no-first-move
//! sentinel, unreachable for a real move because kind is
//! at most 8). Hands take one more word: per owner pawn
//! 5 bits, lance/knight/silver/gold 3 each, bishop/rook
//! 2 each, 21 bits per owner. Nine words, 72 bytes,
//! against 112 for the unpacked tuple key.

use crate::Position;

// Hand-count widths by kind - 1 (pawn..rook).
const HAND_WIDTHS: [u32; 7] = [5, 3, 3, 3, 3, 2, 2];
// No-first-move sentinel in 19 bits.
const NO_FIRST: u64 = (1 << 19) - 1;

// Frontier key: packed position, stage, flag, first move.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct PackedState([u64; 9]);

impl PackedState {
    // Pack one DP state into nine words.
    pub(crate) fn pack(pos: &Position, stage: u8, reached: bool, first: u32) -> PackedState {
        let mut words = [0u64; 9];
        for (square, &cell) in pos.board.iter().enumerate() {
            let bit = 6 * square;
            words[bit / 64] |= (cell as u64) << (bit % 64);
            if bit % 64 > 58 {
                words[bit / 64 + 1] |= (cell as u64) >> (64 - bit % 64);
            }
        }
        // Spare bits of word 7, from bit 486 of the board.
        let first_bits = if first == u32::MAX {
            NO_FIRST
        } else {
            assert!(first < (1 << 19), "packed move exceeds 19 bits");
            first as u64
        };
        words[7] |= ((stage as u64) << 38)
            | ((reached as u64) << 42)
            | ((pos.turn as u64) << 43)
            | (first_bits << 44);
        // Hands in word 8, owner 0 then owner 1.
        let mut shift = 0;
        for hand in &pos.hands {
            for (kind, &count) in hand.iter().enumerate() {
                let width = HAND_WIDTHS[kind];
                assert!(
                    (count as u32) < (1 << width),
                    "hand count exceeds packed width"
                );
                words[8] |= (count as u64) << shift;
                shift += width;
            }
        }
        PackedState(words)
    }

    // Raw words, for checkpoint serialisation.
    pub(crate) fn words(self) -> [u64; 9] {
        self.0
    }

    // Rebuild from checkpoint words.
    pub(crate) fn from_words(words: [u64; 9]) -> PackedState {
        PackedState(words)
    }

    // Unpack back to the DP state tuple.
    pub(crate) fn unpack(self) -> (Position, u8, bool, u32) {
        let words = self.0;
        let mut pos = Position::empty();
        for (square, slot) in pos.board.iter_mut().enumerate() {
            let bit = 6 * square;
            let mut cell = words[bit / 64] >> (bit % 64);
            if bit % 64 > 58 {
                cell |= words[bit / 64 + 1] << (64 - bit % 64);
            }
            *slot = (cell & 63) as u8;
        }
        let stage = ((words[7] >> 38) & 15) as u8;
        let reached = (words[7] >> 42) & 1 == 1;
        pos.turn = ((words[7] >> 43) & 1) as u8;
        let first_bits = words[7] >> 44;
        let first = if first_bits == NO_FIRST {
            u32::MAX
        } else {
            first_bits as u32
        };
        let mut shift = 0;
        for hand in &mut pos.hands {
            for (kind, count) in hand.iter_mut().enumerate() {
                let width = HAND_WIDTHS[kind];
                *count = ((words[8] >> shift) & ((1u64 << width) - 1)) as u8;
                shift += width;
            }
        }
        (pos, stage, reached, first)
    }
}
