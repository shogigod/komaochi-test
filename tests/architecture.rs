//! Architecture pins: structure rules enforced mechanically.

use std::path::{Path, PathBuf};

// Every Rust file under src/ and tests/, recursively.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_glob_imports_or_unsafe() {
    // Glob imports hide name origins and silently widen the
    // public surface; unsafe is forbidden at the crate root.
    let mut files = Vec::new();
    rust_files(Path::new("src"), &mut files);
    rust_files(Path::new("tests"), &mut files);
    for path in files {
        if path.file_name().is_some_and(|n| n == "architecture.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines() {
            let line = line.trim();
            assert!(
                line == "use super::*;" || (!line.contains("::*;") && !line.contains("::* }")),
                "{}: glob import: {line}",
                path.display()
            );
            assert!(
                !line.starts_with("unsafe ") && !line.contains(" unsafe {"),
                "{}: unsafe: {line}",
                path.display()
            );
        }
    }
}

#[test]
fn every_module_has_doc_header() {
    // Each module states what it owns in a //! summary.
    let mut files = Vec::new();
    rust_files(Path::new("src"), &mut files);
    for path in files {
        if path.file_name().is_some_and(|n| n == "main.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("//!"),
            "{}: missing module doc",
            path.display()
        );
    }
}

#[test]
fn long_program_entry_points_are_checkpoint_gated() {
    // Every binary either calls the checkpoint gate or is a
    // named short-program exemption: bench (fixed formal
    // cases; a checkpoint would contaminate node counts) and
    // legal_moves (one line in, one line out). A new binary
    // without the gate fails here, not after a lost long run.
    // The main CLI lives in src/cli.rs and is gated there.
    let exempt = ["bench.rs", "legal_moves.rs"];
    let mut files = Vec::new();
    rust_files(Path::new("src/bin"), &mut files);
    assert!(!files.is_empty());
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        if exempt.contains(&name.as_str()) {
            assert!(
                !text.contains("env::var(\"CHECKPOINT\")"),
                "{name}: exempt binary must not read CHECKPOINT"
            );
        } else {
            assert!(
                text.contains("require_checkpoint_or_exit"),
                "{name}: long-program entry point without checkpoint gate"
            );
        }
    }
    let cli = std::fs::read_to_string("src/cli.rs").unwrap();
    assert!(
        cli.contains("require_checkpoint_or_exit"),
        "src/cli.rs: exact search without checkpoint gate"
    );
    // No entry point may reintroduce the optional form: an
    // `if let Ok(..CHECKPOINT..)` silently runs without one.
    let mut files = Vec::new();
    rust_files(Path::new("src"), &mut files);
    for path in files {
        if path.file_name().is_some_and(|n| n == "checkpoint_env.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("env::var(\"CHECKPOINT\")"),
            "{}: CHECKPOINT read outside the gate",
            path.display()
        );
    }
}

#[test]
fn rust_files_stay_within_about_500_lines() {
    // Files split by meaning, not by a strict line cut; about
    // 500 lines (tests and benchmarks included) is the pin,
    // and a file near it should already have been split
    // unless it is one coherent concept.
    let mut files = Vec::new();
    rust_files(Path::new("src"), &mut files);
    rust_files(Path::new("tests"), &mut files);
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        let lines = text.lines().count();
        assert!(
            lines <= 500,
            "{}: {lines} lines, split by meaning",
            path.display()
        );
    }
}
