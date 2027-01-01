//! Mirror-twin regression tests for optimal enumeration.
    use super::*;
    use std::collections::HashMap;
    fn exact(pos: &Position, usi: &str) -> Move {
        let p = Move::from_usi(usi).unwrap();
        legal_moves(pos).into_iter().find(|m| m.from() == p.from()
            && m.to() == p.to() && m.promote() == p.promote()
            && (p.from().is_some() || m.kind() == p.kind()))
            .unwrap_or_else(|| panic!("{usi} not legal in {}", pos.to_sfen()))
    }
    fn replay(pos: &Position, usis: &[&str]) -> Position {
        usis.iter().fold(*pos, |p, u| apply(&p, exact(&p, u)))
    }
    // Symmetric mate in 2, uwate to move in check from P5b:
    // king escapes only to 4a or 6a (mirror twins at
    // remaining 1), then S3c-4b / S7c-6b and similar mates.
    // Canonical-keyed adjacency would hand one twin the
    // other's unmirrored moves: illegal lines, open DAG.
    #[test]
    fn mirror_twins_count_stream_dag_closure() {
        let pos = Position::from_sfen(
            "4k4/4P4/2SP1PS2/3N1N3/9/9/9/9/4K4 w -").unwrap();
        let mut ks = KingSet::new();
        let mut legal: Vec<String> = legal_moves(&pos).iter()
            .map(|m| m.to_usi()).collect();
        legal.sort();
        assert_eq!(legal, ["5a4a", "5a6a"], "only twin escapes");
        let lines = ks.optimal_lines(&pos, 2);
        assert!(!lines.is_empty());
        assert_eq!(ks.count_optimal_lines(&pos, 2), lines.len() as u128);
        let usi: Vec<Vec<String>> = lines.iter()
            .map(|l| l.iter().map(|m| m.to_usi()).collect()).collect();
        for l in &usi {
            assert_eq!(l.len(), 2);
            let end = replay(&pos, &l.iter().map(|s| s.as_str()).collect::<Vec<_>>());
            assert_eq!(end.turn, UWATE);
            assert!(legal_moves(&end).is_empty(), "terminal mate: {l:?}");
        }
        for escape in ["5a4a", "5a6a"] {
            assert!(usi.iter().any(|l| l[0] == escape),
                "twin escape {escape} present");
        }
        let mut buf = Vec::new();
        let n = ks.stream_optimal_lines(&pos, 2, &mut buf).unwrap();
        assert_eq!(n, lines.len() as u128);
        let text = String::from_utf8(buf).unwrap();
        assert_eq!(text.lines().count(), lines.len());
        for row in text.lines() {
            let end = replay(&pos, &row.split(' ').collect::<Vec<_>>());
            assert!(legal_moves(&end).is_empty(), "streamed mate: {row}");
        }
        let mut dag = Vec::new();
        let (dl, nodes, edges) = ks.write_optimal_dag_json(&pos, 2, &mut dag).unwrap();
        assert_eq!(dl, lines.len() as u128);
        let text = String::from_utf8(dag).unwrap();
        let mut entries: HashMap<(String, u32), Vec<String>> = HashMap::new();
        for row in text.lines().skip(1) {
            if row == "}}" { continue; }
            let (key, rest) = row.split_once("\":[").unwrap();
            let key = key.trim_start_matches('"');
            let (sfen, rem) = key.rsplit_once('|').unwrap();
            let moves: Vec<String> = rest.trim_end_matches([']', ','])
                .split(',').filter(|s| !s.is_empty())
                .map(|s| s.trim_matches('"').to_string()).collect();
            entries.insert((sfen.to_string(), rem.parse().unwrap()), moves);
        }
        assert_eq!(entries.len(), nodes);
        assert_eq!(entries.values().map(|m| m.len()).sum::<usize>(), edges);
        for escape in ["5a4a", "5a6a"] {
            let twin = replay(&pos, &[escape]);
            assert!(entries.contains_key(&(twin.to_sfen(), 1)),
                "twin DAG node {escape}");
        }
        fn dp(entries: &HashMap<(String, u32), Vec<String>>,
              key: &(String, u32), memo: &mut HashMap<(String, u32), u128>) -> u128 {
            if let Some(&c) = memo.get(key) { return c; }
            let p = Position::from_sfen(&key.0).unwrap();
            let mut total = 0u128;
            for u in &entries[key] {
                let child = apply(&p, exact(&p, u));
                total += if key.1 == 1 {
                    assert_eq!(child.turn, UWATE);
                    assert!(legal_moves(&child).is_empty());
                    1
                } else {
                    let ck = (child.to_sfen(), key.1 - 1);
                    assert!(entries.contains_key(&ck), "DAG closure: {ck:?}");
                    dp(entries, &ck, memo)
                };
            }
            memo.insert(key.clone(), total);
            total
        }
        let root = (pos.to_sfen(), 2);
        assert_eq!(dp(&entries, &root, &mut HashMap::new()), dl);
    }

    // Streaming DAG write: entries reach the writer during
    // the walk (header flushed before the body), not in
    // one buffered dump at the end.
    #[test]
    fn dag_write_streams_and_flushes() {
        struct Counting { buf: Vec<u8>, flushes: usize, first_flush_len: usize }
        impl Write for Counting {
            fn write(&mut self, b: &[u8]) -> io::Result<usize> {
                self.buf.extend_from_slice(b); Ok(b.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                if self.flushes == 0 { self.first_flush_len = self.buf.len(); }
                self.flushes += 1; Ok(())
            }
        }
        let pos = Position::from_sfen(
            "4k4/4P4/2SP1PS2/3N1N3/9/9/9/9/4K4 w -").unwrap();
        let mut ks = KingSet::new();
        let mut w = Counting { buf: Vec::new(), flushes: 0, first_flush_len: 0 };
        let (lines, nodes, edges) = ks.write_optimal_dag_json(&pos, 2, &mut w).unwrap();
        let text = String::from_utf8(w.buf.clone()).unwrap();
        eprintln!("fixture dag lines={lines} nodes={nodes} edges={edges} bytes={} flushes={}",
            w.buf.len(), w.flushes);
        assert!(w.flushes >= 2, "header + final flush");
        assert!(w.first_flush_len < w.buf.len(), "header flushed before body");
        assert!(text.starts_with(&format!(
            "{{\"dtm\":2,\"lines\":\"{lines}\",\"nodes\":{nodes},\"edges\":{edges},\"dag\":{{")));
        assert!(text.trim_end().ends_with("}}"));
        assert_eq!(text.lines().count(), nodes + 2);
    }
    #[test]
    fn proven_or_loud_outcomes() {
        assert!(proven_or_loud(SearchOutcome::Proven));
        assert!(!proven_or_loud(SearchOutcome::Disproven));
    }
    #[test]
    #[should_panic(expected = "Unknown")]
    fn proven_or_loud_unknown_panics() {
        proven_or_loud(SearchOutcome::Unknown);
    }
    // Decomposition must not change probe outcomes:
    // count with every probe decomposed ply-by-ply
    // (threshold 0) equals count with no decomposition.
    #[test]
    fn decomposed_probes_match_direct() {
        let pos = Position::from_sfen(
            "4k4/4P4/2SP1PS2/3N1N3/9/9/9/9/4K4 w -").unwrap();
        let mut direct = KingSet::new();
        direct.decompose_above = 99;
        let want = direct.count_optimal_lines(&pos, 2);
        let mut decomp = KingSet::new();
        decomp.decompose_above = 0;
        assert_eq!(decomp.count_optimal_lines(&pos, 2), want);
        assert_eq!(decomp.optimal_lines(&pos, 2).len() as u128, want);
    }
    // Decomposition cost multiplier (ignored benchmark):
    // production d=18 probe decomposed to d<=12 leaves
    // consumed 114M calls in its first d=15 subtree
    // (2027-01-01 11:38 JST), so measure direct vs
    // decomposed mate_within_bounded on the same probe
    // position at a shallower depth, fresh small TT per
    // arm. Run: DECOMP_PROBE_D=12 cargo test --release
    // --lib decomposed_probe_cost -- --ignored --nocapture
    #[test]
    #[ignore]
    fn decomposed_probe_cost() {
        use crate::kingset::enum_state::EnumState;
        use crate::KingSetConfig;
        // Production probe 6 child: rem18, uwate to move.
        let pos = Position::from_sfen(
            "9/3k5/9/9/9/P8/1PPPPPPPP/1B5R1/LNSGKGSNL w -").unwrap();
        let d: u32 = std::env::var("DECOMP_PROBE_D").ok()
            .and_then(|v| v.parse().ok()).unwrap_or(12);
        let cfg = || KingSetConfig {
            main_tt_bytes: 32 << 20, d2_tt_bytes: 8 << 20,
            legacy_table_capacity: 262_144,
            fallback_cache_cap: 100_000, checkpoint_secs: 120,
        };
        let mut want = None;
        for above in [99u32, 12, 10, 8] {
            let mut ks = KingSet::with_config(cfg());
            ks.decompose_above = above;
            let mut st = EnumState::new(&pos, d);
            let t = std::time::Instant::now();
            let proven = ks.mate_within_bounded(&mut st, &pos, d);
            eprintln!("above={above} d={d} proven={proven} \
                calls={} fallbacks={} fallback_secs={:.2} \
                evictions={} mate_calls={} bounds={} secs={:.3}",
                ks.stats.calls, ks.stats.fallbacks,
                ks.stats.fallback_secs, ks.tt_evictions(),
                st.mate_calls, st.bounds.len(),
                t.elapsed().as_secs_f64());
            match want {
                None => want = Some(proven),
                Some(w) => assert_eq!(proven, w),
            }
        }
    }
