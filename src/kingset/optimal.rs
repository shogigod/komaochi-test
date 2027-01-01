//! Both-optimal line enumeration as a DAG: optimal-move
//! adjacency is memoised per (canonical key, remaining),
//! proven/disproven bounds are inherited across visits,
//! lines are counted by DP and streamed, never collected.
use super::KingSet;
use crate::{Move, Position, SearchOutcome, UWATE, apply, bit, canonical_key, cell_kind, cell_owner, legal_moves, position_hash, KING};
use std::collections::HashMap;
use std::io::{self, Write};
struct EnumState {
    started: std::time::Instant, last_log: std::time::Instant,
    last_ckpt: std::time::Instant, mate_calls: u64, computed: u64,
    adj: HashMap<((u64, u64), u32), Vec<Move>, crate::FastBuildHasher>,
    // canonical key -> (proven within ub, disproven within lb)
    bounds: HashMap<(u64, u64), (u32, i64), crate::FastBuildHasher>,
    counts: HashMap<((u64, u64), u32), u128, crate::FastBuildHasher>,
}
impl Default for EnumState {
    fn default() -> Self { let now = std::time::Instant::now();
        Self { started: now, last_log: now, last_ckpt: now, mate_calls: 0, computed: 0,
            adj: HashMap::default(), bounds: HashMap::default(), counts: HashMap::default() } }
}
impl KingSet {
    fn enum_progress(&mut self, st: &mut EnumState, force: bool) {
        if !force && st.last_log.elapsed().as_secs() < 60 { return; }
        st.last_log = std::time::Instant::now();
        eprintln!("enum-progress elapsed={:.1}s computed_nodes={} adj={} counts={} bounds={} mate_calls={} calls={} fallbacks={} fallback_secs={:.1} tt_main={} tt_d2={} evictions={}",
            st.started.elapsed().as_secs_f64(), st.computed, st.adj.len(), st.counts.len(), st.bounds.len(),
            st.mate_calls, self.stats.calls, self.stats.fallbacks, self.stats.fallback_secs,
            self.tt_len(), self.tt_d2_len(), self.tt_evictions());
        if st.last_ckpt.elapsed().as_secs() >= 300 {
            st.last_ckpt = std::time::Instant::now();
            match self.save_checkpoint() { Ok(()) => eprintln!("enum-progress checkpoint saved"),
                Err(e) => eprintln!("enum-progress checkpoint failed: {e}") }
        }
    }
    fn mate_within_bounded(&mut self, st: &mut EnumState, pos: &Position, d: u32) -> bool {
        st.mate_calls += 1;
        if st.mate_calls % 4096 == 0 { self.enum_progress(st, false); }
        let key = canonical_key(position_hash(pos));
        let (ub, lb) = st.bounds.get(&key).copied().unwrap_or((u32::MAX, -1));
        if d >= ub { return true; }
        if (d as i64) <= lb { return false; }
        let bare = pos.hands[UWATE as usize].iter().all(|&n| n == 0)
            && pos.board.iter().all(|&c| c == 0 || cell_owner(c) == crate::SHITATE || cell_kind(c) == KING);
        let proven = if bare {
            let k = pos.king_square(UWATE).unwrap(); let mut b = *pos; b.board[k] = 0;
            self.w(&b, d, bit(k)) & bit(k) != 0
        } else {
            self.stats.fallbacks += 1;
            self.legacy.prove_within_loaded(pos, d) == SearchOutcome::Proven
        };
        let e = st.bounds.entry(key).or_insert((u32::MAX, -1));
        if proven { e.0 = e.0.min(d); } else { e.1 = e.1.max(d as i64); }
        proven
    }
    /// Optimal moves at an exact-DTM node (mate in exactly
    /// `remaining`, caller guarantees the node invariant).
    fn optimal_moves(&mut self, st: &mut EnumState, pos: &Position, remaining: u32) -> Vec<Move> {
        if remaining == 0 { return Vec::new(); }
        let key = (canonical_key(position_hash(pos)), remaining);
        if let Some(m) = st.adj.get(&key) { return m.clone(); }
        st.computed += 1;
        if st.computed % 1024 == 0 { self.enum_progress(st, false); }
        // Parent bound inheritance: node is proven(remaining)
        // and disproven(remaining-2); record before probing.
        let ck = key.0;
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
            total = total.saturating_add(self.count_lines(st, &apply(pos, mv), remaining - 1));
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
        let mut st = EnumState::default();
        self.count_lines(&mut st, start, dtm)
    }
    /// Build DAG, count lines, write DAG JSON:
    /// {"dtm":N,"lines":"...","nodes":N,"edges":N,
    ///  "dag":{"<SFEN>|<remaining>":["USI",...]}}
    /// Returns (lines, nodes, edges). No line expansion.
    pub fn write_optimal_dag_json(&mut self, start: &Position, dtm: u32,
                                  out: &mut dyn Write) -> io::Result<(u128, usize, usize)> {
        let mut st = EnumState::default();
        let lines = self.count_lines(&mut st, start, dtm);
        // Re-walk reachable nodes to record SFEN per adj key.
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![(*start, dtm)];
        let mut entries: Vec<(String, u32, Vec<Move>)> = Vec::new();
        while let Some((pos, rem)) = stack.pop() {
            if rem == 0 { continue; }
            let key = (canonical_key(position_hash(&pos)), rem);
            if !seen.insert(key) { continue; }
            let moves = self.optimal_moves(&mut st, &pos, rem);
            for mv in &moves { stack.push((apply(&pos, *mv), rem - 1)); }
            entries.push((pos.to_sfen(), rem, moves));
        }
        entries.sort_by(|a,b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let nodes = entries.len();
        let edges: usize = entries.iter().map(|e| e.2.len()).sum();
        writeln!(out, "{{\"dtm\":{dtm},\"lines\":\"{lines}\",\"nodes\":{nodes},\"edges\":{edges},\"dag\":{{")?;
        for (i, (sfen, rem, moves)) in entries.iter().enumerate() {
            let usi: Vec<String> = moves.iter().map(|m| format!("\"{}\"", m.to_usi())).collect();
            writeln!(out, "\"{sfen}|{rem}\":[{}]{}", usi.join(","), if i + 1 < nodes { "," } else { "" })?;
        }
        writeln!(out, "}}}}")?;
        Ok((lines, nodes, edges))
    }
    /// Stream both-optimal lines, one USI line per row.
    pub fn stream_optimal_lines(&mut self, start: &Position, dtm: u32,
                                 out: &mut dyn Write) -> io::Result<u128> {
        let mut st = EnumState::default();
        let count = self.count_lines(&mut st, start, dtm);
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
        let mut st = EnumState::default();
        let mut out = Vec::new(); let mut line = Vec::new();
        go(self, &mut st, start, dtm, &mut line, &mut out);
        out
    }
}
