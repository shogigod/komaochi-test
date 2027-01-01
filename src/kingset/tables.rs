//! King-set bitboard tables, attack masks, shitate movegen.
use crate::{Move, PAWN, Position, SHITATE, cell_kind, cell_owner, cell_promoted};

pub const ALL81: u128 = (1u128 << 81) - 1;
pub fn bit(s: usize) -> u128 { 1u128 << s }
pub(crate) const DIRS: [(i32, i32); 8] = [(-1,-1),(0,-1),(1,-1),(-1,0),(1,0),(-1,1),(0,1),(1,1)];
pub(crate) const ADJ: [u128; 81] = build_adj();
pub(crate) const RAY: [[u128; 81]; 8] = build_rays();
pub(crate) const STEP: [[[u128; 81]; 2]; 9] = build_steps();
pub(crate) const BETWEEN: [[u128; 81]; 81] = build_between();
pub(crate) const GEO: [[[u128; 81]; 2]; 9] = build_geo();
pub(crate) const ALIGNED: [u128; 81] = build_aligned();
const REV9: [u128; 512] = build_rev9();
const FILE0: u128 = build_file(0);
const FILE8: u128 = build_file(8);
const fn build_file(f: usize) -> u128 { let mut m = 0; let mut r = 0; while r < 9 { m |= 1u128 << (r * 9 + f); r += 1; } m }
const fn build_adj() -> [u128; 81] {
    let mut t = [0; 81]; let mut s = 0;
    while s < 81 { let (f, r) = ((s % 9) as i32, (s / 9) as i32); let mut i = 0;
        while i < 8 { let (nf, nr) = (f + DIRS[i].0, r + DIRS[i].1);
            if nf >= 0 && nf < 9 && nr >= 0 && nr < 9 { t[s] |= 1u128 << (nr * 9 + nf) as usize; } i += 1; }
        s += 1; } t
}
const fn build_rays() -> [[u128; 81]; 8] {
    let mut t = [[0; 81]; 8]; let mut d = 0;
    while d < 8 { let mut s = 0;
        while s < 81 { let (mut f, mut r) = ((s % 9) as i32, (s / 9) as i32);
            loop { f += DIRS[d].0; r += DIRS[d].1;
                if f < 0 || f >= 9 || r < 0 || r >= 9 { break; }
                t[d][s] |= 1u128 << (r * 9 + f) as usize; }
            s += 1; } d += 1; } t
}
const fn step_offsets(kind: usize, prom: bool) -> [(i32, i32); 8] {
    // Shitate perspective (forward = rank -1); (9,9) = unused.
    let gold = [( -1,-1),(0,-1),(1,-1),(-1,0),(1,0),(0,1),(9,9),(9,9)];
    if prom && (kind == 1 || kind == 2 || kind == 3 || kind == 4) { return gold; }
    match kind {
        1 => [(0,-1),(9,9),(9,9),(9,9),(9,9),(9,9),(9,9),(9,9)],
        3 => [(-1,-2),(1,-2),(9,9),(9,9),(9,9),(9,9),(9,9),(9,9)],
        4 => [(-1,-1),(0,-1),(1,-1),(-1,1),(1,1),(9,9),(9,9),(9,9)],
        5 => gold,
        6 if prom => [(-1,0),(1,0),(0,-1),(0,1),(9,9),(9,9),(9,9),(9,9)],
        7 if prom => [(-1,-1),(1,-1),(-1,1),(1,1),(9,9),(9,9),(9,9),(9,9)],
        8 => DIRS,
        _ => [(9,9); 8],
    }
}
const fn build_steps() -> [[[u128; 81]; 2]; 9] {
    let mut t = [[[0; 81]; 2]; 9]; let mut kind = 0;
    while kind < 9 { let mut prom = 0;
        while prom < 2 { let offs = step_offsets(kind, prom == 1); let mut s = 0;
            while s < 81 { let (f, r) = ((s % 9) as i32, (s / 9) as i32); let mut i = 0;
                while i < 8 { let (nf, nr) = (f + offs[i].0, r + offs[i].1);
                    if nf >= 0 && nf < 9 && nr >= 0 && nr < 9 { t[kind][prom][s] |= 1u128 << (nr * 9 + nf) as usize; } i += 1; }
                s += 1; } prom += 1; } kind += 1; } t
}
const fn build_between() -> [[u128; 81]; 81] {
    let mut t = [[0; 81]; 81]; let mut a = 0;
    while a < 81 { let mut b = 0;
        while b < 81 { let (df, dr) = ((b % 9) as i32 - (a % 9) as i32, (b / 9) as i32 - (a / 9) as i32);
            if (df == 0 || dr == 0 || df.abs() == dr.abs()) && (df != 0 || dr != 0) {
                let (sf, sr) = (df.signum(), dr.signum());
                let (mut f, mut r) = ((a % 9) as i32 + sf, (a / 9) as i32 + sr);
                while f != (b % 9) as i32 || r != (b / 9) as i32 {
                    t[a][b] |= 1u128 << (r * 9 + f) as usize; f += sf; r += sr; } }
            b += 1; } a += 1; } t
}
const fn build_rev9() -> [u128; 512] {
    let mut t = [0; 512]; let mut x = 0;
    while x < 512 { let mut m = 0u128; let mut i = 0;
        while i < 9 { if x >> i & 1 == 1 { m |= 1u128 << (8 - i); } i += 1; }
        t[x] = m; x += 1; } t
}
pub fn adj_mask(s: usize) -> u128 { ADJ[s] }
pub fn mirror_mask(m: u128) -> u128 {
    let mut out = 0u128; let mut r = 0;
    while r < 9 { out |= REV9[((m >> (9 * r)) & 511) as usize] << (9 * r); r += 1; } out
}
/// King-neighbourhood dilation of a square set.
pub(crate) fn dilate(x: u128) -> u128 {
    (((x & !FILE8) << 1) | ((x & !FILE0) >> 1) | (x << 9) | (x >> 9)
        | ((x & !FILE8) << 10) | ((x & !FILE0) << 8)
        | ((x & !FILE8) >> 8) | ((x & !FILE0) >> 10)) & ALL81
}
pub(crate) fn occupied(b: &Position) -> u128 { let mut m = 0; for s in 0..81 { if b.board[s] != 0 { m |= bit(s); } } m }
pub(crate) fn attack_occ(b: &Position, occ: u128) -> u128 {
    let mut atk = 0u128; let mut x = occ;
    while x != 0 { let s = x.trailing_zeros() as usize; x &= x - 1;
        let c = b.board[s]; if cell_owner(c) != SHITATE { continue; }
        let (kind, prom) = (cell_kind(c) as usize, cell_promoted(c) as usize);
        atk |= STEP[kind][prom][s];
        // Sliding directions: lance 1, bishop diag, rook orth.
        let dirs: &[usize] = match (kind, prom) {
            (2, 0) => &[1], (6, _) => &[0, 2, 5, 7], (7, _) => &[1, 3, 4, 6], _ => &[],
        };
        for &d in dirs { let ray = RAY[d][s]; let blockers = ray & occ;
            atk |= if blockers == 0 { ray } else {
                let blk = if DIRS[d].1 > 0 || (DIRS[d].1 == 0 && DIRS[d].0 > 0) {
                    blockers.trailing_zeros() as usize
                } else { 127 - blockers.leading_zeros() as usize };
                ray ^ RAY[d][blk] }; }
    } atk
}
pub fn attack_mask(b: &Position) -> u128 { attack_occ(b, occupied(b)) }
pub(crate) fn attack_occ_t(b: &Position, occ: u128, targets: u128) -> u128 {
    let mut atk = 0u128; let mut x = occ;
    while x != 0 { let s = x.trailing_zeros() as usize; x &= x - 1;
        let c = b.board[s]; if cell_owner(c) != SHITATE { continue; }
        let (kind, prom) = (cell_kind(c) as usize, cell_promoted(c) as usize);
        if GEO[kind][prom][s] & targets == 0 { continue; }
        atk |= STEP[kind][prom][s] & targets;
        let dirs: &[usize] = match (kind, prom) {
            (2, 0) => &[1], (6, _) => &[0, 2, 5, 7], (7, _) => &[1, 3, 4, 6], _ => &[] };
        for &d in dirs { let ray = RAY[d][s]; if ray & targets == 0 { continue; }
            let blockers = ray & occ;
            atk |= targets & if blockers == 0 { ray } else {
                let blk = if DIRS[d].1 > 0 || (DIRS[d].1 == 0 && DIRS[d].0 > 0) {
                    blockers.trailing_zeros() as usize
                } else { 127 - blockers.leading_zeros() as usize };
                ray ^ RAY[d][blk] }; }
    } atk
}
/// Shitate pseudo-legal moves from occupancy bits (B holds
/// shitate pieces only; captures of uwate pieces cannot occur).
pub(crate) fn shitate_moves(pos: &Position, occ: u128, moves: &mut Vec<Move>) {
    moves.clear();
    let mut x = occ;
    while x != 0 { let s = x.trailing_zeros() as usize; x &= x - 1;
        let c = pos.board[s]; if cell_owner(c) != SHITATE { continue; }
        let (kind, prom) = (cell_kind(c), cell_promoted(c));
        let mut targets = STEP[kind as usize][prom as usize][s];
        let dirs: &[usize] = match (kind, prom) {
            (2, false) => &[1], (6, _) => &[0, 2, 5, 7], (7, _) => &[1, 3, 4, 6], _ => &[] };
        for &d in dirs { let ray = RAY[d][s]; let blockers = ray & occ;
            targets |= if blockers == 0 { ray } else {
                let blk = if DIRS[d].1 > 0 || (DIRS[d].1 == 0 && DIRS[d].0 > 0) {
                    blockers.trailing_zeros() as usize
                } else { 127 - blockers.leading_zeros() as usize };
                ray ^ RAY[d][blk] }; }
        targets &= !occ;
        while targets != 0 { let to = targets.trailing_zeros() as usize; targets &= targets - 1;
            let dead = match kind { 1 | 2 => to < 9, 3 => to < 18, _ => false };
            let can_promote = !prom && matches!(kind, 1 | 2 | 3 | 4 | 6 | 7) && (s < 27 || to < 27);
            if can_promote { moves.push(Move::new(Some(s), to, kind, true));
                if !dead { moves.push(Move::new(Some(s), to, kind, false)); } }
            else if prom || !dead { moves.push(Move::new(Some(s), to, kind, false)); } }
    }
    // Drops (shitate hand; usually empty in 19-piece B).
    if pos.hands[SHITATE as usize].iter().any(|&n| n > 0) {
        let mut pawn_files = 0u128; let mut y = occ;
        while y != 0 { let s = y.trailing_zeros() as usize; y &= y - 1;
            let c = pos.board[s];
            if cell_kind(c) == PAWN && !cell_promoted(c) && cell_owner(c) == SHITATE {
                pawn_files |= FILE0 << (s % 9); } }
        for kind in 1..=7u8 { if pos.hands[SHITATE as usize][(kind - 1) as usize] == 0 { continue; }
            let mut empties = ALL81 & !occ;
            if kind == PAWN { empties &= !pawn_files; }
            while empties != 0 { let to = empties.trailing_zeros() as usize; empties &= empties - 1;
                let dead = match kind { 1 | 2 => to < 9, 3 => to < 18, _ => false };
                if !dead { moves.push(Move::new(None, to, kind, false)); } } }
    }
}
pub(crate) fn w0_mask(atk: u128, occ: u128, sk: usize) -> u128 {
    let blocked = atk | if sk < 81 { bit(sk) } else { 0 };
    ALL81 & !occ & !dilate(ALL81 & !blocked)
}

const fn build_geo() -> [[[u128; 81]; 2]; 9] {
    let mut t = STEP; let mut kind = 0;
    while kind < 9 { let mut prom = 0;
        while prom < 2 { let mut s = 0;
            while s < 81 { let dirs: &[usize] = match (kind, prom) {
                    (2, 0) => &[1], (6, _) => &[0, 2, 5, 7], (7, _) => &[1, 3, 4, 6], _ => &[] };
                let mut i = 0; while i < dirs.len() { t[kind][prom][s] |= RAY[dirs[i]][s]; i += 1; }
                s += 1; } prom += 1; } kind += 1; } t
}
const fn build_aligned() -> [u128; 81] {
    let mut t = [0; 81]; let mut a = 0;
    while a < 81 { let mut b = 0;
        while b < 81 { let (df, dr) = ((b % 9) as i32 - (a % 9) as i32, (b / 9) as i32 - (a / 9) as i32);
            if df == 0 || dr == 0 || df.abs() == dr.abs() { t[a] |= 1u128 << b; } b += 1; }
        a += 1; } t
}

/// Squares a shitate slider would newly attack if the
/// first blocker on its ray moved away: the ray beyond
/// that blocker. A single shitate move can newly cover
/// adjacent king squares only via the moved piece's
/// landing square and attacks from it, plus this
/// discovered set; every other attack change removes
/// coverage (landing piece blocks sliders, origin
/// attacks vanish).
pub(crate) fn possible_discovered(b: &Position, occ: u128) -> u128 {
    let mut out = 0u128; let mut x = occ;
    while x != 0 { let s = x.trailing_zeros() as usize; x &= x - 1;
        let c = b.board[s]; if cell_owner(c) != SHITATE { continue; }
        let (kind, prom) = (cell_kind(c) as usize, cell_promoted(c) as usize);
        let dirs: &[usize] = match (kind, prom) {
            (2, 0) => &[1], (6, _) => &[0, 2, 5, 7], (7, _) => &[1, 3, 4, 6], _ => &[] };
        for &d in dirs { let ray = RAY[d][s]; let blockers = ray & occ;
            if blockers != 0 {
                let blk = if DIRS[d].1 > 0 || (DIRS[d].1 == 0 && DIRS[d].0 > 0) {
                    blockers.trailing_zeros() as usize
                } else { 127 - blockers.leading_zeros() as usize };
                out |= RAY[d][blk];
            } }
    }
    out
}

/// Mate-in-1 safe squares: one shitate move covers at
/// most 6 squares of ADJ[k] through its landing square
/// and attacks from it (a dragon landing orthogonally
/// adjacent to k attains 6; exhaustively pinned by test
/// over every kind/promotion/landing square), so a king
/// square with >=7 adjacent squares that are empty,
/// unattacked, not the shitate king, and outside the
/// discovered set cannot be mated in 1.
pub(crate) fn safe_d1_mask(b: &Position, occ: u128, atk: u128, sk: usize, need: u128) -> u128 {
    let free = ALL81 & !(occ | atk | if sk < 81 { bit(sk) } else { 0 });
    let mut cand = 0u128; let mut x = need;
    while x != 0 { let k = x.trailing_zeros() as usize; x &= x - 1;
        if (ADJ[k] & free).count_ones() >= 7 { cand |= bit(k); } }
    if cand == 0 { return 0; }
    let free = free & !possible_discovered(b, occ);
    let mut out = 0u128; let mut x = cand;
    while x != 0 { let k = x.trailing_zeros() as usize; x &= x - 1;
        if (ADJ[k] & free).count_ones() >= 7 { out |= bit(k); } }
    out
}
