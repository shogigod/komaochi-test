//! Packed frontier key for cooperative enumeration.
//!
//! The bishop-insertion extension OOM-killed at a frontier
//! of 18,737,217 states with a 72-byte key plus a 16-byte
//! path count in every hash-map bucket, beside the collected
//! state vector and the next frontier map. The board is
//! sparse (the 10-piece handicap starts with 30 pieces and
//! captures only move pieces to hand), so the key stores an
//! 81-bit occupancy bitmap and one 6-bit cell per occupied
//! square in square order, instead of 6 bits for all 81
//! squares. Layout in six words: bitmap bits 0..81, cells
//! from bit 81 (at most 39 pieces, ending at bit 315), hands
//! at bits 315..357 (per owner pawn 5 bits,
//! lance/knight/silver/gold 3 each, bishop/rook 2 each),
//! stage 4 bits, reached-rank-6 1 bit, turn 1 bit and the
//! first move's packed bits 19 (all ones is the
//! no-first-move sentinel, unreachable for a real move
//! because kind is at most 8), ending at bit 382. Six
//! words, 48 bytes, against 72 for the dense board key;
//! with the path count narrowed to `u64` a frontier entry
//! is 56 bytes against 88.

use crate::Position;

// Hand-count widths by kind - 1 (pawn..rook).
const HAND_WIDTHS: [u32; 7] = [5, 3, 3, 3, 3, 2, 2];
// No-first-move sentinel in 19 bits.
const NO_FIRST: u64 = (1 << 19) - 1;
// Bit offset of the hand counts, after bitmap and cells.
const HANDS_AT: usize = 315;
// Most board pieces the cell area holds.
const MAX_PIECES: usize = 39;

// Write `width` low bits of `value` at bit `offset`.
fn put_bits(words: &mut [u64; 6], offset: usize, width: u32, value: u64) {
    let word = offset / 64;
    let shift = offset % 64;
    words[word] |= value << shift;
    if shift + width as usize > 64 {
        words[word + 1] |= value >> (64 - shift);
    }
}

// Read `width` bits at bit `offset`.
fn get_bits(words: &[u64; 6], offset: usize, width: u32) -> u64 {
    let word = offset / 64;
    let shift = offset % 64;
    let mut value = words[word] >> shift;
    if shift + width as usize > 64 {
        value |= words[word + 1] << (64 - shift);
    }
    value & ((1u64 << width) - 1)
}

// Frontier key: packed position, stage, flag, first move.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct PackedState([u64; 6]);

impl PackedState {
    // Pack one DP state into six words.
    pub(crate) fn pack(pos: &Position, stage: u8, reached: bool, first: u32) -> PackedState {
        let mut words = [0u64; 6];
        let mut pieces = 0usize;
        for (square, &cell) in pos.board.iter().enumerate() {
            if cell != 0 {
                assert!(pieces < MAX_PIECES, "board pieces exceed packed capacity");
                put_bits(&mut words, square, 1, 1);
                put_bits(&mut words, 81 + 6 * pieces, 6, cell as u64);
                pieces += 1;
            }
        }
        // Hands from bit 315, owner 0 then owner 1.
        let mut offset = HANDS_AT;
        for hand in &pos.hands {
            for (kind, &count) in hand.iter().enumerate() {
                let width = HAND_WIDTHS[kind];
                assert!(
                    (count as u32) < (1 << width),
                    "hand count exceeds packed width"
                );
                put_bits(&mut words, offset, width, count as u64);
                offset += width as usize;
            }
        }
        let first_bits = if first == u32::MAX {
            NO_FIRST
        } else {
            assert!(first < (1 << 19), "packed move exceeds 19 bits");
            first as u64
        };
        put_bits(&mut words, offset, 4, stage as u64);
        put_bits(&mut words, offset + 4, 1, reached as u64);
        put_bits(&mut words, offset + 5, 1, pos.turn as u64);
        put_bits(&mut words, offset + 6, 19, first_bits);
        PackedState(words)
    }

    // Raw words, for checkpoint serialisation.
    pub(crate) fn words(self) -> [u64; 6] {
        self.0
    }

    // Rebuild from checkpoint words.
    pub(crate) fn from_words(words: [u64; 6]) -> PackedState {
        PackedState(words)
    }

    // Rebuild from a version-1 checkpoint key (dense board
    // in nine words), so the saved ply-22 frontier of the
    // bishop-insertion extension resumes under the smaller
    // key instead of restarting.
    pub(crate) fn from_legacy_words(words: [u64; 9]) -> PackedState {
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
        PackedState::pack(&pos, stage, reached, first)
    }

    // Unpack back to the DP state tuple.
    pub(crate) fn unpack(self) -> (Position, u8, bool, u32) {
        let words = self.0;
        let mut pos = Position::empty();
        let mut pieces = 0usize;
        for (square, slot) in pos.board.iter_mut().enumerate() {
            if get_bits(&words, square, 1) == 1 {
                *slot = get_bits(&words, 81 + 6 * pieces, 6) as u8;
                pieces += 1;
            }
        }
        let mut offset = HANDS_AT;
        for hand in &mut pos.hands {
            for (kind, count) in hand.iter_mut().enumerate() {
                let width = HAND_WIDTHS[kind];
                *count = get_bits(&words, offset, width) as u8;
                offset += width as usize;
            }
        }
        let stage = get_bits(&words, offset, 4) as u8;
        let reached = get_bits(&words, offset + 4, 1) == 1;
        pos.turn = get_bits(&words, offset + 5, 1) as u8;
        let first_bits = get_bits(&words, offset + 6, 19);
        let first = if first_bits == NO_FIRST {
            u32::MAX
        } else {
            first_bits as u32
        };
        (pos, stage, reached, first)
    }
}
