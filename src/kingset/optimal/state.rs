//! Enumeration state entry, progress, checkpointing.
use super::super::KingSet;
use super::super::enum_state::EnumState;
use super::rss_mb;
use crate::Position;
use std::io;

impl KingSet {
    /// Enumeration entry state: resume from the enum
    /// checkpoint when present (loud error if corrupt),
    /// else fresh. Initial progress line shows loaded
    /// state sizes and RSS for feasibility judgement.
    pub(super) fn enum_state(&mut self, start: &Position, dtm: u32) -> io::Result<EnumState> {
        let mut st = match self.load_enum_state(start, dtm)? {
            Some(st) => { eprintln!("enum checkpoint loaded: adj={} counts={} bounds={}",
                st.adj.len(), st.counts.len(), st.bounds.len()); st }
            None => EnumState::new(start, dtm),
        };
        for (key, ub) in std::mem::take(&mut self.seed_bounds) {
            let e = st.bounds.entry(key).or_insert((u32::MAX, -1));
            e.0 = e.0.min(ub);
        }
        self.enum_progress(&mut st, true);
        Ok(st)
    }
    pub(super) fn save_enum(&mut self, st: &mut EnumState) {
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
    pub(super) fn enum_progress(&mut self, st: &mut EnumState, force: bool) {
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
}
