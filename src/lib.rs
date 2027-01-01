//! Handicap shogi exact mate solver.
//!
//! Standard handicap positions only, easiest first: 19-piece
//! handicap (uwate king alone), 10-piece handicap (uwate king and
//! nine pawns), fu-sanbyo (19-piece plus three pawns in hand).
//! UWATE moves first (standard rule) in handicap shogi. Solving means a
//! proof that shitate mates, with the exact distance to
//! mate in plies against optimal defence, in the style of the
//! 3x3 solver: exact DTM, fixed-point verification of the proof,
//! and a results log recording counts, DTM, and wall-clock.

#![forbid(unsafe_code)]

mod attacks;
mod bestmove;
mod candidates;
mod certificate;
mod checkpoint;
mod checkpoint_env;
pub mod cli;
mod cooperative;
mod dtm;
mod engine;
mod eval;
mod guide;
mod kingset;
mod lazy_smp;
mod mate1;
mod movegen;
mod movetype;
mod optimal;
mod ordering;
mod position;
mod probe;
mod proof;
mod rollout;
mod search;
mod sfen;
mod solver;
mod stats;
mod store;
mod strategy;
mod strategy_lines;
mod table;
mod tt;
mod zobrist;

pub use attacks::{apply, in_check, in_check_at, is_attacked};
pub(crate) use attacks::{
    in_zone, is_attacked_after_move, is_attacked_override, is_dead, piece_attacks,
    piece_attacks_after_move, piece_attacks_override, promotable,
    slides, steps,
};
pub(crate) use bestmove::{decode_best, encode_best};
pub(crate) use candidates::attacker_relevant;
pub use certificate::{Certificate, StrategyAudit, audit_strategy, certificate_json, parse_strategy_json};
pub use dtm::verify_dtm;
pub use checkpoint_env::{
    CheckpointEnv, MAX_CHECKPOINT_INTERVAL, parse_checkpoint_env, require_checkpoint_or_exit,
};
pub use cooperative::{
    CoopCheckpointOutcome, CoopEnumeration, enumerate_sideways_guide,
    enumerate_sideways_guide_finish, enumerate_sideways_guide_finish_checkpointed,
    representative_mate_line,
};
pub use engine::Engine;
pub use eval::evaluate;
pub(crate) use eval::{
    evaluate_with_uwate_king, king_capture_base, king_confinement, material_base,
};
pub use guide::{GuideDecision, GuideFrontier, quoted_guide_frontier, quoted_guide_move};
pub(crate) use mate1::mate_in_1;
pub use movegen::legal_moves;
pub(crate) use movegen::{
    has_any_legal_move, has_any_non_king_move, has_capture_by, has_king_escape, is_legal_move,
    legal_moves_into, pseudo_moves_into,
};
pub use movetype::Move;
pub use ordering::allows_defender_capture;
pub(crate) use ordering::{attacker_score, defender_score};
pub use position::{
    BISHOP, GOLD, KING, KNIGHT, LANCE, PAWN, Position, ROOK, SHITATE, SILVER, UWATE, cell,
    cell_kind, cell_owner, cell_promoted, handicap, sq,
};
pub(crate) use position::{file_of, on_board, rank_of};
pub use probe::FixedPrefixProbe;
pub use proof::ProofSearch;
pub use rollout::{ParallelConfig, mate_within_parallel, rollout};
pub use solver::{MateSolver, SearchOutcome};
pub use strategy::{Strategy, verify_strategy, verify_strategy_map};
pub use strategy_lines::{StrategyLines, enumerate_strategy_lines};
pub(crate) use table::Table;
pub(crate) use tt::{BoundTable, Bounds, DEFAULT_TABLE_CAPACITY, class_usable};
pub use zobrist::{
    FastBuildHasher, FastHasher, PosHash, board_hash, canonical_key, hash_after, mirror_canonical,
    position_hash,
};
pub(crate) use zobrist::hash_flip_turn;

pub use kingset::{ALL81, KingSet, KingSetConfig, KingSetStats, Rem19BenchConfig, Rem19BenchRow, adj_mask, attack_mask, bit, mirror_mask};
