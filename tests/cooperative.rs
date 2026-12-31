//! Cooperative mate line: one legal line, uwate helping.
//! This is a seed for reverse analysis, never a strategy:
//! it proves nothing against any other uwate reply.

use komaochi_test::{UWATE, apply, handicap, in_check, legal_moves};

// The 18-ply line found by rollout (286/2000 seeds at
// depth 32): uwate cooperates, walking the king 5a-5b-6a-5a-6a
// into the promoted bishop and promoted pawn net. Every move
// is resolved against the legal moves of its position, so the
// line is verified by the rules, not trusted from the search.
#[test]
fn ten_piece_cooperative_mate_within_32() {
    let line = [
        "5a5b", "5g5f", "4c4d", "5f5e", "5c5d", "5e5d", "6c6d", "7g7f", "2c2d", "8h4d", "9c9d",
        "4d5c+", "5b6a", "5c6c", "6a5a", "5d5c+", "5a6a", "6c6b",
    ];
    assert!(line.len() <= 32);
    let mut pos = handicap("10").unwrap();
    assert_eq!(pos.turn, UWATE);
    for usi in line {
        let mv = legal_moves(&pos)
            .into_iter()
            .find(|mv| mv.to_usi() == usi)
            .unwrap_or_else(|| panic!("{usi} legal in {}", pos.to_sfen()));
        pos = apply(&pos, mv);
    }
    // Mate, not stalemate: uwate to move, in check, no reply.
    assert_eq!(pos.turn, UWATE);
    assert!(in_check(&pos, UWATE), "final {}", pos.to_sfen());
    assert!(legal_moves(&pos).is_empty(), "final {}", pos.to_sfen());
}

// Representative cooperative lines: rook sideways on rank 6,
// then promotion on rank 3. Each line is legal move by move;
// none is claimed to mate by itself or to be a strategy.
#[test]
fn representative_sideways_lines_are_legal() {
    let lines: [&[&str]; 3] = [
        &[
            "5a6b", "2h7h", "6b7b", "7g7f", "7b8b", "7f7e", "8b7b", "7h7f", "7b8b", "7f5f", "8b7b",
            "5f5c+",
        ],
        &[
            "5a6b", "2h7h", "6b7b", "7g7f", "7b8b", "7f7e", "8b9b", "7e7d", "7c7d", "7h7d", "9b8b",
        ],
        &[
            "9c9d", "2h7h", "9d9e", "7g7f", "9e9f", "9g9f", "5a6b", "7f7e", "6b7b", "7h7f", "7b6b",
            "7f3f", "6b7b", "3f3c+",
        ],
    ];
    for line in lines {
        assert!(line.len() <= 32);
        let mut pos = handicap("10").unwrap();
        for usi in line {
            let mv = legal_moves(&pos)
                .into_iter()
                .find(|mv| mv.to_usi() == *usi)
                .unwrap_or_else(|| panic!("{usi} legal in {}", pos.to_sfen()));
            pos = apply(&pos, mv);
        }
    }
}

// Complete enumeration against every uwate reply for the
// 6-file sideways guide, the only target file with any
// cooperative mate path: distributions sum to the totals
// and every terminal path is accounted for.
#[test]
fn sideways_guide_enumeration_target_6() {
    let e = komaochi_test::enumerate_sideways_guide(6);
    eprintln!("sideways target 6: {e:?}");
    assert_eq!(e.mate_by_ply.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.mate_by_first.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.total_by_first.values().sum::<u128>(), e.total_paths());
    assert!(e.mate_by_ply.keys().all(|&ply| ply <= 32));
    // Exact exhaustive counts over all uwate replies.
    assert_eq!(e.mate_paths, 14);
    assert_eq!(e.mate_by_ply.get(&12), Some(&14));
    assert_eq!(e.mate_by_first.get("4c4d"), Some(&8));
    assert_eq!(e.mate_by_first.get("5a4b"), Some(&3));
    assert_eq!(e.mate_by_first.get("5a5b"), Some(&3));
    assert_eq!(e.undefined_paths, 5_658_138);
    assert_eq!(e.illegal_paths, 3_102_491);
    assert_eq!(e.capture_unavailable_paths, 16);
    assert_eq!(e.stalemate_paths, 0);
    assert_eq!(e.total_paths(), 8_760_659);
}

// Finishing template TcTb after the promotion: the 3-file
// guide, which mates in zero branches at 33R+ alone, mates
// in 120,524 paths once 3c3b follows; distributions sum to
// the totals and every terminal path is accounted for.
#[test]
fn sideways_guide_finish_target_3_step_to_b() {
    let e = komaochi_test::enumerate_sideways_guide_finish(3, &["TcTb"]);
    eprintln!("sideways target 3 finish TcTb: {e:?}");
    assert_eq!(e.mate_by_ply.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.mate_by_first.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.total_by_first.values().sum::<u128>(), e.total_paths());
    assert!(e.mate_by_ply.keys().all(|&ply| ply <= 32));
    assert_eq!(e.mate_paths, 120_524);
    assert_eq!(e.mate_by_ply.get(&14), Some(&117_348));
    assert_eq!(e.mate_by_ply.get(&16), Some(&3_176));
    assert_eq!(e.mate_by_first.get("5a4a"), Some(&34_135));
    assert_eq!(e.mate_by_first.get("5a4b"), Some(&34_159));
    assert_eq!(e.mate_by_first.len(), 14);
    assert_eq!(e.undefined_paths, 56_414_986);
    assert_eq!(e.illegal_paths, 3_289_823);
    assert_eq!(e.capture_unavailable_paths, 16);
    assert_eq!(e.stalemate_paths, 0);
    assert_eq!(e.total_paths(), 59_825_349);
}

// King-file conditional finish TcKb (K = uwate king file):
// the 3-file guide mates in 732,400 paths, x6.08 the fixed
// TcTb finish, because the promoted rook steps onto the
// king's file on rank b instead of its own file. Branches
// where the king is more than one file away make TcKb
// illegal (a promoted rook steps one square diagonally),
// so illegal absorbs most of the former undefined mass.
#[test]
fn sideways_guide_finish_target_3_king_file() {
    let e = komaochi_test::enumerate_sideways_guide_finish(3, &["TcKb"]);
    eprintln!("sideways target 3 finish TcKb: {e:?}");
    assert_eq!(e.mate_by_ply.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.mate_by_first.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.total_by_first.values().sum::<u128>(), e.total_paths());
    assert!(e.mate_by_ply.keys().all(|&ply| ply <= 32));
    assert_eq!(e.mate_paths, 732_400);
    assert_eq!(e.mate_by_ply.get(&14), Some(&699_736));
    assert_eq!(e.mate_by_ply.get(&16), Some(&32_664));
    assert_eq!(e.mate_by_first.get("5a4a"), Some(&161_157));
    assert_eq!(e.mate_by_first.get("5a4b"), Some(&161_421));
    assert_eq!(e.mate_by_first.len(), 14);
    assert_eq!(e.undefined_paths, 7_734_402);
    assert_eq!(e.illegal_paths, 51_358_531);
    assert_eq!(e.capture_unavailable_paths, 16);
    assert_eq!(e.stalemate_paths, 0);
    assert_eq!(e.total_paths(), 59_825_349);
}

// Second conditional step KbKc after TcKb: mates 80 more
// paths than TcKb alone at target 3 and cuts undefined
// from 7,734,402 to 118,833, the rest becoming illegal
// where the king has left the file the template names.
// Slide-first finishes (TcKc, TcKc+KcKb) mate far fewer
// paths and are recorded in RESEARCH.md, not pinned here.
#[test]
fn sideways_guide_finish_target_3_king_file_second_step() {
    let e = komaochi_test::enumerate_sideways_guide_finish(3, &["TcKb", "KbKc"]);
    eprintln!("sideways target 3 finish TcKb,KbKc: {e:?}");
    assert_eq!(e.mate_by_ply.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.mate_by_first.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.total_by_first.values().sum::<u128>(), e.total_paths());
    assert!(e.mate_by_ply.keys().all(|&ply| ply <= 32));
    assert_eq!(e.mate_paths, 732_480);
    assert_eq!(e.mate_by_ply.get(&14), Some(&699_736));
    assert_eq!(e.mate_by_ply.get(&16), Some(&32_744));
    assert_eq!(e.mate_by_first.get("5a4b"), Some(&161_421));
    assert_eq!(e.undefined_paths, 118_833);
    assert_eq!(e.illegal_paths, 59_124_703);
    assert_eq!(e.capture_unavailable_paths, 16);
    assert_eq!(e.stalemate_paths, 0);
    assert_eq!(e.total_paths(), 59_976_032);
}

// King-rank third alternative TcTr (r = uwate king rank)
// and rank-a fourth alternative TcTa, a dragon-relative
// second stage DdKb|DdKd (d = dragon rank), and third to
// ninth stages DdKc|DdKd: the dragon steps or slides onto
// the king's file, first on rank b, then seven times on
// rank c. At target 1 nine finishing stages mate
// 1,479,228,096 paths under the corrected simultaneous
// substitution (r = king rank, including rank d; the old
// sequential replace rewrote rank d and pinned 207,258,071
// under those buggy semantics, not comparable). Each
// repeated rank-c step converts undefined mass two plies
// later. Exact counts; the other probed variants are in
// RESEARCH.md.
#[test]
fn sideways_guide_finish_target_1_king_rank() {
    let e = komaochi_test::enumerate_sideways_guide_finish(
        1,
        &[
            "TcKb|TcKc|TcTr|TcTa",
            "DdKb|DdKd",
            "DdKc|DdKd",
            "DdKc|DdKd",
            "DdKc|DdKd",
            "DdKc|DdKd",
            "DdKc|DdKd",
            "DdKc|DdKd",
            "DdKc|DdKd",
        ],
    );
    eprintln!(
        "sideways target 1 finish TcKb|TcKc|TcTr|TcTa,DdKb|DdKd,DdKc|DdKd,DdKc|DdKd,DdKc|DdKd,DdKc|DdKd,DdKc|DdKd,DdKc|DdKd,DdKc|DdKd: {e:?}"
    );
    assert_eq!(e.mate_by_ply.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.mate_by_first.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.total_by_first.values().sum::<u128>(), e.total_paths());
    assert_eq!(e.illegal_by_stage.values().sum::<u128>(), e.illegal_paths);
    assert!(e.mate_by_ply.keys().all(|&ply| ply <= 32));
    assert_eq!(e.mate_paths, 1_479_228_096);
    assert_eq!(e.mate_by_ply.get(&14), Some(&241_002));
    assert_eq!(e.mate_by_ply.get(&16), Some(&1_852_814));
    assert_eq!(e.mate_by_ply.get(&18), Some(&267_566));
    assert_eq!(e.mate_by_ply.get(&20), Some(&3_569_980));
    assert_eq!(e.mate_by_ply.get(&22), Some(&14_008_463));
    assert_eq!(e.mate_by_ply.get(&24), Some(&46_663_724));
    assert_eq!(e.mate_by_ply.get(&26), Some(&122_376_628));
    assert_eq!(e.mate_by_ply.get(&28), Some(&348_199_400));
    assert_eq!(e.mate_by_ply.get(&30), Some(&933_516_651));
    assert_eq!(e.mate_by_ply.get(&32), Some(&8_531_868));
    assert_eq!(e.mate_by_first.get("8c8d"), Some(&177_114_073));
    assert_eq!(e.undefined_paths, 641_938_244_617);
    assert_eq!(e.illegal_paths, 1_059_114_851_334);
    assert_eq!(e.illegal_by_stage.get(&2), Some(&1));
    assert_eq!(e.illegal_by_stage.get(&5), Some(&59_798));
    assert_eq!(e.illegal_by_stage.get(&6), Some(&2_816_028));
    assert_eq!(e.illegal_by_stage.get(&7), Some(&213_047));
    assert_eq!(e.illegal_by_stage.get(&8), Some(&7_492_065));
    assert_eq!(e.illegal_by_stage.get(&9), Some(&226_650_708));
    assert_eq!(e.illegal_by_stage.get(&10), Some(&72_303_186));
    assert_eq!(e.illegal_by_stage.get(&11), Some(&1_399_184_920));
    assert_eq!(e.illegal_by_stage.get(&12), Some(&9_269_844_647));
    assert_eq!(e.illegal_by_stage.get(&13), Some(&48_199_724_885));
    assert_eq!(e.illegal_by_stage.get(&14), Some(&194_477_391_289));
    assert_eq!(e.illegal_by_stage.get(&15), Some(&805_459_170_760));
    assert_eq!(e.capture_unavailable_paths, 16);
    assert_eq!(e.stalemate_paths, 0);
    assert_eq!(e.total_paths(), 1_702_532_324_063);
}

// Fallback alternatives branch on king distance: TcKb
// when the king is within one file, else slide TcKc,
// then alternating DbDc/DcKb fallback stages by where
// the dragon stands. At target 1 five stages mate
// 2,061,170 paths, x8.4 the TcKb,KbKc finish's 244,182,
// because the far-king branches that were illegal now
// slide and mate two plies later; the fourth stage adds
// 6,668 mates and the fifth 4,554, so returns diminish
// sharply. Exact exhaustive counts.
#[test]
fn sideways_guide_fallback_finish_target_1() {
    let e = komaochi_test::enumerate_sideways_guide_finish(
        1,
        &[
            "TcKb|TcKc",
            "DbDc|DcKb",
            "DcKb|DbDc",
            "DbDc|DcKb",
            "DcKb|DbDc",
        ],
    );
    eprintln!("sideways target 1 fallback finish: {e:?}");
    assert_eq!(e.mate_by_ply.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.mate_by_first.values().sum::<u128>(), e.mate_paths);
    assert_eq!(e.total_by_first.values().sum::<u128>(), e.total_paths());
    assert_eq!(e.illegal_by_stage.values().sum::<u128>(), e.illegal_paths);
    assert!(e.mate_by_ply.keys().all(|&ply| ply <= 32));
    assert_eq!(e.mate_paths, 2_061_170);
    assert_eq!(e.mate_by_ply.get(&14), Some(&240_444));
    assert_eq!(e.mate_by_ply.get(&16), Some(&1_765_634));
    assert_eq!(e.mate_by_ply.get(&18), Some(&43_870));
    assert_eq!(e.mate_by_ply.get(&20), Some(&6_668));
    assert_eq!(e.mate_by_ply.get(&22), Some(&4_554));
    assert_eq!(e.mate_by_first.get("5a4b"), Some(&338_582));
    assert_eq!(e.undefined_paths, 59_720_306);
    assert_eq!(e.illegal_paths, 82_466_020);
    assert_eq!(e.capture_unavailable_paths, 16);
    assert_eq!(e.stalemate_paths, 0);
    assert_eq!(e.total_paths(), 144_247_512);
}

// Checkpointed enumeration resumes across calls: stopping
// after three stages and resuming in a fresh call gives
// exactly the plain enumeration's counts (target 6, mate
// 14, total 8,760,659, pinned above), and resuming with a
// different guide is refused instead of mixing frontiers.
#[test]
fn checkpointed_enumeration_resumes_exactly() {
    let path = std::env::temp_dir().join(format!("komaochi-coop-ckpt-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let first = komaochi_test::enumerate_sideways_guide_finish_checkpointed(6, &[], &path, Some(3))
        .expect("first checkpointed run");
    assert!(!first.complete);
    assert_eq!(first.next_ply, 6);
    assert!(first.frontier_states > 0);
    assert!(path.exists());
    let resumed = komaochi_test::enumerate_sideways_guide_finish_checkpointed(6, &[], &path, None)
        .expect("resumed run");
    assert!(resumed.complete);
    assert_eq!(resumed.frontier_states, 0);
    let plain = komaochi_test::enumerate_sideways_guide(6);
    assert_eq!(resumed.enumeration, plain);
    assert_eq!(resumed.enumeration.mate_paths, 14);
    assert_eq!(resumed.enumeration.total_paths(), 8_760_659);
    // A different guide must not resume this frontier.
    let mismatch =
        komaochi_test::enumerate_sideways_guide_finish_checkpointed(6, &["TcTb"], &path, None);
    assert!(mismatch.is_err());
    // Streaming load still refuses trailing and truncated
    // bytes instead of silently resuming a partial frontier.
    let mut bytes = std::fs::read(&path).expect("checkpoint bytes");
    bytes.push(0);
    std::fs::write(&path, &bytes).expect("append trailing byte");
    assert!(
        komaochi_test::enumerate_sideways_guide_finish_checkpointed(6, &[], &path, None).is_err()
    );
    bytes.truncate(bytes.len() / 2);
    std::fs::write(&path, &bytes).expect("truncate checkpoint");
    assert!(
        komaochi_test::enumerate_sideways_guide_finish_checkpointed(6, &[], &path, None).is_err()
    );
    let _ = std::fs::remove_file(&path);
}
