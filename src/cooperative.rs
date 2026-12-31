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
    ROOK, SHITATE, UWATE, cell_kind, cell_owner, cell_promoted, file_of, rank_of,
};
use crate::{Move, Position, is_legal_move, pseudo_moves_into};
use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasherDefault, Hasher};

// FxHash-style hasher: frontier keys are large positions
// hashed millions of times, where SipHash dominates.
#[derive(Default)]
pub(crate) struct FxHasher {
    hash: u64,
}

impl FxHasher {
    // Mix one word into the running hash.
    fn mix(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for FxHasher {
    fn finish(&self) -> u64 {
        self.hash
    }
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.mix(u64::from_le_bytes(word));
        }
    }
    fn write_u8(&mut self, n: u8) {
        self.mix(n as u64);
    }
    fn write_u32(&mut self, n: u32) {
        self.mix(n as u64);
    }
    fn write_u64(&mut self, n: u64) {
        self.mix(n);
    }
    fn write_usize(&mut self, n: usize) {
        self.mix(n as u64);
    }
}

// Frontier map with the fast hasher.
pub(crate) type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>;

mod checkpoint;
mod expand;
mod packed;
mod representative;
mod target;
#[cfg(test)]
mod tests;
pub use checkpoint::CoopCheckpointOutcome;
use checkpoint::run_enumeration;
pub use representative::representative_mate_line;
use target::undefendable_sideways;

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
// stage 7, and undefined past the last template. Template
// substitution and pseudo-move generation reuse caller
// buffers: at millions of states, allocating a String per
// alternative (five `replace` calls each) and a fresh move
// vector per reply dominated the enumeration cost.
pub(crate) fn guide_decision(
    pos: &Position,
    stage: usize,
    reached_rank6: bool,
    target_file: u8,
    finish: &[&str],
    scratch: &mut Vec<Move>,
) -> GuideDecision {
    if stage <= 4 {
        return quoted_guide_move(pos, stage, reached_rank6);
    }
    let template = match stage {
        5 | 6 => None,
        _ => match finish.get(stage - 7) {
            Some(template) => Some(*template),
            None => return GuideDecision::Undefined,
        },
    };
    // Pseudo-legal candidates only: the one matching move is
    // then checked for full legality, instead of filtering
    // every legal move to find it.
    pseudo_moves_into(pos, scratch);
    let kings = pos.king_squares();
    // Compare packed fields, never allocate USI per legal move.
    let find_legal = |usi_bytes: &[u8]| -> Option<Move> {
        let want = Move::from_usi(std::str::from_utf8(usi_bytes).ok()?)?;
        scratch
            .iter()
            .find(|mv| {
                mv.from() == want.from()
                    && mv.to() == want.to()
                    && mv.promote() == want.promote()
                    && (want.from().is_some() || mv.kind() == want.kind())
                    && is_legal_move(pos, **mv, kings)
            })
            .copied()
    };
    // Target codes 0, 10 and 11 choose the sideways file
    // at stage 5: 0 is the far edge, 10 the king's own
    // file, 11 the per-position undefendable file (see
    // target.rs). From stage 6 on, `T` is the rook's
    // actual file, so later stages follow the choice
    // without storing it in the state.
    if target_file == 11 && stage == 5 {
        return match undefendable_sideways(pos, &find_legal) {
            Some(mv) => GuideDecision::Play(mv),
            None => GuideDecision::Illegal { stage },
        };
    }
    let digit = if (1..=9).contains(&target_file) {
        b'0' + target_file
    } else if stage == 5 {
        let king_file = pos
            .king_square(UWATE)
            .map(|s| 9 - file_of(s) as u8)
            .unwrap_or(0);
        match target_file {
            0 if king_file <= 5 => b'1',
            0 => b'9',
            10 if king_file == 7 => b'6',
            _ => b'0' + king_file,
        }
    } else {
        pos.board
            .iter()
            .position(|&c| c != 0 && cell_kind(c) == ROOK && cell_owner(c) == SHITATE)
            .map(|s| b'9' - file_of(s) as u8)
            .unwrap_or(b'0')
    };
    let found = match (stage, template) {
        (5, _) => find_legal(&[b'7', b'f', digit, b'f']),
        (6, _) => find_legal(&[digit, b'f', digit, b'c', b'+']),
        (_, Some(template)) => {
            // King conditional: K is the uwate king's shogi
            // file (9 - file index) and r its rank letter, so
            // `TcTr` slides the dragon along the target file
            // onto the king's rank and checks along that rank.
            // D is the shitate dragon's file and d its rank
            // letter, so a second step follows the dragon
            // wherever it went even after the king left that
            // file; 0 (no dragon) makes it illegal.
            let king = pos.king_square(UWATE);
            let king_file = king.map(|s| b'9' - file_of(s) as u8).unwrap_or(b'0');
            let king_rank = king.map(|s| b'a' + rank_of(s) as u8).unwrap_or(b'0');
            let dragon = pos.board.iter().position(|&c| {
                c != 0 && cell_kind(c) == ROOK && cell_owner(c) == SHITATE && cell_promoted(c)
            });
            let dragon_file = dragon.map(|s| b'9' - file_of(s) as u8).unwrap_or(b'0');
            let dragon_rank = dragon.map(|s| b'a' + rank_of(s) as u8).unwrap_or(b'0');
            // Alternatives separated by `|`, in priority
            // order; first legal wins. Substitution is byte
            // by byte into a stack buffer, no allocation,
            // and simultaneous: a king rank of `d` must not
            // be rewritten as the dragon-rank placeholder
            // (the old sequential `replace` chain did that).
            template.split('|').find_map(|one| {
                let mut buf = [0u8; 8];
                if one.len() > buf.len() {
                    return None;
                }
                for (slot, byte) in buf.iter_mut().zip(one.bytes()) {
                    *slot = match byte {
                        b'T' => digit,
                        b'K' => king_file,
                        b'D' => dragon_file,
                        b'r' => king_rank,
                        b'd' => dragon_rank,
                        other => other,
                    };
                }
                find_legal(&buf[..one.len()])
            })
        }
        _ => unreachable!("stage above 6 has a template or returned"),
    };
    match found {
        Some(mv) => GuideDecision::Play(mv),
        None => GuideDecision::Illegal { stage },
    }
}

// DP state key: position, guide stage, rank-6 flag and
// first move packed into six words (see packed.rs), so
// the frontier hash map holds 48-byte keys, not 112.
pub(crate) use packed::PackedState as State;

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
// `D`/`d` = shitate dragon file/rank, all at that stage), still
// within 32 plies. Large frontiers expand in parallel chunks
// (scoped threads, counts merged exactly); small ones run
// sequentially, so results are identical either way.
pub fn enumerate_sideways_guide_finish(target_file: u8, finish: &[&str]) -> CoopEnumeration {
    run_enumeration(target_file, finish, None)
        .expect("plain enumeration does no checkpoint I/O")
        .enumeration
}

// Checkpointed enumeration spanning processes: after every
// stage the frontier and accumulators are saved atomically
// to `checkpoint` (outside the repo), and an existing
// checkpoint for the same guide resumes instead of starting
// over. `max_stages` bounds stages expanded in this call,
// so a time-budgeted caller stops at a stage boundary with
// the checkpoint saved; the outcome says whether the
// enumeration is complete and where it resumes. A call may
// also return incomplete at a spill boundary even with no
// stage bound: the frontier crossed the shard threshold,
// was saved, and rerunning expands it sharded from disk,
// so fresh runs spill exactly like resumed ones. A guide
// mismatch on resume is an error, never a silent restart.
pub fn enumerate_sideways_guide_finish_checkpointed(
    target_file: u8,
    finish: &[&str],
    checkpoint: &std::path::Path,
    max_stages: Option<usize>,
) -> std::io::Result<CoopCheckpointOutcome> {
    run_enumeration(target_file, finish, Some((checkpoint, max_stages)))
}
