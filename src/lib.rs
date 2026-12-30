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

// Piece kinds, base form.

mod attacks;
mod bestmove;
mod candidates;
mod checkpoint;
mod engine;
mod eval;
mod mate1;
mod movegen;
mod ordering;
mod position;
mod proof;
mod rollout;
mod solver;
mod store;
mod strategy;
mod tt;
mod zobrist;

pub use attacks::*;
pub(crate) use bestmove::*;
pub(crate) use candidates::*;
pub use checkpoint::*;
pub use engine::*;
pub use eval::*;
pub(crate) use mate1::*;
pub use movegen::*;
pub use ordering::allows_defender_capture;
pub(crate) use ordering::*;
pub use position::*;
pub use proof::*;
pub use rollout::*;
pub use solver::*;
pub use strategy::*;
pub(crate) use tt::*;
pub use zobrist::*;
