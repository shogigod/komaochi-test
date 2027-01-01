//! Both-optimal line enumeration as a DAG: optimal-move
//! adjacency is memoised per (exact-orientation key,
//! remaining) because cached moves are orientation-specific;
//! line counts and proven/disproven bounds are mirror-
//! symmetric and stay canonical-keyed. Lines are counted
//! by DP and streamed, never collected.
use super::KingSet;
use super::enum_state::EnumState;
use crate::{FastBuildHasher, Move, Position, SearchOutcome, UWATE, apply, bit, canonical_key, cell_kind, cell_owner, legal_moves, position_hash, KING};
use std::io::{self, Write};
mod decompose;
/// Legacy outcome to bool: Unknown is a loud error,
/// never a disproof (AGENTS.md: limited failure is
/// unknown). Caching it as disproven would be unsound.
pub(crate) fn proven_or_loud(outcome: SearchOutcome) -> bool {
    match outcome {
        SearchOutcome::Proven => true,
        SearchOutcome::Disproven => false,
        SearchOutcome::Unknown => panic!(
            "legacy search returned Unknown in exact path;              refusing to cache it as disproven"),
    }
}
fn rss_mb() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:"))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok()))
        .map(|kb| kb >> 10).unwrap_or(0)
}
impl KingSet {
    /// Enumeration entry state: resume from the enum
    /// checkpoint when present (loud error if corrupt),
    /// else fresh. Initial progress line shows loaded
    /// state sizes and RSS for feasibility judgement.
    fn enum_state(&mut self, start: &Position, dtm: u32) -> io::Result<EnumState> {
        let mut st = match self.load_enum_state(start, dtm)? {
            Some(st) => { eprintln!("enum checkpoint loaded: adj={} counts={} bounds={}",
                st.adj.len(), st.counts.len(), st.bounds.len()); st }
            None => EnumState::new(start, dtm),
        };
        self.enum_progress(&mut st, true);
        Ok(st)
    }
    fn save_enum(&mut self, st: &mut EnumState) {
        st.last_ckpt = std::time::Instant::now();
        let t = std::time::Instant::now();
        let tt = self.save_checkpoint().map(|()| t.elapsed().as_secs_f64());
        match (tt, self.save_enum_state(st)) {
            (Ok(tt_secs), Ok(Some((bytes, secs)))) => {
                st.saved_adj = st.adj.len();
                eprintln!("enum-progress checkpoint saved tt_secs={tt_secs:.2} enum_bytes={bytes} enum_secs={secs:.2} adj={}", st.adj.len());
            }
            (Ok(tt_secs), Ok(None)) =>
                eprintln!("enum-progress checkpoint saved tt_secs={tt_secs:.2} enum=off"),
            (Err(e), _) => eprintln!("enum-progress tt checkpoint failed: {e}"),
            (_, Err(e)) => eprintln!("enum-progress enum checkpoint failed: {e}"),
        }
    }
    fn enum_progress(&mut self, st: &mut EnumState, force: bool) {
        // Checkpoint due by time (<=300s loss) or new nodes.
        if st.last_ckpt.elapsed().as_secs() >= 300
            || st.adj.len() - st.saved_adj >= 100_000 {
            self.save_enum(st);
        }
        if !force && st.last_log.elapsed().as_secs() < 60 { return; }
        st.last_log = std::time::Instant::now();
        eprintln!("enum-progress elapsed={:.1}s computed_nodes={} adj={} counts={} bounds={} mate_calls={} calls={} fallbacks={} fallback_secs={:.1} legacy_probes={} legacy_probe_secs={:.1} legacy_nodes={} tt_main={} tt_d2={} evictions={} rss_mb={}",
            st.started.elapsed().as_secs_f64(), st.computed, st.adj.len(), st.counts.len(), st.bounds.len(),
            st.mate_calls, self.stats.calls, self.stats.fallbacks, self.stats.fallback_secs,
            self.stats.legacy_probes, self.stats.legacy_probe_secs, self.legacy.nodes,
            self.tt_len(), self.tt_d2_len(), self.tt_evictions(), rss_mb());
    }
    fn mate_within_bounded(&mut self, st: &mut EnumState, pos: &Position, d: u32) -> bool {
        st.mate_calls += 1;
        // Deep probes near the root can each run minutes;
        // log start so a stall/death is attributable.
        if d >= 15 { eprintln!("enum-probe mate_calls={} d={d} calls={} rss_mb={} sfen={}",
            st.mate_calls, self.stats.calls, rss_mb(), pos.to_sfen()); }
        if st.mate_calls % 512 == 0 { self.enum_progress(st, false); }
        let key = canonical_key(position_hash(pos));
        let (ub, lb) = st.bounds.get(&key).copied().unwrap_or((u32::MAX, -1));
        if d >= ub { return true; }
        if (d as i64) <= lb { return false; }
        let bare = pos.hands[UWATE as usize].iter().all(|&n| n == 0)
            && pos.board.iter().all(|&c| c == 0 || cell_owner(c) == crate::SHITATE || cell_kind(c) == KING);
        let proven = if d > self.decompose_above {
            self.mate_decomposed(st, pos, d)
        } else if bare {
            let k = pos.king_square(UWATE).unwrap(); let mut b = *pos; b.board[k] = 0;
            self.w(&b, d, bit(k)) & bit(k) != 0
        } else {
            // Non-bare leaf: legacy search, invisible to
            // calls/fallback_secs; time it (2027-01-01:
            // bounds grew while calls froze at 122,206,734).
            self.stats.fallbacks += 1; self.stats.legacy_probes += 1;
            let ft = std::time::Instant::now(); let ln = self.legacy.nodes;
            let v = proven_or_loud(self.legacy.prove_within_loaded(pos, d));
            let secs = ft.elapsed().as_secs_f64();
            self.stats.legacy_probe_secs += secs;
            if secs >= 1.0 { eprintln!("legacy-probe d={d} proven={v} secs={secs:.2} legacy_nodes={} sfen={}", self.legacy.nodes - ln, pos.to_sfen()); }
            v
        };
        let e = st.bounds.entry(key).or_insert((u32::MAX, -1));
        if proven { e.0 = e.0.min(d); } else { e.1 = e.1.max(d as i64); }
        // Bounds save throttled 30s (loss: leaf + 30s units).
        if d > self.decompose_above
            && st.last_bounds_save.elapsed().as_secs() >= 30 {
            st.last_bounds_save = std::time::Instant::now();
            match self.save_enum_state(st) {
                Ok(Some((bytes, secs))) => eprintln!(
                    "enum-bounds checkpoint bytes={bytes} secs={secs:.3} bounds={} calls={}",
                    st.bounds.len(), self.stats.calls),
                Ok(None) => {}
                Err(e) => eprintln!("enum-bounds checkpoint failed: {e}"),
            }
        }
        proven
    }
    /// Optimal moves at an exact-DTM node (mate in exactly
    /// `remaining`, caller guarantees the node invariant).
    fn optimal_moves(&mut self, st: &mut EnumState, pos: &Position, remaining: u32) -> Vec<Move> {
        if remaining == 0 { return Vec::new(); }
        // Adjacency is orientation-specific: key by the exact
        // (non-mirrored) hash, never the canonical key, or a
        // mirror twin would inherit unmirrored moves.
        let hash = position_hash(pos);
        let key = (hash.normal, remaining);
        if let Some(m) = st.adj.get(&key) { return m.clone(); }
        st.computed += 1;
        if st.computed % 512 == 0 { self.enum_progress(st, false); }
        // Parent bound inheritance: node is proven(remaining)
        // and disproven(remaining-2); record before probing.
        // Bounds are mirror-symmetric: canonical key is fine.
        let ck = canonical_key(hash);
        // One-sided invariant, asserted not just commented:
        // known bounds must not contradict exact DTM =
        // remaining (proven within remaining, disproven
        // within remaining-2), or the one-sided probes
        // below would silently enumerate a wrong set.
        if let Some(&(ub, lb)) = st.bounds.get(&ck) {
            assert!(ub >= remaining && lb < remaining as i64,
                "optimal_moves invariant violated: remaining={remaining}                  known ub={ub} lb={lb} sfen={}", pos.to_sfen());
        }
        let e = st.bounds.entry(ck).or_insert((u32::MAX, -1));
        e.0 = e.0.min(remaining);
        if remaining >= 2 { e.1 = e.1.max(remaining as i64 - 2); }
        let mut out = Vec::new();
        for mv in legal_moves(pos) {
            let next = apply(pos, mv);
            // One-sided check: exact-DTM invariant gives the
            // other bound for free (AIS review).
            // Uwate node: child trivially proven(remaining-1),
            // only disproof of remaining-3 matters.
            // Shitate node: child trivially disproven(remaining-2),
            // only proof of remaining-1 matters.
            let optimal = if pos.turn == UWATE {
                remaining < 3 || !self.mate_within_bounded(st, &next, remaining - 3)
            } else {
                self.mate_within_bounded(st, &next, remaining - 1)
            };
            if !optimal { continue; }
            if remaining == 1 && !(next.turn == UWATE && legal_moves(&next).is_empty()) { continue; }
            out.push(mv);
        }
        st.adj.insert(key, out.clone());
        out
    }
    fn count_lines(&mut self, st: &mut EnumState, pos: &Position, remaining: u32) -> u128 {
        if remaining == 0 {
            return (pos.turn == UWATE && legal_moves(pos).is_empty()) as u128;
        }
        let key = (canonical_key(position_hash(pos)), remaining);
        if let Some(&c) = st.counts.get(&key) { return c; }
        let mut total = 0u128;
        for mv in self.optimal_moves(st, pos, remaining) {
            total = total.checked_add(self.count_lines(st, &apply(pos, mv), remaining - 1))
                .expect("both-optimal line count overflowed u128");
        }
        st.counts.insert(key, total);
        total
    }
    fn stream_lines(&mut self, st: &mut EnumState, pos: &Position, remaining: u32,
                    line: &mut Vec<Move>, out: &mut dyn Write) -> io::Result<()> {
        if remaining == 0 {
            if pos.turn == UWATE && legal_moves(pos).is_empty() {
                let s = line.iter().map(|m| m.to_usi()).collect::<Vec<_>>().join(" ");
                writeln!(out, "{s}")?;
            }
            return Ok(());
        }
        for mv in self.optimal_moves(st, pos, remaining) {
            line.push(mv);
            self.stream_lines(st, &apply(pos, mv), remaining - 1, line, out)?;
            line.pop();
        }
        Ok(())
    }
    /// Count both-optimal lines (DAG DP, no line materialised).
    pub fn count_optimal_lines(&mut self, start: &Position, dtm: u32) -> u128 {
        let mut st = self.enum_state(start, dtm)
            .expect("enum checkpoint load (see error; move .enum aside to restart)");
        let lines = self.count_lines(&mut st, start, dtm);
        self.save_enum(&mut st);
        lines
    }
    /// Build DAG, count lines, write DAG JSON:
    /// {"dtm":N,"lines":"...","nodes":N,"edges":N,
    ///  "dag":{"<SFEN>|<remaining>":["USI",...]}}
    /// Returns (lines, nodes, edges). No line expansion.
    pub fn write_optimal_dag_json(&mut self, start: &Position, dtm: u32,
                                  out: &mut dyn Write) -> io::Result<(u128, usize, usize)> {
        let mut st = self.enum_state(start, dtm)?;
        let lines = self.count_lines(&mut st, start, dtm);
        self.save_enum(&mut st);
        // Stream the DAG in two walks over cached adjacency
        // (optimal_moves is a cache hit after count_lines):
        // pass 1 counts nodes/edges for the header, pass 2
        // writes each entry as visited and flushes every
        // 8192 entries. No entries Vec duplicating adjacency,
        // no SFEN-string seen set: seen is keyed by the
        // exact-orientation hash + remaining (mirror twins
        // stay distinct nodes, DAG closed under exact SFEN
        // lookup), so write-phase memory is one hash set of
        // 24-byte keys plus the DFS stack, not O(nodes)
        // strings and move lists on top of EnumState.
        let (nodes, edges) = self.dag_walk(&mut st, start, dtm, None)?;
        writeln!(out, "{{\"dtm\":{dtm},\"lines\":\"{lines}\",\"nodes\":{nodes},\"edges\":{edges},\"dag\":{{")?;
        out.flush()?;
        let (written, _) = self.dag_walk(&mut st, start, dtm, Some((out, nodes)))?;
        assert_eq!(written, nodes, "dag write walk diverged from count walk");
        writeln!(out, "}}}}")?;
        out.flush()?;
        self.save_enum(&mut st);
        Ok((lines, nodes, edges))
    }
    /// One reachable-node walk. With `write = Some((out,
    /// total_nodes))` each entry is streamed as visited
    /// (flush + progress log every 8192 entries); with
    /// None it only counts. Returns (nodes, edges).
    fn dag_walk(&mut self, st: &mut EnumState, start: &Position, dtm: u32,
                mut write: Option<(&mut dyn Write, usize)>)
                -> io::Result<(usize, usize)> {
        let mut seen: std::collections::HashSet<((u64, u64), u32), FastBuildHasher> =
            std::collections::HashSet::default();
        let mut stack = vec![(*start, dtm)];
        let (mut nodes, mut edges) = (0usize, 0usize);
        while let Some((pos, rem)) = stack.pop() {
            if rem == 0 { continue; }
            if !seen.insert((position_hash(&pos).normal, rem)) { continue; }
            let moves = self.optimal_moves(st, &pos, rem);
            for mv in &moves { stack.push((apply(&pos, *mv), rem - 1)); }
            nodes += 1;
            edges += moves.len();
            if let Some((out, total)) = &mut write {
                write!(out, "\"{}|{rem}\":[", pos.to_sfen())?;
                for (i, mv) in moves.iter().enumerate() {
                    if i > 0 { write!(out, ",")?; }
                    write!(out, "\"{}\"", mv.to_usi())?;
                }
                writeln!(out, "]{}", if nodes < *total { "," } else { "" })?;
                if nodes % 8192 == 0 {
                    out.flush()?;
                    eprintln!("dag-write nodes={nodes}/{total} edges={edges} rss_mb={}", rss_mb());
                }
            }
        }
        Ok((nodes, edges))
    }
    /// Stream both-optimal lines, one USI line per row.
    pub fn stream_optimal_lines(&mut self, start: &Position, dtm: u32,
                                 out: &mut dyn Write) -> io::Result<u128> {
        let mut st = self.enum_state(start, dtm)?;
        let count = self.count_lines(&mut st, start, dtm);
        self.save_enum(&mut st);
        let mut line = Vec::new();
        self.stream_lines(&mut st, start, dtm, &mut line, out)?;
        Ok(count)
    }
    /// Collecting wrapper for small cases / tests only.
    pub fn optimal_lines(&mut self, start: &Position, dtm: u32) -> Vec<Vec<Move>> {
        fn go(ks: &mut KingSet, st: &mut EnumState, pos: &Position, rem: u32,
              line: &mut Vec<Move>, out: &mut Vec<Vec<Move>>) {
            if rem == 0 {
                if pos.turn == UWATE && legal_moves(pos).is_empty() { out.push(line.clone()); }
                return;
            }
            for mv in ks.optimal_moves(st, pos, rem) {
                line.push(mv); go(ks, st, &apply(pos, mv), rem - 1, line, out); line.pop();
            }
        }
        let mut st = self.enum_state(start, dtm)
            .expect("enum checkpoint load (see error; move .enum aside to restart)");
        let mut out = Vec::new(); let mut line = Vec::new();
        go(self, &mut st, start, dtm, &mut line, &mut out);
        out
    }
}#[cfg(test)]
mod tests;
