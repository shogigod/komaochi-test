//! Streaming checkpoint of the fixed king-set tables:
//! header, main TT slots, d=2 TT slots, fallback cache.
//! Written to a sibling temp file, fsynced, renamed over
//! the target, so a kill mid-save keeps the old state.
//! Bounds are exact for their depth, so loading a table
//! from an earlier phase/depth is always sound.
use super::KingSet;
use std::io::{self, BufReader, BufWriter, Read, Write};
const MAGIC: &[u8; 8] = b"KSCHK001";
impl KingSet {
    pub(crate) fn fallback_record(&mut self, key: (u64, u64), bound: u32, proven: bool) {
        let e = self.fallback_cache.entry(key).or_insert((u32::MAX, -1));
        if proven { e.0 = e.0.min(bound); } else { e.1 = e.1.max(bound as i64); }
    }

    /// Periodic save every `interval` w_node calls (0 = off).
    pub fn set_checkpoint(&mut self, path: std::path::PathBuf, interval: u64) {
        self.checkpoint_path = Some(path);
        self.checkpoint_interval = interval;
        self.last_checkpoint_calls = self.stats.calls;
    }
    pub fn save_checkpoint(&self) -> io::Result<()> {
        let Some(path) = &self.checkpoint_path else { return Ok(()) };
        let mut tmp_os = path.as_os_str().to_owned(); tmp_os.push(".tmp"); let tmp = std::path::PathBuf::from(tmp_os);
        {
            let mut out = BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?);
            out.write_all(MAGIC)?;
            out.write_all(&(self.tt.capacity_bytes() as u64).to_le_bytes())?;
            out.write_all(&(self.tt_d2.capacity_bytes() as u64).to_le_bytes())?;
            self.tt.save(&mut out)?;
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
        if !path.exists() { return Ok(false); }
        let mut inp = BufReader::with_capacity(1 << 20, std::fs::File::open(&path)?);
        let mut head = [0u8; 24];
        inp.read_exact(&mut head)?;
        if &head[..8] != MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad kingset checkpoint magic"));
        }
        let main = u64::from_le_bytes(head[8..16].try_into().unwrap()) as usize;
        let d2 = u64::from_le_bytes(head[16..24].try_into().unwrap()) as usize;
        if main != self.tt.capacity_bytes() || d2 != self.tt_d2.capacity_bytes() {
            return Err(io::Error::new(io::ErrorKind::InvalidData,
                format!("kingset checkpoint tt sizes {main}/{d2} != configured {}/{}",
                    self.tt.capacity_bytes(), self.tt_d2.capacity_bytes())));
        }
        self.tt.load(&mut inp)?;
        self.tt_d2.load(&mut inp)?;
        let mut n = [0u8; 8]; inp.read_exact(&mut n)?;
        let count = u64::from_le_bytes(n) as usize;
        self.fallback_cache.clear();
        let mut raw = vec![0u8; count * 18];
        inp.read_exact(&mut raw)?;
        for rec in raw.chunks_exact(18) {
            let k = (u64::from_le_bytes(rec[0..8].try_into().unwrap()),
                     u64::from_le_bytes(rec[8..16].try_into().unwrap()));
            self.fallback_record(k, rec[16] as u32, rec[17] != 0);
        }
        Ok(true)
    }
}
