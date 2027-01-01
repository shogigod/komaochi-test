//! Move-history sidecar checkpoint: ordering state only,
//! never a bound, so a stale or missing file costs nodes,
//! never correctness. Dense 18x82x81 u32 = 478,233 bytes
//! beside the ~102MB legacy bound file; saved on every
//! bound checkpoint (interval >= 60s in production,
//! measured 0.05-0.11s with fsync), so the I/O share is
//! under 0.5% of the bound write it rides on.
//! Without it every death cold-resets the history
//! heuristic (A5r/A5s: -11.8% nodes warm) and retraversal
//! repeats the cold-ordering cost exactly.

use crate::MateSolver;
use std::io::Write;

const MAGIC: &[u8; 9] = b"KOMAOHIS1";
const CELLS: usize = 18 * 82 * 81;

impl MateSolver {
    fn history_path(&self) -> Option<std::path::PathBuf> {
        let mut os = self.checkpoint_path.as_ref()?.clone().into_os_string();
        os.push(".history");
        Some(std::path::PathBuf::from(os))
    }

    // Atomic: temp, fsync, rename. Never truncates the
    // only copy in place.
    pub(crate) fn save_history_checkpoint(&self) -> std::io::Result<()> {
        let Some(path) = self.history_path() else {
            return Ok(());
        };
        let t = std::time::Instant::now();
        let mut buf = Vec::with_capacity(9 + CELLS * 4);
        buf.extend_from_slice(MAGIC);
        let mut nonzero = 0usize;
        for slot in self.move_history.iter() {
            for from in slot.iter() {
                for cell in from.iter() {
                    nonzero += (*cell != 0) as usize;
                    buf.extend_from_slice(&cell.to_le_bytes());
                }
            }
        }
        let mut tmp_os = path.clone().into_os_string();
        tmp_os.push(".tmp");
        let tmp = std::path::PathBuf::from(tmp_os);
        let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        out.write_all(&buf)?;
        out.flush()?;
        out.get_ref().sync_all()?;
        drop(out);
        std::fs::rename(&tmp, &path)?;
        eprintln!(
            "history checkpoint saved: nonzero={nonzero} bytes={} secs={:.3} -> {}",
            buf.len(),
            t.elapsed().as_secs_f64(),
            path.display()
        );
        Ok(())
    }

    // Merge by per-cell max: loading into a warm solver
    // never regresses counts. Missing file loads zero;
    // corrupt/short file is a loud error, never a silent
    // fresh start.
    pub(crate) fn load_history_checkpoint(&mut self) -> std::io::Result<usize> {
        let Some(path) = self.history_path() else {
            return Ok(0);
        };
        let buf = match std::fs::read(&path) {
            Ok(buf) => buf,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        if buf.len() != 9 + CELLS * 4 || &buf[..9] != MAGIC {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "bad history checkpoint magic/length",
            ));
        }
        let mut nonzero = 0usize;
        let mut at = 9usize;
        for slot in self.move_history.iter_mut() {
            for from in slot.iter_mut() {
                for cell in from.iter_mut() {
                    let v = u32::from_le_bytes(buf[at..at + 4].try_into().unwrap());
                    at += 4;
                    nonzero += (v != 0) as usize;
                    *cell = (*cell).max(v);
                }
            }
        }
        eprintln!(
            "history checkpoint resumed: nonzero={nonzero} from {}",
            path.display()
        );
        Ok(nonzero)
    }
}

#[cfg(test)]
mod tests {
    use crate::MateSolver;

    fn solver_at(name: &str) -> (MateSolver, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "komaochi-history-{name}-{}.ckpt",
            std::process::id()
        ));
        let mut solver = MateSolver::new();
        solver.checkpoint_path = Some(path.clone());
        (solver, path)
    }

    #[test]
    fn history_roundtrip_merge_max_and_wiring() {
        let (mut a, path) = solver_at("roundtrip");
        a.move_history[3][81][40] = 729;
        a.move_history[17][0][80] = 8;
        // Wiring: a bound checkpoint save writes the sidecar.
        a.save_checkpoint().unwrap();
        let mut sidecar = path.clone().into_os_string();
        sidecar.push(".history");
        assert_eq!(
            std::fs::metadata(&sidecar).unwrap().len(),
            9 + 18 * 82 * 81 * 4
        );
        // Wiring: load with no bound entries still loads
        // history; merge is per-cell max, never regress.
        let (mut b, _) = solver_at("roundtrip");
        b.move_history[3][81][40] = 1000;
        assert_eq!(b.load_checkpoint().unwrap(), 0);
        assert_eq!(b.move_history[3][81][40], 1000);
        assert_eq!(b.move_history[17][0][80], 8);
        assert_eq!(b.move_history[0][0][0], 0);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&sidecar);
    }

    #[test]
    fn history_corrupt_is_loud_missing_is_zero() {
        let (mut a, path) = solver_at("corrupt");
        assert_eq!(a.load_history_checkpoint().unwrap(), 0);
        let mut sidecar = path.clone().into_os_string();
        sidecar.push(".history");
        std::fs::write(&sidecar, b"KOMAOHIS1short").unwrap();
        assert!(a.load_history_checkpoint().is_err());
        std::fs::write(&sidecar, vec![0u8; 9 + 18 * 82 * 81 * 4]).unwrap();
        assert!(a.load_history_checkpoint().is_err(), "bad magic");
        let _ = std::fs::remove_file(&sidecar);
    }
}
