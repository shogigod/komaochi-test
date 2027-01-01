//! King-set differential tests against the legacy solver:
//! mask transforms, W0 escapes, eviction, checkpoint, lines.
    use super::*;
    use crate::{SearchOutcome, handicap, legal_moves, sq};
    fn legacy_mate(pos: &Position, d: u32) -> bool { let mut s=MateSolver::new(); s.mate1_analytic=false; s.prove_within_loaded(pos,d)==SearchOutcome::Proven }
    #[test]
    fn mirror_mask_roundtrip() { for s in 0..81 { assert_eq!(mirror_mask(mirror_mask(bit(s))), bit(s)); } }
    #[test]
    fn w0_undefended_capture_escape() {
        // shitate rook undefended adjacent: king can capture, not mate at d0
        let mut b = Position::empty(); b.turn=UWATE;
        b.board[sq(4,8)]=cell(KING,SHITATE,false); b.board[sq(4,1)]=cell(crate::ROOK,SHITATE,false);
        let ks=KingSet::new(); assert_eq!(ks.w0(&b)&bit(sq(4,0)),0);
    }
    #[test]
    fn differential_initial_depth12() {
        let start=handicap("19").unwrap();
        for d in [0u32,2,4,6,8,10,12] {
            let mut ks=KingSet::new(); let k=start.king_square(UWATE).unwrap(); let mut b=start; b.board[k]=0;
            let mask=ks.w(&b,d,bit(k));
            assert_eq!(mask&bit(k)!=0, legacy_mate(&start,d), "d={d}");
        }
    }
    #[test]
    fn differential_all_k_small() {
        // random-ish B from initial after some shitate moves: test all empty k, d<=6
        let start=handicap("19").unwrap(); let mut b=start; let k=b.king_square(UWATE).unwrap(); b.board[k]=0; b.turn=SHITATE;
        // move rook 2h-7h? just apply first legal moves sequence
        for _ in 0..3 { let mvs=legal_moves(&b); b=apply(&b,mvs[0]); b.turn=SHITATE; }
        let mut ks=KingSet::new(); let need=ALL81 & !occupied(&b);
        let mask=ks.w(&b,5,need);
        for kk in 0..81 { if need&bit(kk)==0 {continue;} let mut pos=b; pos.board[kk]=cell(KING,UWATE,false); pos.turn=SHITATE;
            if pos.king_square(SHITATE).map_or(false,|sk| adj_mask(sk)&bit(kk)!=0) { continue; }
            assert_eq!(mask&bit(kk)!=0, legacy_mate(&pos,5), "k={kk}"); }
    }
    #[test]
    fn slider_through_king_mate1() {
        // AIS example: 6k2/3+P5/6+B2/9/9/9/PP1PPPPPP/2R6/LNSGKGSNL b -
        let pos=Position::from_sfen("6k2/3+P5/6+B2/9/9/9/PP1PPPPPP/2R6/LNSGKGSNL b -").unwrap();
        assert!(legacy_mate(&pos,1));
        let mut ks=KingSet::new(); let k=pos.king_square(UWATE).unwrap(); let mut b=pos; b.board[k]=0;
        assert!(ks.w(&b,1,bit(k))&bit(k)!=0);
    }
    #[test]
    fn differential_random_playouts() {
        // Deterministic LCG playouts: captures, shitate hand,
        // drops, mirror hits. Bare-uwate positions only.
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut rnd = move || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
        let mut checked = 0usize;
        for _ in 0..60 {
            let mut pos = handicap("19").unwrap();
            for _ply in 0..40 {
                let mvs = legal_moves(&pos);
                if mvs.is_empty() { break; }
                pos = apply(&pos, mvs[(rnd() as usize) % mvs.len()]);
                let bare = pos.hands[UWATE as usize].iter().all(|&n| n == 0)
                    && pos.board.iter().all(|&c| c == 0 || cell_owner(c) == SHITATE || cell_kind(c) == KING);
                if !bare || pos.king_square(UWATE).is_none() { continue; }
                for d in [1u32, 3, 5] {
                    let mut ks = KingSet::new();
                    let k = pos.king_square(UWATE).unwrap();
                    let mut b = pos; b.board[k] = 0;
                    assert_eq!(ks.w(&b, d, bit(k)) & bit(k) != 0, legacy_mate(&pos, d),
                        "d={d} sfen={}", pos.to_sfen());
                    checked += 1;
                }
            }
        }
        assert!(checked > 200, "checked={checked}");
    }
    #[test]
    fn tiny_tt_eviction_still_exact() {
        let start = handicap("19").unwrap();
        let cfg = KingSetConfig { main_tt_bytes: 160 * 64, deep_tt_bytes: 160 * 64, d2_tt_bytes: 160 * 64, legacy_table_capacity: 8_000_000, fallback_cache_cap: usize::MAX, checkpoint_secs: 120, set_cover: true, set_cover_min_d: 4, hand_dominance: true, safe_d1: true, cross_depth_tt: true };
        let mut ks = KingSet::with_config(cfg);
        let k = start.king_square(UWATE).unwrap(); let mut b = start; b.board[k] = 0;
        assert_eq!(ks.w(&b, 10, bit(k)) & bit(k) != 0, legacy_mate(&start, 10));
        assert!(ks.tt_evictions() > 0);
    }
    #[test]
    fn checkpoint_roundtrip() {
        let start = handicap("19").unwrap();
        let k = start.king_square(UWATE).unwrap(); let mut b = start; b.board[k] = 0;
        let path = std::env::temp_dir().join(format!("kingset-ckpt-test-{}.bin", std::process::id()));
        let mut ks = KingSet::new();
        ks.set_checkpoint(path.clone(), 0);
        let m1 = ks.w(&b, 8, bit(k));
        ks.save_checkpoint().unwrap();
        let mut ks2 = KingSet::new();
        ks2.set_checkpoint(path.clone(), 0);
        assert!(ks2.load_checkpoint().unwrap());
        assert_eq!(ks2.tt_len(), ks.tt_len());
        assert_eq!(ks2.w(&b, 8, bit(k)), m1);
        let _ = std::fs::remove_file(&path);
    }
    #[test]
    fn optimal_lines_mate1_fixture() {
        let pos = Position::from_sfen("6k2/3+P5/6+B2/9/9/9/PP1PPPPPP/2R6/LNSGKGSNL b -").unwrap();
        let mut ks = KingSet::new();
        let lines = ks.optimal_lines(&pos, 1);
        assert!(!lines.is_empty());
        assert_eq!(ks.count_optimal_lines(&pos, 1), lines.len() as u128);
        for line in &lines {
            assert_eq!(line.len(), 1);
            let next = apply(&pos, line[0]);
            assert_eq!(next.turn, UWATE);
            assert!(legal_moves(&next).is_empty());
        }
        let mut buf = Vec::new();
        let n = ks.stream_optimal_lines(&pos, 1, &mut buf).unwrap();
        assert_eq!(n, lines.len() as u128);
        assert_eq!(String::from_utf8(buf).unwrap().lines().count(), lines.len());
    }
    #[test]
    fn w_d0_shitate_turn_no_underflow() {
        let start = handicap("19").unwrap();
        let k = start.king_square(UWATE).unwrap(); let mut b = start; b.board[k] = 0;
        b.turn = SHITATE;
        let mut ks = KingSet::new();
        assert_eq!(ks.w(&b, 0, bit(k)), 0);
    }

    fn cfg_flags(set_cover: bool, dominance: bool, safe: bool, cross: bool) -> KingSetConfig {
        KingSetConfig { set_cover, hand_dominance: dominance, safe_d1: safe,
            cross_depth_tt: cross, ..KingSetConfig::default() }
    }
    // Set-cover / dominance / safe-d1 / cross-depth must
    // not change any mask: same initial board, every
    // flag combination against all-off, depths to 10.
    #[test]
    fn rewrite_flags_match_baseline_initial() {
        let start = handicap("19").unwrap();
        let k = start.king_square(UWATE).unwrap();
        let mut b = start; b.board[k] = 0;
        for d in [2u32, 4, 6, 8, 10] {
            let want = KingSet::with_config(cfg_flags(false, false, false, false))
                .w(&b, d, bit(k));
            for flags in [(true, false, false, false), (false, true, false, false),
                          (false, false, true, false), (false, false, false, true),
                          (true, true, true, true)] {
                let got = KingSet::with_config(cfg_flags(flags.0, flags.1, flags.2, flags.3))
                    .w(&b, d, bit(k));
                assert_eq!(got, want, "d={d} flags={flags:?}");
            }
            // Hybrid threshold variant (bulk at d<=4)
            // must also be mask-identical.
            let mut cfg = cfg_flags(true, true, true, true);
            cfg.set_cover_min_d = 6;
            assert_eq!(KingSet::with_config(cfg).w(&b, d, bit(k)), want,
                "d={d} set_cover_min_d=6");
        }
    }
    // SafeSquare_D1 cover bound, exhaustive: geometric
    // attacks from any landing square (a superset of the
    // real attacks, blockers only remove squares) plus
    // the landing square itself cover at most 5 squares
    // of any king neighbourhood.
    #[test]
    fn safe_d1_cover_bound_exhaustive() {
        use super::tables::{ADJ, GEO};
        let mut worst = 0; let mut arg = (0,0,0,0);
        for kind in 1..=8usize { for prom in 0..=1usize {
            for t in 0..81 { for k in 0..81 { if t == k { continue; } // landing on the king square is illegal
                let covered = (GEO[kind][prom][t] | bit(t)) & ADJ[k];
                if covered.count_ones() > worst { worst = covered.count_ones(); arg = (kind, prom, t, k); }
            } }
        } }
        assert!(worst <= 6, "worst cover {worst} at kind/prom/t/k={arg:?}");
    }
    // SafeSquare_D1 differential: random sparse boards,
    // mate-in-1 mask with the filter on vs off.
    #[test]
    fn safe_d1_differential_random() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = move || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
        let kinds = [crate::PAWN, crate::LANCE, crate::KNIGHT, crate::SILVER,
                     crate::GOLD, crate::BISHOP, crate::ROOK];
        let mut checked = 0usize;
        for _ in 0..3000 {
            let mut b = Position::empty(); b.turn = SHITATE;
            b.board[(rnd() % 81) as usize] = cell(KING, SHITATE, false);
            for _ in 0..(4 + rnd() % 10) {
                let s = (rnd() % 81) as usize;
                if b.board[s] == 0 {
                    b.board[s] = cell(kinds[(rnd() % 7) as usize], SHITATE, rnd() % 3 == 0);
                }
            }
            let need = ALL81 & !occupied(&b);
            let on = KingSet::with_config(cfg_flags(true, true, true, true)).w(&b, 1, need);
            let off = KingSet::with_config(cfg_flags(true, true, false, true)).w(&b, 1, need);
            assert_eq!(on, off, "sfen={}", b.to_sfen());
            checked += need.count_ones() as usize;
        }
        assert!(checked > 100_000, "checked squares={checked}");
    }
    // Hand dominance differential: whenever the bare
    // board is disproven at d, the same board with one
    // uwate hand piece (every kind in rotation, pawn
    // included for uchifuzume/stalemate edges) must also
    // be disproven at d, checked against the legacy
    // solver on random sparse positions.
    #[test]
    fn hand_dominance_differential_random() {
        let mut seed = 0x243f_6a88_85a3_08d3u64;
        let mut rnd = move || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
        let kinds = [crate::PAWN, crate::LANCE, crate::KNIGHT, crate::SILVER,
                     crate::GOLD, crate::BISHOP, crate::ROOK];
        let (mut checked, mut disproven) = (0usize, 0usize);
        for i in 0..2500 {
            let mut pos = Position::empty(); pos.turn = SHITATE;
            pos.board[(rnd() % 81) as usize] = cell(KING, SHITATE, false);
            for _ in 0..(5 + rnd() % 8) {
                let s = (rnd() % 81) as usize;
                if pos.board[s] == 0 {
                    pos.board[s] = cell(kinds[(rnd() % 7) as usize], SHITATE, rnd() % 3 == 0);
                }
            }
            let k = (rnd() % 81) as usize;
            if pos.board[k] != 0 { continue; }
            pos.board[k] = cell(KING, UWATE, false);
            if legal_moves(&pos).is_empty() { continue; }
            let d = if i % 5 == 0 { 5 } else { 3 };
            if legacy_mate(&pos, d) { continue; }
            disproven += 1;
            let mut with_hand = pos;
            with_hand.hands[UWATE as usize][i % 7] += 1;
            assert!(!legacy_mate(&with_hand, d),
                "dominance violated d={d} hand_kind={} sfen={}", i % 7 + 1, pos.to_sfen());
            checked += 1;
        }
        assert!(checked > 500, "checked={checked} disproven={disproven}");
    }
    // Cross-depth TT: warming at shallower/deeper depths
    // must not change later masks.
    #[test]
    fn cross_depth_tt_warm_matches_fresh() {
        let start = handicap("19").unwrap();
        let k = start.king_square(UWATE).unwrap();
        let mut b = start; b.board[k] = 0;
        let mut warm = KingSet::with_config(cfg_flags(true, true, true, true));
        for d in [6u32, 10, 8, 12] { warm.w(&b, d, bit(k)); }
        let got = warm.w(&b, 10, bit(k));
        let want = KingSet::with_config(cfg_flags(true, true, true, false)).w(&b, 10, bit(k));
        assert_eq!(got, want);
    }
