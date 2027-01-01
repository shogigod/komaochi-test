//! Bound storage policy for solver results.

use crate::{MateSolver, Move, encode_best};

impl MateSolver {
    // Attacker moves truncated or restricted: success proves,
    // failure proves nothing.
    pub fn is_limited(&self) -> bool {
        self.candidate_limit > 0
            || self.restrict_attacker
            || self.no_defender_capture
            || self.guide_only
    }
    // Strategy class: bit 0 = attacker restriction, bit 1 =
    // no defender capture, bits 2+ = candidate limit. Every
    // class is position-local: the filters test the move
    // alone, and the candidate set is a deterministic
    // function of the position (mirror-canonical selection
    // with a total-order tie-break, no path input; see
    // ordering). A failure inside a class is therefore a
    // path-independent bound for that class, stored and
    // reused under class_usable. Candidate limits above
    // 16383 do not fit the encoding: they encode as the
    // filter bits alone, so no stored candidate bound can
    // match them (a top-16383 failure says nothing about a
    // wider set), while filter bounds still apply. store()
    // must then refuse to write under that encoding.
    pub fn strategy_class(&self) -> u16 {
        let cand = if self.candidate_limit <= 0x3fff {
            self.candidate_limit
        } else {
            0
        };
        (self.restrict_attacker as u16)
            | ((self.no_defender_capture as u16) << 1)
            | ((cand as u16) << 2)
    }
    // Apply the configured entry capacity to the table.
    pub(crate) fn sync_table_capacity(&mut self) {
        self.table.set_capacity(self.table_capacity);
    }
    pub(crate) fn table_max_entries(&self) -> usize {
        self.table.max_entries()
    }
    // Record a bound; failures using repetition pruning are
    // path-dependent and are not stored. Failures under a
    // candidate limit or attacker restriction are unknown, not
    // disproofs: they enter the table only as class-relative
    // bounds, which exact search never reads.
    pub(crate) fn store(&mut self, key: (u64, u64), depth: u32, result: bool, clean: bool) {
        self.store_best(key, depth, result, clean, None, false);
    }
    pub(crate) fn store_best(
        &mut self,
        key: (u64, u64),
        depth: u32,
        result: bool,
        clean: bool,
        best: Option<Move>,
        mirrored: bool,
    ) {
        let best = best.map_or(0, |mv| encode_best(mv, mirrored));
        if depth <= 1 && !self.store_depth1 {
            return;
        }
        if !result && !clean && depth >= 4 {
            self.dirty_dropped_ge4 += 1;
        }
        if self.aborted || (!result && !clean) {
            return;
        }
        if result {
            self.table.store_bound(key, depth, true, 0, best);
        } else if !self.is_limited() {
            self.table.store_bound(key, depth, false, 0, best);
        } else if self.strategy_class() != 0
            && self.candidate_limit <= 0x3fff
            && !self.guide_admit
            && !self.guide_only
        {
            // Class-relative failure bound: memoisation inside
            // the class without ever claiming a disproof.
            // Without it a limited search stores nothing and
            // re-searches every transposition from scratch.
            self.table
                .store_bound(key, depth, false, self.strategy_class(), best);
        }
    }
}
