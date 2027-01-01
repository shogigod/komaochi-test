//! Streaming checkpoint of the fixed king-set tables:
//! header, main TT slots, d=2 TT slots, fallback cache.
//! Written to a sibling temp file, fsynced, renamed over
//! the target, so a kill mid-save keeps the old state.
//! Bounds are exact for their depth, so loading a table
//! from an earlier phase/depth is always sound.
use super::KingSet;
use std::io::{self, BufReader, BufWriter, Read, Write};
const MAGIC: &[u8; 8] = b"KSCHK002";
const MAGIC_V1: &[u8; 8] = b"KSCHK001";
// Algorithm version: bump when bound semantics change.
// v4 = depth-tiered TT (shallow d=3..4, deep d>=5,
// d=2 cache); three table sizes in the header.
// v3 = cross-depth TT bucket placement (key-only hash);
// older files would probe wrong buckets, refused.
// v2 = Unknown never cached as disproven (A3c). v1 files
// load with a warning: Unknown was unreachable in the
// production path (unlimited legacy solver), so v1
// bounds stand, but the reuse is never silent.
const ALGO_VERSION: u32 = 4;
impl KingSet {
    pub(crate) fn fallback_record(&mut self, key: (u64, u64), bound: u32, proven: bool) {
        // Bounded memo: past the cap, new keys are dropped
        // (recompute later), existing bounds still tighten.
        // Dropping a bound is always sound.
        let len = self.fallback_cache.len();
        use std::collections::hash_map::Entry;
        let e = match self.fallback_cache.entry(key) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(v) if len < self.fallback_cache_cap => v.insert((u32::MAX, -1)),
            Entry::Vacant(_) => return,
        };
        if proven { e.0 = e.0.min(bound); } else { e.1 = e.1.max(bound as i64); }
    }

    /// Periodic save every `interval` w_node calls (0 = off).
    /// The legacy fallback solver checkpoints its own table
    /// to `<path>.legacy` every 2M legacy nodes (periodic
    /// saves inside its search): fallback work was ~90% of
    /// enumeration wall time and previously died with the
    /// process, making every restart re-derive it.
    pub fn set_checkpoint(&mut self, path: std::path::PathBuf, interval: u64) {
        let mut legacy_os = path.as_os_str().to_owned(); legacy_os.push(".legacy");
        self.legacy.checkpoint_path = Some(std::path::PathBuf::from(legacy_os));
        self.legacy.checkpoint_interval = 2_000_000;
        self.legacy.checkpoint_min_secs = 60;
        self.checkpoint_path = Some(path);
        self.checkpoint_interval = interval;
        self.last_checkpoint_calls = self.stats.calls;
    }
    pub fn save_checkpoint(&self) -> io::Result<()> {
        let Some(path) = &self.checkpoint_path else { return Ok(()) };
        // Align legacy bounds with this save; each file is
        // renamed atomically, so a kill keeps both old copies
        // or one new one, never a torn file. A shrink refusal
        // inside legacy save is logged there, not fatal here.
        if let Err(e) = self.legacy.save_checkpoint() {
            eprintln!("legacy checkpoint save failed: {e}");
        }
        let mut tmp_os = path.as_os_str().to_owned(); tmp_os.push(".tmp"); let tmp = std::path::PathBuf::from(tmp_os);
        {
            let mut out = BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?);
            out.write_all(MAGIC)?;
            out.write_all(&ALGO_VERSION.to_le_bytes())?;
            out.write_all(&(self.tt.capacity_bytes() as u64).to_le_bytes())?;
            out.write_all(&(self.tt_deep.capacity_bytes() as u64).to_le_bytes())?;
            out.write_all(&(self.tt_d2.capacity_bytes() as u64).to_le_bytes())?;
            self.tt.save(&mut out)?;
            self.tt_deep.save(&mut out)?;
            self.tt_d2.save(&mut out)?;
            let nrec: u64 = self.fallback_cache.values().map(|&(ub, lb)| (ub != u32::MAX) as u64 + (lb >= 0) as u64).sum();
            out.write_all(&nrec.to_le_bytes())?;
            let mut buf = Vec::with_capacity(1 << 20);
            // Expand (ub,lb) to legacy 18B records for
            // checkpoint-format compatibility.
            for (&k, &(ub, lb)) in &self.fallback_cache {
                for (d, v) in [(ub, true), (lb.max(0) as u32, false)] {
                    if (v && ub == u32::MAX) || (!v && lb < 0) { continue; }
                    buf.extend_from_slice(&k.0.to_le_bytes());
                    buf.extend_from_slice(&k.1.to_le_bytes());
                    buf.push(d.min(255) as u8); buf.push(v as u8);
                    if buf.len() >= (1 << 20) { out.write_all(&buf)?; buf.clear(); }
                }
            }
            out.write_all(&buf)?;
            out.flush()?;
            out.get_ref().sync_all()?;
        }
        std::fs::rename(&tmp, path)?;
        if let Some(dir) = path.parent() {
            if let Ok(d) = std::fs::File::open(dir) { let _ = d.sync_all(); }
        }
        Ok(())
    }
    /// Load if the file exists; sizes must match the
    /// configured tables (use a distinct path per config).
    pub fn load_checkpoint(&mut self) -> io::Result<bool> {
        let Some(path) = self.checkpoint_path.clone() else { return Ok(false) };
        // Legacy bounds are sound for their positions/depths
        // regardless of the king-set tables, so load them
        // even on a fresh king-set checkpoint. Corrupt legacy
        // file is a loud error, never silent fresh start.
        self.legacy.load_checkpoint()?;
        if !path.exists() { return Ok(false); }
        let mut inp = BufReader::with_capacity(1 << 20, std::fs::File::open(&path)?);
        let mut magic = [0u8; 8];
        inp.read_exact(&mut magic)?;
        let header_len = if &magic == MAGIC {
            let mut v = [0u8; 4]; inp.read_exact(&mut v)?;
            let version = u32::from_le_bytes(v);
            if version != ALGO_VERSION {
                return Err(io::Error::new(io::ErrorKind::InvalidData,
                    format!("kingset checkpoint algo version {version} != {ALGO_VERSION}; refusing reuse")));
            }
            36usize
        } else if &magic == MAGIC_V1 {
            return Err(io::Error::new(io::ErrorKind::InvalidData,
                "kingset checkpoint v1 predates cross-depth TT placement; refusing reuse"));
        } else if false {
            24usize
        } else {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad kingset checkpoint magic"));
        };
        let mut sizes = [0u8; 24];
        inp.read_exact(&mut sizes)?;
        let main = u64::from_le_bytes(sizes[0..8].try_into().unwrap()) as usize;
        let deep = u64::from_le_bytes(sizes[8..16].try_into().unwrap()) as usize;
        let d2 = u64::from_le_bytes(sizes[16..24].try_into().unwrap()) as usize;
        if main != self.tt.capacity_bytes() || deep != self.tt_deep.capacity_bytes()
            || d2 != self.tt_d2.capacity_bytes() {
            return Err(io::Error::new(io::ErrorKind::InvalidData,
                format!("kingset checkpoint tt sizes {main}/{deep}/{d2} != configured {}/{}/{}",
                    self.tt.capacity_bytes(), self.tt_deep.capacity_bytes(),
                    self.tt_d2.capacity_bytes())));
        }
        self.tt.load(&mut inp)?;
        self.tt_deep.load(&mut inp)?;
        self.tt_d2.load(&mut inp)?;
        let mut n = [0u8; 8]; inp.read_exact(&mut n)?;
        let count = u64::from_le_bytes(n) as usize;
        self.fallback_cache.clear();
        // Stream records in chunks (never a count*18 buffer:
        // that alone was ~200MB at 11.1M records). When the
        // cache cap binds, keep proven records first, then
        // deepest disproofs: two passes over the file, the
        // first only histogramming (proven, depth).
        let rec_offset = header_len + main + deep + d2 + 8;
        let cap = self.fallback_cache_cap;
        let mut keep: Option<(bool, u8)> = None; // (proven, min depth) threshold
        if count > cap {
            let mut hist = [[0usize; 256]; 2];
            stream_records(&mut inp, count, |_, d, v| hist[v as usize][d as usize] += 1)?;
            let mut budget = cap;
            'outer: for v in [true, false] {
                for d in (0..=255u8).rev() {
                    let c = hist[v as usize][d as usize];
                    if c > budget { keep = Some((v, d)); break 'outer; }
                    budget -= c;
                }
            }
            use std::io::Seek;
            inp.seek(io::SeekFrom::Start(rec_offset as u64))?;
        }
        let mut ks = std::mem::take(&mut self.fallback_cache);
        let cap_now = self.fallback_cache_cap;
        let mut record = |k: (u64, u64), d: u8, v: bool| {
            if let Some((kv, kd)) = keep {
                let above = (v && !kv) || (v == kv && d > kd);
                if !above && !(v == kv && d == kd) { return; }
            }
            let len = ks.len();
            use std::collections::hash_map::Entry;
            let e = match ks.entry(k) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) if len < cap_now => e.insert((u32::MAX, -1)),
                Entry::Vacant(_) => return,
            };
            if v { e.0 = e.0.min(d as u32); } else { e.1 = e.1.max(d as i64); }
        };
        stream_records(&mut inp, count, |k, d, v| record(k, d, v))?;
        self.fallback_cache = ks;
        eprintln!("kingset checkpoint fallback_cache loaded={} cap={} records={count}",
            self.fallback_cache.len(), self.fallback_cache_cap);
        Ok(true)
    }
}

// Stream 18-byte fallback records in bounded chunks.
fn stream_records<R: Read>(
    inp: &mut R, count: usize, mut f: impl FnMut((u64, u64), u8, bool),
) -> io::Result<()> {
    let mut buf = vec![0u8; 18 * 65536];
    let mut remaining = count;
    while remaining > 0 {
        let take = remaining.min(65536);
        inp.read_exact(&mut buf[..take * 18])?;
        for rec in buf[..take * 18].chunks_exact(18) {
            let k = (u64::from_le_bytes(rec[0..8].try_into().unwrap()),
                     u64::from_le_bytes(rec[8..16].try_into().unwrap()));
            f(k, rec[16], rec[17] != 0);
        }
        remaining -= take;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{KingSet, KingSetConfig};
    // Cap binds new keys only; existing bounds tighten.
    // Legacy capacity config is applied to the table at
    // construction (was silently ignored on the loaded
    // path, allocating the 20M-entry default table).
    #[test]
    fn fallback_cap_and_legacy_sync() {
        let cfg = KingSetConfig {
            main_tt_bytes: 160 * 64, deep_tt_bytes: 160 * 64, d2_tt_bytes: 160 * 64,
            legacy_table_capacity: 4_194_304, fallback_cache_cap: 10, checkpoint_secs: 120, set_cover: true, set_cover_min_d: 4, hand_dominance: true, safe_d1: true, cross_depth_tt: true,
        };
        let mut ks = KingSet::with_config(cfg);
        assert_eq!(ks.legacy_table_max_entries(), 4_194_304);
        for i in 0..100u64 { ks.fallback_record((i, i), 5, false); }
        assert_eq!(ks.fallback_cache_len(), 10);
        ks.fallback_record((0, 0), 9, false);
        assert_eq!(ks.fallback_cache_len(), 10);
        assert_eq!(ks.fallback_cache[&(0, 0)].1, 9, "existing bound tightens past cap");
    }
    // v2 save/load roundtrip; a hand-built v1 file still
    // loads (with warning); unknown magic/version refuse.
    #[test]
    fn checkpoint_algo_version() {
        let cfg = KingSetConfig {
            main_tt_bytes: 160 * 64, deep_tt_bytes: 160 * 64, d2_tt_bytes: 160 * 64,
            legacy_table_capacity: 4096, fallback_cache_cap: 10, checkpoint_secs: 120, set_cover: true, set_cover_min_d: 4, hand_dominance: true, safe_d1: true, cross_depth_tt: true,
        };
        let base = std::env::temp_dir()
            .join(format!("kschk-ver-{}", std::process::id()));
        let mut ks = KingSet::with_config(cfg);
        ks.set_checkpoint(base.clone(), 0);
        ks.fallback_record((7, 9), 5, false);
        ks.save_checkpoint().unwrap();
        let bytes = std::fs::read(&base).unwrap();
        assert_eq!(&bytes[..8], b"KSCHK002");
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 4);
        let mut ks2 = KingSet::with_config(cfg);
        ks2.set_checkpoint(base.clone(), 0);
        assert!(ks2.load_checkpoint().unwrap());
        assert_eq!(ks2.fallback_cache_len(), 1);
        // Strip version field + v1 magic: same payload.
        let mut v1 = b"KSCHK001".to_vec();
        v1.extend_from_slice(&bytes[12..]);
        std::fs::write(&base, &v1).unwrap();
        let mut ks3 = KingSet::with_config(cfg);
        ks3.set_checkpoint(base.clone(), 0);
        assert!(ks3.load_checkpoint().is_err(), "v1 refused: TT placement changed");
        // Future version refuses reuse loudly.
        let mut bad = bytes.clone();
        bad[8] = 99;
        std::fs::write(&base, &bad).unwrap();
        let mut ks4 = KingSet::with_config(cfg);
        ks4.set_checkpoint(base.clone(), 0);
        assert!(ks4.load_checkpoint().is_err());
        let _ = std::fs::remove_file(&base);
    }
    // Legacy fallback table checkpoints alongside: set_checkpoint
    // wires <path>.legacy + node interval, save writes it,
    // load reads it back (missing file = zero, not an error).
    #[test]
    fn legacy_checkpoint_wiring() {
        let cfg = KingSetConfig {
            main_tt_bytes: 160 * 64, deep_tt_bytes: 160 * 64, d2_tt_bytes: 160 * 64,
            legacy_table_capacity: 4096, fallback_cache_cap: 10, checkpoint_secs: 120, set_cover: true, set_cover_min_d: 4, hand_dominance: true, safe_d1: true, cross_depth_tt: true,
        };
        let base = std::env::temp_dir()
            .join(format!("kschk-legacy-{}", std::process::id()));
        let legacy = std::path::PathBuf::from(
            format!("{}.legacy", base.display()));
        let _ = std::fs::remove_file(&legacy);
        let mut ks = KingSet::with_config(cfg);
        ks.set_checkpoint(base.clone(), 0);
        assert_eq!(ks.legacy.checkpoint_path.as_deref(), Some(legacy.as_path()));
        assert_eq!(ks.legacy.checkpoint_interval, 2_000_000);
        assert_eq!(ks.legacy.checkpoint_min_secs, 60);
        assert_eq!(ks.checkpoint_secs, 120);
        assert!(!ks.load_checkpoint().unwrap(), "fresh: no king-set file");
        ks.save_checkpoint().unwrap();
        assert!(legacy.exists(), "legacy checkpoint written");
        let mut ks2 = KingSet::with_config(cfg);
        ks2.set_checkpoint(base.clone(), 0);
        assert!(ks2.load_checkpoint().unwrap());
        let _ = std::fs::remove_file(&base);
        let _ = std::fs::remove_file(&legacy);
    }
}
