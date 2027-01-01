//! Uwate node: escape-destination set cover, capture
//! fallbacks with hand-dominance pre-check.
use super::*;
use super::optimal::proven_or_loud;

impl KingSet {
    pub(super) fn w_uwate(&mut self, ctx: Ctx, d: u32, need: u128) -> u128 {
        let atk = if ctx.atk_valid { ctx.atk } else { attack_occ(&ctx.pos, ctx.occ) };
        let adj_sk = if ctx.sk < 81 { ADJ[ctx.sk] | bit(ctx.sk) } else { 0 };
        let dests = ALL81 & !ctx.occ & !atk & !adj_sk;
        let mut child = ctx; child.pos.turn = SHITATE;
        child.hash = hash_flip_turn(ctx.hash); child.atk = atk; child.atk_valid = true;
        // Escape destinations: a destination square that is
        // disproven at d-1 lets every adjacent need square
        // escape. Bulk mode asks for all destinations at
        // once; set-cover mode asks one destination at a
        // time (axis squares first) and stops as soon as
        // every need square has an escape, instead of
        // proving mate for destinations nobody needs.
        let mut candidate = need;
        // Singleton set-cover at d>=set_cover_min_d
        // (default 4). Raising the threshold to 6
        // (bulk at d=4) was measured worse at exact14:
        // calls 27.28M -> 28.96M and capture fallbacks
        // 2,558 -> 19,702, because bulk d=4 leaves
        // candidate squares to the legacy fallback.
        // The threshold stays env-tunable
        // (KINGSET_SET_COVER_MIN_D) for the d=17 shape,
        // where the balance may differ. TT entry
        // semantics are identical either way, so mixed
        // reuse is sound with no flag in the entry.
        if self.set_cover && d >= self.set_cover_min_d.max(4) {
            let mut proven_dests = 0u128;
            // TT prefilter on the child board (mirror-aware):
            // known disproven destinations clear their whole
            // neighbourhood with no recursion.
            if d - 1 >= 3 {
                let flipped = child.hash.mirror < child.hash.normal;
                let key = if flipped { child.hash.mirror } else { child.hash.normal };
                let mut entries = [(0u8, 0u128, 0u128); 8];
                if self.cross_depth_tt {
                    entries[..4].copy_from_slice(&self.tt.get_all(key));
                    entries[4..].copy_from_slice(&self.tt_deep.get_all(key));
                } else if let Some((p, dis)) = self.tt_for(d - 1).get(key, (d - 1) as u8) {
                    entries[0] = ((d - 1) as u8, p, dis);
                }
                for (ed, p, dis) in entries {
                    if ed == 0 { continue; }
                    let (p, dis) = if flipped {
                        (mirror_mask(p), mirror_mask(dis))
                    } else { (p, dis) };
                    if (ed as u32) <= d - 1 { proven_dests |= p & dests; }
                    if (ed as u32) >= d - 1 {
                        let mut y = dis & dests;
                        while y != 0 { let sq = y.trailing_zeros() as usize; y &= y - 1;
                            candidate &= !ADJ[sq]; }
                    }
                }
            }
            while candidate != 0 {
                // Greedy choice: axis (5a-5d) destinations
                // first (the 5a-5b-5c-5d shuttle merges
                // sibling subtrees), then most candidate
                // squares covered, then most escape liberty.
                let reach = dilate(candidate) & dests & !proven_dests;
                if reach == 0 { break; }
                let mut best = usize::MAX; let mut best_key = (0u8, 0u32, 0u32);
                let mut y = reach;
                while y != 0 { let sq = y.trailing_zeros() as usize; y &= y - 1;
                    // Axis shuttle squares only (5a-5d):
                    // the whole 5-file would also boost
                    // 5f/5g in front of the shitate pawns.
                    let axis = (sq % 9 == 4 && sq / 9 <= 3) as u8;
                    let key = (axis, (ADJ[sq] & candidate).count_ones(),
                        (ADJ[sq] & dests).count_ones());
                    if best == usize::MAX || key > best_key { best = sq; best_key = key; } }
                let r = self.w_node(child, d - 1, bit(best));
                if self.aborted { return need; }
                if r & bit(best) != 0 { proven_dests |= bit(best); }
                else { candidate &= !ADJ[best]; }
            }
        } else {
            // safe_d1 lifted to d=2: destinations that
            // cannot be mated in 1 are disproven escapes;
            // excluding them from child_need can skip the
            // d=1 call entirely instead of paying hash,
            // mirror and tt_d2 store for a foregone 0.
            let safe = if d == 2 && self.safe_d1 {
                let m = safe_d1_mask(&ctx.pos, ctx.occ, atk, ctx.sk, dests);
                self.stats.safe_d1_skips += (m & dilate(need) & dests).count_ones() as u64;
                m
            } else { 0 };
            let child_need = dilate(need) & dests & !safe;
            let child_proven = if child_need != 0 {
                self.w_node(child, d - 1, child_need)
            } else { 0 };
            if self.aborted { return need; }
            candidate = 0; let mut x = need;
            while x != 0 { let k = x.trailing_zeros() as usize; x &= x - 1;
                if ADJ[k] & dests & !child_proven == 0 { candidate |= bit(k); } }
        }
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
            // Hand dominance: mate within d-1 against a
            // defender holding hand H implies mate within
            // d-1 against the bare king (extra hand pieces
            // only add defender options; a drop cannot
            // answer an adjacent pawn check, so uchifuzume
            // legality is unchanged; stalemate only gets
            // harder). Contrapositive: if the bare board
            // (captured piece simply removed) is disproven
            // at d-1, the capture escape is proven and the
            // legacy fallback is skipped entirely.
            if cached.is_none() && self.hand_dominance && d >= 4 {
                self.stats.dominance_checks += 1;
                let mut b = ctx.pos; b.board[c] = 0; b.turn = SHITATE;
                b.hands[UWATE as usize] = [0; 7];
                let bctx = Ctx { pos: b, hash: position_hash(&b),
                    occ: ctx.occ & !bit(c), sk: ctx.sk, atk: 0, atk_valid: false };
                let bare = self.w_node(bctx, d - 1, bit(c));
                if self.aborted { return need; }
                if bare & bit(c) == 0 {
                    self.stats.dominance_skips += 1;
                    candidate &= !ADJ[c];
                    if candidate == 0 { break; }
                    continue;
                }
            }
            let proven = if let Some(v) = cached { v }
            else if d == 2 {
                self.stats.fallbacks += 1;
                let ft = std::time::Instant::now();
                let v = self.fallback_mate1(ctx, c, kind);
                self.stats.fallback_secs += ft.elapsed().as_secs_f64();
                let v = match v { Some(v) => v, None => {
                    self.legacy.deadline = self.deadline;
                    self.legacy.aborted = false;
                    let outcome = self.legacy.prove_within_loaded(&pos, 1);
                    if self.legacy.aborted { self.aborted = true; return need; }
                    proven_or_loud(outcome)
                } };
                self.fallback_record(cache_key, bound, v); v
            } else {
                self.stats.fallbacks += 1;
                // Deep fallbacks dominate wall time and are
                // invisible to kingset-progress; log both ends
                // so a stall inside one is attributable.
                if bound >= 7 { eprintln!("fallback-start bound={bound} fallbacks={} calls={} sfen={}", self.stats.fallbacks, self.stats.calls, pos.to_sfen()); }
                let ft = std::time::Instant::now(); let ln = self.legacy.nodes;
                self.legacy.deadline = self.deadline;
                self.legacy.aborted = false;
                let outcome = self.legacy.prove_within_loaded(&pos, d - 1);
                self.stats.fallback_secs += ft.elapsed().as_secs_f64();
                if self.legacy.aborted { self.aborted = true; return need; }
                let v = proven_or_loud(outcome);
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
}
