# AGENTS.md

Read ARCHITECTURE.md first. Rules that bite:

- Standard handicap positions only, easiest first. Verify the
  standard form from a source before writing it. UWATE moves
  first; UWATE/SHITATE naming everywhere, in code and docs.
- Public documents in English only. No third-party names in
  the public repository.
- No file over 300 lines. Split by meaning before the limit
  forces truncation. Library first, thin binaries, explicit
  re-exports, no glob imports, no `unsafe`.
- Tests are the executable specification: expected values
  from rules and known results, never implementation output.
  Expand by dimension, never by variants.
- Benchmarks are formal: fixed case, expected outcome, one
  technique at a time, nodes primary, rows in BENCHMARKS.md.
- Search outcomes are proven, disproven, or unknown. A
  limited failure is unknown, never a disproof. A proof is
  accepted only with a complete strategy verified against
  every defender reply.
- Long programs checkpoint to disk and resume; checkpoint-free
  long execution is forbidden. No blind searching.
- Gates before push: `cargo fmt --check`,
  `cargo clippy --release --all-targets -- -D warnings`,
  `cargo test --release`, full log read.
