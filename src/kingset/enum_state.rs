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

const MAGIC: &[u8; 8] = b"KSENUM02";
const MAGIC_V1: &[u8; 8] = b"KSENUM01";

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
    // Bundle probe results: canonical key of B_M +
    // remaining -> escape proven (candidate non-optimal).
    // Persisted because the TT alone loses them to
    // eviction between the five rem=19 root squares.
    pub(crate) bundle: HashMap<((u64, u64), u32), bool, FastBuildHasher>,
}

impl EnumState {
    pub(crate) fn new(start: &Position, dtm: u32) -> Self {
        let now = Instant::now();
        Self {
            started: now, last_log: now, last_ckpt: now, last_bounds_save: now,
            mate_calls: 0, computed: 0, saved_adj: 0,
            start_key: position_hash(start).normal, dtm,
            adj: HashMap::default(), bounds: HashMap::default(),
            counts: HashMap::default(), bundle: HashMap::default(),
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
            out.write_all(&(st.bundle.len() as u64).to_le_bytes())?;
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
            for (&(k, rem), &escape) in &st.bundle {
                buf.extend_from_slice(&k.0.to_le_bytes());
                buf.extend_from_slice(&k.1.to_le_bytes());
                buf.extend_from_slice(&rem.to_le_bytes());
                buf.push(escape as u8);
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
        let v2 = if &magic == MAGIC { true }
            else if &magic == MAGIC_V1 { false }
            else { return Err(bad("bad magic")); };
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
        let bundle_len = if v2 { inp.u64()? as usize } else { 0 };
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
        st.bundle.reserve(bundle_len);
        for _ in 0..bundle_len {
            let k = (inp.u64()?, inp.u64()?);
            let rem = inp.u32()?;
            let mut b = [0u8; 1];
            inp.exact(&mut b)?;
            st.bundle.insert((k, rem), b[0] != 0);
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
mod tests;
