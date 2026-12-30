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
        if let Some((proven, disproven)) = self.table.get(key) {
            if proven.is_some_and(|d| d <= depth) {
                return true;
            }
            if disproven.is_some_and(|d| d >= depth) {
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
        // Children with ordering scores, best first for the mover.
        let king = kings[GOTE as usize];
        // King and sente coordinates once per node; scoring
        // loops over moves and sente pieces would otherwise
        // repeat the same table lookups.
        let king_coords = king.map(|k| (file_of(k), rank_of(k)));
        let mut sente_squares = [(0usize, 0i32, 0i32); 81];
        let mut n_sente = 0;
        if pos.turn == GOTE {
            for (sq_idx, &c) in pos.board.iter().enumerate() {
                if c != 0 && cell_owner(c) == SENTE {
                    sente_squares[n_sente] = (sq_idx, file_of(sq_idx), rank_of(sq_idx));
                    n_sente += 1;
                }
            }
        }
        children.clear();
        if depth == 1 && pos.turn == SENTE && self.candidate_limit == 0 && !self.restrict_attacker {
            // Depth-1 children are leaves: order cannot change
            // the result or the node count, so skip scoring.
            children.extend(moves.iter().map(|&mv| (0, mv)));
        } else if pos.turn == SENTE && self.candidate_limit > 0 {
            // Candidate ranking in two stages. Stage one is the
            // cheap attacker score (check, capture, promotion,
            // king distance); only its leading pool earns the
            // two-ply greedy confinement score, the rollout
            // policy that finds 18-ply mate lines: the worst
            // king reply dominates. Scoring every legal move
            // two plies deep cost ~70us per node and starved
            // the proof search of nodes.
            for &mv in &moves {
                let next = apply(pos, mv);
                children.push((attacker_score(pos, mv, &next, king), mv));
            }
            children.sort_unstable_by_key(|c| -c.0);
            children.truncate((self.candidate_limit * 3).max(24));
            for entry in children.iter_mut() {
                let mv = entry.1;
                let next = apply(pos, mv);
                let replies = legal_moves(&next);
                let greedy = if replies.is_empty() {
                    1_000_000
                } else {
                    let worst = replies
                        .iter()
                        .map(|&reply| evaluate(&apply(&next, reply)))
                        .min()
                        .unwrap_or(0);
                    worst + evaluate(&next) / 2 + entry.0 / 10
                };
                entry.0 = if path.contains(&canonical_key(hash_after(pos, mv, hash))) {
                    greedy - 400
                } else {
                    greedy
                };
            }
            children.sort_unstable_by_key(|c| -c.0);
            children.truncate(self.candidate_limit);
        } else {
            for &mv in &moves {
                let score = if pos.turn == SENTE {
                    // Exact disproof explores every attacker move,
                    // so ordering only needs to be cheap: capture,
                    // promotion, drop, and king distance. The full
                    // attacker score cost more than it saved.
                    let mut score = 0;
                    if pos.board[mv.to()] != 0 {
                        score += 200;
                    }
                    if mv.promote() {
                        score += 150;
                    }
                    if mv.from().is_none() {
                        score += 80;
                    }
                    if let Some((kf, kr)) = king_coords {
                        let dist = (file_of(mv.to()) - kf).abs() + (rank_of(mv.to()) - kr).abs();
                        score += (12 - dist) * 8;
                    }
                    score
                } else {
                    defender_score(pos, mv, &sente_squares[..n_sente], king)
                };
                children.push((score, mv));
            }
            if pos.turn == SENTE && self.restrict_attacker {
                children.retain(|&(_, mv)| attacker_relevant(pos, mv, king));
            }
            children.sort_unstable_by_key(|c| -c.0);
        }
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
