//! Sharded frontier expansion for large checkpoints.
//!
//! The ply-22 bishop-insertion frontier (18,737,217 states)
//! OOM-killed twice: the loaded frontier map, the collected
//! state vector, the next frontier map and the chunk maps
//! coexist. Here the input frontier streams from the
//! checkpoint in chunks, each chunk expands and deduplicates
//! in its own map as before, and successor entries append to
//! on-disk shard files chosen by successor hash, so every
//! duplicate of a state lands in the same shard. Then one
//! shard at a time is read, sorted, deduplicated and
//! streamed into the next checkpoint. Peak memory is one
//! wave of chunk maps plus one shard, independent of the
//! frontier size. The original checkpoint is replaced only
//! by the final rename, so a crash mid-stage leaves it
//! intact; leftover shard files are truncated on rerun.

use super::super::expand::{expand_chunk, merge_counts};
use super::format::write_header;
use super::reader::invalid;
use super::{CoopCheckpointOutcome, Header, read_entry};
use crate::cooperative::{FxHasher, State};
use std::hash::{Hash, Hasher};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

// Successor shards: enough that one shard fits easily,
// few enough that buffered writers stay small.
const SHARDS: usize = 64;
// Input states per chunk: chunk successor maps stay in the
// tens of megabytes while still deduplicating locally.
const CHUNK: usize = 131_072;
// Serialised successor entry: six key words plus paths.
const ENTRY: usize = 56;

// Shard file beside the checkpoint.
fn shard_path(checkpoint: &Path, shard: usize) -> PathBuf {
    PathBuf::from(format!("{}.shard{shard}", checkpoint.display()))
}

// Shard index for a successor state, by its hash.
fn shard_of(state: State) -> usize {
    let mut hasher = FxHasher::default();
    state.hash(&mut hasher);
    (hasher.finish() % SHARDS as u64) as usize
}

// Sort entries by state and merge duplicates in place,
// summing path counts; returns the deduplicated length.
fn dedup(entries: &mut [(State, u64)]) -> usize {
    entries.sort_unstable_by_key(|entry| entry.0);
    let mut kept = 0usize;
    for read in 0..entries.len() {
        if kept > 0 && entries[kept - 1].0 == entries[read].0 {
            entries[kept - 1].1 = entries[kept - 1]
                .1
                .checked_add(entries[read].1)
                .expect("frontier paths fit u64");
        } else {
            entries[kept] = entries[read];
            kept += 1;
        }
    }
    kept
}

// Expand one stage from a streamed checkpoint frontier and
// write the next checkpoint, never holding either frontier
// whole in memory.
pub(super) fn sharded_stage(
    checkpoint: &Path,
    target_file: u8,
    finish: &[&str],
    mut header: Header,
    threads: usize,
) -> io::Result<CoopCheckpointOutcome> {
    let mut writers: Vec<BufWriter<std::fs::File>> = (0..SHARDS)
        .map(|shard| {
            Ok(BufWriter::with_capacity(
                1 << 16,
                std::fs::File::create(shard_path(checkpoint, shard))?,
            ))
        })
        .collect::<io::Result<_>>()?;
    // Stream input in waves of one chunk per thread.
    let mut remaining = header.count;
    while remaining > 0 {
        let mut parts: Vec<Vec<(State, u64)>> = Vec::new();
        while parts.len() < threads && remaining > 0 {
            let size = CHUNK.min(remaining);
            let mut chunk = Vec::with_capacity(size);
            for _ in 0..size {
                chunk.push(read_entry(&mut header.reader, header.legacy)?);
            }
            remaining -= size;
            parts.push(chunk);
        }
        let ply = header.ply;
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
        // Append chunk successors to their hash shards.
        for (next, counts) in results {
            merge_counts(&mut header.out, counts);
            for (state, paths) in next {
                let mut buf = [0u8; ENTRY];
                for (slot, word) in buf
                    .as_chunks_mut::<8>()
                    .0
                    .iter_mut()
                    .zip(state.words().iter().chain([paths].iter()))
                {
                    slot.copy_from_slice(&word.to_le_bytes());
                }
                writers[shard_of(state)].write_all(&buf)?;
            }
        }
    }
    if header.reader.has_more()? {
        return Err(invalid("cooperative checkpoint trailing bytes"));
    }
    for writer in &mut writers {
        writer.flush()?;
    }
    drop(writers);
    header.out.states_expanded += header.count;
    let ply = header.ply + 2;
    // Next checkpoint: header, placeholder count, then the
    // deduplicated shards streamed in; count patched after.
    let mut tmp = checkpoint.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut head: Vec<u8> = Vec::new();
    write_header(&mut head, target_file, finish, &header.out, ply)?;
    let count_at = head.len() as u64;
    let mut frontier_states = 0usize;
    {
        let mut w = BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?);
        w.write_all(&head)?;
        w.write_all(&0u64.to_le_bytes())?;
        for shard in 0..SHARDS {
            let path = shard_path(checkpoint, shard);
            let bytes = std::fs::metadata(&path)?.len() as usize;
            if !bytes.is_multiple_of(ENTRY) {
                return Err(invalid("cooperative shard truncated"));
            }
            let mut entries: Vec<(State, u64)> = Vec::with_capacity(bytes / ENTRY);
            let mut r = BufReader::with_capacity(1 << 20, std::fs::File::open(&path)?);
            let mut buf = [0u8; ENTRY];
            for _ in 0..bytes / ENTRY {
                r.read_exact(&mut buf)?;
                let mut words = [0u64; 6];
                for (word, slot) in words.iter_mut().zip(buf.as_chunks::<8>().0.iter()) {
                    *word = u64::from_le_bytes(*slot);
                }
                let paths = u64::from_le_bytes(buf[48..].try_into().unwrap());
                entries.push((State::from_words(words), paths));
            }
            let kept = dedup(&mut entries);
            for (state, paths) in &entries[..kept] {
                for word in state.words() {
                    w.write_all(&word.to_le_bytes())?;
                }
                w.write_all(&paths.to_le_bytes())?;
            }
            frontier_states += kept;
            std::fs::remove_file(&path)?;
        }
        w.flush()?;
    }
    // Patch the frontier count into the placeholder.
    let mut file = std::fs::OpenOptions::new().write(true).open(&tmp)?;
    file.seek(SeekFrom::Start(count_at))?;
    file.write_all(&(frontier_states as u64).to_le_bytes())?;
    drop(file);
    std::fs::rename(&tmp, checkpoint)?;
    Ok(CoopCheckpointOutcome {
        complete: frontier_states == 0 || ply >= 32,
        next_ply: ply,
        frontier_states,
        stages_done: 1,
        enumeration: header.out,
    })
}

#[cfg(test)]
mod tests {
    use super::{dedup, shard_of};
    use crate::cooperative::State;

    // Dedup merges equal states across the whole shard and
    // sums their path counts, keeping distinct states.
    #[test]
    fn dedup_sums_duplicate_states() {
        let pos = crate::handicap("10").expect("10-piece handicap");
        let a = State::pack(&pos, 7, false, 1);
        let b = State::pack(&pos, 8, false, 1);
        let mut entries = vec![(b, 3), (a, 5), (b, 4), (a, 6), (b, 1)];
        let kept = dedup(&mut entries);
        assert_eq!(kept, 2);
        let mut got = entries[..kept].to_vec();
        got.sort_unstable_by_key(|entry| entry.1);
        assert_eq!(got, vec![(b, 8), (a, 11)]);
        // Equal states always choose the same shard.
        assert_eq!(shard_of(a), shard_of(State::pack(&pos, 7, false, 1)));
    }
}
