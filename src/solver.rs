use crate::*;
pub struct MateSolver {
    pub nodes: u64,
    // Candidate limit for sente moves (0 = all). A proof under a
    // limit is a valid mate strategy (upper bound); a failure
    // proves nothing. Never mix with exact disproofs.
    pub candidate_limit: usize,
    // Node cap for bounded experiments (0 = none). Aborted
    // searches store no bounds and prove nothing either way.
    pub node_limit: u64,
    pub aborted: bool,
    // Proven depth (mate within) and disproven depth (no mate
    // within), kept as separate bounds per position.
    // Keyed by mirror-canonical 128-bit Zobrist hash.
    pub(crate) table: BoundTable,
    // Repetition prunes in the current search; a disproof that
    // used one is path-dependent and must not enter the table.
    pub(crate) rep_prunes: u64,
    // Reusable move buffers per recursion depth (two per level:
    // legal moves and pseudo-legal scratch), plus scored moves.
    pub(crate) move_pool: Vec<Vec<Move>>,
    pub(crate) scored_pool: Vec<Vec<(i32, Move)>>,
    // Checkpoint file for the transposition table bounds.
    // Long searches save periodically and resume from the
    // saved bounds; bounds are exact, so resume is sound.
    pub checkpoint_path: Option<std::path::PathBuf>,
    // Nodes between checkpoint saves (0 = only on demand).
    pub checkpoint_interval: u64,
    // Brinkmate-style attacker restriction for strategy
    // search: checks, attacks on the king neighbourhood,
    // major promotion/approach, captures near the king.
    // A proof under restriction is a complete upper bound.
    pub restrict_attacker: bool,
    // No-capture strategy class: sente moves after which the
    // defender has no legal capture are the only sente moves.
    // Hard filter before candidate extraction (see ordering).
    pub no_defender_capture: bool,
    // Table capacity bound in entries (rounded down to
    // whole buckets); set before searching.
    pub table_capacity: usize,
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
            move_pool: Vec::new(),
            scored_pool: Vec::new(),
            checkpoint_path: None,
            checkpoint_interval: 0,
            restrict_attacker: false,
            no_defender_capture: false,
            table_capacity: DEFAULT_TABLE_CAPACITY,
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
    ) -> bool {
        if self.aborted || (self.node_limit > 0 && self.nodes >= self.node_limit) {
            self.aborted = true;
            return false;
        }
        self.nodes += 1;
        if self.checkpoint_interval > 0
            && self.nodes - self.last_checkpoint_nodes >= self.checkpoint_interval
        {
            self.last_checkpoint_nodes = self.nodes;
            let _ = self.save_checkpoint();
        }
        // Depth exhausted is exact without the table: sente to
        // move is unconditionally no mate, and gote to move is
        // mate iff it has no legal move. A disproven-0 bound
        // could only serve depth-0 queries, which this answers
        // directly, so only a proven-0 (mate already) is stored
        // for deeper queries of the same position. Neither
        // result is path-dependent, so repetition state is not
        // touched and ancestors stay clean.
        if depth == 0 {
            if pos.turn == SENTE {
                return false;
            }
            // A king escape settles existence without full
            // move generation; only a king with no escape
            // needs the full list (other pieces, drops, mate).
            if kings[GOTE as usize].is_some_and(|k| has_king_escape(pos, k)) {
                return false;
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
            return result;
        }
        let key = canonical_key(hash);
        // A repeated position can be cut from any mating line, so
        // it cannot help mate within the remaining depth.
        if path.contains(&key) {
            self.rep_prunes += 1;
            return false;
        }
        if let Some((proven, disproven, limited)) = self.table.get(key) {
            if proven.is_some_and(|d| d <= depth) {
                return true;
            }
            if disproven.is_some_and(|d| d >= depth) {
                return false;
            }
            // Class-relative bound: usable when the stored
            // class is a subset of the current filters (its
            // move set was a superset of the current one).
            // Exact search (class 0) can never use one.
            if let Some((d, class)) = limited
                && d >= depth
                && class & !self.strategy_class() == 0
            {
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
        legal_moves_into(pos, &mut moves, &mut scratch, kings);
        if moves.is_empty() {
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
        self.order_children(pos, hash, kings, depth, path, &moves, &mut children);
        let mut result = pos.turn == GOTE;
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
            let child = self.mate_within(&next, child_hash, next_kings, depth - 1, path);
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
}

// Outcome of a bounded mate search. Only an unrestricted,
// unaborted failure is a disproof; a candidate-limited or
// attacker-restricted failure, and any aborted search, is
// unknown. A restricted success is still a complete strategy
// proof (upper bound), because the defender kept every move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOutcome {
    Proven,
    Disproven,
    Unknown,
}
impl SearchOutcome {
    pub fn is_proven(self) -> bool {
        self == SearchOutcome::Proven
    }
}
impl std::fmt::Display for SearchOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SearchOutcome::Proven => "proven",
            SearchOutcome::Disproven => "disproven",
            SearchOutcome::Unknown => "unknown",
        })
    }
}

impl MateSolver {
    // Attacker moves truncated or restricted: success proves,
    // failure proves nothing.
    pub fn is_limited(&self) -> bool {
        self.candidate_limit > 0 || self.restrict_attacker || self.no_defender_capture
    }

    // Strategy-class bitmask: 1 = attacker restriction,
    // 2 = no defender capture. Class filters are
    // position-local, so a failure inside a class is a
    // path-independent bound for that class and every
    // subclass (more filters). Candidate truncation is not
    // a class: its set depends on path and ordering.
    pub fn strategy_class(&self) -> u8 {
        (self.restrict_attacker as u8) | ((self.no_defender_capture as u8) << 1)
    }

    // Apply the configured entry capacity to the table.
    pub(crate) fn sync_table_capacity(&mut self) {
        self.table.set_capacity(self.table_capacity);
    }

    // Record a bound; disproofs using repetition pruning are
    // path-dependent and are not stored. Failures under a
    // candidate limit or attacker restriction are unknown, not
    // disproofs, and must never enter the table or a checkpoint:
    // they would poison later exact searches reusing the table.
    pub(crate) fn store(&mut self, key: (u64, u64), depth: u32, result: bool, clean: bool) {
        if self.aborted || (!result && !clean) {
            return;
        }
        if result {
            self.table.store_bound(key, depth, true, 0);
        } else if !self.is_limited() {
            self.table.store_bound(key, depth, false, 0);
        } else if self.candidate_limit == 0 && self.strategy_class() != 0 {
            // Class-relative failure bound: memoisation inside
            // the class without ever claiming a disproof.
            // Without it a limited search stores nothing and
            // re-searches every transposition from scratch.
            self.table
                .store_bound(key, depth, false, self.strategy_class());
        }
        // Candidate-limited failure stores nothing at all.
    }
}
