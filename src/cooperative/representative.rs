//! Representative cooperative mate line extraction.
//!
//! Counts alone do not record a mate, so this depth-first
//! search returns one concrete USI line mating at exactly
//! `exact_ply` under the sideways guide, or `None` when no
//! such line exists. Uwate branches over every legal reply
//! (king moves first, so mates near the king surface
//! early); shitate plays only the guide. Dead states are
//! memoised by position, stage, rank-6 flag and ply, so a
//! merged frontier state is never re-searched. The line is
//! a procedure to replay and verify, not a strategy:
//! uwate cooperates on every move.

use super::guide_decision;
use crate::guide::GuideDecision;
use crate::position::{KING, PAWN, UWATE, rank_of};
use crate::{Move, Position, apply, handicap, has_any_legal_move, in_check, legal_moves};
use std::collections::HashSet;

// Dead-state key: SFEN, guide stage, rank-6 flag, ply.
type Dead = HashSet<(String, usize, bool, usize)>;

/// One cooperative mate line at exactly `exact_ply` plies
/// under the sideways guide for `target_file` with the
/// given finishing templates, as USI moves from the
/// 10-piece handicap (uwate first), if one exists.
pub fn representative_mate_line(
    target_file: u8,
    finish: &[&str],
    exact_ply: usize,
) -> Option<Vec<String>> {
    let start = handicap("10").expect("10-piece handicap");
    let mut dead = Dead::new();
    let mut line = Vec::new();
    if search(
        &start,
        0,
        false,
        0,
        target_file,
        finish,
        exact_ply,
        &mut dead,
        &mut line,
    ) {
        Some(line)
    } else {
        None
    }
}

// Depth-first search from an uwate-to-move state.
#[allow(clippy::too_many_arguments)]
fn search(
    pos: &Position,
    stage: usize,
    reached: bool,
    ply: usize,
    target_file: u8,
    finish: &[&str],
    exact_ply: usize,
    dead: &mut Dead,
    line: &mut Vec<String>,
) -> bool {
    if ply + 2 > exact_ply || stage >= 7 + finish.len() {
        return false;
    }
    let key = (pos.to_sfen(), stage, reached, ply);
    if dead.contains(&key) {
        return false;
    }
    let mut replies = legal_moves(pos);
    // King moves first: cooperative mates cluster there.
    replies.sort_by_key(|mv| (mv.kind() != KING, mv.to_usi()));
    let mut scratch: Vec<Move> = Vec::new();
    for reply in replies {
        let reached = reached || (reply.kind() == PAWN && rank_of(reply.to()) >= 5);
        let after_reply = apply(pos, reply);
        // Play the guide, stepping over a skipped capture.
        let mut stage = stage;
        let guide = loop {
            match guide_decision(
                &after_reply,
                stage,
                reached,
                target_file,
                finish,
                &mut scratch,
            ) {
                GuideDecision::SkipCapture => stage += 1,
                GuideDecision::Play(mv) => break Some(mv),
                _ => break None,
            }
        };
        let Some(guide) = guide else { continue };
        let after = apply(&after_reply, guide);
        let next_ply = ply + 2;
        line.push(reply.to_usi());
        line.push(guide.to_usi());
        let mated = !has_any_legal_move(&after) && in_check(&after, UWATE);
        if (mated && next_ply == exact_ply)
            || (!mated
                && has_any_legal_move(&after)
                && search(
                    &after,
                    stage + 1,
                    reached,
                    next_ply,
                    target_file,
                    finish,
                    exact_ply,
                    dead,
                    line,
                ))
        {
            return true;
        }
        line.truncate(line.len() - 2);
    }
    dead.insert(key);
    false
}
