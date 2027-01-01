//! Formal rem=19 candidate benchmark: measure the
//! near-root enumeration unit (bundle probe + main
//! judgement) directly, without the exact18 re-proof
//! or the root probes that precede it in count-dag.
//! Each candidate runs under a wall-clock deadline;
//! expiry is unknown, never a disproof, and stores no
//! partial bound (see KingSet::set_deadline).
use super::super::KingSet;
use super::super::enum_state::EnumState;
use crate::{Position, SearchOutcome, apply, canonical_key, legal_moves, position_hash};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Rem19BenchConfig {
    /// Candidate USI moves at the rem=19 node, in order.
    pub candidates: Vec<String>,
    pub total_secs: f64,
    pub candidate_secs: f64,
    /// Bundle probe depth (w(B_M, bundle_depth, {5a}));
    /// 17 in production, smaller for the growth curve.
    pub bundle_depth: u32,
    /// Skip the bundle probe and judge the main
    /// mate-within-18 directly (bundle premise check).
    pub skip_bundle: bool,
}

#[derive(Clone, Debug)]
pub struct Rem19BenchRow {
    pub root_move: String,
    pub candidate: String,
    /// bundled / not-bundled / unknown / not-legal
    /// / skipped-seeded / skipped-mode
    pub bundle: &'static str,
    pub bundle_secs: f64,
    pub bundle_calls: u64,
    pub bundle_fallbacks: u64,
    /// Seeded proven upper bound for the child, if any
    /// (strategy certificate ub=18 for the reply move).
    pub seeded_ub: Option<u32>,
    /// optimal / non-optimal / unknown / seeded-optimal
    /// / skipped-bundled / skipped-unknown / not-legal
    pub main: &'static str,
    pub main_secs: f64,
    pub main_calls: u64,
    pub main_fallbacks: u64,
    pub total_secs: f64,
}

impl KingSet {
    /// Judge the configured candidates at one rem=19
    /// node (root king move 5a4a when legal, else the
    /// first legal root move; the bundle board B_M is
    /// identical across the five rem=19 nodes). The TT
    /// stays warm across candidates, so row 2 onward
    /// shows the incremental cost. Seed bounds queued
    /// via seed_bound are checked first, exactly as in
    /// enumeration: a seeded child is optimal with no
    /// bundle probe and no main search.
    pub fn rem19_bench(
        &mut self,
        start: &Position,
        cfg: &Rem19BenchConfig,
    ) -> Vec<Rem19BenchRow> {
        let root_moves = legal_moves(start);
        let root_mv = root_moves
            .iter()
            .find(|m| m.to_usi() == "5a4a")
            .copied()
            .unwrap_or(root_moves[0]);
        let node = apply(start, root_mv);
        let legal = legal_moves(&node);
        let mut st = EnumState::new(start, 20);
        for (key, ub) in std::mem::take(&mut self.seed_bounds) {
            let e = st.bounds.entry(key).or_insert((u32::MAX, -1));
            e.0 = e.0.min(ub);
        }
        let bench_start = Instant::now();
        let total_deadline = bench_start + Duration::from_secs_f64(cfg.total_secs.max(0.0));
        let mut rows = Vec::new();
        for cand in &cfg.candidates {
            let row_start = Instant::now();
            let mut row = Rem19BenchRow {
                root_move: root_mv.to_usi(),
                candidate: cand.clone(),
                bundle: "unknown",
                bundle_secs: 0.0,
                bundle_calls: 0,
                bundle_fallbacks: 0,
                seeded_ub: None,
                main: "unknown",
                main_secs: 0.0,
                main_calls: 0,
                main_fallbacks: 0,
                total_secs: 0.0,
            };
            let Some(&mv) = legal.iter().find(|m| &m.to_usi() == cand) else {
                row.bundle = "not-legal";
                row.main = "not-legal";
                rows.push(row);
                continue;
            };
            let child = apply(&node, mv);
            let key = canonical_key(position_hash(&child));
            row.seeded_ub = st
                .bounds
                .get(&key)
                .map(|&(ub, _)| ub)
                .filter(|&ub| ub != u32::MAX);
            if row.seeded_ub.is_some_and(|ub| ub <= 18) {
                row.bundle = "skipped-seeded";
                row.main = "seeded-optimal";
                row.total_secs = row_start.elapsed().as_secs_f64();
                rows.push(row);
                continue;
            }
            if Instant::now() >= total_deadline {
                row.main = "skipped-unknown";
                row.total_secs = row_start.elapsed().as_secs_f64();
                rows.push(row);
                continue;
            }
            let deadline = total_deadline
                .min(Instant::now() + Duration::from_secs_f64(cfg.candidate_secs.max(0.0)));
            self.set_deadline(Some(deadline));
            // Stage 1: bundle probe w(B_M, depth, {5a}),
            // exactly as enumeration orders it (seed first).
            let (c0, f0) = (self.stats.calls, self.stats.fallbacks);
            let t0 = Instant::now();
            let bundled = !cfg.skip_bundle
                && self.bundle_escape(Some(&mut st), &node, mv, cfg.bundle_depth + 2);
            row.bundle_secs = t0.elapsed().as_secs_f64();
            row.bundle_calls = self.stats.calls - c0;
            row.bundle_fallbacks = self.stats.fallbacks - f0;
            if self.aborted {
                row.bundle = "unknown";
                row.main = "skipped-unknown";
            } else if cfg.skip_bundle {
                row.bundle = "skipped-mode";
                let (c1, f1) = (self.stats.calls, self.stats.fallbacks);
                let t1 = Instant::now();
                row.main = match self.mate_within_outcome(&mut st, &child, 18) {
                    SearchOutcome::Proven => "optimal",
                    SearchOutcome::Disproven => "non-optimal",
                    SearchOutcome::Unknown => "unknown",
                };
                row.main_secs = t1.elapsed().as_secs_f64();
                row.main_calls = self.stats.calls - c1;
                row.main_fallbacks = self.stats.fallbacks - f1;
            } else if bundled {
                row.bundle = "bundled";
                row.main = "skipped-bundled";
            } else {
                row.bundle = "not-bundled";
                // Stage 2: main judgement mate within 18.
                let (c1, f1) = (self.stats.calls, self.stats.fallbacks);
                let t1 = Instant::now();
                if row.seeded_ub.is_some_and(|ub| ub <= 18) {
                    row.main = "seeded-optimal";
                } else {
                    row.main = match self.mate_within_outcome(&mut st, &child, 18) {
                        SearchOutcome::Proven => "optimal",
                        SearchOutcome::Disproven => "non-optimal",
                        SearchOutcome::Unknown => "unknown",
                    };
                }
                row.main_secs = t1.elapsed().as_secs_f64();
                row.main_calls = self.stats.calls - c1;
                row.main_fallbacks = self.stats.fallbacks - f1;
            }
            self.set_deadline(None);
            row.total_secs = row_start.elapsed().as_secs_f64();
            rows.push(row);
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Deadline expiry is unknown and poisons nothing:
    // an aborted probe on a proven position must not
    // store a disproof that the retry would read back.
    #[test]
    fn deadline_abort_stores_no_bound() {
        let pos = Position::from_sfen(
            "6k2/3+P5/6+B2/9/9/9/PP1PPPPPP/2R6/LNSGKGSNL b -",
        )
        .unwrap();
        let k = pos.king_square(crate::UWATE).unwrap();
        let mut b = pos;
        b.board[k] = 0;
        let mut ks = KingSet::new();
        ks.set_deadline(Some(Instant::now()));
        let mask = ks.w(&b, 3, crate::bit(k));
        assert!(ks.deadline_aborted());
        assert_eq!(mask & crate::bit(k), 0);
        ks.set_deadline(None);
        let mask = ks.w(&b, 3, crate::bit(k));
        assert!(!ks.deadline_aborted());
        assert_ne!(mask & crate::bit(k), 0, "mate-in-1 must prove at d=3");
    }

    // Tiny deadlines: unseeded candidates are unknown,
    // the bench still returns promptly, and the seeded
    // strategy reply is optimal with no search at all
    // (seed checked before the bundle probe).
    #[test]
    fn rem19_bench_tiny_deadline_unknown() {
        let start = crate::handicap("19").unwrap();
        let mut ks = KingSet::new();
        let root = legal_moves(&start)
            .into_iter()
            .find(|m| m.to_usi() == "5a4a")
            .unwrap();
        let node = apply(&start, root);
        let reply = legal_moves(&node)
            .into_iter()
            .find(|m| m.to_usi() == "2h7h")
            .unwrap();
        ks.seed_bound(&apply(&node, reply), 18);
        let cfg = Rem19BenchConfig {
            candidates: vec!["9g9f".into(), "8g8f".into(), "2h7h".into()],
            total_secs: 0.001,
            candidate_secs: 0.001,
            bundle_depth: 17,
            skip_bundle: false,
        };
        let t = Instant::now();
        let rows = ks.rem19_bench(&start, &cfg);
        assert!(t.elapsed() < Duration::from_secs(10));
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].root_move, "5a4a");
        for row in &rows[..2] {
            assert!(
                row.main == "unknown" || row.main == "skipped-unknown",
                "{} main={}",
                row.candidate,
                row.main
            );
        }
        assert_eq!(rows[2].bundle, "skipped-seeded");
        assert_eq!(rows[2].main, "seeded-optimal");
        assert_eq!(rows[2].bundle_calls, 0);
        assert_eq!(rows[2].seeded_ub, Some(18));
        assert_eq!(rows[0].seeded_ub, None);
    }
}
