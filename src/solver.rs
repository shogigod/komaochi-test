//! Bounded AND-OR exact mate search.

use crate::{DEFAULT_TABLE_CAPACITY, Move, Position, Table, UWATE};
// Bounded-search outcome; restricted failure is unknown.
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
    // Wall-clock deadline (None = none); expiry aborts
    // the search exactly like node_limit: outcome is
    // unknown and store() refuses partial bounds.
    pub deadline: Option<std::time::Instant>,
    pub(crate) table: Table,
    // Lazy SMP winner stop flag; None in serial search.
    pub(crate) stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub order_seed: u64, // SMP jitter seed; 0 = serial order.
    // Optimal-line bounds by Lazy SMP when > 1 (optimal.rs);
    // smp_millis time-boxes each bound so the caller can
    // checkpoint between bounds (0 = no time box).
    pub smp_threads: usize,
    pub smp_millis: u64,
    pub smp_thread_nodes: Vec<u64>, // Per-thread SMP node counts.
    pub rep_prunes: u64,
    pub dirty_dropped_ge4: u64,
    pub uwate_hand_nodes: u64,
    // Same-board/different-hands frequency measurement (opt-in;
    pub hand_stats: bool,
    pub hand_variant_nodes: u64,
    pub hand_stats_nodes: u64,
    pub(crate) board_hands_seen: std::collections::HashMap<(u64, u64), u128>,
    pub(crate) move_pool: Vec<Vec<Move>>,
    pub(crate) scored_pool: Vec<Vec<(i32, Move)>>,
    pub checkpoint_path: Option<std::path::PathBuf>,
    pub checkpoint_interval: u64,
    pub checkpoint_min_secs: u64,
    pub(crate) last_checkpoint_time: std::time::Instant,
    // Entries in the checkpoint file last loaded or saved;
    // a save with fewer entries is refused (checkpoint.rs),
    // so a too-small table cap cannot shrink the resume
    // state by evicting loaded bounds and overwriting it.
    pub(crate) checkpoint_file_entries: std::cell::Cell<usize>,
    pub restrict_attacker: bool,
    // No-capture class filter (see ordering).
    pub no_defender_capture: bool,
    pub table_capacity: usize,
    // Guide ordered first per shitate ply (root_turn aligns it);
    pub guide_moves: Vec<Move>,
    // Certificate strategy move per position, ordering only:
    // a proven upper-bound strategy tried first makes the
    // prove-within search follow it instead of rediscovering
    // it; soundness never depends on the hint.
    pub strategy_hint: std::collections::HashMap<Position, Move, crate::FastBuildHasher>,
    // Guide joins candidate set; class bounds off (ordering).
    pub guide_admit: bool,
    // Legal guide is the sole shitate move; failure is unknown.
    pub guide_only: bool,
    // Guide index of the current root (extraction re-search).
    pub(crate) guide_offset: usize,
    pub(crate) root_turn: u8,
    // Defender axis shuttle: 0 off, 1/2 single, 3 multi-anchor.
    pub axis_mode: u8,
    pub mate1_analytic: bool,
    pub use_best: bool,
    pub store_depth1: bool,
    // Attacker ordering: 0 scored+sorted, 1 promotion-only
    // (hint/guide/best first, rest raw), 2 raw legal order.
    pub attacker_order_mode: u8,
    // Scored attacker ordering weights: capture, promote,
    // drop, king-distance step (ordering.rs). Default
    // ratio 5 (was 25): -3.4% nodes probes 1-8, -1.7%
    // held-out 9-16 (tests/legacy_probe.rs, A5l).
    pub attacker_weights: [i32; 4],
    // Exact-ordering check bonus: 40 = 5 distance steps
    // (A5m: -10.9% nodes probes 1-4, -6.5% held-out
    // 9-16, secs down despite apply() per move).
    pub attacker_check_weight: i32,
    // Defender ordering weights: capture, captured-kind
    // step, nearest-shitate step, mobility step.
    pub defender_weights: [i32; 4],
    // History heuristic weight (ordering only; 0 = off).
    // Settling moves (attacker proof, defender escape)
    // accumulate depth^2 in move_history[from][to]
    // (from = 81 for drops); the ordering bonus is
    // weight * log2(count), so popularity saturates.
    // Default 400 (A5r): legacy replay nodes -15.1%
    // probes 1-4, -22.5% probes 5-8, -33.3% held-out
    // 9-16 vs weight 0; 800 worse on both scanned sets.
    pub history_weight: i32,
    // Ablation knobs (A5s): sides bitmask (1 = attacker
    // settling, 2 = defender settling; either side alone
    // is +23-27% nodes, both are needed), increment
    // depth^power, kind key separates piece kind and
    // promotion (slot 0 = conflated key, the A5r form).
    // Defaults kind+power3 (A5s): replay 16 probes
    // 20,970,767 vs 23,786,430 at A5r form (-11.8%);
    // weight 600 wins probes 1-4 but loses held-out.
    pub history_sides: u8,
    pub history_power: u32,
    pub history_kind: bool,
    // Killer-move bonus (A5u: -1.2% probes 1-4 at
    // 1000 but +7.0% held-out 9-12, cliff at 1250+;
    // default 0 = off, knob kept for retest).
    // Last two settling moves per remaining depth.
    pub killer_weight: i32,
    pub(crate) killers: [[Option<Move>; 2]; 64],
    // Counter-move (continuation) history weight
    // (ordering only; 0 = off). Settling replies are
    // recorded against the previous move in a hashed
    // 2^18-cell table (collisions only blur ordering);
    // bonus is weight * log2(count), increment
    // depth^history_power like move history.
    pub counter_weight: i32,
    pub(crate) counter_history: Box<[u32; 262_144]>,
    pub(crate) prev_moves: Vec<Move>,
    pub(crate) move_history: Box<[[[u32; 81]; 82]; 18]>,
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
            deadline: None,
            table: Table::local(),
            stop: None,
            order_seed: 0,
            smp_threads: 1,
            smp_millis: 0,
            smp_thread_nodes: Vec::new(),
            rep_prunes: 0,
            dirty_dropped_ge4: 0,
            uwate_hand_nodes: 0,
            hand_stats: false,
            hand_variant_nodes: 0,
            hand_stats_nodes: 0,
            board_hands_seen: std::collections::HashMap::new(),
            move_pool: Vec::new(),
            scored_pool: Vec::new(),
            checkpoint_path: None,
            checkpoint_interval: 0,
            checkpoint_min_secs: 0,
            last_checkpoint_time: std::time::Instant::now(),
            checkpoint_file_entries: std::cell::Cell::new(0),
            restrict_attacker: false,
            no_defender_capture: false,
            table_capacity: DEFAULT_TABLE_CAPACITY,
            guide_moves: Vec::new(),
            strategy_hint: std::collections::HashMap::default(),
            guide_admit: false,
            guide_only: false,
            guide_offset: 0,
            root_turn: UWATE,
            axis_mode: 3,
            mate1_analytic: true,
            use_best: true,
            store_depth1: true,
            attacker_order_mode: 0,
            attacker_weights: [40, 30, 15, 8],
            attacker_check_weight: 40,
            defender_weights: [500, 20, 20, 5],
            history_weight: 400,
            history_sides: 3,
            history_power: 3,
            history_kind: true,
            killer_weight: 0,
            killers: [[None; 2]; 64],
            counter_weight: 0,
            counter_history: Box::new([0; 262_144]),
            prev_moves: Vec::new(),
            move_history: Box::new([[[0; 81]; 82]; 18]),
            mate1_stats: (0, 0),
            last_checkpoint_nodes: 0,
        }
    }
    pub fn table_len(&self) -> usize {
        // For memory accounting.
        self.table.len()
    }
}
