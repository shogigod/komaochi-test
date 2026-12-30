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
            table: std::collections::HashMap::default(),
            rep_prunes: 0,
            move_pool: Vec::new(),
            scored_pool: Vec::new(),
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

    // Mate within `depth` plies from this position?
    fn mate_within(&mut self, pos: &Position, depth: u32, path: &mut Vec<Position>) -> bool {
        self.nodes += 1;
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
        for &mv in &moves {
            let score = if pos.turn == SENTE {
                let next = apply(pos, mv);
                attacker_score(pos, mv, &next, king)
            } else {
                defender_score(pos, mv, &sente_squares[..n_sente], king)
            };
            children.push((score, mv));
        }
        children.sort_by_key(|c| -c.0);
        let mut result = pos.turn == GOTE;
        for i in 0..children.len() {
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
        if !result && !clean {
            return;
        }
        let entry = self.table.entry(key).or_insert((None, None));
        if result {
            entry.0 = Some(entry.0.map_or(depth, |d| d.min(depth)));
        } else {
            entry.1 = Some(entry.1.map_or(depth, |d| d.max(depth)));
        }
    }

    // Exact DTM in plies, searching up to `max_depth`. Mate lands
    // on a sente move, so DTM parity is fixed by the side to move.
    pub fn solve(&mut self, pos: &Position, max_depth: u32) -> Option<u32> {
        let start = if pos.turn == GOTE { 0 } else { 1 };
        (start..=max_depth)
            .step_by(2)
            .find(|&depth| self.mate_within_root(pos, depth))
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
                children.sort_by_key(|c| c.2);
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
                children.sort_by_key(|c| c.3);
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

// Heuristic evaluation from sente's perspective: material, king
// mobility, and attacker pieces near the gote king. Guidance for
// finding a mate line; exactness comes from bounded proof search.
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
            if let Some(k) = gote_king {
                let dist = (file_of(s) - file_of(k)).abs() + (rank_of(s) - rank_of(k)).abs();
                if dist <= 3 {
                    score += (4 - dist) * 30;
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
    if in_check(pos, GOTE) {
        score += 300;
    }
    score
}

// Alpha-beta search returning score and principal variation.
// Mate scores are near +/-1_000_000, preferring faster mate.
pub struct Engine {
    pub nodes: u64,
}

impl Engine {
    pub fn new() -> Engine {
        Engine { nodes: 0 }
    }

    fn search(
        &mut self,
        pos: &Position,
        depth: u32,
        mut alpha: i32,
        mut beta: i32,
    ) -> (i32, Vec<Move>) {
        self.nodes += 1;
        let moves = legal_moves(pos);
        if moves.is_empty() {
            return (
                if pos.turn == GOTE {
                    1_000_000 + depth as i32
                } else {
                    -1_000_000 - depth as i32
                },
                Vec::new(),
            );
        }
        if depth == 0 {
            return (evaluate(pos), Vec::new());
        }
        // Attacker candidates: checks, captures, promotions,
        // drops, and advances toward the gote king. Guidance only;
        // exact proof uses all legal moves.
        let moves: Vec<Move> = if pos.turn == SENTE {
            let king = pos.king_square(GOTE).unwrap_or(4);
            moves
                .into_iter()
                .filter(|&mv| {
                    let next = apply(pos, mv);
                    in_check(&next, GOTE)
                        || mv.from.is_none()
                        || mv.promote
                        || pos.board[mv.to] != 0
                        || rank_of(mv.to) <= 5
                        || matches!(mv.kind, BISHOP | ROOK)
                        || (file_of(mv.to) - file_of(king)).abs()
                            + (rank_of(mv.to) - rank_of(king)).abs()
                            <= 3
                })
                .collect()
        } else {
            moves
        };
        let mut ordered: Vec<(i32, Move, Position)> = moves
            .iter()
            .map(|&mv| {
                let next = apply(pos, mv);
                let mut key = evaluate(&next);
                if in_check(&next, next.turn) {
                    key += if pos.turn == SENTE { 500 } else { -500 };
                }
                (key, mv, next)
            })
            .collect();
        if pos.turn == SENTE {
            ordered.sort_by_key(|c| -c.0);
            let mut best = (-2_000_000, Vec::new());
            for (_, mv, next) in ordered {
                let (score, mut pv) = self.search(&next, depth - 1, alpha, beta);
                if score > best.0 {
                    pv.insert(0, mv);
                    best = (score, pv);
                }
                alpha = alpha.max(best.0);
                if alpha >= beta {
                    break;
                }
            }
            best
        } else {
            ordered.sort_by_key(|c| c.0);
            let mut best = (2_000_000, Vec::new());
            for (_, mv, next) in ordered {
                let (score, mut pv) = self.search(&next, depth - 1, alpha, beta);
                if score < best.0 {
                    pv.insert(0, mv);
                    best = (score, pv);
                }
                beta = beta.min(best.0);
                if alpha >= beta {
                    break;
                }
            }
            best
        }
    }

    // Iterative deepening to the given depth.
    pub fn analyse(&mut self, pos: &Position, depth: u32) -> (i32, Vec<Move>) {
        self.search(pos, depth, -2_000_000, 2_000_000)
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}
