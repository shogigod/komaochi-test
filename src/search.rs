//! Bounded AND-OR exact mate search recursion.

use crate::{
    KING, MateSolver, Move, PosHash, Position, SHITATE, UWATE, apply, canonical_key, class_usable,
    decode_best, has_king_escape, hash_after, legal_moves_into, mate_in_1, position_hash,
};

impl MateSolver {
    // Record a settling move for the history heuristic
    // (ordering only; recorded even at weight 0 so a
    // weight change mid-search sees warm counts, at the
    // cost of one saturating add per settled node).
    pub(crate) fn note_history(&mut self, mv: Move, depth: u32, turn: u8) {
        let k = &mut self.killers[(depth as usize).min(63)];
        if k[0] != Some(mv) { k[1] = k[0]; k[0] = Some(mv); }
        let side = if turn == SHITATE { 1 } else { 2 };
        if self.history_sides & side == 0 {
            return;
        }
        if let Some(&prev) = self.prev_moves.last() {
            let cell = &mut self.counter_history[crate::ordering::counter_index(prev, mv)];
            *cell = cell.saturating_add(depth.saturating_pow(self.history_power));
        }
        let slot = crate::ordering::history_slot(mv, self.history_kind);
        let cell = &mut self.move_history[slot][mv.from().unwrap_or(81)][mv.to()];
        *cell = cell.saturating_add(depth.saturating_pow(self.history_power));
    }
    // Mate within `depth` plies, fresh path.
    pub(crate) fn mate_within_root(&mut self, pos: &Position, depth: u32) -> bool {
        self.root_turn = pos.turn;
        let mut path = Vec::new();
        self.mate_within(
            pos,
            position_hash(pos),
            pos.king_squares(),
            depth,
            &mut path,
        )
        .0
    }
    // Mate within `depth` plies? All legal moves searched:
    pub(crate) fn mate_within(
        &mut self,
        pos: &Position,
        hash: PosHash,
        kings: [Option<usize>; 2],
        depth: u32,
        path: &mut Vec<(u64, u64)>,
    ) -> (bool, usize) {
        // Second component: shallowest tainting path index;
        // level k may store iff dirty >= k (GHI).
        if self.aborted
            || self.stop_requested()
            || (self.node_limit > 0 && self.nodes >= self.node_limit)
            || (self.nodes & 4095 == 0
                && self.deadline.is_some_and(|t| std::time::Instant::now() >= t))
        {
            self.aborted = true;
            return (false, usize::MAX);
        }
        self.nodes += 1;
        if depth >= 1 && pos.hands[UWATE as usize].iter().any(|&n| n > 0) {
            self.uwate_hand_nodes += 1;
        }
        if self.hand_stats && depth >= 1 {
            self.note_hand_variant(pos);
        }
        if self.checkpoint_interval > 0
            && self.nodes - self.last_checkpoint_nodes >= self.checkpoint_interval
            && self.last_checkpoint_time.elapsed().as_secs() >= self.checkpoint_min_secs
        {
            self.last_checkpoint_nodes = self.nodes;
            self.last_checkpoint_time = std::time::Instant::now();
            let _ = self.save_checkpoint();
        }
        // Depth exhausted: mate iff uwate to move, no legal move.
        if depth == 0 {
            if pos.turn == SHITATE {
                return (false, usize::MAX);
            }
            // King escape settles it; else full move list decides.
            if kings[UWATE as usize].is_some_and(|k| has_king_escape(pos, k)) {
                return (false, usize::MAX);
            }
            let level = path.len();
            while self.move_pool.len() < 2 * level + 2 {
                self.move_pool.push(Vec::new());
            }
            let mut moves = std::mem::take(&mut self.move_pool[2 * level]);
            let mut scratch = std::mem::take(&mut self.move_pool[2 * level + 1]);
            legal_moves_into(pos, &mut moves, &mut scratch, kings);
            let result = moves.is_empty();
            self.move_pool[2 * level] = moves;
            self.move_pool[2 * level + 1] = scratch;
            if result {
                // Rare: key computed here, not by depth-1 parents.
                self.store(canonical_key(position_hash(pos)), 0, true, true);
            }
            return (result, usize::MAX);
        }
        let key = canonical_key(hash);
        let mirrored = hash.mirror < hash.normal;
        let mut best_code = 0u16;
        if let Some((proven, disproven, limited, best)) = self.table.get(key) {
            best_code = best;
            if proven.is_some_and(|d| d <= depth) {
                return (true, usize::MAX);
            }
            if disproven.is_some_and(|d| d >= depth) {
                return (false, usize::MAX);
            }
            // Class bound: class_usable only; exact/guide-admit never.
            if let Some((d, class)) = limited
                && d >= depth
                && !self.guide_admit
                && !self.guide_only
                && class_usable(class, self.strategy_class())
            {
                return (false, usize::MAX);
            }
        }
        if let Some(index) = path.iter().position(|&k| k == key) {
            self.rep_prunes += 1;
            return (false, index);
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
        legal_moves_into(pos, &mut moves, &mut scratch, kings);
        if moves.is_empty() {
            // No legal move loses: mate iff uwate to move.
            let result = moves.is_empty() && pos.turn == UWATE;
            self.move_pool[2 * level] = moves;
            self.move_pool[2 * level + 1] = scratch;
            self.scored_pool[level] = children;
            self.store(key, depth, result, true);
            return (result, usize::MAX);
        }
        if depth == 1 && pos.turn == SHITATE && !self.is_limited() && self.mate1_analytic {
            // Analytic mate-in-1 on the raw list; children unfilled.
            let result = kings[UWATE as usize]
                .is_some_and(|k| mate_in_1(pos, k, &moves, &mut self.mate1_stats));
            self.move_pool[2 * level] = moves;
            self.move_pool[2 * level + 1] = scratch;
            self.scored_pool[level] = children;
            self.store(key, depth, result, true);
            return (result, usize::MAX);
        }
        path.push(key);
        self.order_children(
            pos,
            hash,
            kings,
            depth,
            path,
            &moves,
            &mut children,
            if self.use_best {
                decode_best(best_code, mirrored)
            } else {
                None
            },
        );
        let mut result = pos.turn == UWATE;
        let mut dirty = usize::MAX;
        let mut best_mv: Option<Move> = None;
        for &(_, mv) in children.iter() {
            if self.aborted {
                break;
            }
            let next = apply(pos, mv);
            let mut next_kings = kings;
            if mv.kind() == KING {
                next_kings[pos.turn as usize] = Some(mv.to());
            }
            let child_hash = if depth == 1 {
                hash
            } else {
                hash_after(pos, mv, hash)
            };
            self.prev_moves.push(mv);
            let (child, child_dirty) =
                self.mate_within(&next, child_hash, next_kings, depth - 1, path);
            self.prev_moves.pop();
            if pos.turn == SHITATE && child {
                result = true;
                dirty = child_dirty;
                best_mv = Some(mv);
                self.note_history(mv, depth, pos.turn);
                break;
            }
            if pos.turn == UWATE && !child {
                best_mv = Some(mv);
                self.note_history(mv, depth, pos.turn);
                // One escape settles it: only that child's
                // dirtiness can taint this bound.
                result = false;
                dirty = child_dirty;
                break;
            }
            dirty = dirty.min(child_dirty);
        }
        path.pop();
        self.move_pool[2 * level] = moves;
        self.move_pool[2 * level + 1] = scratch;
        self.scored_pool[level] = children;
        self.store_best(key, depth, result, dirty >= level, best_mv, mirrored);
        (result, dirty)
    }
}
