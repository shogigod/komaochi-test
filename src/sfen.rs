//! SFEN notation: serialisation and strict parsing.

use crate::position::{
    BISHOP, GOLD, KING, KNIGHT, LANCE, PAWN, Position, ROOK, SHITATE, SILVER, UWATE, cell,
    cell_kind, cell_owner, cell_promoted, sq,
};

// SFEN piece letter, uppercase, to kind.
fn kind_of_letter(letter: char) -> Option<u8> {
    match letter {
        'P' => Some(PAWN),
        'L' => Some(LANCE),
        'N' => Some(KNIGHT),
        'S' => Some(SILVER),
        'G' => Some(GOLD),
        'B' => Some(BISHOP),
        'R' => Some(ROOK),
        'K' => Some(KING),
        _ => None,
    }
}

impl Position {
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

    // Parse the SFEN form `to_sfen` emits, plus an optional
    // trailing move number. Strict: nine ranks of nine files,
    // no promoted gold or king, exactly one king per side,
    // hand pieces pawn..rook only. Anything else is None,
    // never a best-effort position.
    pub fn from_sfen(sfen: &str) -> Option<Position> {
        let mut fields = sfen.split_whitespace();
        let board_field = fields.next()?;
        let turn_field = fields.next()?;
        let hand_field = fields.next()?;
        // Optional move number, ignored: depth is the caller's.
        if let Some(extra) = fields.next()
            && (extra.is_empty() || !extra.bytes().all(|b| b.is_ascii_digit()))
        {
            return None;
        }
        if fields.next().is_some() {
            return None;
        }
        let mut pos = Position::empty();
        pos.turn = match turn_field {
            "b" => SHITATE,
            "w" => UWATE,
            _ => return None,
        };
        // Board ranks, uwate home rank first.
        let ranks: Vec<&str> = board_field.split('/').collect();
        if ranks.len() != 9 {
            return None;
        }
        let mut kings = [0u8; 2];
        for (rank, text) in ranks.iter().enumerate() {
            let mut file = 0i32;
            let mut promoted = false;
            for ch in text.chars() {
                match ch {
                    '1'..='9' if !promoted => file += ch as i32 - '0' as i32,
                    '+' if !promoted => promoted = true,
                    _ => {
                        let kind = kind_of_letter(ch.to_ascii_uppercase())?;
                        // Gold and king never promote.
                        if promoted && (kind == GOLD || kind == KING) {
                            return None;
                        }
                        if file >= 9 {
                            return None;
                        }
                        let owner = if ch.is_ascii_uppercase() {
                            SHITATE
                        } else if ch.is_ascii_lowercase() {
                            UWATE
                        } else {
                            return None;
                        };
                        if kind == KING {
                            kings[owner as usize] += 1;
                        }
                        pos.board[sq(file, rank as i32)] = cell(kind, owner, promoted);
                        file += 1;
                        promoted = false;
                    }
                }
            }
            // A rank is exactly nine files, no dangling '+'.
            if file != 9 || promoted {
                return None;
            }
        }
        if kings != [1, 1] {
            return None;
        }
        // Hands: '-' or [count]letter runs, pawn..rook only.
        if hand_field != "-" {
            let mut count: Option<u8> = None;
            for ch in hand_field.chars() {
                if ch.is_ascii_digit() {
                    let digit = ch as u8 - b'0';
                    count = Some(count.unwrap_or(0).checked_mul(10)?.checked_add(digit)?);
                    continue;
                }
                let kind = kind_of_letter(ch.to_ascii_uppercase())?;
                if kind == KING {
                    return None;
                }
                let owner = if ch.is_ascii_uppercase() {
                    SHITATE
                } else if ch.is_ascii_lowercase() {
                    UWATE
                } else {
                    return None;
                };
                // A zero count names no piece; reject it.
                if count == Some(0) {
                    return None;
                }
                let slot = &mut pos.hands[owner as usize][(kind - 1) as usize];
                *slot = slot.checked_add(count.take().unwrap_or(1))?;
            }
            // A trailing count with no piece is malformed.
            if count.is_some() {
                return None;
            }
        }
        Some(pos)
    }
}
