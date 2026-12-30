//! Search outcomes, bound checkpoints, DTM verification.

use crate::{
    Bounds, MateSolver, Move, Position, SHITATE, UWATE, allows_defender_capture, apply,
    legal_moves, sq,
};

// Outcome of a bounded mate search. Only an unrestricted,
// unaborted failure is a disproof; a candidate-limited or
// attacker-restricted failure, and any aborted search, is
// unknown. A restricted success is still a complete strategy
// proof (upper bound), because the defender kept every move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOutcome {
    Proven,
    Disproven,
    Unknown,
}
impl SearchOutcome {
    pub fn is_proven(self) -> bool {
        self == SearchOutcome::Proven
    }
}
impl std::fmt::Display for SearchOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SearchOutcome::Proven => "proven",
            SearchOutcome::Disproven => "disproven",
            SearchOutcome::Unknown => "unknown",
        })
    }
}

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
        let count = self.table.iter().filter(|(_, b)| keep(b)).count();
        // Append, never replace the extension: foo.14 and
        // foo.16 must not share one temp file.
        let mut tmp = path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = std::path::PathBuf::from(tmp);
        let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        // Version 5 widens the class-relative limited bound's
        // class to u16 (candidate limit in bits 2+); version 4
        // stored filter bits only in one byte. Version 3 has
        // no limited bound; version-2 files may contain
        // disproven bounds written by limited searches, which
        // are not disproofs (see store()). The trailing u16,
        // padding in early version-5 files, now holds the
        // entry's best move (0 = none, as old files read):
        // ordering survives resume, format and size unchanged,
        // and old readers ignore the field.
        out.write_all(b"KOMAOCHI5")?;
        out.write_all(&(count as u64).to_le_bytes())?;
        for (key, bounds @ (proven, disproven, limited, best)) in self.table.iter() {
            if !keep(&bounds) {
                continue;
            }
            out.write_all(&key.0.to_le_bytes())?;
            out.write_all(&key.1.to_le_bytes())?;
            out.write_all(&proven.map_or(-1i32, |d| d as i32).to_le_bytes())?;
            out.write_all(&disproven.map_or(-1i32, |d| d as i32).to_le_bytes())?;
            out.write_all(&limited.map_or(-1i32, |(d, _)| d as i32).to_le_bytes())?;
            out.write_all(&limited.map_or(0u16, |(_, class)| class).to_le_bytes())?;
            out.write_all(&best.to_le_bytes())?;
        }
        out.flush()?;
        drop(out);
        std::fs::rename(&tmp, path)
    }

    // Load saved bounds, merging with any existing table.
    // Returns usable entries loaded; a missing file loads
    // zero. Version-2 files are contaminated (see above):
    // only their proven bounds load, disproven bounds are
    // dropped, so an old checkpoint cannot poison exact work.
    pub fn load_checkpoint(&mut self) -> std::io::Result<usize> {
        self.sync_table_capacity();
        let Some(path) = self.checkpoint_path.clone() else {
            return Ok(0);
        };
        let buf = match std::fs::read(&path) {
            Ok(buf) => buf,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        let contaminated = buf.len() >= 17 && &buf[..9] == b"KOMAOCHI2";
        let version = if buf.len() >= 17 {
            match &buf[..9] {
                b"KOMAOCHI2" => 2,
                b"KOMAOCHI3" => 3,
                b"KOMAOCHI4" => 4,
                b"KOMAOCHI5" => 5,
                _ => 0,
            }
        } else {
            0
        };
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
            let limited = if version >= 4 {
                let d = i32::from_le_bytes(buf[at + 24..at + 28].try_into().unwrap());
                let class = if version == 5 {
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
            // Best move: v5 trailing u16 (zero in old files).
            let best = if version == 5 {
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
            }
        }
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

// Mirror-canonical position: left-right flip, smaller board wins.
// The handicap positions are mirror-symmetric, so this halves the
// search space without changing DTM.
pub fn mirror_canonical(pos: &Position) -> Position {
    let mut flipped = *pos;
    for rank in 0..9 {
        for file in 0..9 {
            flipped.board[sq(8 - file, rank)] = pos.board[sq(file, rank)];
        }
    }
    if flipped.board < pos.board {
        flipped
    } else {
        *pos
    }
}

// Proof-number search for mate existence (df-pn), after the 3x3
// solver's lesson: forward search only where retrograde cannot go,
// with exact DTM recovered afterwards by bounded search.
