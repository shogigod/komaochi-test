use crate::*;
impl MateSolver {
    // Save table bounds atomically: write temp, then rename.
    pub fn save_checkpoint(&self) -> std::io::Result<()> {
        let Some(path) = &self.checkpoint_path else {
            return Ok(());
        };
        let mut buf = Vec::with_capacity(self.table.len() * 104 + 16);
        buf.extend_from_slice(b"KOMAOCHI1");
        buf.extend_from_slice(&(self.table.len() as u64).to_le_bytes());
        for (pos, &(proven, disproven)) in &self.table {
            buf.extend_from_slice(&pos.board);
            for owner in 0..2 {
                buf.extend_from_slice(&pos.hands[owner]);
            }
            buf.push(pos.turn);
            buf.extend_from_slice(&proven.map_or(-1i32, |d| d as i32).to_le_bytes());
            buf.extend_from_slice(&disproven.map_or(-1i32, |d| d as i32).to_le_bytes());
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, buf)?;
        std::fs::rename(&tmp, path)
    }

    // Load saved bounds, merging with any existing table.
    // Returns entries loaded; a missing file loads zero.
    pub fn load_checkpoint(&mut self) -> std::io::Result<usize> {
        let Some(path) = self.checkpoint_path.clone() else {
            return Ok(0);
        };
        let buf = match std::fs::read(&path) {
            Ok(buf) => buf,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        if buf.len() < 17 || &buf[..9] != b"KOMAOCHI1" {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "bad checkpoint magic",
            ));
        }
        let count = u64::from_le_bytes(buf[9..17].try_into().unwrap()) as usize;
        let entry = 81 + 14 + 1 + 4 + 4;
        if buf.len() != 17 + count * entry {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "bad checkpoint length",
            ));
        }
        for i in 0..count {
            let at = 17 + i * entry;
            let mut pos = Position::empty();
            pos.board.copy_from_slice(&buf[at..at + 81]);
            pos.hands[0].copy_from_slice(&buf[at + 81..at + 88]);
            pos.hands[1].copy_from_slice(&buf[at + 88..at + 95]);
            pos.turn = buf[at + 95];
            let proven = i32::from_le_bytes(buf[at + 96..at + 100].try_into().unwrap());
            let disproven = i32::from_le_bytes(buf[at + 100..at + 104].try_into().unwrap());
            let slot = self.table.entry(pos).or_insert((None, None));
            if proven >= 0 {
                slot.0 = Some(slot.0.map_or(proven as u32, |d| d.min(proven as u32)));
            }
            if disproven >= 0 {
                slot.1 = Some(slot.1.map_or(disproven as u32, |d| d.max(disproven as u32)));
            }
        }
        Ok(count)
    }

    // Mate within exactly this depth bound, no iterative
    // deepening. Candidate-limited proofs are upper bounds and
    // must be sought directly at the target depth: deepening
    // through smaller depths first wastes the whole budget on
    // failures that prove nothing.
    pub fn prove_within(&mut self, pos: &Position, depth: u32) -> bool {
        let _ = self.load_checkpoint();
        let result = self.mate_within_root(pos, depth);
        let _ = self.save_checkpoint();
        result
    }

    // Exact DTM in plies, searching up to `max_depth`. Mate lands
    // on a sente move, so DTM parity is fixed by the side to move.
    pub fn solve(&mut self, pos: &Position, max_depth: u32) -> Option<u32> {
        let start = if pos.turn == GOTE { 0 } else { 1 };
        (start..=max_depth).step_by(2).find(|&depth| {
            let result = self.mate_within_root(pos, depth);
            eprintln!("depth {depth} mate {result} nodes {}", self.nodes);
            result
        })
    }

    // One optimal line: attacker minimises, defender maximises.
    pub fn principal_variation(&mut self, pos: &Position, dtm: u32) -> Vec<Move> {
        let mut line = Vec::new();
        let mut current = pos.clone();
        let mut remaining = dtm;
        while remaining > 0 {
            let moves = legal_moves(&current);
            if moves.is_empty() {
                break;
            }
            let chosen = if current.turn == SENTE {
                moves
                    .iter()
                    .copied()
                    .find(|&mv| self.mate_within_root(&apply(&current, mv), remaining - 1))
            } else if self.candidate_limit > 0 {
                // Sample defence under a candidate-limited proof:
                // any reply the strategy still mates against.
                moves
                    .iter()
                    .copied()
                    .find(|&mv| self.mate_within_root(&apply(&current, mv), remaining - 1))
            } else {
                // Slowest defence: largest exact DTM successor.
                moves.iter().copied().max_by_key(|&mv| {
                    let next = apply(&current, mv);
                    self.solve(&next, remaining - 1).unwrap_or(0)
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
    let mut flipped = pos.clone();
    for rank in 0..9 {
        for file in 0..9 {
            flipped.board[sq(8 - file, rank)] = pos.board[sq(file, rank)];
        }
    }
    if flipped.board < pos.board {
        flipped
    } else {
        pos.clone()
    }
}

// Proof-number search for mate existence (df-pn), after the 3x3
// solver's lesson: forward search only where retrograde cannot go,
// with exact DTM recovered afterwards by bounded search.
