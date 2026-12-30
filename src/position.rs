//! Board, hands, turn, standard forms, packed moves.

pub const PAWN: u8 = 1;
pub const LANCE: u8 = 2;
pub const KNIGHT: u8 = 3;
pub const SILVER: u8 = 4;
pub const GOLD: u8 = 5;
pub const BISHOP: u8 = 6;
pub const ROOK: u8 = 7;
pub const KING: u8 = 8;

// Owners.
pub const SHITATE: u8 = 0;
pub const UWATE: u8 = 1;

// Cell encoding: 0 empty, else kind + 16*promoted + 32*owner.
pub fn cell(kind: u8, owner: u8, promoted: bool) -> u8 {
    kind + if promoted { 16 } else { 0 } + 32 * owner
}
pub fn cell_kind(c: u8) -> u8 {
    c % 16
}
pub fn cell_owner(c: u8) -> u8 {
    c / 32
}
pub fn cell_promoted(c: u8) -> bool {
    c % 32 >= 16
}

// Square index: rank * 9 + file, rank 0 = rank 1 (uwate home),
// file 0 = file 9 (shitate's left). Shitate moves toward rank 0.
pub fn sq(file: i32, rank: i32) -> usize {
    (rank * 9 + file) as usize
}
// Square coordinate tables: division and modulo by nine sat in
// every hot loop (movegen, attacks, ordering).
const FILE_OF: [i32; 81] = {
    let mut table = [0; 81];
    let mut s = 0;
    while s < 81 {
        table[s] = (s % 9) as i32;
        s += 1;
    }
    table
};
const RANK_OF: [i32; 81] = {
    let mut table = [0; 81];
    let mut s = 0;
    while s < 81 {
        table[s] = (s / 9) as i32;
        s += 1;
    }
    table
};
pub(crate) fn file_of(s: usize) -> i32 {
    FILE_OF[s]
}
pub(crate) fn rank_of(s: usize) -> i32 {
    RANK_OF[s]
}
pub(crate) fn on_board(file: i32, rank: i32) -> bool {
    (0..9).contains(&file) && (0..9).contains(&rank)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    pub board: [u8; 81],
    // Hand counts by kind - 1 (pawn..rook), per owner.
    pub hands: [[u8; 7]; 2],
    pub turn: u8,
}

// Chunked hash: board and hands as u64 words, not byte by byte.
impl std::hash::Hash for Position {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        for chunk in self.board.as_chunks::<8>().0 {
            state.write_u64(u64::from_le_bytes(*chunk));
        }
        state.write_u8(self.board[80]);
        for hand in &self.hands {
            let mut word = 0u64;
            for (kind, &count) in hand.iter().enumerate() {
                word |= (count as u64) << (8 * kind);
            }
            state.write_u64(word);
        }
        state.write_u8(self.turn);
    }
}

impl Position {
    // Empty board, shitate to move.
    pub fn empty() -> Position {
        Position {
            board: [0; 81],
            hands: [[0; 7]; 2],
            turn: SHITATE,
        }
    }

    // SFEN-like notation, 9 ranks, for records and tests.
    pub fn to_sfen(&self) -> String {
        let mut out = String::new();
        for rank in 0..9 {
            let mut empty = 0;
            for file in 0..9 {
                let c = self.board[sq(file, rank)];
                if c == 0 {
                    empty += 1;
                    continue;
                }
                if empty > 0 {
                    out.push_str(&empty.to_string());
                    empty = 0;
                }
                if cell_promoted(c) {
                    out.push('+');
                }
                let letter = b" PLNSGBRK"[cell_kind(c) as usize] as char;
                out.push(if cell_owner(c) == SHITATE {
                    letter
                } else {
                    letter.to_ascii_lowercase()
                });
            }
            if empty > 0 {
                out.push_str(&empty.to_string());
            }
            if rank < 8 {
                out.push('/');
            }
        }
        out.push_str(if self.turn == SHITATE { " b " } else { " w " });
        let mut hand = String::new();
        for owner in [SHITATE, UWATE] {
            for kind in [ROOK, BISHOP, GOLD, SILVER, KNIGHT, LANCE, PAWN] {
                let n = self.hands[owner as usize][(kind - 1) as usize];
                if n > 0 {
                    if n > 1 {
                        hand.push_str(&n.to_string());
                    }
                    let letter = b" PLNSGBR"[kind as usize] as char;
                    hand.push(if owner == SHITATE {
                        letter
                    } else {
                        letter.to_ascii_lowercase()
                    });
                }
            }
        }
        out.push_str(if hand.is_empty() { "-" } else { &hand });
        out
    }

    // Both king squares in one board scan, by owner.
    pub fn king_squares(&self) -> [Option<usize>; 2] {
        let mut kings = [None, None];
        for (s, &c) in self.board.iter().enumerate() {
            if c != 0 && cell_kind(c) == KING {
                kings[cell_owner(c) as usize] = Some(s);
            }
        }
        kings
    }

    // King square of an owner, if present.
    pub fn king_square(&self, owner: u8) -> Option<usize> {
        self.board
            .iter()
            .position(|&c| c != 0 && cell_kind(c) == KING && cell_owner(c) == owner)
    }
}

// Standard handicap starting positions. Shitate is the full shitate
// army; uwate keeps only the named pieces; uwate moves first.
pub fn handicap(name: &str) -> Option<Position> {
    let mut pos = Position::empty();
    // Shitate (shitate) full army.
    let back = [
        LANCE, KNIGHT, SILVER, GOLD, KING, GOLD, SILVER, KNIGHT, LANCE,
    ];
    for (file, &kind) in back.iter().enumerate() {
        pos.board[sq(file as i32, 8)] = cell(kind, SHITATE, false);
        pos.board[sq(file as i32, 6)] = cell(PAWN, SHITATE, false);
    }
    pos.board[sq(7, 7)] = cell(ROOK, SHITATE, false);
    pos.board[sq(1, 7)] = cell(BISHOP, SHITATE, false);
    // Uwate king always on 5一.
    pos.board[sq(4, 0)] = cell(KING, UWATE, false);
    match name {
        // 19枚落ち: uwate king alone.
        "19" => {}
        // 10枚落ち: uwate king and nine pawns on rank 3.
        "10" => {
            for file in 0..9 {
                pos.board[sq(file, 2)] = cell(PAWN, UWATE, false);
            }
        }
        // 歩三兵: 19-piece handicap plus three pawns in hand.
        "fu-sanbyo" => {
            pos.hands[UWATE as usize][(PAWN - 1) as usize] = 3;
        }
        _ => return None,
    }
    pos.turn = UWATE;
    Some(pos)
}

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
