//! King-Set solver: bare uwate king grouped by shitate board B
//! canonical TT masks, capture fallback for candidates only.
mod checkpoint; mod enum_state; mod optimal; mod tables; mod tt;
use crate::{FastBuildHasher, KING, MateSolver, Move, PAWN, PosHash, Position, SHITATE, UWATE, apply, canonical_key, cell, cell_kind, cell_owner, cell_promoted, hash_after, hash_flip_turn, position_hash};
use std::collections::HashMap;
use tables::{ADJ, ALIGNED, BETWEEN, DIRS, GEO, RAY, STEP, attack_occ, attack_occ_t, dilate, occupied, shitate_moves, w0_mask};
use tt::KingTt;
pub use tables::{ALL81, adj_mask, attack_mask, bit, mirror_mask};
#[derive(Clone, Debug)]
pub struct KingSetStats { pub calls: u64, pub tt_hits: u64, pub fallbacks: u64, pub fallback_secs: f64, pub need_total: u64, pub calls_by_d: [u64; 21] }
impl Default for KingSetStats { fn default() -> Self { Self { calls: 0, tt_hits: 0, fallbacks: 0, fallback_secs: 0.0, need_total: 0, calls_by_d: [0; 21] } } }

#[derive(Clone, Copy)]
struct Ctx { pos: Position, hash: PosHash, occ: u128, sk: usize, atk: u128, atk_valid: bool }
/// Table sizing: main TT (d>=3), d=2 cache, legacy cap.
/// Production: main 2304MiB, d2 384MiB, legacy 16,777,216 (384MiB).
#[derive(Clone, Copy, Debug)]
pub struct KingSetConfig { pub main_tt_bytes: usize, pub d2_tt_bytes: usize, pub legacy_table_capacity: usize, pub fallback_cache_cap: usize }
impl KingSetConfig { pub fn production() -> Self { Self { main_tt_bytes: 2304 << 20, d2_tt_bytes: 384 << 20, legacy_table_capacity: 16_777_216, fallback_cache_cap: usize::MAX } } }
impl Default for KingSetConfig { fn default() -> Self { Self { main_tt_bytes: 64 << 20, d2_tt_bytes: 16 << 20, legacy_table_capacity: 16_777_216, fallback_cache_cap: usize::MAX } } }
pub struct KingSet {
    tt: KingTt, tt_d2: KingTt,
    checkpoint_path: Option<std::path::PathBuf>,
    checkpoint_interval: u64, last_checkpoint_calls: u64, last_checkpoint_time: std::time::Instant, fallback_cache_cap: usize,
    fallback_cache: HashMap<(u64, u64), (u32, i64), FastBuildHasher>, // key -> (ub proven, lb disproven)
    move_pool: Vec<Vec<Move>>,
    pub stats: KingSetStats,
    legacy: MateSolver,
}
impl KingSet {
    pub fn new() -> Self { Self::with_config(KingSetConfig::default()) }
    pub fn with_config(cfg: KingSetConfig) -> Self {
        let mut legacy = MateSolver::new();
        legacy.table_capacity = cfg.legacy_table_capacity; legacy.sync_table_capacity();
        Self { tt: KingTt::with_bytes(cfg.main_tt_bytes),
            tt_d2: KingTt::with_bytes(cfg.d2_tt_bytes),
            checkpoint_path: None, checkpoint_interval: 0, last_checkpoint_calls: 0, last_checkpoint_time: std::time::Instant::now(),
            fallback_cache: HashMap::default(), fallback_cache_cap: cfg.fallback_cache_cap,
            move_pool: vec![Vec::new(); 32], stats: KingSetStats::default(), legacy }
    }
    pub fn tt_len(&self) -> usize { self.tt.len }
    pub fn tt_d2_len(&self) -> usize { self.tt_d2.len }
    pub fn tt_evictions(&self) -> u64 { self.tt.evictions + self.tt_d2.evictions }
    pub fn tt_capacity_bytes(&self) -> (usize, usize) { (self.tt.capacity_bytes(), self.tt_d2.capacity_bytes()) }
    pub fn unique_b(&self) -> usize { self.tt.len }
    pub fn legacy_table_max_entries(&self) -> usize { self.legacy.table_max_entries() }
    pub fn fallback_cache_len(&self) -> usize { self.fallback_cache.len() }

    /// B: uwate king removed, no uwate pieces/hand (bare). need: king squares.
    pub fn w(&mut self, b: &Position, d: u32, need: u128) -> u128 {
        let ctx = Ctx { pos: *b, hash: position_hash(b), occ: occupied(b),
            sk: b.king_square(SHITATE).unwrap_or(usize::MAX), atk: 0, atk_valid: false };
        self.w_node(ctx, d, need)
    }
    fn w_node(&mut self, ctx: Ctx, d: u32, need: u128) -> u128 {
        let valid = ALL81 & !ctx.occ & if ctx.sk < 81 { !(ADJ[ctx.sk] | bit(ctx.sk)) } else { ALL81 };
        let need = need & valid;
        if need == 0 { return 0; }
        self.stats.calls += 1;
        self.stats.need_total += need.count_ones() as u64;
        // Time-based gate (120s) on top of call interval:
        // bounds loss inside one long enumeration probe and
        // logs progress there; TT rewrite ~0.68GiB at VM size.
        if self.checkpoint_interval > 0 && self.stats.calls - self.last_checkpoint_calls >= self.checkpoint_interval
            && self.last_checkpoint_time.elapsed().as_secs() >= 120 {
            self.last_checkpoint_calls = self.stats.calls;
            self.last_checkpoint_time = std::time::Instant::now();
            eprintln!("kingset-progress calls={} fallbacks={} fallback_secs={:.1} tt_main={} tt_d2={} evictions={}", self.stats.calls, self.stats.fallbacks, self.stats.fallback_secs, self.tt.len, self.tt_d2.len, self.tt.evictions + self.tt_d2.evictions);
            let save_t = std::time::Instant::now();
            match self.save_checkpoint() {
                Ok(()) => eprintln!("kingset-checkpoint saved calls={} secs={:.2}",
                    self.stats.calls, save_t.elapsed().as_secs_f64()),
                Err(e) => eprintln!("kingset checkpoint save failed: {e}"),
            }
        }
        if d == 0 { self.stats.calls_by_d[0] += 1;
            return if ctx.pos.turn == UWATE { w0_mask(attack_occ(&ctx.pos, ctx.occ), ctx.occ, ctx.sk) & need } else { 0 }; }
        // Mate is detected on uwate's turn: parity-normalise d.
        let d = if (ctx.pos.turn == UWATE) != (d % 2 == 0) { d - 1 } else { d };
        self.stats.calls_by_d[(d as usize).min(20)] += 1;
        if d == 0 { return if ctx.pos.turn == UWATE { w0_mask(attack_occ(&ctx.pos, ctx.occ), ctx.occ, ctx.sk) & need } else { 0 }; }
        // TT masks are stored in mirror-canonical orientation.
        let flipped = ctx.hash.mirror < ctx.hash.normal;
        let key = if flipped { ctx.hash.mirror } else { ctx.hash.normal };
        let need_c = if flipped { mirror_mask(need) } else { need };
        let mut proven_c = 0u128; let mut disproven_c = 0u128;
        let hit = if d == 1 { None } else if d == 2 { self.tt_d2.get(key, d as u8) } else { self.tt.get(key, d as u8) };
        if let Some((p, dis)) = hit { proven_c |= p; disproven_c |= dis; }
        proven_c &= need_c; disproven_c &= need_c & !proven_c;
        let remaining_c = need_c & !proven_c & !disproven_c;
        if remaining_c == 0 {
            self.stats.tt_hits += 1;
            return if flipped { mirror_mask(proven_c) } else { proven_c };
        }
        let remaining = if flipped { mirror_mask(remaining_c) } else { remaining_c };
        let result = if d == 1 { self.w_shitate1(ctx, remaining) }
            else if ctx.pos.turn == UWATE { self.w_uwate(ctx, d, remaining) }
            else { self.w_shitate(ctx, d, remaining) };
        let result_c = if flipped { mirror_mask(result) } else { result };
        if d == 2 { self.tt_d2.store(key, d as u8, result_c, remaining_c & !result_c); }
        else if d >= 3 { self.tt.store(key, d as u8, result_c, remaining_c & !result_c); }
        let proven = if flipped { mirror_mask(proven_c) } else { proven_c };
        proven | result
    }
        #[cfg(test)]
    fn w0(&self, b: &Position) -> u128 {
        let occ = occupied(b);
        w0_mask(attack_occ(b, occ), occ, b.king_square(SHITATE).unwrap_or(usize::MAX))
    }
    fn legal_k(&self, ctx: &Ctx, mv: Move, need: u128) -> u128 {
        let sk_child = if mv.kind() == KING { mv.to() } else { ctx.sk };
        let mut legal = need & !bit(mv.to());
        if sk_child < 81 { legal &= !(ADJ[sk_child] | bit(sk_child)); }
        if let Some(from) = mv.from() { legal &= !BETWEEN[from][mv.to()]; }
        legal
    }
    fn sorted_moves(&mut self, ctx: &Ctx, d: u32, need: u128) -> Vec<Move> {
        let mut moves = std::mem::take(&mut self.move_pool[(d as usize).min(31)]);
        shitate_moves(&ctx.pos, ctx.occ, &mut moves);
        if d < 5 { return moves; }
        let need_adj = dilate(need) | need;
        let pos = ctx.pos;
        moves.sort_by_cached_key(|mv| {
            let prom = mv.promote() || mv.from().is_some_and(|f| cell_promoted(pos.board[f]));
            let score = (STEP[mv.kind() as usize][prom as usize][mv.to()] & need).count_ones() * 8
                + (ADJ[mv.to()] & need_adj).count_ones();
            std::cmp::Reverse(score)
        });
        moves
    }
    /// Bulk mate-in-1 for all need squares: no d=0 recursion/TT.
    fn w_shitate1(&mut self, ctx: Ctx, need: u128) -> u128 {
        let moves = self.sorted_moves(&ctx, 1, need);
        let atk_parent = if ctx.atk_valid { ctx.atk } else { attack_occ(&ctx.pos, ctx.occ) };
        let free_parent = ALL81 & !(atk_parent | if ctx.sk < 81 { bit(ctx.sk) } else { 0 });
        let mut esc_list = [(0usize, 0u128); 4]; let mut n_esc = 0usize;
        if need.count_ones() <= 4 { let mut x = need;
            while x != 0 { let k = x.trailing_zeros() as usize; x &= x - 1;
                esc_list[n_esc] = (k, ADJ[k] & free_parent); n_esc += 1; } }
        let mut proven = 0u128;
        for mv in &moves {
            if proven & need == need { break; }
            let prom = mv.promote() || mv.from().is_some_and(|f| cell_promoted(ctx.pos.board[f]));
            let mut covered = GEO[mv.kind() as usize][prom as usize][mv.to()] | bit(mv.to());
            if let Some(from) = mv.from() { covered |= ALIGNED[from]; }
            let candidate = if n_esc > 0 {
                let mut cand = 0u128;
                for &(k, esc) in &esc_list[..n_esc] {
                    if proven & bit(k) == 0 && esc & !covered == 0 { cand |= bit(k); } }
                cand
            } else { (need & !proven) & !dilate(free_parent & !covered) };
            if candidate == 0 { continue; }
            let legal = self.legal_k(&ctx, *mv, candidate);
            if legal == 0 { continue; }
            let child = apply(&ctx.pos, *mv);
            let mut occ = ctx.occ | bit(mv.to());
            if let Some(from) = mv.from() { occ &= !bit(from); }
            let sk_child = if mv.kind() == KING { mv.to() } else { ctx.sk };
            let mut mate = w0_mask(attack_occ_t(&child, occ, dilate(legal)), occ, sk_child) & legal;
            // Uchifuzume: pawn-drop mate on the square in front
            // of the drop is illegal for that king square only.
            if mv.from().is_none() && mv.kind() == PAWN && mv.to() >= 9 { mate &= !bit(mv.to() - 9); }
            proven |= mate;
        }
        self.move_pool[1] = moves;
        proven & need
    }
    fn w_uwate(&mut self, ctx: Ctx, d: u32, need: u128) -> u128 {
        let atk = if ctx.atk_valid { ctx.atk } else { attack_occ(&ctx.pos, ctx.occ) };
        let adj_sk = if ctx.sk < 81 { ADJ[ctx.sk] | bit(ctx.sk) } else { 0 };
        let dests = ALL81 & !ctx.occ & !atk & !adj_sk;
        let child_need = dilate(need) & dests;
        let child_proven = if child_need != 0 {
            let mut child = ctx; child.pos.turn = SHITATE;
            child.hash = hash_flip_turn(ctx.hash); child.atk = atk; child.atk_valid = true;
            self.w_node(child, d - 1, child_need)
        } else { 0 };
        let mut candidate = 0u128; let mut x = need;
        while x != 0 { let k = x.trailing_zeros() as usize; x &= x - 1;
            if ADJ[k] & dests & !child_proven == 0 { candidate |= bit(k); } }
        if candidate == 0 { return 0; }
        let undefended = ctx.occ & !atk & !adj_sk;
        let mut y = undefended;
        while y != 0 { let c = y.trailing_zeros() as usize; y &= y - 1;
            if candidate & ADJ[c] == 0 || cell_kind(ctx.pos.board[c]) == KING { continue; }
            let mut pos = ctx.pos; let kind = cell_kind(pos.board[c]);
            pos.board[c] = cell(KING, UWATE, false);
            pos.hands[UWATE as usize][(kind - 1) as usize] += 1; pos.turn = SHITATE;
            let cache_key = canonical_key(position_hash(&pos));
            let bound = d - 1;
            let cached = self.fallback_cache.get(&cache_key).copied()
                .and_then(|(ub, lb)| if bound >= ub { Some(true) }
                    else if (bound as i64) <= lb { Some(false) } else { None });
            let proven = if let Some(v) = cached { v }
            else if d == 2 {
                self.stats.fallbacks += 1;
                let ft = std::time::Instant::now();
                let v = self.fallback_mate1(ctx, c, kind);
                self.stats.fallback_secs += ft.elapsed().as_secs_f64();
                let v = match v { Some(v) => v, None =>
                    optimal::proven_or_loud(self.legacy.prove_within_loaded(&pos, 1)) };
                self.fallback_record(cache_key, bound, v); v
            } else {
                self.stats.fallbacks += 1;
                // Deep fallbacks dominate wall time and are
                // invisible to kingset-progress; log both ends
                // so a stall inside one is attributable.
                if bound >= 7 { eprintln!("fallback-start bound={bound} fallbacks={} calls={} sfen={}", self.stats.fallbacks, self.stats.calls, pos.to_sfen()); }
                let ft = std::time::Instant::now(); let ln = self.legacy.nodes;
                let v = optimal::proven_or_loud(self.legacy.prove_within_loaded(&pos, d - 1));
                self.stats.fallback_secs += ft.elapsed().as_secs_f64();
                if bound >= 7 { eprintln!("fallback-end bound={bound} proven={v} secs={:.1} legacy_nodes={}", ft.elapsed().as_secs_f64(), self.legacy.nodes - ln); }
                self.fallback_record(cache_key, bound, v); v };
            if !proven { candidate &= !ADJ[c]; if candidate == 0 { break; } }
        }
        candidate & need
    }
    /// Exact mate-in-1 after uwate captures on c (hand = {kind}):
    /// bulk d1 plus drop defence. None = delegate to legacy
    /// (possible uchifuzume drop defence).
    fn fallback_mate1(&mut self, ctx: Ctx, c: usize, kind: u8) -> Option<bool> {
        let mut b = ctx.pos; b.board[c] = 0; b.turn = SHITATE;
        let occ_b = ctx.occ & !bit(c);
        let bctx = Ctx { pos: b, hash: ctx.hash, occ: occ_b, sk: ctx.sk, atk: 0, atk_valid: false };
        let atk_parent = attack_occ(&b, occ_b);
        let free_parent = ALL81 & !(atk_parent | if ctx.sk < 81 { bit(ctx.sk) } else { 0 });
        let dead_mask = match kind { 1 | 2 => ALL81 << 72, 3 => ALL81 << 63, _ => 0 } & ALL81;
        let mut moves = std::mem::take(&mut self.move_pool[0]);
        shitate_moves(&b, occ_b, &mut moves);
        let mut result = Some(false);
        for mv in &moves {
            let prom = mv.promote() || mv.from().is_some_and(|f| cell_promoted(b.board[f]));
            let mut covered = GEO[mv.kind() as usize][prom as usize][mv.to()] | bit(mv.to());
            if let Some(from) = mv.from() { covered |= ALIGNED[from]; }
            if ADJ[c] & free_parent & !covered != 0 { continue; }
            if self.legal_k(&bctx, *mv, bit(c)) == 0 { continue; }
            if mv.from().is_none() && mv.kind() == PAWN && mv.to() == c + 9 { continue; }
            let child = apply(&b, *mv);
            let mut occ = occ_b | bit(mv.to());
            if let Some(from) = mv.from() { occ &= !bit(from); }
            let sk_child = if mv.kind() == KING { mv.to() } else { ctx.sk };
            let atk_child = attack_occ_t(&child, occ, ADJ[c] | bit(c));
            if w0_mask(atk_child, occ, sk_child) & bit(c) == 0 { continue; }
            // King trapped; drop defence may still save uwate.
            let empties = ALL81 & !occ & !bit(c);
            let drop_squares = if atk_child & bit(c) == 0 {
                empties & !dead_mask
            } else {
                // Block a single sliding checker, or no defence.
                let mut block = 0u128; let mut checkers = 0;
                let mut x = occ;
                while x != 0 { let s = x.trailing_zeros() as usize; x &= x - 1;
                    let cellv = child.board[s]; if cell_owner(cellv) != SHITATE { continue; }
                    let (k2, p2) = (cell_kind(cellv) as usize, cell_promoted(cellv) as usize);
                    if GEO[k2][p2][s] & bit(c) == 0 { continue; }
                    let mut patk = STEP[k2][p2][s];
                    let dirs: &[usize] = match (k2, p2) {
                        (2, 0) => &[1], (6, _) => &[0, 2, 5, 7], (7, _) => &[1, 3, 4, 6], _ => &[] };
                    for &dir in dirs { let ray = RAY[dir][s]; let blockers = ray & (occ | bit(c));
                        patk |= if blockers == 0 { ray } else {
                            let blk = if DIRS[dir].1 > 0 || (DIRS[dir].1 == 0 && DIRS[dir].0 > 0) {
                                blockers.trailing_zeros() as usize
                            } else { 127 - blockers.leading_zeros() as usize };
                            ray ^ RAY[dir][blk] }; }
                    if patk & bit(c) != 0 { checkers += 1; block |= BETWEEN[s][c]; } }
                if checkers == 1 { block & empties & !dead_mask } else { 0 }
            };
            if drop_squares == 0 { result = Some(true); break; }
            // Pawn drop checking the shitate king might be
            // uchifuzume (illegal defence): delegate that case.
            if kind == PAWN && sk_child >= 9 && sk_child < 81 && drop_squares & bit(sk_child - 9) != 0
                && ADJ[sk_child] & !occ & !ADJ[c] == 0 { result = None; break; }
        }
        self.move_pool[0] = moves;
        result
    }
    fn w_shitate(&mut self, ctx: Ctx, d: u32, need: u128) -> u128 {
        let moves = self.sorted_moves(&ctx, d, need);
        let mut proven = 0u128;
        for mv in &moves {
            if proven & need == need { break; }
            let legal = self.legal_k(&ctx, *mv, need & !proven);
            if legal == 0 { continue; }
            // Uchifuzume at d>=3: pawn drop mating in 1 is
            // illegal for that king square; other squares fine.
            let mut legal = legal;
            if mv.from().is_none() && mv.kind() == PAWN && mv.to() >= 9 {
                let k = mv.to() - 9;
                if legal & bit(k) != 0 {
                    let child = apply(&ctx.pos, *mv);
                    let mut occ = ctx.occ | bit(mv.to());
                    if let Some(from) = mv.from() { occ &= !bit(from); }
                    if w0_mask(attack_occ(&child, occ), occ, ctx.sk) & bit(k) != 0 { legal &= !bit(k); }
                }
            }
            if legal == 0 { continue; }
            let child_pos = apply(&ctx.pos, *mv);
            let mut occ = ctx.occ | bit(mv.to());
            if let Some(from) = mv.from() { occ &= !bit(from); }
            let child = Ctx { pos: child_pos, hash: hash_after(&ctx.pos, *mv, ctx.hash), occ,
                sk: if mv.kind() == KING { mv.to() } else { ctx.sk }, atk: 0, atk_valid: false };
            proven |= self.w_node(child, d - 1, legal);
        }
        self.move_pool[(d as usize).min(31)] = moves;
        proven & need
    }
}
impl Default for KingSet { fn default() -> Self { Self::new() } }
#[cfg(test)]
mod tests;
