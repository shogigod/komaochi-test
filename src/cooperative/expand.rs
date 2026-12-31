//! Parallel frontier expansion for cooperative enumeration:
//! one chunk expands every uwate reply then plays the guide,
//! and chunk counts merge exactly into the running total.

use super::{CoopEnumeration, State, guide_decision};
use crate::guide::GuideDecision;
use crate::position::{PAWN, rank_of};
use crate::{Position, UWATE, apply, in_check, legal_moves};
use std::collections::HashMap;

// Merge one chunk's counts into the running total.
pub(crate) fn merge_counts(out: &mut CoopEnumeration, part: CoopEnumeration) {
    out.mate_paths += part.mate_paths;
    out.undefined_paths += part.undefined_paths;
    out.illegal_paths += part.illegal_paths;
    out.capture_unavailable_paths += part.capture_unavailable_paths;
    out.stalemate_paths += part.stalemate_paths;
    for (map, part_map) in [
        (&mut out.mate_by_ply, part.mate_by_ply),
        (&mut out.illegal_by_stage, part.illegal_by_stage),
    ] {
        for (key, value) in part_map {
            *map.entry(key).or_default() += value;
        }
    }
    for (map, part_map) in [
        (&mut out.mate_by_first, part.mate_by_first),
        (&mut out.total_by_first, part.total_by_first),
    ] {
        for (key, value) in part_map {
            *map.entry(key).or_default() += value;
        }
    }
}

// Expand one frontier chunk: every uwate reply, then guide.
pub(crate) fn expand_chunk(
    chunk: Vec<(State, u128)>,
    ply: usize,
    target_file: u8,
    finish: &[&str],
) -> (HashMap<State, u128>, CoopEnumeration) {
    let mut out = CoopEnumeration {
        target_file,
        ..CoopEnumeration::default()
    };
    let mut next: HashMap<State, u128> = HashMap::new();
    for ((pos, stage, reached, first), paths) in chunk {
        let replies = legal_moves(&pos);
        if replies.is_empty() {
            // Uwate to move with no reply: mate only if in
            // check; normally caught after the guide move.
            if in_check(&pos, UWATE) {
                out.mate_paths += paths;
                *out.mate_by_ply.entry(ply).or_default() += paths;
                *out.mate_by_first.entry(first.clone()).or_default() += paths;
            } else {
                out.stalemate_paths += paths;
            }
            *out.total_by_first.entry(first).or_default() += paths;
            continue;
        }
        for reply in replies {
            let first = if ply == 0 {
                reply.to_usi()
            } else {
                first.clone()
            };
            let reached = reached || (reply.kind() == PAWN && rank_of(reply.to()) >= 5);
            let after_reply = apply(&pos, reply);
            play_guide(
                &after_reply,
                stage as usize,
                reached,
                first,
                paths,
                ply + 1,
                target_file,
                finish,
                &mut out,
                &mut next,
            );
        }
    }
    (next, out)
}

// Play the guide move (or skip) after one uwate reply.
// `ply` is plies already played, uwate's reply included.
#[allow(clippy::too_many_arguments)]
fn play_guide(
    pos: &Position,
    mut stage: usize,
    reached: bool,
    first: String,
    paths: u128,
    ply: usize,
    target_file: u8,
    finish: &[&str],
    out: &mut CoopEnumeration,
    next: &mut HashMap<State, u128>,
) {
    loop {
        match guide_decision(pos, stage, reached, target_file, finish) {
            GuideDecision::SkipCapture => stage += 1,
            GuideDecision::Play(mv) => {
                let after = apply(pos, mv);
                let ply = ply + 1;
                if legal_moves(&after).is_empty() {
                    if in_check(&after, UWATE) {
                        out.mate_paths += paths;
                        *out.mate_by_ply.entry(ply).or_default() += paths;
                        *out.mate_by_first.entry(first.clone()).or_default() += paths;
                    } else {
                        out.stalemate_paths += paths;
                    }
                    *out.total_by_first.entry(first).or_default() += paths;
                } else if stage + 1 >= 7 + finish.len() {
                    // Guide exhausted without mate: undefined.
                    out.undefined_paths += paths;
                    *out.total_by_first.entry(first).or_default() += paths;
                } else {
                    *next
                        .entry((after, (stage + 1) as u8, reached, first))
                        .or_default() += paths;
                }
                return;
            }
            GuideDecision::Illegal { stage } => {
                out.illegal_paths += paths;
                *out.illegal_by_stage.entry(stage).or_default() += paths;
                *out.total_by_first.entry(first).or_default() += paths;
                return;
            }
            GuideDecision::CaptureUnavailable => {
                out.capture_unavailable_paths += paths;
                *out.total_by_first.entry(first).or_default() += paths;
                return;
            }
            GuideDecision::Undefined => {
                out.undefined_paths += paths;
                *out.total_by_first.entry(first).or_default() += paths;
                return;
            }
        }
    }
}
