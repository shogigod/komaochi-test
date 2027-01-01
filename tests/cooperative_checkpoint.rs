//! Checkpointed cooperative enumeration resume equivalence.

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
