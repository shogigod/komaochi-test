# Architecture

## Shape

One Cargo package, library first. `src/lib.rs` declares the
modules and the public surface; `src/main.rs` and `src/bin/*`
are thin shells that parse arguments and environment, call the
library, and print results. Logic that a test or a second
binary might need lives in the library, never in a binary.

Modules are named after the domain concept they own, one file
per concept, shallow tree. A module that outgrows its file
splits into `name.rs` plus `name/` children (modern layout, no
`mod.rs`). Files split by meaning, not by a strict line cut:
no Rust file (tests and benchmarks included) exceeds about
500 lines, pinned recursively by the architecture test, and
a file near that size should already have been split unless
it is one coherent concept.

| module | owns |
|---|---|
| `position` | board, hands, turn, square indexing, standard handicap forms |
| `sfen` | SFEN serialisation and strict parsing |
| `attacks` | attack tests and king-escape detection |
| `movegen` | legal move generation (nifu, dead pieces, uchifuzume) |
| `ordering` | move ordering scores for both sides |
| `candidates` | candidate restriction and strategy classes |
| `solver` | bounded AND-OR exact search, outcomes proven/disproven/unknown |
| `stats` | opt-in search measurement counters |
| `store` | bound storage policy for solver results |
| `tt` | fixed-bucket transposition table |
| `lazy_smp` | shared sharded table and Lazy SMP parallel exact search |
| `checkpoint` | bound checkpoint save/load and format versioning |
| `strategy` | strategy extraction and every-defence verification |
| `certificate` | strategy audit (terminal counts, reachability) and certificate JSON |
| `mate1` | analytic mate-in-one by escape-square coverage |
| `eval`, `engine`, `rollout` | heuristic search for candidate lines only |
| `kingset` | King-Set solver: board-grouped king-square masks, depth-tiered TT, set-cover escape search, capture fallback, both-optimal enumeration, rem19 bench |
| `cooperative` | 10-piece cooperative (guide-template) enumeration experiments |
| `guide` | quoted 10-piece guide sequence and its branch enumeration |
| `proof` | disabled df-pn reference (unfit for the bare king as written) |
| `zobrist`, `bestmove` | hashing and packed best-move encoding |
| `dtm` | DTM solving entry points over the checkpointed table |
| `movetype` | packed move representation and USI notation |
| `checkpoint_env` | mandatory checkpoint gate for long programs |
| `strategy_lines` | line enumeration under a fixed shitate strategy |
| `table`, `search`, `probe`, `optimal`, `cli` | bound table storage, exact-search recursion, fixed-prefix probing, legacy both-optimal enumeration, command-line dispatch |

## Visibility

Default private. `pub(crate)` for cross-module internals,
`pub` only for the surface binaries and integration tests
use. `lib.rs` re-exports explicitly, item by item; glob
re-exports and glob imports are banned by architecture test,
because they hide where a name comes from and silently widen
the public surface when a module grows. `unsafe` is forbidden
at the crate root.

## Naming and documentation

Rust conventions: `snake_case` functions and modules,
`UpperCamelCase` types, `SCREAMING_SNAKE_CASE` constants.
Domain names over mechanism names: UWATE and SHITATE
throughout, never the even-game player names. Every module
opens with a `//!` summary of what it owns; public items carry
`///` docs. Comments state the invariant or the reason, in
short headlinese English, one per meaning unit.

## Tooling gates

Before every push, all green, full log read:

```
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
cargo test --release
```

Formatting is rustfmt defaults, no custom config. Lint policy
lives in `Cargo.toml` `[lints]`, not in scattered attributes.

## Formal tests

Tests are the executable specification. Expected values come
from shogi rules, standard forms, and known results, never
from implementation output. Expansion adds a dimension (a new
rule, a new invariant, a new failure mode), never variants of
a rule already pinned. Fixtures are built by the test itself;
the suite passes from a fresh checkout with no generated data.
Architecture pins (file size, banned patterns, public surface)
are tests, so a rule that matters is enforced mechanically,
not remembered.

Current dimensions: standard forms, initial move counts,
uchifuzume, nifu and dead drops, node-cap outcome, checkpoint
resume, zobrist incremental/mirror equivalence, attack
fixtures, packed-move round trip, fixed-prefix probe, limited
failure storing no disproof, contaminated checkpoint handling,
strategy verification against every defence, class-bound reuse
scope, SFEN round trip and malformed-SFEN rejection, the
published 20-ply strategy certificate verified at depth 20
(and not at 18) from `docs/strategy-20.json`, certificate
audit/JSON header pins on a mate-in-1 fixture.

## Formal benchmarks

`src/bin/bench.rs` is the formal benchmark: fixed positions,
expected outcome from rules or known results, one technique
changed at a time (ablation), correctness before speed.
Every row in BENCHMARKS.md records commit, date, technique,
case, expected, actual, nodes, seconds (median of at least
three where feasible), nodes per second, and table size.
Node count is the primary metric for pruning and table
changes; wall-clock only in same-session alternating A/B,
because the shared VM makes absolute times noisy. Setup stays
outside the timed region; a benchmark that measures nothing
(dead-code eliminated) is a defect. Long searches checkpoint
to disk, never tmpfs.

## Sources

Rust layout, visibility, naming, lint, and benchmark
conventions surveyed 2026-12-31:

https://rustbestpractices.jhrussztgo8.workers.dev/rust-project-structure/

https://softwarepatternslexicon.com/rust/rust-language-features-and-best-practices/modules-and-crate-organization/

https://softwarepatternslexicon.com/rust/rust-language-features-and-best-practices/coding-style-and-conventions/

https://rusthacks.dev/library/organizing-rust-projects

https://grokkingwithgunny.io/books/essential-rust/discipline/benchmarking.html
