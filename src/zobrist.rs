//! Position hashing and mirror canonical keys.

use crate::{Move, Position, UWATE, cell, cell_kind, cell_promoted, file_of, sq};

// Incremental Zobrist hash pair: two independent 64-bit hashes
// for the position and two for its left-right mirror, so the
// transposition key is the smaller orientation. A 128-bit key
// makes collision-driven unsoundness negligible; the full
// 96-byte position key it replaces cost a clone, a mirror flip,
// and a long compare at every node.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PosHash {
    pub normal: (u64, u64),
    pub mirror: (u64, u64),
}

// Splitmix64 stream for table generation at compile time.
const fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

// Piece-square keys by cell value (kind + 16*promoted +
// 32*owner, below 64) and square.
static PIECE: [[(u64, u64); 81]; 64] = {
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut table = [[(0, 0); 81]; 64];
    let mut c = 0;
    while c < 64 {
        let mut s = 0;
        while s < 81 {
            table[c][s] = (splitmix(&mut state), splitmix(&mut state));
            s += 1;
        }
        c += 1;
    }
    table
};

// Hand keys by owner, kind - 1, and count (pawn count max 18).
static HAND: [[[(u64, u64); 19]; 7]; 2] = {
    let mut state = 0x0fed_cba9_8765_4321u64;
    let mut table = [[[(0, 0); 19]; 7]; 2];
    let mut owner = 0;
    while owner < 2 {
        let mut kind = 0;
        while kind < 7 {
            let mut count = 0;
            while count < 19 {
                table[owner][kind][count] = (splitmix(&mut state), splitmix(&mut state));
                count += 1;
            }
            kind += 1;
        }
        owner += 1;
    }
    table
};

// Side-to-move key, xored in when uwate is to move.
const TURN: (u64, u64) = (0xa5a5_5a5a_1234_9876, 0x3c3c_c3c3_8765_4321);

// Left-right mirror of a square.
fn mirror_square(s: usize) -> usize {
    s - file_of(s) as usize + (8 - file_of(s)) as usize
}

fn xor_pair(a: (u64, u64), b: (u64, u64)) -> (u64, u64) {
    (a.0 ^ b.0, a.1 ^ b.1)
}

// Hash from scratch; used at search roots and in tests.
pub fn position_hash(pos: &Position) -> PosHash {
    let mut normal = (0, 0);
    let mut mirror = (0, 0);
    for (s, &c) in pos.board.iter().enumerate() {
        if c != 0 {
            normal = xor_pair(normal, PIECE[c as usize][s]);
            mirror = xor_pair(mirror, PIECE[c as usize][mirror_square(s)]);
        }
    }
    for owner in 0..2 {
        for kind in 0..7 {
            let count = pos.hands[owner][kind] as usize;
            normal = xor_pair(normal, HAND[owner][kind][count]);
            mirror = xor_pair(mirror, HAND[owner][kind][count]);
        }
    }
    if pos.turn == UWATE {
        normal = xor_pair(normal, TURN);
        mirror = xor_pair(mirror, TURN);
    }
    PosHash { normal, mirror }
}

// Hash after a move, by xoring only the changed squares and
// hand counts. Must equal position_hash of the applied move.
pub fn hash_after(pos: &Position, mv: Move, hash: PosHash) -> PosHash {
    let owner = pos.turn;
    let mut normal = xor_pair(hash.normal, TURN);
    let mut mirror = xor_pair(hash.mirror, TURN);
    // Hand-count delta, shared by both orientations.
    let hand_delta = |owner: usize, kind: u8, before: usize, after: usize| {
        xor_pair(
            HAND[owner][(kind - 1) as usize][before],
            HAND[owner][(kind - 1) as usize][after],
        )
    };
    if let Some(from) = mv.from() {
        let moving = pos.board[from];
        normal = xor_pair(normal, PIECE[moving as usize][from]);
        mirror = xor_pair(mirror, PIECE[moving as usize][mirror_square(from)]);
    } else {
        let before = pos.hands[owner as usize][(mv.kind() - 1) as usize] as usize;
        let delta = hand_delta(owner as usize, mv.kind(), before, before - 1);
        normal = xor_pair(normal, delta);
        mirror = xor_pair(mirror, delta);
    }
    let captured = pos.board[mv.to()];
    if captured != 0 {
        normal = xor_pair(normal, PIECE[captured as usize][mv.to()]);
        mirror = xor_pair(mirror, PIECE[captured as usize][mirror_square(mv.to())]);
        let kind = cell_kind(captured);
        let before = pos.hands[owner as usize][(kind - 1) as usize] as usize;
        let delta = hand_delta(owner as usize, kind, before, before + 1);
        normal = xor_pair(normal, delta);
        mirror = xor_pair(mirror, delta);
    }
    let was_promoted = mv
        .from()
        .map(|f| cell_promoted(pos.board[f]))
        .unwrap_or(false);
    let placed = cell(mv.kind(), owner, was_promoted || mv.promote());
    normal = xor_pair(normal, PIECE[placed as usize][mv.to()]);
    mirror = xor_pair(mirror, PIECE[placed as usize][mirror_square(mv.to())]);
    PosHash { normal, mirror }
}

// Mirror-canonical transposition key: the smaller orientation.
// A mirrored position swaps the pair, so both map to one key.
pub fn canonical_key(hash: PosHash) -> (u64, u64) {
    hash.normal.min(hash.mirror)
}

// Fast non-cryptographic hasher for position keys in the
// engine and rollout hash tables.
#[derive(Default)]
pub struct FastHasher(u64);
impl std::hash::Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u8(b);
        }
    }
    fn write_u8(&mut self, n: u8) {
        self.0 = (self.0 ^ n as u64).wrapping_mul(0x100000001b3);
        self.0 ^= self.0 >> 29;
    }
    fn write_usize(&mut self, n: usize) {
        self.0 = (self.0 ^ n as u64).wrapping_mul(0x100000001b3);
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0 ^ n).wrapping_mul(0x100000001b3);
        self.0 ^= self.0 >> 29;
    }
}
pub type FastBuildHasher = std::hash::BuildHasherDefault<FastHasher>;

// Board-only mirror-canonical hash (no hands, no turn), for
// measuring same-board/different-hands frequency before any
// hand-dominance (Pareto) table is considered.
pub fn board_hash(pos: &Position) -> (u64, u64) {
    let mut normal = (0, 0);
    let mut mirror = (0, 0);
    for (s, &c) in pos.board.iter().enumerate() {
        if c != 0 {
            normal = xor_pair(normal, PIECE[c as usize][s]);
            mirror = xor_pair(mirror, PIECE[c as usize][mirror_square(s)]);
        }
    }
    normal.min(mirror)
}

// Mirror-canonical position: left-right flip, smaller board wins.
// The handicap positions are mirror-symmetric, so this halves the
// search space without changing DTM.
pub fn mirror_canonical(pos: &Position) -> Position {
    let mut flipped = *pos;
    for rank in 0..9 {
        for file in 0..9 {
            flipped.board[sq(8 - file, rank)] = pos.board[sq(file, rank)];
        }
    }
    if flipped.board < pos.board {
        flipped
    } else {
        *pos
    }
}

// Hash with side to move flipped, board and hands unchanged
// (king-set uwate node to its shitate child on the same B).
pub(crate) fn hash_flip_turn(hash: PosHash) -> PosHash {
    PosHash {
        normal: xor_pair(hash.normal, TURN),
        mirror: xor_pair(hash.mirror, TURN),
    }
}

