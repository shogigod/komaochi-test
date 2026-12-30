//! Quoted conditional guide for the 10-piece handicap.
//!
//! The only guide sequence used here is the quoted shitate
//! procedure 78R, 76P, 75P, capture on the same square if an
//! uwate pawn has been pushed to rank 6 (any file 1-9), then
//! 76R, after which the quotation ends in an ellipsis. No
//! move after 76R is defined, and no other guide move is
//! invented. Uwate moves first (the standard handicap rule),
//! so a pawn pushed straight to rank 6 arrives before 75P;
//! the capture stage therefore looks at the board, not only
//! at uwate's last move. If such a pawn has already pushed
//! past rank 6, the quoted capture is no longer available:
//! that branch is reported as broken, never silently skipped
//! to 76R. If no uwate pawn ever reached rank 6, the
//! conditional capture is skipped and 76R follows.

use crate::position::{PAWN, UWATE, cell_kind, cell_owner, file_of, rank_of, sq};
use crate::{Move, Position, apply, handicap, legal_moves};
use std::collections::HashSet;

// Fixed quoted moves by stage; stage 3 is the conditional
// capture and stage 5 is the undefined ellipsis.
const QUOTED: [&str; 5] = ["2h7h", "7g7f", "7f7e", "", "7h7f"];

// Decision at one guide stage.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GuideDecision {
    // Play this legal guide move.
    Play(Move),
    // Conditional capture not triggered; advance a stage
    // without consuming a turn.
    SkipCapture,
    // Quoted move is not legal in this branch.
    Illegal { stage: usize },
    // A pawn reached rank 6 but the quoted capture of it is
    // no longer (or not uniquely) available.
    CaptureUnavailable,
    // Past 76R: the quotation defines nothing further.
    Undefined,
}

// Legal move matching a USI string, if any.
fn legal_usi(pos: &Position, usi: &str) -> Option<Move> {
    legal_moves(pos).into_iter().find(|mv| mv.to_usi() == usi)
}

// Guide decision for `pos` (shitate to move) at `stage`.
// `pawn_reached_rank6` records whether any uwate pawn has
// stood on rank 6 or beyond earlier in this branch.
pub fn quoted_guide_move(pos: &Position, stage: usize, pawn_reached_rank6: bool) -> GuideDecision {
    match stage {
        0 | 1 | 2 | 4 => match legal_usi(pos, QUOTED[stage]) {
            Some(mv) => GuideDecision::Play(mv),
            None => GuideDecision::Illegal { stage },
        },
        3 => {
            // Uwate pawns now standing on rank 6 (rank index 5).
            let targets: Vec<usize> = (0..9)
                .map(|file| sq(file, 5))
                .filter(|&s| {
                    let c = pos.board[s];
                    c != 0 && cell_kind(c) == PAWN && cell_owner(c) == UWATE
                })
                .collect();
            match targets.as_slice() {
                [] if pawn_reached_rank6 => GuideDecision::CaptureUnavailable,
                [] => GuideDecision::SkipCapture,
                [target] => {
                    // Capture with the shitate pawn behind it.
                    let from = sq(file_of(*target), 6);
                    let capture = legal_moves(pos).into_iter().find(|mv| {
                        mv.from() == Some(from) && mv.to() == *target && mv.kind() == PAWN
                    });
                    match capture {
                        Some(mv) => GuideDecision::Play(mv),
                        None => GuideDecision::CaptureUnavailable,
                    }
                }
                _ => GuideDecision::CaptureUnavailable,
            }
        }
        _ => GuideDecision::Undefined,
    }
}

// Branch counts from applying the guide against every uwate
// legal reply. Paths, not deduplicated positions, except
// `completed_positions`.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct GuideFrontier {
    // Branches reaching the undefined ellipsis after 76R.
    pub completed_paths: usize,
    pub completed_with_capture: usize,
    pub completed_without_capture: usize,
    pub completed_positions: usize,
    // Branches where a fixed quoted move is illegal, by stage.
    pub illegal_by_stage: [usize; 5],
    // Branches where the conditional capture was triggered
    // but unavailable.
    pub capture_unavailable: usize,
}

impl GuideFrontier {
    // Total uwate-reply branches accounted for.
    pub fn total_paths(&self) -> usize {
        self.completed_paths
            + self.illegal_by_stage.iter().sum::<usize>()
            + self.capture_unavailable
    }
}

// Recursive branch expansion: uwate replies exhaustively,
// shitate follows the guide only. No search, no candidates.
fn expand(
    pos: &Position,
    stage: usize,
    reached_rank6: bool,
    captured: bool,
    frontier: &mut GuideFrontier,
    completed: &mut HashSet<String>,
) {
    if stage >= 5 {
        frontier.completed_paths += 1;
        if captured {
            frontier.completed_with_capture += 1;
        } else {
            frontier.completed_without_capture += 1;
        }
        completed.insert(pos.to_sfen());
        return;
    }
    // Uwate to move at every stage entry.
    for reply in legal_moves(pos) {
        let reached = reached_rank6 || (reply.kind() == PAWN && rank_of(reply.to()) >= 5);
        let after_reply = apply(pos, reply);
        play_guide(&after_reply, stage, reached, captured, frontier, completed);
    }
}

// Shitate guide move (or skip) after one uwate reply.
fn play_guide(
    pos: &Position,
    stage: usize,
    reached_rank6: bool,
    captured: bool,
    frontier: &mut GuideFrontier,
    completed: &mut HashSet<String>,
) {
    match quoted_guide_move(pos, stage, reached_rank6) {
        GuideDecision::Play(mv) => {
            let next = apply(pos, mv);
            expand(
                &next,
                stage + 1,
                reached_rank6,
                captured || stage == 3,
                frontier,
                completed,
            );
        }
        GuideDecision::SkipCapture => {
            play_guide(pos, stage + 1, reached_rank6, captured, frontier, completed);
        }
        GuideDecision::Illegal { stage } => frontier.illegal_by_stage[stage] += 1,
        GuideDecision::CaptureUnavailable => frontier.capture_unavailable += 1,
        GuideDecision::Undefined => unreachable!("stage below 5 is defined"),
    }
}

// Apply the quoted guide to the 10-piece handicap against
// every uwate legal reply, up to the undefined ellipsis.
pub fn quoted_guide_frontier() -> GuideFrontier {
    let start = handicap("10").expect("10-piece handicap");
    let mut frontier = GuideFrontier::default();
    let mut completed = HashSet::new();
    expand(&start, 0, false, false, &mut frontier, &mut completed);
    frontier.completed_positions = completed.len();
    frontier
}
