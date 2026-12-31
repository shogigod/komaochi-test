// Temporary probe: stage-7 checking alternatives.
#[test]
fn probe_stage7_alternatives() {
    for finish in [
        "TcKb|TcKc",
        "TcKb|TcKc|P*Kb",
        "TcKb|TcKc|P*Kc",
        "TcKb|TcKc|8hKa+",
        "TcKb|P*Kb|TcKc",
        "TcKb|8hKa+|TcKc",
        "TcKb|TcKc|TcTb",
    ] {
        let e = komaochi_test::enumerate_sideways_guide_finish(1, &[finish]);
        eprintln!(
            "PROBE {finish} mate={} by_ply={:?} undef={} illegal={} by_stage={:?} total={}",
            e.mate_paths, e.mate_by_ply, e.undefined_paths, e.illegal_paths,
            e.illegal_by_stage, e.total_paths()
        );
    }
}
