//! Cooperative-mate enumeration under a fixed shitate guide.
//!
//! Uwate branches over every legal move; shitate plays only
//! the guide: the quoted conditional guide (78R, 76P, 75P,
//! conditional capture, 76R), then the rook sideways on
//! rank 6 to a chosen file and promotes on rank 3 of that
//! file (for example 56R, 53R+). That sideways pattern is a
//! solver-side generalisation of representative cooperative
//! lines, not a claim about an exact procedure. Optional
//! finishing templates (USI with `T` for the target file,
//! `K`/`r` for the uwate king's file/rank at that stage,
//! and `D`/`d` for the shitate dragon's file/rank, for
//! example `TcTb`, `TbKb`, `DbDc`; a drop template such
//! as `P*Ka` needs no placeholder) extend the guide past the
//! promotion. One stage may list alternatives separated by
//! `|`; the first legal alternative is played, so a stage
//! can branch on king distance (for example `TcKb|TcKc`
//! steps to rank b when the king is near and slides along
//! rank c when it is far). After the last guide move the guide
//! is undefined: a branch that has not mated by then stops
//! and is counted as undefined, never extended by invented
//! moves. Identical positions at the
//! same stage with the same first move are merged and their
//! path counts added, so the enumeration is complete over
//! paths while expanding each distinct state once. Counts
//! are path counts, not position counts.

use crate::guide::{GuideDecision, quoted_guide_move};
use crate::position::{
    PAWN, ROOK, SHITATE, UWATE, cell_kind, cell_owner, cell_promoted, file_of, rank_of,
};
use crate::{Position, apply, handicap, in_check, legal_moves};
use std::collections::{BTreeMap, HashMap};

// Terminal path counts for one sideways target file.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct CoopEnumeration {
    // Shogi file number (1-9) the rook promotes on.
    pub target_file: u8,
    // Paths mating uwate within 32 plies.
    pub mate_paths: u128,
    // Mate paths by total plies played.
    pub mate_by_ply: BTreeMap<usize, u128>,
    // Mate paths by uwate's first move (USI).
    pub mate_by_first: BTreeMap<String, u128>,
    // All terminal paths by uwate's first move (USI).
    pub total_by_first: BTreeMap<String, u128>,
    // Paths reaching the end of the guide without mate.
    pub undefined_paths: u128,
    // Paths where a fixed guide move is illegal.
    pub illegal_paths: u128,
    // Illegal paths by guide stage (0-4 quoted guide,
    // 5 sideways, 6 promotion, 7+ finishing templates),
    // so the stage where branches die is visible.
    pub illegal_by_stage: BTreeMap<usize, u128>,
    // Paths where the quoted capture is unavailable.
    pub capture_unavailable_paths: u128,
    // Paths where uwate has no legal move but is not in
    // check after a guide move (not counted as mate).
    pub stalemate_paths: u128,
    // Distinct states expanded across all stages.
    pub states_expanded: usize,
}

impl CoopEnumeration {
    // Every terminal path accounted for.
    pub fn total_paths(&self) -> u128 {
        self.mate_paths
            + self.undefined_paths
            + self.illegal_paths
            + self.capture_unavailable_paths
            + self.stalemate_paths
    }
}

// Guide decision at any stage, including the sideways rook
// stages 5 (7fTf) and 6 (TfTc+), finishing templates from
// stage 7, and undefined past the last template.
fn guide_decision(
    pos: &Position,
    stage: usize,
    reached_rank6: bool,
    target_file: u8,
    finish: &[&str],
) -> GuideDecision {
    let alternatives: Vec<String> = match stage {
        0..=4 => return quoted_guide_move(pos, stage, reached_rank6),
        5 => vec![format!("7f{target_file}f")],
        6 => vec![format!("{target_file}f{target_file}c+")],
        _ => match finish.get(stage - 7) {
            Some(template) => {
                // King conditional: K is the uwate king's
                // shogi file (9 - file index) and r its rank
                // letter, so `TcKr` slides the dragon along
                // the target file onto the king's rank and
                // checks along that rank. D is the shitate
                // dragon's file and d its rank letter, so a
                // second step follows the dragon wherever
                // it went even after the king left that
                // file; 0 (no dragon) makes it illegal.
                let king = pos.king_square(UWATE);
                let king_file = king.map(|s| 9 - file_of(s)).unwrap_or(0);
                let king_rank = king
                    .map(|s| (b'a' + rank_of(s) as u8) as char)
                    .unwrap_or('0');
                let dragon = pos.board.iter().position(|&c| {
                    c != 0 && cell_kind(c) == ROOK && cell_owner(c) == SHITATE && cell_promoted(c)
                });
                let dragon_file = dragon.map(|s| 9 - file_of(s)).unwrap_or(0);
                let dragon_rank = dragon
                    .map(|s| (b'a' + rank_of(s) as u8) as char)
                    .unwrap_or('0');
                // Alternatives separated by `|`, in
                // priority order; first legal wins.
                template
                    .split('|')
                    .map(|one| {
                        one.replace('T', &target_file.to_string())
                            .replace('K', &king_file.to_string())
                            .replace('D', &dragon_file.to_string())
                            .replace('r', &king_rank.to_string())
                            .replace('d', &dragon_rank.to_string())
                    })
                    .collect()
            }
            None => return GuideDecision::Undefined,
        },
    };
    let legal = legal_moves(pos);
    match alternatives
        .iter()
        .find_map(|usi| legal.iter().find(|mv| &mv.to_usi() == usi).copied())
    {
        Some(mv) => GuideDecision::Play(mv),
        None => GuideDecision::Illegal { stage },
    }
}

// DP state: position, guide stage, rank-6 flag, first move.
type State = (Position, u8, bool, String);

// Enumerate every uwate reply against the sideways guide
// for `target_file` (1-9 except 7, where sideways is the
// identity), stopping at mate, illegality, or the undefined
// end of the guide, all within 32 plies by construction
// (the guide has at most seven shitate moves).
pub fn enumerate_sideways_guide(target_file: u8) -> CoopEnumeration {
    enumerate_sideways_guide_finish(target_file, &[])
}

// Same enumeration with finishing templates after the
// promotion (`T` = target file, `K`/`r` = uwate king file/rank,
// `D`/`d` = shitate dragon file/rank, all at that stage), still within 32 plies.
pub fn enumerate_sideways_guide_finish(target_file: u8, finish: &[&str]) -> CoopEnumeration {
    assert!((1..=9).contains(&target_file) && target_file != 7);
    assert!(finish.len() <= 9, "guide must end within 32 plies");
    let mut out = CoopEnumeration {
        target_file,
        ..CoopEnumeration::default()
    };
    let start = handicap("10").expect("10-piece handicap");
    let mut frontier: HashMap<State, u128> = HashMap::new();
    frontier.insert((start, 0, false, String::new()), 1);
    let mut ply = 0usize;
    while !frontier.is_empty() && ply < 32 {
        out.states_expanded += frontier.len();
        let mut next: HashMap<State, u128> = HashMap::new();
        for ((pos, stage, reached, first), paths) in frontier {
            let replies = legal_moves(&pos);
            if replies.is_empty() {
                // Uwate to move with no reply: mate only if
                // in check; normally caught after the guide
                // move, kept here for completeness.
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
        frontier = next;
        ply += 2;
    }
    out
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
