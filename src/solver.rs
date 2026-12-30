//! Bounded AND-OR exact mate search.

use crate::{
    BoundTable, DEFAULT_TABLE_CAPACITY, KING, Move, PosHash, Position, SHITATE, UWATE, apply,
    canonical_key, class_usable, decode_best, has_king_escape, hash_after, legal_moves_into,
    mate_in_1, position_hash,
};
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

pub struct MateSolver {
    pub nodes: u64,
    // Candidate limit (0 = all): failure proves nothing.
    pub candidate_limit: usize,
    // Node cap (0 = none); aborted searches prove nothing.
    pub node_limit: u64,
    pub aborted: bool,
    pub(crate) table: BoundTable,
    pub rep_prunes: u64,
    pub dirty_dropped_ge4: u64,
    pub uwate_hand_nodes: u64,
    // Same-board/different-hands frequency measurement (opt-in;
    // a Pareto dominance table is considered only if frequent).
    pub hand_stats: bool,
    pub hand_variant_nodes: u64,
    pub(crate) board_hands_seen: std::collections::HashMap<(u64, u64), u128>,
    // Reusable move buffers per recursion depth, plus scored moves.
    pub(crate) move_pool: Vec<Vec<Move>>,
    pub(crate) scored_pool: Vec<Vec<(i32, Move)>>,
    // Checkpoint file: long searches save periodically, resume.
    pub checkpoint_path: Option<std::path::PathBuf>,
    pub checkpoint_interval: u64,
    pub restrict_attacker: bool,
    // No-capture class filter (see ordering).
    pub no_defender_capture: bool,
    pub table_capacity: usize,
    // Guide ordered first per shitate ply (root_turn aligns it);
    // ordering only, never a restriction.
    pub guide_moves: Vec<Move>,
    pub(crate) root_turn: u8,
    // Defender axis shuttle: 0 off, 1/2 single, 3 multi-anchor.
    pub axis_mode: u8,
    pub mate1_analytic: bool,
    pub use_best: bool,
    pub store_depth1: bool,
    pub mate1_stats: (u64, u64),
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
            uwate_hand_nodes: 0,
            hand_stats: false,
            hand_variant_nodes: 0,
            board_hands_seen: std::collections::HashMap::new(),
            move_pool: Vec::new(),
            scored_pool: Vec::new(),
            checkpoint_path: None,
            checkpoint_interval: 0,
            restrict_attacker: false,
            no_defender_capture: false,
            table_capacity: DEFAULT_TABLE_CAPACITY,
            guide_moves: Vec::new(),
            root_turn: UWATE,
            axis_mode: 3,
            mate1_analytic: true,
            use_best: true,
            store_depth1: true,
            mate1_stats: (0, 0),
            last_checkpoint_nodes: 0,
        }
    }
    // Transposition table size, for memory accounting.
    pub fn table_len(&self) -> usize {
        self.table.len()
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
    // not tsume-shogi; mate may start non-checking.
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
        if depth >= 1 && pos.hands[UWATE as usize].iter().any(|&n| n > 0) {
            self.uwate_hand_nodes += 1;
        }
        if self.hand_stats && depth >= 1 {
            let mut code: u128 = 0;
            for (i, hand) in pos.hands.iter().enumerate() {
                for (j, &n) in hand.iter().enumerate() {
                    code |= (n as u128) << (5 * (i * 7 + j));
                }
            }
            match self.board_hands_seen.get(&crate::board_hash(pos)) {
                Some(&seen) if seen != code => self.hand_variant_nodes += 1,
                Some(_) => {}
                None => {
                    self.board_hands_seen.insert(crate::board_hash(pos), code);
                }
            }
        }
        if self.checkpoint_interval > 0
            && self.nodes - self.last_checkpoint_nodes >= self.checkpoint_interval
        {
            self.last_checkpoint_nodes = self.nodes;
            let _ = self.save_checkpoint();
        }
        // Depth exhausted is exact without the table: shitate to
        // move is no mate, uwate to move is mate iff no legal
        // move. Only proven-0 is stored (disproven-0 could serve
        // only depth-0 queries, answered here). Neither result
        // is path-dependent; ancestors stay clean.
        if depth == 0 {
            if pos.turn == SHITATE {
                return (false, usize::MAX);
            }
            // A king escape settles existence without full
            // move generation; only a king with no escape
            // needs the full list (other pieces, drops, mate).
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
                // Rare: compute the key here so parents at
                // depth 1 can skip hash_after for every child.
                self.store(canonical_key(position_hash(pos)), 0, true, true);
            }
            return (result, usize::MAX);
        }
        let key = canonical_key(hash);
        // Table first: stored bounds are path-independent
        // and answer cleanly even on the current path.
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
            // Class-relative bound: usable only as class_usable
            // allows; exact search (class 0) can never use one.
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
            // No legal move loses: mate iff uwate to move.
            let result = moves.is_empty() && pos.turn == UWATE;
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
        if depth == 1 && pos.turn == SHITATE && !self.is_limited() && self.mate1_analytic {
            // Analytic mate-in-1: no depth-0 child nodes.
            let result = kings[UWATE as usize]
                .is_some_and(|k| mate_in_1(pos, k, &moves, &mut self.mate1_stats));
            path.pop();
            self.move_pool[2 * level] = moves;
            self.move_pool[2 * level + 1] = scratch;
            self.scored_pool[level] = children;
            self.store(key, depth, result, true);
            return (result, usize::MAX);
        }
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
            let (child, child_dirty) =
                self.mate_within(&next, child_hash, next_kings, depth - 1, path);
            if pos.turn == SHITATE && child {
                result = true;
                dirty = child_dirty;
                best_mv = Some(mv);
                break;
            }
            if pos.turn == UWATE && !child {
                best_mv = Some(mv);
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
