use crate::*;
pub struct MateSolver {
    pub nodes: u64,
    // Candidate limit for sente moves (0 = all): proof under
    // it is an upper bound, failure proves nothing.
    pub candidate_limit: usize,
    // Node cap for bounded experiments (0 = none). Aborted
    // searches store no bounds and prove nothing either way.
    pub node_limit: u64,
    pub aborted: bool,
    // Proven/disproven/limited bounds per position, keyed by
    // mirror-canonical 128-bit Zobrist hash.
    pub(crate) table: BoundTable,
    // Repetition prunes in the current search; a disproof that
    // used one is path-dependent and must not enter the table.
    pub rep_prunes: u64,
    // Measurement: disproof stores dropped as path-dirty at
    // depth >= 4, and nodes with a non-empty gote hand.
    pub dirty_dropped_ge4: u64,
    pub gote_hand_nodes: u64,
    // Reusable move buffers per recursion depth (two per level:
    // legal moves and pseudo-legal scratch), plus scored moves.
    pub(crate) move_pool: Vec<Vec<Move>>,
    pub(crate) scored_pool: Vec<Vec<(i32, Move)>>,
    // Checkpoint file for table bounds: long searches save
    // periodically and resume; bounds are exact/class-relative.
    pub checkpoint_path: Option<std::path::PathBuf>,
    // Nodes between checkpoint saves (0 = only on demand).
    pub checkpoint_interval: u64,
    // Brinkmate attacker restriction (checks, king-neighbourhood
    // attacks, major promotion/approach, near-king captures).
    pub restrict_attacker: bool,
    // No-capture class: only sente moves leaving the defender
    // no legal capture; hard filter before candidate extraction.
    pub no_defender_capture: bool,
    // Table capacity in entries (whole buckets); set first.
    pub table_capacity: usize,
    // Guide sequence, one move per sente ply from the root,
    // ordered first at its ply. Ordering only, never a
    // restriction: exact outcomes stay exact, and a known
    // near-optimal line backtracks only where it fails.
    pub guide_moves: Vec<Move>,
    pub(crate) last_checkpoint_nodes: u64,
}

impl MateSolver {
    pub fn new() -> MateSolver {
        MateSolver {
            nodes: 0,
            candidate_limit: 0,
            node_limit: 0,
            aborted: false,
            table: BoundTable::new(),
            rep_prunes: 0,
            dirty_dropped_ge4: 0,
            gote_hand_nodes: 0,
            move_pool: Vec::new(),
            scored_pool: Vec::new(),
            checkpoint_path: None,
            checkpoint_interval: 0,
            restrict_attacker: false,
            no_defender_capture: false,
            table_capacity: DEFAULT_TABLE_CAPACITY,
            guide_moves: Vec::new(),
            last_checkpoint_nodes: 0,
        }
    }

    // Transposition table size, for memory accounting.
    pub fn table_len(&self) -> usize {
        self.table.len()
    }

    // Mate within `depth` plies, fresh path.
    pub(crate) fn mate_within_root(&mut self, pos: &Position, depth: u32) -> bool {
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

    // Mate within `depth` plies from this position? All legal
    // moves are searched: this is not tsume-shogi, and the
    // shortest forced mate may start with non-checking
    // preparatory moves.
    pub(crate) fn mate_within(
        &mut self,
        pos: &Position,
        hash: PosHash,
        kings: [Option<usize>; 2],
        depth: u32,
        path: &mut Vec<(u64, u64)>,
    ) -> (bool, usize) {
        // Second component: shallowest path index whose
        // repetition prune taints the result (MAX = clean).
        // Level k may store iff dirty >= k (GHI).
        if self.aborted || (self.node_limit > 0 && self.nodes >= self.node_limit) {
            self.aborted = true;
            return (false, usize::MAX);
        }
        self.nodes += 1;
        if depth >= 1 && pos.hands[GOTE as usize].iter().any(|&n| n > 0) {
            self.gote_hand_nodes += 1;
        }
        if self.checkpoint_interval > 0
            && self.nodes - self.last_checkpoint_nodes >= self.checkpoint_interval
        {
            self.last_checkpoint_nodes = self.nodes;
            let _ = self.save_checkpoint();
        }
        // Depth exhausted is exact without the table: sente to
        // move is no mate, gote to move is mate iff no legal
        // move. Only proven-0 is stored (disproven-0 could serve
        // only depth-0 queries, answered here). Neither result
        // is path-dependent; ancestors stay clean.
        if depth == 0 {
            if pos.turn == SENTE {
                return (false, usize::MAX);
            }
            // A king escape settles existence without full
            // move generation; only a king with no escape
            // needs the full list (other pieces, drops, mate).
            if kings[GOTE as usize].is_some_and(|k| has_king_escape(pos, k)) {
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
                // Rare: compute the key here so parents at
                // depth 1 can skip hash_after for every child.
                self.store(canonical_key(position_hash(pos)), 0, true, true);
            }
            return (result, usize::MAX);
        }
        let key = canonical_key(hash);
        // Table first: stored bounds are path-independent
        // and answer cleanly even on the current path.
        if let Some((proven, disproven, limited)) = self.table.get(key) {
            if proven.is_some_and(|d| d <= depth) {
                return (true, usize::MAX);
            }
            if disproven.is_some_and(|d| d >= depth) {
                return (false, usize::MAX);
            }
            // Class-relative bound: usable only as
            // class_usable allows (filter bounds inside
            // containing filters, candidate bounds only in
            // the identical class). Exact search (class 0)
            // can never use one.
            if let Some((d, class)) = limited
                && d >= depth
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
            // No legal move loses: mate iff gote to move.
            let result = moves.is_empty() && pos.turn == GOTE;
            self.move_pool[2 * level] = moves;
            self.move_pool[2 * level + 1] = scratch;
            self.scored_pool[level] = children;
            self.store(key, depth, result, true);
            return (result, usize::MAX);
        }
        path.push(key);
        self.order_children(pos, hash, kings, depth, path, &moves, &mut children);
        let mut result = pos.turn == GOTE;
        let mut dirty = usize::MAX;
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
            let (child, child_dirty) =
                self.mate_within(&next, child_hash, next_kings, depth - 1, path);
            if pos.turn == SENTE && child {
                result = true;
                dirty = child_dirty;
                break;
            }
            if pos.turn == GOTE && !child {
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
        self.store(key, depth, result, dirty >= level);
        (result, dirty)
    }
}

impl MateSolver {
    // Attacker moves truncated or restricted: success proves,
    // failure proves nothing.
    pub fn is_limited(&self) -> bool {
        self.candidate_limit > 0 || self.restrict_attacker || self.no_defender_capture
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

    // Record a bound; failures using repetition pruning are
    // path-dependent and are not stored. Failures under a
    // candidate limit or attacker restriction are unknown, not
    // disproofs: they enter the table only as class-relative
    // bounds, which exact search never reads.
    pub(crate) fn store(&mut self, key: (u64, u64), depth: u32, result: bool, clean: bool) {
        if !result && !clean && depth >= 4 {
            self.dirty_dropped_ge4 += 1;
        }
        if self.aborted || (!result && !clean) {
            return;
        }
        if result {
            self.table.store_bound(key, depth, true, 0);
        } else if !self.is_limited() {
            self.table.store_bound(key, depth, false, 0);
        } else if self.strategy_class() != 0 && self.candidate_limit <= 0x3fff {
            // Class-relative failure bound: memoisation inside
            // the class without ever claiming a disproof.
            // Without it a limited search stores nothing and
            // re-searches every transposition from scratch.
            self.table
                .store_bound(key, depth, false, self.strategy_class());
        }
    }
}
