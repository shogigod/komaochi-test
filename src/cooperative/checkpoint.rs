//! Stage-boundary checkpoint for cooperative enumeration.
//! Frontier plus accumulators save after every stage
//! (temp file, then rename, so never torn); a later
//! process resumes. The guide is stored and checked on
//! resume, so two enumerations never silently mix.

use super::expand::{expand_chunk, merge_counts};
use super::{CoopEnumeration, FastMap, State};
use crate::handicap;
use std::io::{self, BufWriter, Write};
use std::path::Path;

mod format;
mod reader;
mod sharded;

use format::{put_u64, write_header};
use reader::{Reader, invalid};

// Outcome of one checkpointed run.
#[derive(Clone, Debug)]
pub struct CoopCheckpointOutcome {
    pub enumeration: CoopEnumeration,
    pub complete: bool,
    pub next_ply: usize,
    pub frontier_states: usize,
    // Stages expanded in this call, sharded or in memory.
    pub stages_done: usize,
}

const MAGIC: &[u8; 8] = b"KCOOPCK2";
const LEGACY_MAGIC: &[u8; 8] = b"KCOOPCK1";
// Frontiers above this many states expand sharded, fresh
// or resumed: crossing it in memory spills at the save.
const SHARD_THRESHOLD: usize = 2_000_000;

// Run, checkpointing after each stage; `max_stages`
// bounds this call. No checkpoint: plain enumeration.
pub(crate) fn run_enumeration(
    target_file: u8,
    finish: &[&str],
    checkpoint: Option<(&Path, Option<usize>)>,
) -> io::Result<CoopCheckpointOutcome> {
    run_enumeration_with_threshold(target_file, finish, checkpoint, SHARD_THRESHOLD)
}

// Threshold parameterised for the lowered-threshold
// fresh-run spill test (OOM is routine).
pub(crate) fn run_enumeration_with_threshold(
    target_file: u8,
    finish: &[&str],
    checkpoint: Option<(&Path, Option<usize>)>,
    shard_threshold: usize,
) -> io::Result<CoopCheckpointOutcome> {
    // Codes 0/10/11 choose the sideways file at stage 5.
    assert!(
        target_file == 0
            || target_file == 10
            || target_file == 11
            || ((1..=9).contains(&target_file) && target_file != 7)
    );
    assert!(finish.len() <= 9, "guide must end within 32 plies");
    // Large saved frontiers expand sharded, one stage
    // per iteration; a shrunken one continues in memory.
    let mut stage_budget = checkpoint.and_then(|(_, max)| max).unwrap_or(usize::MAX);
    assert!(stage_budget > 0, "stage budget must be positive");
    if let Some((path, _)) = checkpoint {
        while path.exists() {
            let header = load_header(path, target_file, finish)?;
            if header.count <= shard_threshold {
                break;
            }
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1);
            let mut outcome = sharded::sharded_stage(path, target_file, finish, header, threads)?;
            stage_budget -= 1;
            outcome.stages_done = checkpoint
                .and_then(|(_, max)| max)
                .unwrap_or(usize::MAX)
                .saturating_sub(stage_budget);
            if outcome.complete || stage_budget == 0 {
                return Ok(outcome);
            }
        }
    }
    let (mut out, mut frontier, mut ply) = match checkpoint {
        Some((path, _)) if path.exists() => load(path, target_file, finish)?,
        _ => {
            let start = handicap("10").expect("10-piece handicap");
            let mut frontier: FastMap<State, u64> = FastMap::default();
            frontier.insert(State::pack(&start, 0, false, u32::MAX), 1u64);
            (
                CoopEnumeration {
                    target_file,
                    ..CoopEnumeration::default()
                },
                frontier,
                0usize,
            )
        }
    };
    let sharded_done = checkpoint
        .and_then(|(_, max)| max)
        .unwrap_or(usize::MAX)
        .saturating_sub(stage_budget);
    let max_stages = stage_budget;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let mut stages_done = 0usize;
    while !frontier.is_empty() && ply < 32 && stages_done < max_stages {
        out.states_expanded += frontier.len();
        let mut states: Vec<(State, u64)> = frontier.into_iter().collect();
        // Waves of one small chunk per thread, merged
        // before the next wave (holding all chunk maps
        // at once OOM-killed an earlier enumeration).
        let chunks = if states.len() > 4096 { threads * 64 } else { 1 };
        let size = states.len().div_ceil(chunks).max(1);
        let mut next: FastMap<State, u64> = FastMap::default();
        next.reserve(states.len());
        while !states.is_empty() {
            let mut parts: Vec<Vec<(State, u64)>> = Vec::new();
            while parts.len() < threads && !states.is_empty() {
                let split = states.len().saturating_sub(size);
                parts.push(states.split_off(split));
            }
            let results: Vec<_> = if parts.len() == 1 {
                vec![expand_chunk(parts.pop().unwrap(), ply, target_file, finish)]
            } else {
                std::thread::scope(|scope| {
                    let handles: Vec<_> = parts
                        .into_iter()
                        .map(|part| {
                            scope.spawn(move || expand_chunk(part, ply, target_file, finish))
                        })
                        .collect();
                    handles.into_iter().map(|h| h.join().unwrap()).collect()
                })
            };
            for (part_next, part_counts) in results {
                merge_counts(&mut out, part_counts);
                for (state, paths) in part_next {
                    let slot = next.entry(state).or_default();
                    *slot = slot.checked_add(paths).expect("frontier paths fit u64");
                }
            }
            if states.len() * 2 < states.capacity() {
                states.shrink_to_fit();
            }
        }
        frontier = next;
        ply += 2;
        stages_done += 1;
        if let Some((path, _)) = checkpoint {
            save(path, target_file, finish, &out, &frontier, ply)?;
            // Fresh-run spill: return at the saved
            // boundary; rerunning expands sharded.
            if frontier.len() > shard_threshold && ply < 32 {
                break;
            }
        }
    }
    Ok(CoopCheckpointOutcome {
        complete: frontier.is_empty() || ply >= 32,
        next_ply: ply,
        frontier_states: frontier.len(),
        stages_done: sharded_done + stages_done,
        enumeration: out,
    })
}

// Save frontier and accumulators atomically (temp+rename).
fn save(
    path: &Path,
    target_file: u8,
    finish: &[&str],
    out: &CoopEnumeration,
    frontier: &FastMap<State, u64>,
    ply: usize,
) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    {
        let mut w = BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?);
        write_header(&mut w, target_file, finish, out, ply)?;
        put_u64(&mut w, frontier.len() as u64)?;
        for (state, paths) in frontier {
            for word in state.words() {
                put_u64(&mut w, word)?;
            }
            put_u64(&mut w, *paths)?;
        }
        w.flush()?;
    }
    std::fs::rename(&tmp, path)
}

// Saved checkpoint header with the reader positioned at
// the frontier entries, for streaming expansion.
struct Header {
    out: CoopEnumeration,
    ply: usize,
    count: usize,
    legacy: bool,
    reader: Reader,
}

// Load and validate the header for this exact guide,
// leaving the frontier unread for the caller.
fn load_header(path: &Path, target_file: u8, finish: &[&str]) -> io::Result<Header> {
    // Streaming load: the ninth-stage checkpoint is 1.8 GiB,
    // so the whole file must not sit beside the frontier map.
    let mut r = Reader::open(path)?;
    let magic = r.array::<8>()?;
    let legacy = if &magic == MAGIC {
        false
    } else if &magic == LEGACY_MAGIC {
        true
    } else {
        return Err(invalid("cooperative checkpoint magic mismatch"));
    };
    if r.u8()? != target_file {
        return Err(invalid("cooperative checkpoint target mismatch"));
    }
    let ply = r.u64()? as usize;
    let saved_finish: Vec<String> = (0..r.u64()?)
        .map(|_| r.string())
        .collect::<io::Result<_>>()?;
    if saved_finish.iter().map(String::as_str).collect::<Vec<_>>() != finish {
        return Err(invalid("cooperative checkpoint guide mismatch"));
    }
    let mut out = CoopEnumeration {
        target_file,
        mate_paths: r.u128()?,
        undefined_paths: r.u128()?,
        illegal_paths: r.u128()?,
        capture_unavailable_paths: r.u128()?,
        stalemate_paths: r.u128()?,
        ..CoopEnumeration::default()
    };
    out.states_expanded = r.u64()? as usize;
    out.mate_by_ply = r.usize_map()?;
    out.illegal_by_stage = r.usize_map()?;
    out.mate_by_first = r.str_map()?;
    out.total_by_first = r.str_map()?;
    let count = r.u64()? as usize;
    Ok(Header {
        out,
        ply,
        count,
        legacy,
        reader: r,
    })
}

// Read one frontier entry (legacy v1 converts on load).
fn read_entry(r: &mut Reader, legacy: bool) -> io::Result<(State, u64)> {
    if legacy {
        let mut words = [0u64; 9];
        for word in &mut words {
            *word = r.u64()?;
        }
        let paths = u64::try_from(r.u128()?)
            .map_err(|_| invalid("cooperative checkpoint paths exceed u64"))?;
        Ok((State::from_legacy_words(words), paths))
    } else {
        let mut words = [0u64; 6];
        for word in &mut words {
            *word = r.u64()?;
        }
        Ok((State::from_words(words), r.u64()?))
    }
}

// Load and validate a saved frontier for this exact guide.
fn load(
    path: &Path,
    target_file: u8,
    finish: &[&str],
) -> io::Result<(CoopEnumeration, FastMap<State, u64>, usize)> {
    let mut header = load_header(path, target_file, finish)?;
    let mut frontier: FastMap<State, u64> = FastMap::default();
    frontier.reserve(header.count);
    for _ in 0..header.count {
        let (state, paths) = read_entry(&mut header.reader, header.legacy)?;
        let slot = frontier.entry(state).or_default();
        *slot = slot
            .checked_add(paths)
            .ok_or_else(|| invalid("cooperative checkpoint paths exceed u64"))?;
    }
    if header.reader.has_more()? {
        return Err(invalid("cooperative checkpoint trailing bytes"));
    }
    Ok((header.out, frontier, header.ply))
}
