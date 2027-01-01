# komaochi-test

Handicap shogi solver, in Rust. Standard handicap positions
only, easiest first: 19-piece handicap (uwate king alone),
then 10-piece handicap (uwate king and nine pawns). Uwate
moves first, the standard handicap rule. Solving means a
proof that shitate mates, with exact distance to mate in
plies against optimal defence. This is not tsume-shogi: the
search covers all legal moves, and the shortest forced mate
may include non-checking preparatory moves. Rule convention:
the side with no legal move loses (stalemate included), the
standard shogi-AI convention; the 20-ply certificate below
is pure checkmate and does not depend on it.

## Status (2027-01-01)

**19-piece handicap: DTM = 20 plies, determined.**
Upper bound DTM <= 20 by the strategy certificate
`docs/strategy-20.json` (241 entries, 21 checkmate
terminals, 0 stalemate terminals), verified independently
by `tools/verify_strategy.py` (its own SFEN parser and move
generation). Lower bound DTM > 18 by the King-Set exact18
disproof (767,501,622 calls, 1300.755 s on a Mac, older
configuration). Parity (mate lands on a shitate move)
closes the gap.

**Enumerating all 20-ply both-optimal lines is not
complete, and production enumeration is on hold.** What is
known: all five uwate king moves at the root are optimal;
at the first remaining-19 node the strategy reply 2h7h is
optimal by certificate. The remaining candidates each need
a depth-17/18-class judgement. Measured unit costs (Mac,
see BENCHMARKS.md): one return-to-5a bundle probe at depth
15 took 101.918 s / 223,132,751 calls, extrapolating to
roughly 14-18 minutes per candidate at depth 17; the main
mate-within-18 judgement for the same candidate was still
unknown after 600 s / 1,265,659,904 calls. With about 29
unclassified candidates at the first node alone, plus all
lower optimal nodes, a full enumeration is estimated at
tens of hours single-threaded (extrapolation, wide error
bars). Constant-factor work has not changed that picture:
legacy fallback is already eliminated (fallback ratio
0.000), and the bottleneck is call volume (d=1/d=2 are
88% of calls) plus transposition-table random-access cost.
Enlarging the d=2 table at the shallow table's expense
reduced calls and evictions but made wall clock 41-54%
worse. A structural improvement (sharing proof/disproof
certificates between candidates, or a shared exact-DTM
DP) is needed before a production run is worthwhile.

10-piece handicap: unsolved. A quoted guide sequence
(78R, 76P, 75P, conditional capture, 76R; `src/guide.rs`)
and cooperative-enumeration experiments exist, but no DTM
bound is proven.

## Solver shape

The King-Set solver (`src/kingset.rs`) groups positions by
the shitate board with the uwate king removed: for a board
B and depth d it computes the mask of king squares from
which mate within d is proven, so one node answers for all
king placements at once. Need-mask propagation, mirror-
canonical transposition tables split by depth tier
(shallow d=3..4, deep d>=5, d=2 cache), escape-destination
set cover, hand-dominance pre-checks before capture
fallback, and a legacy AND-OR solver only for capture
positions the grouping cannot represent. Outcomes are
proven, disproven, or unknown; a limited failure is
unknown, never a disproof. Long runs checkpoint to disk
and resume; checkpoint-free long execution is refused
mechanically. See ARCHITECTURE.md for module layout and
BENCHMARKS.md for measurements.

## Reproduce

```bash
cargo test --release --lib kingset
python3 tools/verify_strategy.py docs/strategy-20.json
mkdir -p "$HOME/komaochi-checkpoints"
CHECKPOINT="$HOME/komaochi-checkpoints/exact14.ckpt" KINGSET_CKPT_SECS=3600 ./target/release/kingset 14
CHECKPOINT="$HOME/komaochi-checkpoints/rem19.ckpt" KINGSET_CKPT_SECS=3600 KINGSET_BENCH_CANDIDATES=9g9f KINGSET_BENCH_BUNDLE_DEPTH=15 KINGSET_BENCH_TOTAL_SECS=300 KINGSET_BENCH_CANDIDATE_SECS=300 STRATEGY_JSON=docs/strategy-20.json ./target/release/kingset 17 rem19-bench
```

Build first with `cargo build --release --bin kingset`.
Exact-depth runs need a fresh checkpoint path per table
configuration; the checkpoint header refuses mismatched
table sizes. Full `cargo test --release` includes a long
cooperative test; the kingset lib tests plus the targeted
suites (architecture, certificate, checkpoint, optimal,
rules, solver, soundness, verification) are the fast gate.

## Goal shape

Strong solving of the whole 19-piece material signature is
certainly impossible (81!/(60!*2!^4*9!) ~ 10^32.1 board
arrangements before hands, promotion, and legality), so the
goal is the exact DTM of the initial position, a complete
strategy proof, and enumeration of all both-optimal lines.
The 10-piece handicap is the next target after that.
