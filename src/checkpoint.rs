//! Bound checkpoints and DTM solving entry points.

use crate::{
    Bounds, MateSolver, Move, Position, SHITATE, SearchOutcome, UWATE, allows_defender_capture,
    apply, legal_moves,
};

impl MateSolver {
    // Save table bounds atomically: write temp, then rename.
    pub fn save_checkpoint(&self) -> std::io::Result<()> {
        let Some(path) = &self.checkpoint_path else {
            return Ok(());
        };
        use std::io::Write;
        // Only depth >= 4 bounds are worth persisting; the
        // shallow majority recomputes cheaply and dominated
        // file size. Streamed: no whole-table Vec copy.
        let keep = |b: &Bounds| {
            b.0.is_some_and(|d| d >= 4)
                || b.1.is_some_and(|d| d >= 4)
                || b.2.is_some_and(|(d, _)| d >= 4)
        };
        let mut count = 0usize;
        self.table.for_each(&mut |_, b| {
            if keep(&b) {
                count += 1;
            }
        });
        if count < self.checkpoint_file_entries.get() {
            eprintln!(
                "checkpoint save refused: {count} entries would shrink {} ({} entries); raise TABLE_CAP",
                path.display(),
                self.checkpoint_file_entries.get()
            );
            return Ok(());
        }
        // Append, never replace the extension: foo.14 and
        // foo.16 must not share one temp file.
        let mut tmp = path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = std::path::PathBuf::from(tmp);
        let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        // Version 6 has the version-5 layout; the bump marks
        // bounds written after the analytic mate-in-1 fix
        // (escape squares tested with the king vacated).
        // Earlier files may contain disproven bounds from
        // searches that missed such mates, so they load
        // proven bounds only. Version 5 widened the
        // class-relative limited bound's class to u16
        // (candidate limit in bits 2+); version 4 stored
        // filter bits only in one byte. Version 3 has no
        // limited bound; version-2 files may also contain
        // disproven bounds written by limited searches. The
        // trailing u16 holds the entry's best move.
        out.write_all(b"KOMAOCHI6")?;
        out.write_all(&(count as u64).to_le_bytes())?;
        // Streamed entry by entry; a shared table locks one
        // shard at a time, never a whole-table copy.
        let mut write_error: Option<std::io::Error> = None;
        self.table
            .for_each(&mut |key, bounds @ (proven, disproven, limited, best)| {
                if write_error.is_some() || !keep(&bounds) {
                    return;
                }
                let mut write = |bytes: &[u8]| {
                    if write_error.is_none() {
                        write_error = out.write_all(bytes).err();
                    }
                };
                write(&key.0.to_le_bytes());
                write(&key.1.to_le_bytes());
                write(&proven.map_or(-1i32, |d| d as i32).to_le_bytes());
                write(&disproven.map_or(-1i32, |d| d as i32).to_le_bytes());
                write(&limited.map_or(-1i32, |(d, _)| d as i32).to_le_bytes());
                write(&limited.map_or(0u16, |(_, class)| class).to_le_bytes());
                write(&best.to_le_bytes());
            });
        if let Some(error) = write_error {
            return Err(error);
        }
        out.flush()?;
        drop(out);
        std::fs::rename(&tmp, path)?;
        self.checkpoint_file_entries.set(count);
        // Save evidence in the log: a long run must be able to
        // show periodic checkpointing, not merely claim it.
        eprintln!("checkpoint saved: {count} entries -> {}", path.display());
        Ok(())
    }

    // Load saved bounds, merging with any existing table.
    // Returns usable entries loaded; a missing file loads
    // zero. Pre-version-6 files are contaminated (see
    // above): only their proven bounds load, disproven
    // bounds are dropped, so an old checkpoint cannot
    // poison exact work. Proven bounds stay sound: a missed
    // mate-in-1 only ever turned a proof into a failure,
    // never a failure into a proof.
    pub fn load_checkpoint(&mut self) -> std::io::Result<usize> {
        self.sync_table_capacity();
        let Some(path) = self.checkpoint_path.clone() else {
            return Ok(0);
        };
        let buf = match std::fs::read(&path) {
            Ok(buf) => buf,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("checkpoint resume: no file yet at {}", path.display());
                return Ok(0);
            }
            Err(e) => return Err(e),
        };
        let version = if buf.len() >= 17 {
            match &buf[..9] {
                b"KOMAOCHI2" => 2,
                b"KOMAOCHI3" => 3,
                b"KOMAOCHI4" => 4,
                b"KOMAOCHI5" => 5,
                b"KOMAOCHI6" => 6,
                _ => 0,
            }
        } else {
            0
        };
        let contaminated = (2..=5).contains(&version);
        if version == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "bad checkpoint magic",
            ));
        }
        let count = u64::from_le_bytes(buf[9..17].try_into().unwrap()) as usize;
        let entry = if version >= 4 { 32 } else { 24 };
        if buf.len() != 17 + count * entry {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "bad checkpoint length",
            ));
        }
        let mut loaded = 0usize;
        let mut loaded_keep = 0usize;
        for i in 0..count {
            let at = 17 + i * entry;
            let key = (
                u64::from_le_bytes(buf[at..at + 8].try_into().unwrap()),
                u64::from_le_bytes(buf[at + 8..at + 16].try_into().unwrap()),
            );
            let proven = i32::from_le_bytes(buf[at + 16..at + 20].try_into().unwrap());
            let disproven = if contaminated {
                -1
            } else {
                i32::from_le_bytes(buf[at + 20..at + 24].try_into().unwrap())
            };
            // Limited bounds drop too: a limited search could
            // have read a false disproof from the table.
            let limited = if version >= 6 {
                let d = i32::from_le_bytes(buf[at + 24..at + 28].try_into().unwrap());
                let class = if version >= 5 {
                    u16::from_le_bytes(buf[at + 28..at + 30].try_into().unwrap())
                } else {
                    buf[at + 28] as u16
                };
                (d >= 0 && class != 0).then_some((d as u32, class))
            } else {
                None
            };
            if proven < 0 && disproven < 0 && limited.is_none() {
                continue;
            }
            // Best move: v5+ trailing u16 (zero in old files).
            let best = if version >= 5 {
                u16::from_le_bytes(buf[at + 30..at + 32].try_into().unwrap())
            } else {
                0
            };
            // A full bucket may reject a weak bound under
            // capacity pressure; only held bounds count.
            if self.table.insert_bounds(
                key,
                (proven >= 0).then_some(proven as u32),
                (disproven >= 0).then_some(disproven as u32),
                limited,
                best,
            ) {
                loaded += 1;
                if proven >= 4 {
                    loaded_keep += 1;
                }
            }
        }
        // A contaminated file's dropped disproofs must not
        // trip the shrink guard forever: the baseline is
        // what actually loaded and would be re-saved.
        if contaminated {
            self.checkpoint_file_entries.set(loaded_keep);
        } else {
            self.checkpoint_file_entries
                .set(self.checkpoint_file_entries.get().max(count));
        }
        eprintln!(
            "checkpoint resumed: {loaded} entries from {}",
            path.display()
        );
        Ok(loaded)
    }

    // Mate within exactly this depth bound, no iterative
    // deepening. Candidate-limited proofs are upper bounds and
    // must be sought directly at the target depth: deepening
    // through smaller depths first wastes the whole budget on
    // failures that prove nothing.
    pub fn prove_within(&mut self, pos: &Position, depth: u32) -> SearchOutcome {
        self.sync_table_capacity();
        if let Err(e) = self.load_checkpoint() {
            eprintln!("checkpoint load failed, ignoring file: {e}");
        }
        let outcome = self.prove_within_loaded(pos, depth);
        if let Err(e) = self.save_checkpoint() {
            eprintln!("checkpoint save failed: {e}");
        }
        outcome
    }

    // prove_within without checkpoint load/save, for callers
    // proving many roots against one loaded table (periodic
    // saves inside the search still apply).
    pub fn prove_within_loaded(&mut self, pos: &Position, depth: u32) -> SearchOutcome {
        let result = self.mate_within_root(pos, depth);
        if result && !self.aborted {
            SearchOutcome::Proven
        } else if !result && !self.aborted && !self.is_limited() {
            SearchOutcome::Disproven
        } else {
            SearchOutcome::Unknown
        }
    }

    // Exact DTM in plies, searching up to `max_depth`. Mate lands
    // on a shitate move, so DTM parity is fixed by the side to move.
    // Exact only: a limited search proves an upper bound at one
    // depth (prove_within), never an exact DTM by deepening.
    pub fn solve(&mut self, pos: &Position, max_depth: u32) -> Option<u32> {
        self.sync_table_capacity();
        if let Err(e) = self.load_checkpoint() {
            eprintln!("checkpoint load failed, ignoring file: {e}");
        }
        let found = self.solve_loaded(pos, max_depth);
        if let Err(e) = self.save_checkpoint() {
            eprintln!("checkpoint save failed: {e}");
        }
        found
    }

    // solve without checkpoint IO: principal_variation calls
    // this per defender reply, and reloading/saving the whole
    // table each time was pure waste (and reset nothing).
    pub fn solve_loaded(&mut self, pos: &Position, max_depth: u32) -> Option<u32> {
        assert!(!self.is_limited(), "solve is exact-only; use prove_within");
        let start = if pos.turn == UWATE { 0 } else { 1 };
        let found = (start..=max_depth).step_by(2).find(|&depth| {
            let result = self.mate_within_root(pos, depth);
            result && !self.aborted
        });
        if self.aborted { None } else { found }
    }

    // One optimal line: attacker minimises, defender maximises.
    pub fn principal_variation(&mut self, pos: &Position, dtm: u32) -> Vec<Move> {
        let mut line = Vec::new();
        let mut current = *pos;
        let mut remaining = dtm;
        while remaining > 0 {
            let moves = legal_moves(&current);
            if moves.is_empty() {
                break;
            }
            let chosen = if current.turn == SHITATE {
                moves.iter().copied().find(|&mv| {
                    let next = apply(&current, mv);
                    !(self.no_defender_capture && allows_defender_capture(&next))
                        && self.mate_within_root(&next, remaining - 1)
                })
            } else if self.is_limited() {
                // Sample defence under a limited proof:
                // any reply the strategy still mates against.
                moves
                    .iter()
                    .copied()
                    .find(|&mv| self.mate_within_root(&apply(&current, mv), remaining - 1))
            } else {
                // Slowest defence: largest exact DTM successor.
                moves.iter().copied().max_by_key(|&mv| {
                    let next = apply(&current, mv);
                    self.solve_loaded(&next, remaining - 1).unwrap_or(0)
                })
            };
            let Some(mv) = chosen else { break };
            line.push(mv);
            current = apply(&current, mv);
            remaining -= 1;
        }
        line
    }
}

impl Default for MateSolver {
    fn default() -> Self {
        Self::new()
    }
}

// Fixed-point verification of a claimed exact DTM, independent of
// the search order: mate in dtm, and not in dtm - 1 (fresh solver).
pub fn verify_dtm(pos: &Position, dtm: u32) -> bool {
    let mut solver = MateSolver::new();
    solver.solve(pos, dtm) == Some(dtm)
}
