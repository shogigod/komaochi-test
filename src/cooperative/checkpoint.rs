//! Stage-boundary checkpoint for cooperative enumeration.
//!
//! The eighth finishing stage took 298.53 s in one process
//! and a ninth extrapolates past one 10-minute slot, so the
//! frontier plus accumulators are saved after every stage
//! (one uwate reply and guide move, two plies) and a later
//! process resumes from the saved frontier. A crash or slot
//! end loses at most the stage in flight. Writes go to a
//! sibling temp file and rename over the checkpoint, so a
//! crash mid-write leaves the old checkpoint or the new
//! one, never a torn file. The guide (target file and
//! finishing templates) is stored and checked on resume:
//! resuming a different guide from a saved frontier would
//! silently mix two enumerations.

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

// Outcome of one checkpointed run: the counts so far,
// whether the enumeration is complete, and where the
// saved frontier resumes (next ply, frontier size).
#[derive(Clone, Debug)]
pub struct CoopCheckpointOutcome {
    // Counts accumulated up to the saved frontier.
    pub enumeration: CoopEnumeration,
    // True when the frontier is exhausted.
    pub complete: bool,
    // Ply the next run resumes at.
    pub next_ply: usize,
    // Distinct states in the saved frontier.
    pub frontier_states: usize,
}

const MAGIC: &[u8; 8] = b"KCOOPCK2";
const LEGACY_MAGIC: &[u8; 8] = b"KCOOPCK1";
// Saved frontiers above this many states expand sharded.
const SHARD_THRESHOLD: usize = 2_000_000;

// Run the enumeration, checkpointing after each stage.
// `max_stages` bounds stages expanded in this call, so a
// caller with a time budget stops at a stage boundary
// with the checkpoint already saved; `None` runs to the
// end. Without a checkpoint path this is the plain
// enumeration and `max_stages` must be `None`.
pub(crate) fn run_enumeration(
    target_file: u8,
    finish: &[&str],
    checkpoint: Option<(&Path, Option<usize>)>,
) -> io::Result<CoopCheckpointOutcome> {
    // Codes 0 (far edge), 10 (king file) and 11
    // (per-position undefendable file) choose the sideways
    // file at stage 5.
    assert!(
        target_file == 0
            || target_file == 10
            || target_file == 11
            || ((1..=9).contains(&target_file) && target_file != 7)
    );
    assert!(finish.len() <= 9, "guide must end within 32 plies");
    // Large saved frontiers expand sharded (streaming input,
    // successors spilled to disk shards) instead of loading
    // both frontier maps (the ply-22 OOM), one stage per
    // iteration; a shrunken frontier continues in memory.
    let mut stage_budget = checkpoint.and_then(|(_, max)| max).unwrap_or(usize::MAX);
    assert!(stage_budget > 0, "stage budget must be positive");
    if let Some((path, _)) = checkpoint {
        while path.exists() {
            let header = load_header(path, target_file, finish)?;
            if header.count <= SHARD_THRESHOLD {
                break;
            }
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1);
            let outcome = sharded::sharded_stage(path, target_file, finish, header, threads)?;
            stage_budget -= 1;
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
    let max_stages = stage_budget;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let mut stages_done = 0usize;
    while !frontier.is_empty() && ply < 32 && stages_done < max_stages {
        out.states_expanded += frontier.len();
        let mut states: Vec<(State, u64)> = frontier.into_iter().collect();
        // Waves of one chunk per thread, merged before the
        // next wave: holding every chunk map at once
        // OOM-killed the eighth-stage enumeration.
        // Many small chunks: a wave holds one chunk map per
        // thread, so smaller chunks shrink the chunk maps
        // coexisting with the state vector and next map.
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
        }
    }
    Ok(CoopCheckpointOutcome {
        complete: frontier.is_empty() || ply >= 32,
        next_ply: ply,
        frontier_states: frontier.len(),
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

// Read one frontier entry. Version 1 stored nine-word dense
// keys and u128 path counts; version 2 stores six-word
// sparse keys and u64 counts. Legacy entries convert on
// load, so a saved frontier resumes in place.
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
