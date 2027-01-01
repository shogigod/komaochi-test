//! Enum checkpoint kill/resume equivalence tests.
use super::*;
fn fixture() -> Position {
    Position::from_sfen("4k4/4P4/2SP1PS2/3N1N3/9/9/9/9/4K4 w -").unwrap()
}
fn temp_checkpoint(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("ksenum-{tag}-{}", std::process::id()))
}
fn cleanup(base: &std::path::Path) {
    for suffix in ["", ".enum", ".enum.bak", ".enum.tmp"] {
        let mut s = base.as_os_str().to_owned();
        s.push(suffix);
        let _ = std::fs::remove_file(std::path::PathBuf::from(s));
    }
}
// Kill/resume equivalence: a fresh solver loading the
// enum checkpoint reproduces the uninterrupted count
// with adjacency already computed; corrupt or
// mismatched files error loudly instead of restarting.
#[test]
fn enum_checkpoint_resume_equivalence() {
    let base = temp_checkpoint("resume");
    cleanup(&base);
    let pos = fixture();
    let mut ks = KingSet::new();
    ks.set_checkpoint(base.clone(), 0);
    let count = ks.count_optimal_lines(&pos, 2);
    assert!(count > 0);
    let mut enum_os = base.as_os_str().to_owned();
    enum_os.push(".enum");
    assert!(std::path::PathBuf::from(&enum_os).exists(), "enum checkpoint written");
    let mut ks2 = KingSet::new();
    ks2.set_checkpoint(base.clone(), 0);
    let mut loaded = ks2.load_enum_state(&pos, 2).unwrap().expect("state present");
    assert!(!loaded.adj.is_empty() && !loaded.counts.is_empty());
    // Bundle cache persists across save/load (v2).
    loaded.bundle.insert(((7, 9), 19), true);
    ks2.save_enum_state(&loaded).unwrap();
    let reloaded = ks2.load_enum_state(&pos, 2).unwrap().expect("state present");
    assert_eq!(reloaded.bundle.get(&((7, 9), 19)), Some(&true));
    assert_eq!(ks2.count_optimal_lines(&pos, 2), count, "resumed count");
    assert!(ks2.load_enum_state(&pos, 4).is_err(), "dtm mismatch is loud");
    // Truncated copy must error, not silently restart.
    let base2 = temp_checkpoint("corrupt");
    cleanup(&base2);
    let mut src_os = base.as_os_str().to_owned();
    src_os.push(".enum");
    let bytes = std::fs::read(std::path::PathBuf::from(src_os)).unwrap();
    let mut dst_os = base2.as_os_str().to_owned();
    dst_os.push(".enum");
    std::fs::write(std::path::PathBuf::from(dst_os), &bytes[..bytes.len() - 3]).unwrap();
    let mut ks3 = KingSet::new();
    ks3.set_checkpoint(base2.clone(), 0);
    assert!(ks3.load_enum_state(&pos, 2).is_err(), "truncation is loud");
    cleanup(&base);
    cleanup(&base2);
}
