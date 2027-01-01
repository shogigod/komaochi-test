//! Both-optimal enumeration state and its checkpoint.
//! The TT checkpoint alone cannot resume enumeration:
//! computed adjacency, line counts, and bounds would be
//! lost on every VM restart/OOM kill. They are saved
//! atomically beside the TT checkpoint as
//! `<checkpoint>.enum` (.tmp + fsync + rename, previous
//! file hardlinked to `.enum.bak`), with magic, start
//! position, DTM, and an FNV-1a trailer; a corrupt or
//! mismatched file is a loud error, never a fresh start.
use super::KingSet;
use crate::{FastBuildHasher, Move, Position, position_hash};
use std::collections::HashMap;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::time::Instant;

const MAGIC: &[u8; 8] = b"KSENUM01";

pub(crate) struct EnumState {
    pub(crate) started: Instant,
    pub(crate) last_log: Instant,
    pub(crate) last_ckpt: Instant,
    pub(crate) last_bounds_save: Instant,
    pub(crate) mate_calls: u64,
    pub(crate) computed: u64,
    pub(crate) saved_adj: usize,
    pub(crate) start_key: (u64, u64),
    pub(crate) dtm: u32,
    // Exact-orientation key -> optimal moves (orientation-
    // specific, never canonical: see optimal.rs A1b fix).
    pub(crate) adj: HashMap<((u64, u64), u32), Vec<Move>, FastBuildHasher>,
    // Canonical key -> (proven within ub, disproven within lb).
    pub(crate) bounds: HashMap<(u64, u64), (u32, i64), FastBuildHasher>,
    // Canonical key + remaining -> both-optimal line count.
    pub(crate) counts: HashMap<((u64, u64), u32), u128, FastBuildHasher>,
}

impl EnumState {
    pub(crate) fn new(start: &Position, dtm: u32) -> Self {
        let now = Instant::now();
        Self {
            started: now, last_log: now, last_ckpt: now, last_bounds_save: now,
            mate_calls: 0, computed: 0, saved_adj: 0,
            start_key: position_hash(start).normal, dtm,
            adj: HashMap::default(), bounds: HashMap::default(),
            counts: HashMap::default(),
        }
    }
}

// FNV-1a 64 streaming hash for the checkpoint trailer.
struct HashWriter<W: Write> { inner: W, hash: u64, bytes: u64 }
impl<W: Write> Write for HashWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        for &b in buf {
            self.hash = (self.hash ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.bytes += buf.len() as u64;
        self.inner.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> { self.inner.flush() }
}
struct HashReader<R: Read> { inner: R, hash: u64 }
impl<R: Read> HashReader<R> {
    fn exact(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.inner.read_exact(buf)?;
        for &b in buf.iter() {
            self.hash = (self.hash ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
        Ok(())
    }
    fn u32(&mut self) -> io::Result<u32> {
        let mut b = [0u8; 4]; self.exact(&mut b)?; Ok(u32::from_le_bytes(b))
    }
    fn u64(&mut self) -> io::Result<u64> {
        let mut b = [0u8; 8]; self.exact(&mut b)?; Ok(u64::from_le_bytes(b))
    }
    fn i64(&mut self) -> io::Result<i64> {
        let mut b = [0u8; 8]; self.exact(&mut b)?; Ok(i64::from_le_bytes(b))
    }
    fn u128(&mut self) -> io::Result<u128> {
        let mut b = [0u8; 16]; self.exact(&mut b)?; Ok(u128::from_le_bytes(b))
    }
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("enum checkpoint: {msg}"))
}

impl KingSet {
    fn enum_checkpoint_path(&self) -> Option<std::path::PathBuf> {
        self.checkpoint_path.as_ref().map(|p| {
            let mut s = p.as_os_str().to_owned();
            s.push(".enum");
            std::path::PathBuf::from(s)
        })
    }

    /// Save enumeration state atomically. Returns
    /// (bytes written, seconds) or None without a
    /// checkpoint path. Previous file kept as `.enum.bak`.
    pub(crate) fn save_enum_state(&self, st: &EnumState) -> io::Result<Option<(u64, f64)>> {
        let Some(path) = self.enum_checkpoint_path() else { return Ok(None) };
        let t = Instant::now();
        let mut tmp_os = path.as_os_str().to_owned();
        tmp_os.push(".tmp");
        let tmp = std::path::PathBuf::from(tmp_os);
        let bytes = {
            let file = std::fs::File::create(&tmp)?;
            let mut out = HashWriter {
                inner: BufWriter::with_capacity(1 << 20, file),
                hash: 0xcbf2_9ce4_8422_2325, bytes: 0,
            };
            out.write_all(MAGIC)?;
            out.write_all(&st.dtm.to_le_bytes())?;
            out.write_all(&st.start_key.0.to_le_bytes())?;
            out.write_all(&st.start_key.1.to_le_bytes())?;
            out.write_all(&(st.adj.len() as u64).to_le_bytes())?;
            out.write_all(&(st.bounds.len() as u64).to_le_bytes())?;
            out.write_all(&(st.counts.len() as u64).to_le_bytes())?;
            let mut buf = Vec::with_capacity(1 << 20);
            for (&(k, rem), moves) in &st.adj {
                buf.extend_from_slice(&k.0.to_le_bytes());
                buf.extend_from_slice(&k.1.to_le_bytes());
                buf.extend_from_slice(&rem.to_le_bytes());
                buf.extend_from_slice(&(moves.len() as u32).to_le_bytes());
                for mv in moves { buf.extend_from_slice(&mv.packed().to_le_bytes()); }
                if buf.len() >= (1 << 20) { out.write_all(&buf)?; buf.clear(); }
            }
            for (&k, &(ub, lb)) in &st.bounds {
                buf.extend_from_slice(&k.0.to_le_bytes());
                buf.extend_from_slice(&k.1.to_le_bytes());
                buf.extend_from_slice(&ub.to_le_bytes());
                buf.extend_from_slice(&lb.to_le_bytes());
                if buf.len() >= (1 << 20) { out.write_all(&buf)?; buf.clear(); }
            }
            for (&(k, rem), &count) in &st.counts {
                buf.extend_from_slice(&k.0.to_le_bytes());
                buf.extend_from_slice(&k.1.to_le_bytes());
                buf.extend_from_slice(&rem.to_le_bytes());
                buf.extend_from_slice(&count.to_le_bytes());
                if buf.len() >= (1 << 20) { out.write_all(&buf)?; buf.clear(); }
            }
            out.write_all(&buf)?;
            let hash = out.hash;
            let bytes = out.bytes + 8;
            out.inner.write_all(&hash.to_le_bytes())?;
            out.inner.flush()?;
            out.inner.get_ref().sync_all()?;
            bytes
        };
        if path.exists() {
            let mut bak_os = path.as_os_str().to_owned();
            bak_os.push(".bak");
            let bak = std::path::PathBuf::from(bak_os);
            let _ = std::fs::remove_file(&bak);
            let _ = std::fs::hard_link(&path, &bak);
        }
        std::fs::rename(&tmp, &path)?;
        if let Some(dir) = path.parent() {
            if let Ok(d) = std::fs::File::open(dir) { let _ = d.sync_all(); }
        }
        Ok(Some((bytes, t.elapsed().as_secs_f64())))
    }

    /// Load enumeration state for (start, dtm) if a
    /// checkpoint file exists. Corrupt, truncated, or
    /// start/DTM-mismatched files are loud errors.
    pub(crate) fn load_enum_state(
        &self, start: &Position, dtm: u32,
    ) -> io::Result<Option<EnumState>> {
        let Some(path) = self.enum_checkpoint_path() else { return Ok(None) };
        if !path.exists() { return Ok(None) }
        let file = std::fs::File::open(&path)?;
        let mut inp = HashReader {
            inner: BufReader::with_capacity(1 << 20, file),
            hash: 0xcbf2_9ce4_8422_2325,
        };
        let mut magic = [0u8; 8];
        inp.exact(&mut magic)?;
        if &magic != MAGIC { return Err(bad("bad magic")); }
        let file_dtm = inp.u32()?;
        let start_key = (inp.u64()?, inp.u64()?);
        if file_dtm != dtm || start_key != position_hash(start).normal {
            return Err(bad(&format!(
                "start/dtm mismatch: file dtm={file_dtm} key={start_key:?}, \
                 requested dtm={dtm}; move the .enum file aside to restart enumeration")));
        }
        let adj_len = inp.u64()? as usize;
        let bounds_len = inp.u64()? as usize;
        let counts_len = inp.u64()? as usize;
        let mut st = EnumState::new(start, dtm);
        st.adj.reserve(adj_len);
        for _ in 0..adj_len {
            let k = (inp.u64()?, inp.u64()?);
            let rem = inp.u32()?;
            let n = inp.u32()? as usize;
            if n > 4096 { return Err(bad("implausible move count")); }
            let mut moves = Vec::with_capacity(n);
            for _ in 0..n { moves.push(Move::from_packed(inp.u32()?)); }
            st.adj.insert((k, rem), moves);
        }
        st.bounds.reserve(bounds_len);
        for _ in 0..bounds_len {
            let k = (inp.u64()?, inp.u64()?);
            let ub = inp.u32()?;
            let lb = inp.i64()?;
            st.bounds.insert(k, (ub, lb));
        }
        st.counts.reserve(counts_len);
        for _ in 0..counts_len {
            let k = (inp.u64()?, inp.u64()?);
            let rem = inp.u32()?;
            let count = inp.u128()?;
            st.counts.insert((k, rem), count);
        }
        let mut trailer = [0u8; 8];
        inp.inner.read_exact(&mut trailer)?;
        if u64::from_le_bytes(trailer) != inp.hash {
            return Err(bad("checksum mismatch (corrupt/truncated); \
                            restore .enum.bak or move aside"));
        }
        st.computed = st.adj.len() as u64;
        st.saved_adj = st.adj.len();
        Ok(Some(st))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Position {
        Position::from_sfen("4k4/4P4/2SP1PS2/3N1N3/9/9/9/9/4K4 w -").unwrap()
    }
    fn temp_checkpoint(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ksenum-{tag}-{}", std::process::id()))
    }
    fn cleanup(base: &std::path::Path) {
        for suffix in ["", ".enum", ".enum.bak", ".enum.tmp"] {
            let mut s = base.as_os_str().to_owned();
            s.push(suffix);
            let _ = std::fs::remove_file(std::path::PathBuf::from(s));
        }
    }
    // Kill/resume equivalence: a fresh solver loading the
    // enum checkpoint reproduces the uninterrupted count
    // with adjacency already computed; corrupt or
    // mismatched files error loudly instead of restarting.
    #[test]
    fn enum_checkpoint_resume_equivalence() {
        let base = temp_checkpoint("resume");
        cleanup(&base);
        let pos = fixture();
        let mut ks = KingSet::new();
        ks.set_checkpoint(base.clone(), 0);
        let count = ks.count_optimal_lines(&pos, 2);
        assert!(count > 0);
        let mut enum_os = base.as_os_str().to_owned();
        enum_os.push(".enum");
        assert!(std::path::PathBuf::from(&enum_os).exists(), "enum checkpoint written");
        let mut ks2 = KingSet::new();
        ks2.set_checkpoint(base.clone(), 0);
        let loaded = ks2.load_enum_state(&pos, 2).unwrap().expect("state present");
        assert!(!loaded.adj.is_empty() && !loaded.counts.is_empty());
        assert_eq!(ks2.count_optimal_lines(&pos, 2), count, "resumed count");
        assert!(ks2.load_enum_state(&pos, 4).is_err(), "dtm mismatch is loud");
        // Truncated copy must error, not silently restart.
        let base2 = temp_checkpoint("corrupt");
        cleanup(&base2);
        let mut src_os = base.as_os_str().to_owned();
        src_os.push(".enum");
        let bytes = std::fs::read(std::path::PathBuf::from(src_os)).unwrap();
        let mut dst_os = base2.as_os_str().to_owned();
        dst_os.push(".enum");
        std::fs::write(std::path::PathBuf::from(dst_os), &bytes[..bytes.len() - 3]).unwrap();
        let mut ks3 = KingSet::new();
        ks3.set_checkpoint(base2.clone(), 0);
        assert!(ks3.load_enum_state(&pos, 2).is_err(), "truncation is loud");
        cleanup(&base);
        cleanup(&base2);
    }
}
