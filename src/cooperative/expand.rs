//! Parallel frontier expansion for cooperative enumeration:
//! one chunk expands every uwate reply then plays the guide,
//! and chunk counts merge exactly into the running total.

use super::{CoopEnumeration, FastMap, State, guide_decision};
use crate::guide::GuideDecision;
use crate::position::{PAWN, rank_of};
use crate::{Move, Position, UWATE, apply, has_any_legal_move, in_check, legal_moves_into};
use std::collections::{BTreeMap, HashMap};

// Chunk-local counts: first move stays packed bits, so
// terminal accounting never allocates or compares strings;
// conversion to USI happens once per distinct first move.
#[derive(Default)]
pub(crate) struct ChunkCounts {
    mate_paths: u128,
    undefined_paths: u128,
    illegal_paths: u128,
    capture_unavailable_paths: u128,
    stalemate_paths: u128,
    mate_by_ply: BTreeMap<usize, u128>,
    illegal_by_stage: BTreeMap<usize, u128>,
    mate_by_first: HashMap<u32, u128>,
    total_by_first: HashMap<u32, u128>,
}

// Merge one chunk's counts into the running total.
pub(crate) fn merge_counts(out: &mut CoopEnumeration, part: ChunkCounts) {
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
        for (first, value) in part_map {
            let usi = if first == u32::MAX {
                String::new()
            } else {
                Move::from_packed(first).to_usi()
            };
            *map.entry(usi).or_default() += value;
        }
    }
}

// Expand one frontier chunk: every uwate reply, then guide.
pub(crate) fn expand_chunk(
    chunk: Vec<(State, u64)>,
    ply: usize,
    target_file: u8,
    finish: &[&str],
) -> (FastMap<State, u64>, ChunkCounts) {
    let mut out = ChunkCounts::default();
    let mut next: FastMap<State, u64> = FastMap::default();
    next.reserve(chunk.len());
    // Reusable move buffers: one allocation per chunk, not
    // per state or per reply.
    let mut replies: Vec<Move> = Vec::new();
    let mut reply_scratch: Vec<Move> = Vec::new();
    let mut guide_scratch: Vec<Move> = Vec::new();
    for (packed, paths) in chunk {
        let (pos, stage, reached, first) = packed.unpack();
        legal_moves_into(&pos, &mut replies, &mut reply_scratch, pos.king_squares());
        if replies.is_empty() {
            // Uwate to move with no reply: mate only if in
            // check; normally caught after the guide move.
            if in_check(&pos, UWATE) {
                out.mate_paths += paths as u128;
                *out.mate_by_ply.entry(ply).or_default() += paths as u128;
                *out.mate_by_first.entry(first).or_default() += paths as u128;
            } else {
                out.stalemate_paths += paths as u128;
            }
            *out.total_by_first.entry(first).or_default() += paths as u128;
            continue;
        }
        for &reply in &replies {
            let first = if ply == 0 { reply.packed() } else { first };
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
                &mut guide_scratch,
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
    first: u32,
    paths: u64,
    ply: usize,
    target_file: u8,
    finish: &[&str],
    out: &mut ChunkCounts,
    next: &mut FastMap<State, u64>,
    guide_scratch: &mut Vec<Move>,
) {
    loop {
        match guide_decision(pos, stage, reached, target_file, finish, guide_scratch) {
            GuideDecision::SkipCapture => stage += 1,
            GuideDecision::Play(mv) => {
                let after = apply(pos, mv);
                let ply = ply + 1;
                if !has_any_legal_move(&after) {
                    if in_check(&after, UWATE) {
                        out.mate_paths += paths as u128;
                        *out.mate_by_ply.entry(ply).or_default() += paths as u128;
                        *out.mate_by_first.entry(first).or_default() += paths as u128;
                    } else {
                        out.stalemate_paths += paths as u128;
                    }
                    *out.total_by_first.entry(first).or_default() += paths as u128;
                } else if stage + 1 >= 7 + finish.len() {
                    // Guide exhausted without mate: undefined.
                    out.undefined_paths += paths as u128;
                    *out.total_by_first.entry(first).or_default() += paths as u128;
                } else {
                    let slot = next
                        .entry(State::pack(&after, (stage + 1) as u8, reached, first))
                        .or_default();
                    *slot = slot.checked_add(paths).expect("frontier paths fit u64");
                }
                return;
            }
            GuideDecision::Illegal { stage } => {
                out.illegal_paths += paths as u128;
                *out.illegal_by_stage.entry(stage).or_default() += paths as u128;
                *out.total_by_first.entry(first).or_default() += paths as u128;
                return;
            }
            GuideDecision::CaptureUnavailable => {
                out.capture_unavailable_paths += paths as u128;
                *out.total_by_first.entry(first).or_default() += paths as u128;
                return;
            }
            GuideDecision::Undefined => {
                out.undefined_paths += paths as u128;
                *out.total_by_first.entry(first).or_default() += paths as u128;
                return;
            }
        }
    }
}
