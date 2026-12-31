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
use crate::{Move, Position, handicap, is_legal_move, pseudo_moves_into};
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

mod expand;
use expand::{expand_chunk, merge_counts};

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
pub(crate) fn guide_decision(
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
                // letter, so `TcTr` slides the dragon along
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
    // Pseudo-legal candidates only: the one matching move is
    // then checked for full legality, instead of filtering
    // every legal move to find it.
    let mut legal = Vec::new();
    pseudo_moves_into(pos, &mut legal);
    let kings = pos.king_squares();
    // Compare packed fields, never allocate USI per legal move.
    let matches = |mv: &Move, want: &Move| {
        mv.from() == want.from()
            && mv.to() == want.to()
            && mv.promote() == want.promote()
            && (want.from().is_some() || mv.kind() == want.kind())
    };
    match alternatives.iter().find_map(|usi| {
        let want = Move::from_usi(usi)?;
        legal
            .iter()
            .find(|mv| matches(mv, &want) && is_legal_move(pos, **mv, kings))
            .copied()
    }) {
        Some(mv) => GuideDecision::Play(mv),
        None => GuideDecision::Illegal { stage },
    }
}

// DP state: position, guide stage, rank-6 flag, first move
// as packed bits (u32::MAX before uwate's first reply), so
// hashing and cloning a state never touch a string.
pub(crate) type State = (Position, u8, bool, u32);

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
    assert!((1..=9).contains(&target_file) && target_file != 7);
    assert!(finish.len() <= 9, "guide must end within 32 plies");
    let mut out = CoopEnumeration {
        target_file,
        ..CoopEnumeration::default()
    };
    let start = handicap("10").expect("10-piece handicap");
    let mut frontier: FastMap<State, u128> = FastMap::default();
    frontier.insert((start, 0, false, u32::MAX), 1);
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let mut ply = 0usize;
    while !frontier.is_empty() && ply < 32 {
        out.states_expanded += frontier.len();
        let states: Vec<(State, u128)> = frontier.into_iter().collect();
        let chunks = if states.len() > 4096 { threads } else { 1 };
        let size = states.len().div_ceil(chunks);
        let mut parts: Vec<Vec<(State, u128)>> = Vec::new();
        let mut rest = states.into_iter();
        loop {
            let part: Vec<_> = rest.by_ref().take(size).collect();
            if part.is_empty() {
                break;
            }
            parts.push(part);
        }
        let results: Vec<_> = if parts.len() == 1 {
            vec![expand_chunk(parts.pop().unwrap(), ply, target_file, finish)]
        } else {
            std::thread::scope(|scope| {
                let handles: Vec<_> = parts
                    .into_iter()
                    .map(|part| scope.spawn(move || expand_chunk(part, ply, target_file, finish)))
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            })
        };
        let mut next: FastMap<State, u128> = FastMap::default();
        next.reserve(results.iter().map(|(part, _)| part.len()).sum());
        for (part_next, part_counts) in results {
            merge_counts(&mut out, part_counts);
            for (state, paths) in part_next {
                *next.entry(state).or_default() += paths;
            }
        }
        frontier = next;
        ply += 2;
    }
    out
}
