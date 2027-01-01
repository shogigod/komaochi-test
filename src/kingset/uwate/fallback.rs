//! Capture fallback mate-in-1: bulk d=1 plus drop
//! defence, delegating uchifuzume-ambiguous cases.
use super::super::config::Ctx;
use super::super::tables::{
    ADJ, ALIGNED, ALL81, BETWEEN, DIRS, GEO, RAY, STEP, attack_occ, attack_occ_t, bit,
    shitate_moves, w0_mask,
};
use super::super::KingSet;
use crate::{KING, PAWN, SHITATE, apply, cell_kind, cell_owner, cell_promoted};

impl KingSet {
    /// Exact mate-in-1 after uwate captures on c (hand = {kind}):
    /// bulk d1 plus drop defence. None = delegate to legacy
    /// (possible uchifuzume drop defence).
    pub(super) fn fallback_mate1(&mut self, ctx: Ctx, c: usize, kind: u8) -> Option<bool> {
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
