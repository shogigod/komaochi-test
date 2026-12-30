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
        for chunk in self.board.chunks_exact(8) {
            state.write_u64(u64::from_le_bytes(chunk.try_into().unwrap()));
        }
        state.write_u8(self.board[80]);
        for owner in 0..2 {
            let mut word = 0u64;
            for kind in 0..7 {
                word |= (self.hands[owner][kind] as u64) << (8 * kind);
            }
            state.write_u64(word);
        }
        state.write_u8(self.turn);
    }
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

// Sliding directions per kind, sente perspective. A promoted
// lance moves as gold and no longer slides.
fn slides(kind: u8, promoted: bool) -> &'static [(i32, i32)] {
    match (kind, promoted) {
        (LANCE, false) => &[(0, -1)],
        (BISHOP, _) => &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
        (ROOK, _) => &[(-1, 0), (1, 0), (0, -1), (0, 1)],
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

// Does the piece on `s` attack `target`? Direct piece-to-target
// test: step patterns by delta, sliding patterns with clear path.
fn piece_attacks(pos: &Position, s: usize, target: usize) -> bool {
    let c = pos.board[s];
    let by = cell_owner(c);
    let (tf, tr) = (file_of(target), rank_of(target));
    {
        if c == 0 || s == target {
            return false;
        }
        let (f, r) = (file_of(s), rank_of(s));
        let df = tf - f;
        // Forward distance in the attacker's direction.
        let fwd = if by == SENTE { r - tr } else { tr - r };
        let dr = tr - r;
        let (kind, promoted) = (cell_kind(c), cell_promoted(c));
        let step_hit = if promoted && matches!(kind, PAWN | LANCE | KNIGHT | SILVER) {
            // Gold movement.
            (fwd == 1 && df.abs() <= 1) || (fwd == 0 && df.abs() == 1) || (fwd == -1 && df == 0)
        } else {
            match kind {
                PAWN => df == 0 && fwd == 1,
                KNIGHT => df.abs() == 1 && fwd == 2,
                SILVER => (fwd == 1 && df.abs() <= 1) || (fwd == -1 && df.abs() == 1),
                GOLD => {
                    (fwd == 1 && df.abs() <= 1)
                        || (fwd == 0 && df.abs() == 1)
                        || (fwd == -1 && df == 0)
                }
                KING => df.abs() <= 1 && dr.abs() <= 1,
                BISHOP if promoted => (df == 0 && dr.abs() == 1) || (dr == 0 && df.abs() == 1),
                ROOK if promoted => df.abs() == 1 && dr.abs() == 1,
                _ => false,
            }
        };
        if step_hit {
            return true;
        }
        // Sliding hit: direction matches and path is clear.
        let slide_dir = match (kind, promoted) {
            (LANCE, false) => df == 0 && fwd > 0,
            (BISHOP, _) => df.abs() == dr.abs() && df != 0,
            (ROOK, _) => (df == 0) != (dr == 0),
            _ => false,
        };
        if slide_dir {
            let (sf, sr) = (df.signum(), dr.signum());
            let (mut cf, mut cr) = (f + sf, r + sr);
            let mut clear = true;
            while (cf, cr) != (tf, tr) {
                if pos.board[sq(cf, cr)] != 0 {
                    clear = false;
                    break;
                }
                cf += sf;
                cr += sr;
            }
            if clear {
                return true;
            }
        }
    }
    false
}

// Is a square attacked by an owner?
pub fn is_attacked(pos: &Position, target: usize, by: u8) -> bool {
    pos.board
        .iter()
        .enumerate()
        .any(|(s, &c)| c != 0 && cell_owner(c) == by && piece_attacks(pos, s, target))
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
fn pseudo_moves_into(pos: &Position, moves: &mut Vec<Move>) {
    let owner = pos.turn;
    let dir = if owner == SENTE { 1 } else { -1 };
    moves.clear();
    for (s, &c) in pos.board.iter().enumerate() {
        if c == 0 || cell_owner(c) != owner {
            continue;
        }
        let (kind, promoted) = (cell_kind(c), cell_promoted(c));
        // Stack target buffer; a piece has at most 32 targets.
        let mut targets = [0usize; 32];
        let mut n_targets = 0;
        for &(df, dr) in steps(kind, promoted) {
            let (f, r) = (file_of(s) + df, rank_of(s) + dr * dir);
            if on_board(f, r) {
                targets[n_targets] = sq(f, r);
                n_targets += 1;
            }
        }
        for &(df, dr) in slides(kind, promoted) {
            let (mut f, mut r) = (file_of(s), rank_of(s));
            loop {
                f += df;
                r += dr * dir;
                if !on_board(f, r) {
                    break;
                }
                targets[n_targets] = sq(f, r);
                n_targets += 1;
                if pos.board[sq(f, r)] != 0 {
                    break;
                }
            }
        }
        for &to in &targets[..n_targets] {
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
    // Drops. Files holding an unpromoted pawn of the mover (nifu).
    let mut pawn_files = [false; 9];
    for (s, &c) in pos.board.iter().enumerate() {
        if c != 0 && cell_kind(c) == PAWN && !cell_promoted(c) && cell_owner(c) == owner {
            pawn_files[file_of(s) as usize] = true;
        }
    }
    for kind in PAWN..=ROOK {
        if pos.hands[owner as usize][(kind - 1) as usize] == 0 {
            continue;
        }
        for to in 0..81 {
            if pos.board[to] != 0 || is_dead(kind, owner, to) {
                continue;
            }
            if kind == PAWN && pawn_files[file_of(to) as usize] {
                continue;
            }
            moves.push(Move {
                from: None,
                to,
                kind,
                promote: false,
            });
        }
    }
}

// Full legal moves, including king safety and uchifuzume.
pub fn legal_moves(pos: &Position) -> Vec<Move> {
    let mut out = Vec::new();
    let mut scratch = Vec::new();
    legal_moves_into(pos, &mut out, &mut scratch);
    out
}

// Legal moves into reusable buffers (search hot path).
fn legal_moves_into(pos: &Position, out: &mut Vec<Move>, scratch: &mut Vec<Move>) {
    legal_moves_depth_into(pos, 0, out, scratch)
}

fn legal_moves_depth_into(
    pos: &Position,
    depth: u32,
    out: &mut Vec<Move>,
    scratch: &mut Vec<Move>,
) {
    // King safety needs a full check only when in check, moving
    // the king, or moving a piece aligned with the king (the only
    // pieces that can be shielding it from a sliding attacker).
    let king = pos.king_square(pos.turn);
    let checked = in_check(pos, pos.turn);
    pseudo_moves_into(pos, scratch);
    out.clear();
    for i in 0..scratch.len() {
        let mv = scratch[i];
        let needs_check = checked
            || match (mv.from, king) {
                (Some(from), Some(k)) => {
                    from == k
                        || file_of(from) == file_of(k)
                        || rank_of(from) == rank_of(k)
                        || (file_of(from) - file_of(k)).abs() == (rank_of(from) - rank_of(k)).abs()
                }
                _ => false,
            };
        let pawn_drop = mv.from.is_none() && mv.kind == PAWN && depth < 2;
        if needs_check || pawn_drop {
            let next = apply(pos, mv);
            if needs_check && in_check(&next, pos.turn) {
                continue;
            }
            // Uchifuzume: a pawn drop that checkmates is illegal.
            if pawn_drop && in_check(&next, next.turn) {
                let mut reply = Vec::new();
                let mut reply_scratch = Vec::new();
                legal_moves_depth_into(&next, depth + 1, &mut reply, &mut reply_scratch);
                if reply.is_empty() {
                    continue;
                }
            }
        }
        out.push(mv);
    }
}

// Exact mate search: sente (shitate) mates gote (uwate).
// Iterative deepening over plies; attacker nodes take the minimum,
// defender nodes the maximum, so the first depth that proves mate
// is the exact DTM. A transposition table records proven bounds.
pub struct MateSolver {
    pub nodes: u64,
    // Candidate limit for sente moves (0 = all). A proof under a
    // limit is a valid mate strategy (upper bound); a failure
    // proves nothing. Never mix with exact disproofs.
    pub candidate_limit: usize,
    // Node cap for bounded experiments (0 = none). Aborted
    // searches store no bounds and prove nothing either way.
    pub node_limit: u64,
    pub aborted: bool,
    // Proven depth (mate within) and disproven depth (no mate
    // within), kept as separate bounds per position.
    table: std::collections::HashMap<Position, (Option<u32>, Option<u32>), FastBuildHasher>,
    // Repetition prunes in the current search; a disproof that
    // used one is path-dependent and must not enter the table.
    rep_prunes: u64,
    // Reusable move buffers per recursion depth (two per level:
    // legal moves and pseudo-legal scratch), plus scored moves.
    move_pool: Vec<Vec<Move>>,
    scored_pool: Vec<Vec<(i32, Move)>>,
    // Checkpoint file for the transposition table bounds.
    // Long searches save periodically and resume from the
    // saved bounds; bounds are exact, so resume is sound.
    pub checkpoint_path: Option<std::path::PathBuf>,
    // Nodes between checkpoint saves (0 = only on demand).
    pub checkpoint_interval: u64,
    // Brinkmate-style attacker restriction for strategy
    // search: checks, attacks on the king neighbourhood,
    // major promotion/approach, captures near the king.
    // A proof under restriction is a complete upper bound.
    pub restrict_attacker: bool,
    last_checkpoint_nodes: u64,
}

// Fast non-cryptographic hasher for position keys.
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

// Brinkmate attacker relevance: check, attack on the king
// 15-neighbourhood (5x3 around the king), major-piece
// promotion or approach, capture near the king.
fn attacker_relevant(pos: &Position, mv: Move, king: Option<usize>) -> bool {
    let Some(k) = king else { return true };
    let next = apply(pos, mv);
    if in_check(&next, GOTE) {
        return true;
    }
    let (kf, kr) = (file_of(k), rank_of(k));
    let near = |s: usize| (file_of(s) - kf).abs() <= 2 && (rank_of(s) - kr).abs() <= 1;
    if near(mv.to) && pos.board[mv.to] != 0 {
        return true;
    }
    if (mv.kind == BISHOP || mv.kind == ROOK) && (mv.promote || near(mv.to)) {
        return true;
    }
    // Approach moves for the opening phase: pawn or lance
    // advance near the king file, major-piece development,
    // silver/gold advance into the king half. Brinkmate
    // restriction alone admits no first move here.
    let advance = mv.from.is_some_and(|from| rank_of(mv.to) < rank_of(from));
    if advance && matches!(mv.kind, PAWN | LANCE) && (file_of(mv.to) - kf).abs() <= 2 {
        return true;
    }
    if matches!(mv.kind, BISHOP | ROOK) && rank_of(mv.to) <= 5 {
        return true;
    }
    if advance && matches!(mv.kind, SILVER | GOLD) && rank_of(mv.to) <= 5 {
        return true;
    }
    if mv.from.is_none() && near(mv.to) {
        return true;
    }
    // Attack on any square of the 15-neighbourhood.
    for df in -2..=2 {
        for dr in -1..=1 {
            let (f, r) = (kf + df, kr + dr);
            if on_board(f, r) && piece_attacks(&next, mv.to, sq(f, r)) {
                return true;
            }
        }
    }
    false
}

// Attacker ordering score: checks, captures, promotions, and
// moves landing near the gote king first. Check detection is
// moved-piece plus discovered attack through the vacated square;
// the gote king is not in check before a legal sente move.
fn attacker_score(pos: &Position, mv: Move, next: &Position, king: Option<usize>) -> i32 {
    let mut score = 0;
    if let Some(k) = king {
        let discovered = match mv.from {
            Some(from) => {
                file_of(from) == file_of(k)
                    || rank_of(from) == rank_of(k)
                    || (file_of(from) - file_of(k)).abs() == (rank_of(from) - rank_of(k)).abs()
            }
            None => false,
        };
        if piece_attacks(next, mv.to, k) || (discovered && is_attacked(next, k, SENTE)) {
            score += 1000;
        }
        let dist = (file_of(mv.to) - file_of(k)).abs() + (rank_of(mv.to) - rank_of(k)).abs();
        score += (12 - dist) * 8;
    }
    if pos.board[mv.to] != 0 {
        score += 200 + cell_kind(pos.board[mv.to]) as i32 * 10;
    }
    if mv.promote {
        score += 150;
    }
    if mv.from.is_none() {
        score += 80;
    }
    score
}

// Defender ordering score: captures, distance from sente pieces,
// and king mobility first, so an escape is found early.
fn defender_score(pos: &Position, mv: Move, sente_squares: &[usize], king: Option<usize>) -> i32 {
    let mut score = 0;
    if pos.board[mv.to] != 0 {
        score += 500 + cell_kind(pos.board[mv.to]) as i32 * 20;
    }
    if let Some(k0) = king {
        let k = if mv.kind == KING { mv.to } else { k0 };
        let mut nearest = 18;
        for &s in sente_squares {
            if s == mv.to {
                continue;
            }
            let dist = (file_of(s) - file_of(k)).abs() + (rank_of(s) - rank_of(k)).abs();
            nearest = nearest.min(dist);
        }
        score += nearest * 20;
        // Neighbour squares on the board (mobility room).
        let (kf, kr) = (file_of(k), rank_of(k));
        for df in -1..=1 {
            for dr in -1..=1 {
                if (df, dr) != (0, 0) && on_board(kf + df, kr + dr) {
                    score += 5;
                }
            }
        }
    }
    score
}

impl MateSolver {
    pub fn new() -> MateSolver {
        MateSolver {
            nodes: 0,
            candidate_limit: 0,
            node_limit: 0,
            aborted: false,
            table: std::collections::HashMap::default(),
            rep_prunes: 0,
            move_pool: Vec::new(),
            scored_pool: Vec::new(),
            checkpoint_path: None,
            checkpoint_interval: 0,
            restrict_attacker: false,
            last_checkpoint_nodes: 0,
        }
    }

    // Transposition table size, for memory accounting.
    pub fn table_len(&self) -> usize {
        self.table.len()
    }

    // Mate within `depth` plies, fresh path.
    fn mate_within_root(&mut self, pos: &Position, depth: u32) -> bool {
        let mut path = Vec::new();
        self.mate_within(pos, depth, &mut path)
    }

    // Mate within `depth` plies from this position? All legal
    // moves are searched: this is not tsume-shogi, and the
    // shortest forced mate may start with non-checking
    // preparatory moves.
    fn mate_within(&mut self, pos: &Position, depth: u32, path: &mut Vec<Position>) -> bool {
        if self.aborted || (self.node_limit > 0 && self.nodes >= self.node_limit) {
            self.aborted = true;
            return false;
        }
        self.nodes += 1;
        if self.checkpoint_interval > 0
            && self.nodes - self.last_checkpoint_nodes >= self.checkpoint_interval
        {
            self.last_checkpoint_nodes = self.nodes;
            let _ = self.save_checkpoint();
        }
        let key = mirror_canonical(pos);
        // A repeated position can be cut from any mating line, so
        // it cannot help mate within the remaining depth.
        if path.contains(&key) {
            self.rep_prunes += 1;
            return false;
        }
        if let Some(&(proven, disproven)) = self.table.get(&key) {
            if proven.is_some_and(|d| d <= depth) {
                return true;
            }
            if disproven.is_some_and(|d| d >= depth) {
                return false;
            }
        }
        // Take this depth's reusable buffers.
        let level = path.len();
        while self.move_pool.len() < 2 * level + 2 {
            self.move_pool.push(Vec::new());
        }
        while self.scored_pool.len() < level + 1 {
            self.scored_pool.push(Vec::new());
        }
        let mut moves = std::mem::take(&mut self.move_pool[2 * level]);
        let mut scratch = std::mem::take(&mut self.move_pool[2 * level + 1]);
        let mut children = std::mem::take(&mut self.scored_pool[level]);
        legal_moves_into(pos, &mut moves, &mut scratch);
        if moves.is_empty() || depth == 0 {
            // No legal move loses: mate iff gote to move.
            let result = moves.is_empty() && pos.turn == GOTE;
            self.move_pool[2 * level] = moves;
            self.move_pool[2 * level + 1] = scratch;
            self.scored_pool[level] = children;
            self.store(key, depth, result, true);
            return result;
        }
        let prunes_before = self.rep_prunes;
        path.push(key);
        // Children with ordering scores, best first for the mover.
        let king = pos.king_square(GOTE);
        let mut sente_squares = [0usize; 81];
        let mut n_sente = 0;
        if pos.turn == GOTE {
            for (sq_idx, &c) in pos.board.iter().enumerate() {
                if c != 0 && cell_owner(c) == SENTE {
                    sente_squares[n_sente] = sq_idx;
                    n_sente += 1;
                }
            }
        }
        children.clear();
        if pos.turn == SENTE && self.candidate_limit > 0 {
            // Candidate ranking in two stages. Stage one is the
            // cheap attacker score (check, capture, promotion,
            // king distance); only its leading pool earns the
            // two-ply greedy confinement score, the rollout
            // policy that finds 18-ply mate lines: the worst
            // king reply dominates. Scoring every legal move
            // two plies deep cost ~70us per node and starved
            // the proof search of nodes.
            for &mv in &moves {
                let next = apply(pos, mv);
                children.push((attacker_score(pos, mv, &next, king), mv));
            }
            children.sort_unstable_by_key(|c| -c.0);
            children.truncate((self.candidate_limit * 3).max(24));
            for entry in children.iter_mut() {
                let mv = entry.1;
                let next = apply(pos, mv);
                let replies = legal_moves(&next);
                let greedy = if replies.is_empty() {
                    1_000_000
                } else {
                    let worst = replies
                        .iter()
                        .map(|&reply| evaluate(&apply(&next, reply)))
                        .min()
                        .unwrap_or(0);
                    worst + evaluate(&next) / 2 + entry.0 / 10
                };
                entry.0 = if path.contains(&mirror_canonical(&next)) {
                    greedy - 400
                } else {
                    greedy
                };
            }
            children.sort_unstable_by_key(|c| -c.0);
            children.truncate(self.candidate_limit);
        } else {
            for &mv in &moves {
                let score = if pos.turn == SENTE {
                    // Exact disproof explores every attacker move,
                    // so ordering only needs to be cheap: capture,
                    // promotion, drop, and king distance. The full
                    // attacker score cost more than it saved.
                    let mut score = 0;
                    if pos.board[mv.to] != 0 {
                        score += 200;
                    }
                    if mv.promote {
                        score += 150;
                    }
                    if mv.from.is_none() {
                        score += 80;
                    }
                    if let Some(k) = king {
                        let dist = (file_of(mv.to) - file_of(k)).abs()
                            + (rank_of(mv.to) - rank_of(k)).abs();
                        score += (12 - dist) * 8;
                    }
                    score
                } else {
                    defender_score(pos, mv, &sente_squares[..n_sente], king)
                };
                children.push((score, mv));
            }
            if pos.turn == SENTE && self.restrict_attacker {
                children.retain(|&(_, mv)| attacker_relevant(pos, mv, king));
            }
            children.sort_unstable_by_key(|c| -c.0);
        }
        let mut result = pos.turn == GOTE;
        for i in 0..children.len() {
            if self.aborted {
                break;
            }
            let next = apply(pos, children[i].1);
            let child = self.mate_within(&next, depth - 1, path);
            if pos.turn == SENTE && child {
                result = true;
                break;
            }
            if pos.turn == GOTE && !child {
                result = false;
                break;
            }
        }
        path.pop();
        self.move_pool[2 * level] = moves;
        self.move_pool[2 * level + 1] = scratch;
        self.scored_pool[level] = children;
        let clean = self.rep_prunes == prunes_before;
        self.store(key, depth, result, clean);
        result
    }

    // Record a bound; disproofs using repetition pruning are
    // path-dependent and are not stored.
    fn store(&mut self, key: Position, depth: u32, result: bool, clean: bool) {
        if self.aborted || (!result && !clean) {
            return;
        }
        // Bounded table: depth-14 search OOM-killed at 6 GB with an
        // unbounded table. Clearing loses bounds, never soundness.
        if self.table.len() >= 20_000_000 && !self.table.contains_key(&key) {
            self.table.clear();
        }
        let entry = self.table.entry(key).or_insert((None, None));
        if result {
            entry.0 = Some(entry.0.map_or(depth, |d| d.min(depth)));
        } else {
            entry.1 = Some(entry.1.map_or(depth, |d| d.max(depth)));
        }
    }

    // Save table bounds atomically: write temp, then rename.
    pub fn save_checkpoint(&self) -> std::io::Result<()> {
        let Some(path) = &self.checkpoint_path else {
            return Ok(());
        };
        let mut buf = Vec::with_capacity(self.table.len() * 104 + 16);
        buf.extend_from_slice(b"KOMAOCHI1");
        buf.extend_from_slice(&(self.table.len() as u64).to_le_bytes());
        for (pos, &(proven, disproven)) in &self.table {
            buf.extend_from_slice(&pos.board);
            for owner in 0..2 {
                buf.extend_from_slice(&pos.hands[owner]);
            }
            buf.push(pos.turn);
            buf.extend_from_slice(&proven.map_or(-1i32, |d| d as i32).to_le_bytes());
            buf.extend_from_slice(&disproven.map_or(-1i32, |d| d as i32).to_le_bytes());
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, buf)?;
        std::fs::rename(&tmp, path)
    }

    // Load saved bounds, merging with any existing table.
    // Returns entries loaded; a missing file loads zero.
    pub fn load_checkpoint(&mut self) -> std::io::Result<usize> {
        let Some(path) = self.checkpoint_path.clone() else {
            return Ok(0);
        };
        let buf = match std::fs::read(&path) {
            Ok(buf) => buf,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        if buf.len() < 17 || &buf[..9] != b"KOMAOCHI1" {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "bad checkpoint magic",
            ));
        }
        let count = u64::from_le_bytes(buf[9..17].try_into().unwrap()) as usize;
        let entry = 81 + 14 + 1 + 4 + 4;
        if buf.len() != 17 + count * entry {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "bad checkpoint length",
            ));
        }
        for i in 0..count {
            let at = 17 + i * entry;
            let mut pos = Position::empty();
            pos.board.copy_from_slice(&buf[at..at + 81]);
            pos.hands[0].copy_from_slice(&buf[at + 81..at + 88]);
            pos.hands[1].copy_from_slice(&buf[at + 88..at + 95]);
            pos.turn = buf[at + 95];
            let proven = i32::from_le_bytes(buf[at + 96..at + 100].try_into().unwrap());
            let disproven = i32::from_le_bytes(buf[at + 100..at + 104].try_into().unwrap());
            let slot = self.table.entry(pos).or_insert((None, None));
            if proven >= 0 {
                slot.0 = Some(slot.0.map_or(proven as u32, |d| d.min(proven as u32)));
            }
            if disproven >= 0 {
                slot.1 = Some(slot.1.map_or(disproven as u32, |d| d.max(disproven as u32)));
            }
        }
        Ok(count)
    }

    // Mate within exactly this depth bound, no iterative
    // deepening. Candidate-limited proofs are upper bounds and
    // must be sought directly at the target depth: deepening
    // through smaller depths first wastes the whole budget on
    // failures that prove nothing.
    pub fn prove_within(&mut self, pos: &Position, depth: u32) -> bool {
        let _ = self.load_checkpoint();
        let result = self.mate_within_root(pos, depth);
        let _ = self.save_checkpoint();
        result
    }

    // Exact DTM in plies, searching up to `max_depth`. Mate lands
    // on a sente move, so DTM parity is fixed by the side to move.
    pub fn solve(&mut self, pos: &Position, max_depth: u32) -> Option<u32> {
        let start = if pos.turn == GOTE { 0 } else { 1 };
        (start..=max_depth).step_by(2).find(|&depth| {
            let result = self.mate_within_root(pos, depth);
            eprintln!("depth {depth} mate {result} nodes {}", self.nodes);
            result
        })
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
                    .find(|&mv| self.mate_within_root(&apply(&current, mv), remaining - 1))
            } else if self.candidate_limit > 0 {
                // Sample defence under a candidate-limited proof:
                // any reply the strategy still mates against.
                moves
                    .iter()
                    .copied()
                    .find(|&mv| self.mate_within_root(&apply(&current, mv), remaining - 1))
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

// Mirror-canonical position: left-right flip, smaller board wins.
// The handicap positions are mirror-symmetric, so this halves the
// search space without changing DTM.
pub fn mirror_canonical(pos: &Position) -> Position {
    let mut flipped = pos.clone();
    for rank in 0..9 {
        for file in 0..9 {
            flipped.board[sq(8 - file, rank)] = pos.board[sq(file, rank)];
        }
    }
    if flipped.board < pos.board {
        flipped
    } else {
        pos.clone()
    }
}

// Proof-number search for mate existence (df-pn), after the 3x3
// solver's lesson: forward search only where retrograde cannot go,
// with exact DTM recovered afterwards by bounded search.
pub struct ProofSearch {
    pub nodes: u64,
    table: std::collections::HashMap<Position, (u64, u64)>,
}

const INF: u64 = 1_000_000_000;

impl ProofSearch {
    pub fn new() -> ProofSearch {
        ProofSearch {
            nodes: 0,
            table: std::collections::HashMap::new(),
        }
    }

    // Proof and disproof numbers of a position.
    fn numbers(&mut self, pos: &Position) -> (u64, u64) {
        let moves = legal_moves(pos);
        if moves.is_empty() {
            return if pos.turn == GOTE { (0, INF) } else { (INF, 0) };
        }
        if let Some(&pair) = self.table.get(&mirror_canonical(pos)) {
            return pair;
        }
        (1, 1)
    }

    // Depth-first proof-number search with thresholds.
    fn search(&mut self, pos: &Position, pn_limit: u64, dn_limit: u64) -> (u64, u64) {
        self.nodes += 1;
        let (mut pn, mut dn) = self.numbers(pos);
        if pn == 0 || dn == 0 || pn >= pn_limit || dn >= dn_limit {
            return (pn, dn);
        }
        let moves = legal_moves(pos);
        loop {
            // Expand the most promising child.
            let mut children: Vec<(Move, Position, u64, u64)> = moves
                .iter()
                .map(|&mv| {
                    let next = apply(pos, mv);
                    let (cpn, cdn) = self.numbers(&next);
                    (mv, next, cpn, cdn)
                })
                .collect();
            if pos.turn == SENTE {
                // OR node: pn = min child pn, dn = sum child dn.
                children.sort_unstable_by_key(|c| c.2);
                pn = children.iter().map(|c| c.2).min().unwrap_or(INF);
                dn = children.iter().map(|c| c.3).sum::<u64>().min(INF);
                if pn == 0 || dn == 0 || pn >= pn_limit || dn >= dn_limit {
                    break;
                }
                let second = children.get(1).map(|c| c.2).unwrap_or(INF);
                let child_pn_limit = pn_limit.min(second.saturating_add(1));
                let child_dn_limit = dn_limit.saturating_sub(dn - children[0].3);
                let next = children[0].1.clone();
                self.search(&next, child_pn_limit, child_dn_limit);
            } else {
                // AND node: pn = sum child pn, dn = min child dn.
                children.sort_unstable_by_key(|c| c.3);
                pn = children.iter().map(|c| c.2).sum::<u64>().min(INF);
                dn = children.iter().map(|c| c.3).min().unwrap_or(INF);
                if pn == 0 || dn == 0 || pn >= pn_limit || dn >= dn_limit {
                    break;
                }
                let second = children.get(1).map(|c| c.3).unwrap_or(INF);
                let child_dn_limit = dn_limit.min(second.saturating_add(1));
                let child_pn_limit = pn_limit.saturating_sub(pn - children[0].2);
                let next = children[0].1.clone();
                self.search(&next, child_pn_limit, child_dn_limit);
            }
        }
        self.table.insert(mirror_canonical(pos), (pn, dn));
        (pn, dn)
    }

    // Mate exists? Returns proof numbers at the root.
    pub fn prove(&mut self, pos: &Position) -> bool {
        let (pn, _dn) = self.search(pos, INF, INF);
        pn == 0
    }
}

impl Default for ProofSearch {
    fn default() -> Self {
        Self::new()
    }
}

// Heuristic evaluation from sente's perspective: material, gote
// king confinement (covered or off-board neighbour squares, edge
// and corner proximity), and attacker pieces near the gote king.
// Guidance for finding a mate line; exactness comes from the
// bounded proof search, never from this score.
pub fn evaluate(pos: &Position) -> i32 {
    let values = [0, 100, 300, 300, 400, 500, 800, 1000, 0];
    let mut score = 0;
    let gote_king = pos.king_square(GOTE);
    for (s, &c) in pos.board.iter().enumerate() {
        if c == 0 {
            continue;
        }
        let kind = cell_kind(c);
        let mut value = values[kind as usize];
        if cell_promoted(c) {
            value += 400;
        }
        if cell_owner(c) == SENTE {
            score += value;
            // Advancement into or toward the promotion zone.
            if kind != KING {
                score += match rank_of(s) {
                    0..=2 => 30,
                    3..=5 => 10,
                    _ => 0,
                };
            }
            if let Some(k) = gote_king {
                let dist = (file_of(s) - file_of(k)).abs() + (rank_of(s) - rank_of(k)).abs();
                if dist <= 4 && kind != KING {
                    // Close-range pieces confine the king most.
                    let weight = match kind {
                        SILVER | GOLD => 35,
                        BISHOP | ROOK => 25,
                        _ => 10,
                    } + if cell_promoted(c) { 20 } else { 0 };
                    score += (5 - dist) * weight;
                }
            }
        } else {
            score -= value;
        }
    }
    for owner in [SENTE, GOTE] {
        for kind in PAWN..=ROOK {
            let n = pos.hands[owner as usize][(kind - 1) as usize] as i32;
            let value = values[kind as usize] * 12 / 10;
            score += if owner == SENTE {
                n * value
            } else {
                -n * value
            };
        }
    }
    if let Some(k) = gote_king {
        // Edge and corner proximity: fewer squares to flee to.
        let (kf, kr) = (file_of(k), rank_of(k));
        score += match kr {
            0 => 120,
            1 => 40,
            _ => 0,
        };
        score += match kf {
            0 | 8 => 120,
            1 | 7 => 40,
            _ => 0,
        };
        // Neighbour squares: covered or off-board confines, an
        // uncovered empty square is an escape hatch.
        for df in -1..=1 {
            for dr in -1..=1 {
                if (df, dr) == (0, 0) {
                    continue;
                }
                let (f, r) = (kf + df, kr + dr);
                if !on_board(f, r) {
                    score += 60;
                } else {
                    let s = sq(f, r);
                    if pos.board[s] != 0 && cell_owner(pos.board[s]) == SENTE {
                        score += 40;
                    } else if is_attacked(pos, s, SENTE) {
                        score += 70;
                    } else {
                        score -= 90;
                    }
                }
            }
        }
        if in_check(pos, GOTE) {
            score += 300;
        }
    }
    score
}

// Alpha-beta search with a transposition table and iterative
// deepening. Mate scores are near +/-1_000_000, preferring the
// faster mate. Attacker candidates are pruned to checks,
// promotions, captures, drops, major-piece moves, and advances
// toward the king; this is guidance only, and the exact proof
// search always uses every legal move.
pub struct Engine {
    pub nodes: u64,
    // Depth, score, bound flag (0 exact, 1 lower, 2 upper), and
    // the best move in the orientation that stored the entry.
    table: std::collections::HashMap<Position, (u32, i32, u8, Option<Move>), FastBuildHasher>,
    path: Vec<Position>,
}

impl Engine {
    pub fn new() -> Engine {
        Engine {
            nodes: 0,
            table: std::collections::HashMap::default(),
            path: Vec::new(),
        }
    }

    // Ordered candidate moves, best first for the mover.
    fn candidates(&self, pos: &Position, moves: &[Move]) -> Vec<Move> {
        let king = pos.king_square(GOTE);
        let mut sente_squares = [0usize; 81];
        let mut n_sente = 0;
        if pos.turn == GOTE {
            for (sq_idx, &c) in pos.board.iter().enumerate() {
                if c != 0 && cell_owner(c) == SENTE {
                    sente_squares[n_sente] = sq_idx;
                    n_sente += 1;
                }
            }
        }
        let mut scored: Vec<(i32, Move)> = moves
            .iter()
            .filter_map(|&mv| {
                if pos.turn == GOTE {
                    let score = defender_score(pos, mv, &sente_squares[..n_sente], king);
                    return Some((score, mv));
                }
                let next = apply(pos, mv);
                let score = attacker_score(pos, mv, &next, king);
                // Attacker pruning: keep forcing and advancing
                // moves, drop shuffling far from the king.
                let northward = mv.from.is_some_and(|from| rank_of(mv.to) < rank_of(from));
                let near_king = king.is_some_and(|k| {
                    (file_of(mv.to) - file_of(k)).abs() + (rank_of(mv.to) - rank_of(k)).abs() <= 4
                });
                let opening_pawn = mv.kind == PAWN
                    && mv.from.is_some_and(|from| rank_of(from) == 6)
                    && matches!(file_of(mv.to), 2 | 7);
                let keep = score >= 1000
                    || mv.promote
                    || mv.from.is_none()
                    || pos.board[mv.to] != 0
                    || matches!(mv.kind, BISHOP | ROOK)
                    || rank_of(mv.to) <= 5
                    || (northward && matches!(mv.kind, SILVER | GOLD | KNIGHT | LANCE))
                    || (northward && near_king)
                    || opening_pawn;
                keep.then_some((score, mv))
            })
            .collect();
        if scored.is_empty() {
            scored = moves.iter().map(|&mv| (0, mv)).collect();
        }
        scored.sort_unstable_by_key(|c| -c.0);
        scored.into_iter().map(|c| c.1).collect()
    }

    fn search(
        &mut self,
        pos: &Position,
        depth: u32,
        mut alpha: i32,
        mut beta: i32,
        ply: u32,
    ) -> i32 {
        self.nodes += 1;
        let key = mirror_canonical(pos);
        // A repeated position is not progress toward mate.
        if self.path.contains(&key) {
            return 0;
        }
        if let Some(&(stored_depth, stored_score, flag, _)) = self.table.get(&key) {
            if stored_depth >= depth {
                match flag {
                    0 => return stored_score,
                    1 => alpha = alpha.max(stored_score),
                    _ => beta = beta.min(stored_score),
                }
                if alpha >= beta {
                    return stored_score;
                }
            }
        }
        let moves = legal_moves(pos);
        if moves.is_empty() {
            return if pos.turn == GOTE {
                1_000_000 - ply as i32
            } else {
                -1_000_000 + ply as i32
            };
        }
        if depth == 0 {
            return evaluate(pos);
        }
        let (alpha0, beta0) = (alpha, beta);
        let candidates = self.candidates(pos, &moves);
        self.path.push(key);
        let mut best_move = None;
        let best = if pos.turn == SENTE {
            let mut best = -2_000_000;
            for mv in candidates {
                let score = self.search(&apply(pos, mv), depth - 1, alpha, beta, ply + 1);
                if score > best {
                    best = score;
                    best_move = Some(mv);
                }
                alpha = alpha.max(best);
                if alpha >= beta {
                    break;
                }
            }
            best
        } else {
            let mut best = 2_000_000;
            for mv in candidates {
                let score = self.search(&apply(pos, mv), depth - 1, alpha, beta, ply + 1);
                if score < best {
                    best = score;
                    best_move = Some(mv);
                }
                beta = beta.min(best);
                if alpha >= beta {
                    break;
                }
            }
            best
        };
        self.path.pop();
        let flag = if best <= alpha0 {
            2
        } else if best >= beta0 {
            1
        } else {
            0
        };
        self.table.insert(key, (depth, best, flag, best_move));
        best
    }

    // Iterative deepening to the given depth, then principal
    // variation extraction by re-scoring children with a warm
    // table (stored best moves may be in mirrored orientation).
    pub fn analyse(&mut self, pos: &Position, depth: u32) -> (i32, Vec<Move>) {
        let mut score = evaluate(pos);
        let mut reached = 0;
        for d in 1..=depth {
            score = self.search(pos, d, -2_000_000, 2_000_000, 0);
            reached = d;
            if score.abs() > 900_000 {
                break;
            }
        }
        let mut pv = Vec::new();
        let mut current = pos.clone();
        let mut remaining = reached;
        while remaining > 0 {
            let legal = legal_moves(&current);
            let candidates = self.candidates(&current, &legal);
            if candidates.is_empty() {
                break;
            }
            let mut chosen = None;
            let mut chosen_score = if current.turn == SENTE {
                -2_000_000
            } else {
                2_000_000
            };
            for mv in candidates {
                let child = self.search(
                    &apply(&current, mv),
                    remaining - 1,
                    -2_000_000,
                    2_000_000,
                    (reached - remaining + 1) as u32,
                );
                let better = if current.turn == SENTE {
                    child > chosen_score
                } else {
                    child < chosen_score
                };
                if better {
                    chosen_score = child;
                    chosen = Some(mv);
                }
            }
            let Some(mv) = chosen else { break };
            pv.push(mv);
            current = apply(&current, mv);
            remaining -= 1;
            if legal_moves(&current).is_empty() {
                break;
            }
        }
        (score, pv)
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

// Guided rollout: sente picks the move whose worst king reply
// evaluates best (two-ply greedy confinement), the king picks a
// near-best escape, both with seeded exploration. Finds mate
// lines (upper bounds) cheaply; a line is not a proof, and the
// exact solver must still verify a strategy against every
// defence. Returns the move line if gote is mated.
pub fn rollout(pos: &Position, seed: u64, max_plies: u32) -> Option<Vec<Move>> {
    // Xorshift64* deterministic generator.
    let mut state = seed.wrapping_add(0x9e3779b97f4a7c15);
    let mut next_rand = move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545f4914f6cdd1d)
    };
    let mut current = pos.clone();
    let mut line = Vec::new();
    let mut visited: std::collections::HashSet<Position, FastBuildHasher> =
        std::collections::HashSet::default();
    visited.insert(mirror_canonical(&current));
    for _ in 0..max_plies {
        let moves = legal_moves(&current);
        if moves.is_empty() {
            return (current.turn == GOTE).then_some(line);
        }
        let chosen = if current.turn == GOTE {
            // King escape: minimise sente's evaluation, exploring
            // among replies within a small margin of the best.
            let scored: Vec<(i32, Move)> = moves
                .iter()
                .map(|&mv| {
                    let child = apply(&current, mv);
                    let mut score = evaluate(&child);
                    if visited.contains(&mirror_canonical(&child)) {
                        score -= 400;
                    }
                    (score, mv)
                })
                .collect();
            let best = scored.iter().map(|c| c.0).min().unwrap_or(0);
            let pool: Vec<Move> = scored
                .iter()
                .filter(|c| c.0 <= best + 60)
                .map(|c| c.1)
                .collect();
            pool[(next_rand() % pool.len() as u64) as usize]
        } else {
            // Attacker: worst king reply dominates, immediate
            // confinement and forcing character break ties.
            let king = current.king_square(GOTE);
            let mut scored: Vec<(i32, Move)> = moves
                .iter()
                .map(|&mv| {
                    let child = apply(&current, mv);
                    let replies = legal_moves(&child);
                    let score = if replies.is_empty() {
                        1_000_000
                    } else {
                        let worst = replies
                            .iter()
                            .map(|&reply| evaluate(&apply(&child, reply)))
                            .min()
                            .unwrap_or(0);
                        worst
                            + evaluate(&child) / 2
                            + attacker_score(&current, mv, &child, king) / 10
                    };
                    let score = if visited.contains(&mirror_canonical(&child)) {
                        score - 400
                    } else {
                        score
                    };
                    (score, mv)
                })
                .collect();
            scored.sort_unstable_by_key(|c| -c.0);
            if next_rand() % 100 < 15 && scored.len() > 1 {
                // Exploration among the leading candidates.
                let pool = scored.len().min(8);
                scored[(next_rand() % pool as u64) as usize].1
            } else {
                scored[0].1
            }
        };
        line.push(chosen);
        current = apply(&current, chosen);
        visited.insert(mirror_canonical(&current));
    }
    // Mate exactly on the final ply still counts.
    (legal_moves(&current).is_empty() && current.turn == GOTE).then_some(line)
}

// Parallel exact-depth check: root defender moves split across
// threads, each with its own transposition table. Returns mate
// within `depth` and total nodes. Mirror-duplicate root moves are
// checked once.
pub fn mate_within_parallel(pos: &Position, depth: u32) -> (bool, u64) {
    if pos.turn != GOTE || depth == 0 {
        let mut solver = MateSolver::new();
        let result = solver.mate_within_root(pos, depth);
        return (result, solver.nodes);
    }
    let mut seen: Vec<Position> = Vec::new();
    let mut children: Vec<Position> = Vec::new();
    for mv in legal_moves(pos) {
        let next = apply(pos, mv);
        let key = mirror_canonical(&next);
        if !seen.contains(&key) {
            seen.push(key);
            children.push(next);
        }
    }
    if children.is_empty() {
        return (true, 1);
    }
    let results: Vec<(bool, u64)> = std::thread::scope(|scope| {
        let handles: Vec<_> = children
            .iter()
            .map(|child| {
                scope.spawn(move || {
                    let mut solver = MateSolver::new();
                    // Iterative deepening fills the table with
                    // bounds that prune the exact-depth pass.
                    let result = solver.solve(child, depth - 1).is_some();
                    (result, solver.nodes)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    (
        results.iter().all(|&(result, _)| result),
        results.iter().map(|&(_, nodes)| nodes).sum(),
    )
}
