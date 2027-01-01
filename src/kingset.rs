//! King-Set solver: bare uwate king grouped by shitate board B
//! canonical TT masks, capture fallback for candidates only.
mod checkpoint; mod config; mod enum_state; mod optimal; mod tables; mod tt; mod uwate;
use crate::{FastBuildHasher, KING, MateSolver, Move, PAWN, Position, SHITATE, UWATE, apply, canonical_key, cell, cell_kind, cell_owner, cell_promoted, hash_after, hash_flip_turn, position_hash};
use std::collections::HashMap;
use tables::{ADJ, ALIGNED, BETWEEN, DIRS, GEO, RAY, STEP, attack_occ, attack_occ_t, dilate, occupied, safe_d1_mask, shitate_moves, w0_mask};
use tt::KingTt;
use config::Ctx;
pub use config::{KingSetConfig, KingSetStats};
pub use optimal::bench::{Rem19BenchConfig, Rem19BenchRow};
pub use tables::{ALL81, adj_mask, attack_mask, bit, mirror_mask};
pub struct KingSet {
    tt: KingTt, tt_deep: KingTt, tt_d2: KingTt,
    checkpoint_path: Option<std::path::PathBuf>,
    checkpoint_interval: u64, last_checkpoint_calls: u64, last_checkpoint_time: std::time::Instant, checkpoint_secs: u64, fallback_cache_cap: usize,
    fallback_cache: HashMap<(u64, u64), (u32, i64), FastBuildHasher>, // key -> (ub proven, lb disproven)
    decompose_above: u32, move_pool: Vec<Vec<Move>>,
    set_cover: bool, set_cover_min_d: u32, hand_dominance: bool, safe_d1: bool, cross_depth_tt: bool,
    seed_bounds: Vec<((u64, u64), u32)>,
    deadline: Option<std::time::Instant>, aborted: bool,
    pub stats: KingSetStats,
    legacy: MateSolver,
}
impl KingSet {
    pub fn new() -> Self { Self::with_config(KingSetConfig::default()) }
    pub fn with_config(cfg: KingSetConfig) -> Self {
        let mut legacy = MateSolver::new();
        legacy.table_capacity = cfg.legacy_table_capacity; legacy.sync_table_capacity();
        let env_flag = |name: &str, default: bool| std::env::var(name)
            .map(|v| v != "0").unwrap_or(default);
        Self { tt: KingTt::with_bytes(cfg.main_tt_bytes, env_flag("KINGSET_CROSS_DEPTH_TT", cfg.cross_depth_tt)),
            tt_deep: KingTt::with_bytes(cfg.deep_tt_bytes, env_flag("KINGSET_CROSS_DEPTH_TT", cfg.cross_depth_tt)),
            tt_d2: KingTt::with_bytes(cfg.d2_tt_bytes, false),
            checkpoint_path: None, checkpoint_interval: 0, last_checkpoint_calls: 0, last_checkpoint_time: std::time::Instant::now(), checkpoint_secs: cfg.checkpoint_secs.max(1),
            fallback_cache: HashMap::default(), fallback_cache_cap: cfg.fallback_cache_cap,
            decompose_above: std::env::var("KINGSET_DECOMPOSE_ABOVE").ok().and_then(|v| v.parse().ok()).unwrap_or(u32::MAX),
            move_pool: vec![Vec::new(); 32], stats: KingSetStats::default(), legacy,
            set_cover: env_flag("KINGSET_SET_COVER", cfg.set_cover),
            set_cover_min_d: std::env::var("KINGSET_SET_COVER_MIN_D").ok().and_then(|v| v.parse().ok()).unwrap_or(cfg.set_cover_min_d),
            hand_dominance: env_flag("KINGSET_HAND_DOMINANCE", cfg.hand_dominance),
            safe_d1: env_flag("KINGSET_SAFE_D1", cfg.safe_d1),
            cross_depth_tt: env_flag("KINGSET_CROSS_DEPTH_TT", cfg.cross_depth_tt),
            seed_bounds: Vec::new(), deadline: None, aborted: false }
    }
    pub fn tt_len(&self) -> usize { self.tt.len }
    pub fn tt_deep_len(&self) -> usize { self.tt_deep.len }
    pub fn tt_d2_len(&self) -> usize { self.tt_d2.len }
    pub fn tt_evictions(&self) -> u64 { self.tt.evictions + self.tt_deep.evictions + self.tt_d2.evictions }
    /// (shallow d=3..4, deep d>=5, d=2) evictions, split
    /// so a thrashing tier is attributable from one log line.
    pub fn tt_evictions_split(&self) -> (u64, u64, u64) {
        (self.tt.evictions, self.tt_deep.evictions, self.tt_d2.evictions)
    }
    pub fn tt_capacity_bytes(&self) -> (usize, usize, usize) {
        (self.tt.capacity_bytes(), self.tt_deep.capacity_bytes(), self.tt_d2.capacity_bytes())
    }
    /// Depth-tiered table: d>=5 entries are few and the
    /// costliest to recompute; d=3..4 entries flood in
    /// bulk and must not evict them.
    pub(super) fn tt_for(&self, d: u32) -> &KingTt {
        if d >= 5 { &self.tt_deep } else { &self.tt }
    }
    pub(super) fn tt_for_mut(&mut self, d: u32) -> &mut KingTt {
        if d >= 5 { &mut self.tt_deep } else { &mut self.tt }
    }
    pub fn unique_b(&self) -> usize { self.tt.len }
    pub fn legacy_table_max_entries(&self) -> usize { self.legacy.table_max_entries() }
    pub fn fallback_cache_len(&self) -> usize { self.fallback_cache.len() }
    /// Wall-clock deadline for bounded probes (formal
    /// benchmarks). Expiry sets the abort flag and unwinds;
    /// partial results are never stored in the TT or the
    /// fallback cache, so the outcome is unknown, never a
    /// disproof. Completed subtrees stored before expiry
    /// are exact bounds and stay sound. Clear with None
    /// before the next probe; that also resets the flag.
    pub fn set_deadline(&mut self, deadline: Option<std::time::Instant>) {
        self.deadline = deadline;
        self.aborted = false;
        self.legacy.deadline = deadline;
        self.legacy.aborted = false;
    }
    pub fn deadline_aborted(&self) -> bool { self.aborted }

    /// B: uwate king removed, no uwate pieces/hand (bare). need: king squares.
    pub fn w(&mut self, b: &Position, d: u32, need: u128) -> u128 {
        let ctx = Ctx { pos: *b, hash: position_hash(b), occ: occupied(b),
            sk: b.king_square(SHITATE).unwrap_or(usize::MAX), atk: 0, atk_valid: false };
        self.w_node(ctx, d, need)
    }
    fn w_node(&mut self, ctx: Ctx, d: u32, need: u128) -> u128 {
        if self.aborted { return 0; }
        if self.stats.calls & 4095 == 0
            && self.deadline.is_some_and(|t| std::time::Instant::now() >= t) {
            self.aborted = true;
            return 0;
        }
        let valid = ALL81 & !ctx.occ & if ctx.sk < 81 { !(ADJ[ctx.sk] | bit(ctx.sk)) } else { ALL81 };
        let need = need & valid;
        if need == 0 { return 0; }
        self.stats.calls += 1;
        self.stats.need_total += need.count_ones() as u64;
        // Time gate on top of call interval bounds loss in
        // one long probe; save ~11.5s/0.68GiB at VM size, so
        // interval trades I/O share vs loss (env-tunable).
        if self.checkpoint_interval > 0 && self.stats.calls - self.last_checkpoint_calls >= self.checkpoint_interval
            && self.last_checkpoint_time.elapsed().as_secs() >= self.checkpoint_secs {
            self.last_checkpoint_calls = self.stats.calls;
            self.last_checkpoint_time = std::time::Instant::now();
            eprintln!("kingset-progress calls={} fallbacks={} fallback_secs={:.1} legacy_probes={} legacy_probe_secs={:.1} legacy_nodes={} tt_main={} tt_d2={} evictions={}", self.stats.calls, self.stats.fallbacks, self.stats.fallback_secs, self.stats.legacy_probes, self.stats.legacy_probe_secs, self.legacy.nodes, self.tt.len, self.tt_d2.len, self.tt_evictions());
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
        if d == 2 {
            if let Some((p, dis)) = self.tt_d2.get(key, d as u8) { proven_c |= p; disproven_c |= dis; }
        } else if d >= 3 {
            if self.cross_depth_tt {
                // Monotonic reuse: proven within d'<=d is
                // proven within d; disproven within d'>=d is
                // disproven within d. Same key = same board
                // and turn, so parity is already pinned.
                // Both tiers are probed: a deep query reuses
                // shallow proofs and a shallow query reuses
                // deep disproofs.
                for table in [&self.tt, &self.tt_deep] {
                    for (ed, p, dis) in table.get_all(key) {
                        if ed == 0 { continue; }
                        if (ed as u32) <= d { proven_c |= p; }
                        if (ed as u32) >= d { disproven_c |= dis; }
                    }
                }
            } else if let Some((p, dis)) = self.tt_for(d).get(key, d as u8) {
                proven_c |= p; disproven_c |= dis;
            }
        }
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
        // Aborted subtree: result is partial, store nothing.
        if !self.aborted {
            if d == 2 { self.tt_d2.store(key, d as u8, result_c, remaining_c & !result_c); }
            else if d >= 3 { self.tt_for_mut(d).store(key, d as u8, result_c, remaining_c & !result_c); }
        }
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
        let atk_parent = if ctx.atk_valid { ctx.atk } else { attack_occ(&ctx.pos, ctx.occ) };
        let need = if self.safe_d1 {
            let safe = safe_d1_mask(&ctx.pos, ctx.occ, atk_parent, ctx.sk, need);
            self.stats.safe_d1_skips += (safe & need).count_ones() as u64;
            need & !safe
        } else { need };
        if need == 0 { return 0; }
        let moves = self.sorted_moves(&ctx, 1, need);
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
    fn w_shitate(&mut self, ctx: Ctx, d: u32, need: u128) -> u128 {
        let moves = self.sorted_moves(&ctx, d, need);
        let mut proven = 0u128;
        for mv in &moves {
            if proven & need == need || self.aborted { break; }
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
#[cfg(test)]
mod tests;
