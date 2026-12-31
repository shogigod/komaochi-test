// Temporary probe, replaced by pinned counts before push.
#[test]
fn probe_king_rank() {
    for (target, finish) in [
        (1u8, &["TcKb|TcKc|TcKr"][..]),
        (1, &["TcKb|TcKr|TcKc"][..]),
        (1, &["TcKr"][..]),
        (3, &["TcKb|TcKc|TcKr"][..]),
    ] {
        let e = komaochi_test::enumerate_sideways_guide_finish(target, finish);
        eprintln!(
            "PROBE target={target} finish={finish:?} mate={} by_ply={:?} undef={} illegal={} by_stage={:?} cap={} stale={} total={} first5a4b={:?}",
            e.mate_paths,
            e.mate_by_ply,
            e.undefined_paths,
            e.illegal_paths,
            e.illegal_by_stage,
            e.capture_unavailable_paths,
            e.stalemate_paths,
            e.total_paths(),
            e.mate_by_first.get("5a4b")
        );
    }
}
