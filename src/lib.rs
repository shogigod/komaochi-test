//! Handicap shogi exact mate solver.
//!
//! Standard handicap positions only, easiest first: 19-piece
//! handicap (uwate king alone), 10-piece handicap (uwate king and
//! nine pawns), fu-sanbyo (19-piece plus three pawns in hand).
//! Uwate (gote) moves first in handicap shogi. Solving means a
//! proof that shitate (sente) mates, with the exact distance to
//! mate in plies against optimal defence, in the style of the
//! 3x3 solver: exact DTM, fixed-point verification of the proof,
//! and a results log recording counts, DTM, and wall-clock.

// Piece kinds, base form.
pub const PAWN: u8 = 1;
pub const LANCE: u8 = 2;
pub const KNIGHT: u8 = 3;
pub const SILVER: u8 = 4;
pub const GOLD: u8 = 5;
pub const BISHOP: u8 = 6;
pub const ROOK: u8 = 7;
pub const KING: u8 = 8;

// Owners.
pub const SENTE: u8 = 0;
pub const GOTE: u8 = 1;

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

// Square index: rank * 9 + file, rank 0 = rank 1 (gote home),
// file 0 = file 9 (sente's left). Sente moves toward rank 0.
pub fn sq(file: i32, rank: i32) -> usize {
    (rank * 9 + file) as usize
}
fn file_of(s: usize) -> i32 {
    (s % 9) as i32
}
fn rank_of(s: usize) -> i32 {
    (s / 9) as i32
}
fn on_board(file: i32, rank: i32) -> bool {
    (0..9).contains(&file) && (0..9).contains(&rank)
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Position {
    pub board: [u8; 81],
    // Hand counts by kind - 1 (pawn..rook), per owner.
    pub hands: [[u8; 7]; 2],
    pub turn: u8,
}

impl Position {
    // Empty board, sente to move.
    pub fn empty() -> Position {
        Position {
            board: [0; 81],
            hands: [[0; 7]; 2],
            turn: SENTE,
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
                out.push(if cell_owner(c) == SENTE {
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
        out.push_str(if self.turn == SENTE { " b " } else { " w " });
        let mut hand = String::new();
        for owner in [SENTE, GOTE] {
            for kind in [ROOK, BISHOP, GOLD, SILVER, KNIGHT, LANCE, PAWN] {
                let n = self.hands[owner as usize][(kind - 1) as usize];
                if n > 0 {
                    if n > 1 {
                        hand.push_str(&n.to_string());
                    }
                    let letter = b" PLNSGBR"[kind as usize] as char;
                    hand.push(if owner == SENTE {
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

    // King square of an owner, if present.
    pub fn king_square(&self, owner: u8) -> Option<usize> {
        self.board
            .iter()
            .position(|&c| c != 0 && cell_kind(c) == KING && cell_owner(c) == owner)
    }
}

// Standard handicap starting positions. Shitate is the full sente
// army; uwate keeps only the named pieces; uwate moves first.
pub fn handicap(name: &str) -> Option<Position> {
    let mut pos = Position::empty();
    // Shitate (sente) full army.
    let back = [
        LANCE, KNIGHT, SILVER, GOLD, KING, GOLD, SILVER, KNIGHT, LANCE,
    ];
    for (file, &kind) in back.iter().enumerate() {
        pos.board[sq(file as i32, 8)] = cell(kind, SENTE, false);
        pos.board[sq(file as i32, 6)] = cell(PAWN, SENTE, false);
    }
    pos.board[sq(7, 7)] = cell(ROOK, SENTE, false);
    pos.board[sq(1, 7)] = cell(BISHOP, SENTE, false);
    // Uwate king always on 5一.
    pos.board[sq(4, 0)] = cell(KING, GOTE, false);
    match name {
        // 19枚落ち: uwate king alone.
        "19" => {}
        // 10枚落ち: uwate king and nine pawns on rank 3.
        "10" => {
            for file in 0..9 {
                pos.board[sq(file, 2)] = cell(PAWN, GOTE, false);
            }
        }
        // 歩三兵: 19-piece handicap plus three pawns in hand.
        "fu-sanbyo" => {
            pos.hands[GOTE as usize][(PAWN - 1) as usize] = 3;
        }
        _ => return None,
    }
    pos.turn = GOTE;
    Some(pos)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move {
    // None for a drop.
    pub from: Option<usize>,
    pub to: usize,
    pub kind: u8,
    pub promote: bool,
}

impl Move {
    // USI notation.
    pub fn to_usi(&self) -> String {
        let dest = format!(
            "{}{}",
            9 - file_of(self.to),
            (b'a' + rank_of(self.to) as u8) as char
        );
        match self.from {
            None => format!("{}*{}", b" PLNSGBR"[self.kind as usize] as char, dest),
            Some(from) => format!(
                "{}{}{}{}",
                9 - file_of(from),
                (b'a' + rank_of(from) as u8) as char,
                dest,
                if self.promote { "+" } else { "" }
            ),
        }
    }
}

// Step directions per kind, sente perspective (forward = -rank).
fn steps(kind: u8, promoted: bool) -> &'static [(i32, i32)] {
    if promoted && matches!(kind, PAWN | LANCE | KNIGHT | SILVER) {
        return &GOLD_STEPS;
    }
    match kind {
        PAWN => &[(0, -1)],
        KNIGHT => &[(-1, -2), (1, -2)],
        SILVER => &[(-1, -1), (0, -1), (1, -1), (-1, 1), (1, 1)],
        GOLD => &GOLD_STEPS,
        KING => &[
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ],
        BISHOP if promoted => &[(-1, 0), (1, 0), (0, -1), (0, 1)],
        ROOK if promoted => &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
        _ => &[],
    }
}
const GOLD_STEPS: [(i32, i32); 6] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (0, 1)];

// Sliding directions per kind, sente perspective.
fn slides(kind: u8) -> &'static [(i32, i32)] {
    match kind {
        LANCE => &[(0, -1)],
        BISHOP => &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
        ROOK => &[(-1, 0), (1, 0), (0, -1), (0, 1)],
        _ => &[],
    }
}

fn promotable(kind: u8) -> bool {
    matches!(kind, PAWN | LANCE | KNIGHT | SILVER | BISHOP | ROOK)
}
fn in_zone(owner: u8, s: usize) -> bool {
    if owner == SENTE {
        rank_of(s) <= 2
    } else {
        rank_of(s) >= 6
    }
}
fn is_dead(kind: u8, owner: u8, s: usize) -> bool {
    let rank = rank_of(s);
    match (kind, owner) {
        (PAWN | LANCE, SENTE) => rank == 0,
        (PAWN | LANCE, _) => rank == 8,
        (KNIGHT, SENTE) => rank <= 1,
        (KNIGHT, _) => rank >= 7,
        _ => false,
    }
}

// Is a square attacked by an owner?
pub fn is_attacked(pos: &Position, target: usize, by: u8) -> bool {
    let (tf, tr) = (file_of(target), rank_of(target));
    for (s, &c) in pos.board.iter().enumerate() {
        if c == 0 || cell_owner(c) != by {
            continue;
        }
        let (kind, promoted) = (cell_kind(c), cell_promoted(c));
        let dir = if by == SENTE { 1 } else { -1 };
        for &(df, dr) in steps(kind, promoted) {
            if file_of(s) + df == tf && rank_of(s) + dr * dir == tr {
                return true;
            }
        }
        for &(df, dr) in slides(kind) {
            let (mut f, mut r) = (file_of(s), rank_of(s));
            loop {
                f += df;
                r += dr * dir;
                if !on_board(f, r) {
                    break;
                }
                if f == tf && r == tr {
                    return true;
                }
                if pos.board[sq(f, r)] != 0 {
                    break;
                }
            }
        }
    }
    false
}

pub fn in_check(pos: &Position, owner: u8) -> bool {
    match pos.king_square(owner) {
        Some(k) => is_attacked(pos, k, 1 - owner),
        None => false,
    }
}

// Apply a move, returning the new position.
pub fn apply(pos: &Position, mv: Move) -> Position {
    let mut next = pos.clone();
    let owner = pos.turn;
    if let Some(from) = mv.from {
        next.board[from] = 0;
    } else {
        next.hands[owner as usize][(mv.kind - 1) as usize] -= 1;
    }
    let captured = pos.board[mv.to];
    if captured != 0 {
        next.hands[owner as usize][(cell_kind(captured) - 1) as usize] += 1;
    }
    let was_promoted = mv
        .from
        .map(|f| cell_promoted(pos.board[f]))
        .unwrap_or(false);
    next.board[mv.to] = cell(mv.kind, owner, was_promoted || mv.promote);
    next.turn = 1 - owner;
    next
}

// Pseudo-legal moves: movement, drops, nifu, dead squares, but not
// king safety or uchifuzume.
fn pseudo_moves(pos: &Position) -> Vec<Move> {
    let owner = pos.turn;
    let dir = if owner == SENTE { 1 } else { -1 };
    let mut moves = Vec::new();
    for (s, &c) in pos.board.iter().enumerate() {
        if c == 0 || cell_owner(c) != owner {
            continue;
        }
        let (kind, promoted) = (cell_kind(c), cell_promoted(c));
        let mut targets: Vec<usize> = Vec::new();
        for &(df, dr) in steps(kind, promoted) {
            let (f, r) = (file_of(s) + df, rank_of(s) + dr * dir);
            if on_board(f, r) {
                targets.push(sq(f, r));
            }
        }
        for &(df, dr) in slides(kind) {
            let (mut f, mut r) = (file_of(s), rank_of(s));
            loop {
                f += df;
                r += dr * dir;
                if !on_board(f, r) {
                    break;
                }
                targets.push(sq(f, r));
                if pos.board[sq(f, r)] != 0 {
                    break;
                }
            }
        }
        for to in targets {
            let dest = pos.board[to];
            if dest != 0 && cell_owner(dest) == owner {
                continue;
            }
            if dest != 0 && cell_kind(dest) == KING {
                continue;
            }
            let can_promote =
                !promoted && promotable(kind) && (in_zone(owner, s) || in_zone(owner, to));
            if can_promote {
                moves.push(Move {
                    from: Some(s),
                    to,
                    kind,
                    promote: true,
                });
                if !is_dead(kind, owner, to) {
                    moves.push(Move {
                        from: Some(s),
                        to,
                        kind,
                        promote: false,
                    });
                }
            } else if promoted || !is_dead(kind, owner, to) {
                moves.push(Move {
                    from: Some(s),
                    to,
                    kind,
                    promote: false,
                });
            }
        }
    }
    // Drops.
    for kind in PAWN..=ROOK {
        if pos.hands[owner as usize][(kind - 1) as usize] == 0 {
            continue;
        }
        for to in 0..81 {
            if pos.board[to] != 0 || is_dead(kind, owner, to) {
                continue;
            }
            if kind == PAWN {
                // Nifu: no second unpromoted pawn on the file.
                let file = file_of(to);
                let nifu = (0..9).any(|rank| {
                    let c = pos.board[sq(file, rank)];
                    c != 0 && cell_kind(c) == PAWN && !cell_promoted(c) && cell_owner(c) == owner
                });
                if nifu {
                    continue;
                }
            }
            moves.push(Move {
                from: None,
                to,
                kind,
                promote: false,
            });
        }
    }
    moves
}

// Full legal moves, including king safety and uchifuzume.
pub fn legal_moves(pos: &Position) -> Vec<Move> {
    legal_moves_depth(pos, 0)
}

fn legal_moves_depth(pos: &Position, depth: u32) -> Vec<Move> {
    pseudo_moves(pos)
        .into_iter()
        .filter(|&mv| {
            let next = apply(pos, mv);
            if in_check(&next, pos.turn) {
                return false;
            }
            // Uchifuzume: a pawn drop that checkmates is illegal.
            if mv.from.is_none()
                && mv.kind == PAWN
                && depth < 2
                && in_check(&next, next.turn)
                && legal_moves_depth(&next, depth + 1).is_empty()
            {
                return false;
            }
            true
        })
        .collect()
}

// Exact mate search: sente (shitate) mates gote (uwate).
// Iterative deepening over plies; attacker nodes take the minimum,
// defender nodes the maximum, so the first depth that proves mate
// is the exact DTM. A transposition table records proven bounds.
pub struct MateSolver {
    pub nodes: u64,
    table: std::collections::HashMap<Position, (u32, bool)>,
}

impl MateSolver {
    pub fn new() -> MateSolver {
        MateSolver {
            nodes: 0,
            table: std::collections::HashMap::new(),
        }
    }

    // Mate within `depth` plies from this position?
    fn mate_within(&mut self, pos: &Position, depth: u32) -> bool {
        self.nodes += 1;
        let moves = legal_moves(pos);
        if moves.is_empty() {
            // No legal move loses: mate iff gote to move.
            return pos.turn == GOTE;
        }
        if depth == 0 {
            return false;
        }
        if let Some(&(d, proven)) = self.table.get(pos) {
            if proven && d <= depth {
                return true;
            }
            if !proven && d >= depth {
                return false;
            }
        }
        let result = if pos.turn == SENTE {
            // Attacker: one mating move suffices; checks first.
            let mut ordered = moves;
            ordered.sort_by_key(|&mv| {
                let next = apply(pos, mv);
                !in_check(&next, GOTE)
            });
            ordered
                .iter()
                .any(|&mv| self.mate_within(&apply(pos, mv), depth - 1))
        } else {
            // Defender: every reply must still mate.
            moves
                .iter()
                .all(|&mv| self.mate_within(&apply(pos, mv), depth - 1))
        };
        self.table.insert(pos.clone(), (depth, result));
        result
    }

    // Exact DTM in plies, searching up to `max_depth`.
    pub fn solve(&mut self, pos: &Position, max_depth: u32) -> Option<u32> {
        (0..=max_depth).find(|&depth| self.mate_within(pos, depth))
    }

    // One optimal line: attacker minimises, defender maximises.
    pub fn principal_variation(&mut self, pos: &Position, dtm: u32) -> Vec<Move> {
        let mut line = Vec::new();
        let mut current = pos.clone();
        let mut remaining = dtm;
        while remaining > 0 {
            let moves = legal_moves(&current);
            if moves.is_empty() {
                break;
            }
            let chosen = if current.turn == SENTE {
                moves
                    .iter()
                    .copied()
                    .find(|&mv| self.mate_within(&apply(&current, mv), remaining - 1))
            } else {
                // Slowest defence: largest exact DTM successor.
                moves.iter().copied().max_by_key(|&mv| {
                    let next = apply(&current, mv);
                    self.solve(&next, remaining - 1).unwrap_or(0)
                })
            };
            let Some(mv) = chosen else { break };
            line.push(mv);
            current = apply(&current, mv);
            remaining -= 1;
        }
        line
    }
}

impl Default for MateSolver {
    fn default() -> Self {
        Self::new()
    }
}

// Fixed-point verification of a claimed exact DTM, independent of
// the search order: mate in dtm, and not in dtm - 1 (fresh solver).
pub fn verify_dtm(pos: &Position, dtm: u32) -> bool {
    let mut solver = MateSolver::new();
    solver.solve(pos, dtm) == Some(dtm)
}
