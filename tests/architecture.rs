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
