# AGENTS.md

Read ARCHITECTURE.md first. Rules that bite:

- Standard handicap positions only, easiest first. Verify the
  standard form from a source before writing it. UWATE moves
  first; UWATE/SHITATE naming everywhere, in code and docs.
- Public documents in English only. No third-party names in
  the public repository.
- No Rust file over about 500 lines, tests and benchmarks
  included. Split by meaning, not by a strict line cut;
  prefer readable, maintainable units over hitting a number.
  Library first, thin binaries, explicit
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
  long execution is forbidden and mechanically refused:
  exact search and strategy20 solver-tail probes exit(2)
  without `CHECKPOINT` (outside repo and `/tmp`, interval
  1..=50,000,000 nodes). Never bypass the gate, never read
  `CHECKPOINT` outside `src/checkpoint_env.rs`; the
  architecture test pins every binary to the gate or a named
  short-program exemption (bench, legal_moves). No blind
  searching. OOM is routine: cooperative frontiers over the
  shard threshold spill to disk shards on fresh runs too
  (save, return, rerun sharded), pinned by a lowered-
  threshold test; never rerun an OOMed command unchanged.
- Gates before push: `cargo fmt --check`,
  `cargo clippy --release --all-targets -- -D warnings`,
  `cargo test --release`, full log read.
