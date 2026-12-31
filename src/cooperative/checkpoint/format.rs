//! Checkpoint serialisation primitives and header writer.

use super::{CoopEnumeration, MAGIC};
use std::collections::BTreeMap;
use std::io::{self, Write};

// Checkpoint header: everything before the frontier count.
// Small (maps hold one entry per ply, stage or first move),
// so the sharded writer can build it in memory and patch
// the count in after streaming the deduplicated shards.
pub(super) fn write_header(
    w: &mut impl Write,
    target_file: u8,
    finish: &[&str],
    out: &CoopEnumeration,
    ply: usize,
) -> io::Result<()> {
    w.write_all(MAGIC)?;
    w.write_all(&[target_file])?;
    put_u64(w, ply as u64)?;
    put_u64(w, finish.len() as u64)?;
    for template in finish {
        put_str(w, template)?;
    }
    for value in [
        out.mate_paths,
        out.undefined_paths,
        out.illegal_paths,
        out.capture_unavailable_paths,
        out.stalemate_paths,
    ] {
        put_u128(w, value)?;
    }
    put_u64(w, out.states_expanded as u64)?;
    put_usize_map(w, &out.mate_by_ply)?;
    put_usize_map(w, &out.illegal_by_stage)?;
    put_str_map(w, &out.mate_by_first)?;
    put_str_map(w, &out.total_by_first)
}

pub(super) fn put_u64(w: &mut impl Write, value: u64) -> io::Result<()> {
    w.write_all(&value.to_le_bytes())
}
pub(super) fn put_u128(w: &mut impl Write, value: u128) -> io::Result<()> {
    w.write_all(&value.to_le_bytes())
}
pub(super) fn put_str(w: &mut impl Write, value: &str) -> io::Result<()> {
    put_u64(w, value.len() as u64)?;
    w.write_all(value.as_bytes())
}
pub(super) fn put_usize_map(w: &mut impl Write, map: &BTreeMap<usize, u128>) -> io::Result<()> {
    put_u64(w, map.len() as u64)?;
    for (key, value) in map {
        put_u64(w, *key as u64)?;
        put_u128(w, *value)?;
    }
    Ok(())
}
pub(super) fn put_str_map(w: &mut impl Write, map: &BTreeMap<String, u128>) -> io::Result<()> {
    put_u64(w, map.len() as u64)?;
    for (key, value) in map {
        put_str(w, key)?;
        put_u128(w, *value)?;
    }
    Ok(())
}
