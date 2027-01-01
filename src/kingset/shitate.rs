//! Shitate node: move generation, ordering, bulk
//! mate-in-1, and the AND/OR recursion over need squares.
use super::*;
use super::config::Ctx;

impl KingSet {
    pub(super) fn legal_k(&self, ctx: &Ctx, mv: Move, need: u128) -> u128 {
        let sk_child = if mv.kind() == KING { mv.to() } else { ctx.sk };
        let mut legal = need & !bit(mv.to());
        if sk_child < 81 { legal &= !(ADJ[sk_child] | bit(sk_child)); }
        if let Some(from) = mv.from() { legal &= !BETWEEN[from][mv.to()]; }
        legal
    }
    pub(super) fn sorted_moves(&mut self, ctx: &Ctx, d: u32, need: u128) -> Vec<Move> {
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
    pub(super) fn w_shitate1(&mut self, ctx: Ctx, need: u128) -> u128 {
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
    pub(super) fn w_shitate(&mut self, ctx: Ctx, d: u32, need: u128) -> u128 {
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
