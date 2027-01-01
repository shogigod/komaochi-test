# komaochi-test

[WIP] Handicap shogi solver, in Rust.

Standard handicap positions only, easiest first: 19-piece handicap
(uwate king alone), 10-piece handicap (uwate king and nine pawns),
fu-sanbyo (19-piece plus three pawns in hand). Uwate moves
first, the standard handicap rule.
Solving means a proof that shitate mates, with exact distance to
mate in plies against optimal defence. This is not tsume-shogi:
the search covers all legal moves, and the shortest forced mate
may include non-checking preparatory moves. Rule convention:
the side with no legal move loses (stalemate included),
the standard shogi-AI convention; the
20-ply certificate is pure checkmate and does not depend on it.

The transposition table is fixed-length buckets (four
entries, depth-preferred replacement, capacity-bounded by
`table_capacity`); it never clears whole under pressure.
Long searches checkpoint the transposition-table bounds, and
the gate is mechanical: exact search and `strategy20`
solver-tail probes refuse to start without `CHECKPOINT`
(exit 2), because the machine may restart at any time.
`CHECKPOINT=path CHECKPOINT_NODES=50000000` saves periodically
and resumes from saved bounds on restart; the path must be
outside the repo and outside `/tmp`, its parent directory
must exist, and the interval must be 1..=50,000,000 nodes.
Startup, resume, and each save are logged to stderr. The
formal benchmark is the one exemption: its cases are fixed
in code and a loaded checkpoint would contaminate node
counts. Heuristic `ROLLOUT`/`ENGINE` modes have no resumable
state and are capped as short probes instead. Checkpoint format
KOMAOCHI6; pre-version-6 files may contain disproven
bounds from searches whose analytic mate-in-1 missed mates
covering the escape square beyond the king, so only their
proven bounds load. Entries also carry a class-relative limited
bound: no proof within N plies using only sente moves of a
recorded strategy class (attacker restriction, no-capture
filter, candidate limit). That bound is not a disproof and
exact search never reads it; a filter-only bound is reused
inside any class it covers, a candidate bound only in its
identical class, because re-ranking need not subset.

Design follows the 3x3 solver: exact DTM, fixed-point verification
of the claimed DTM, results recorded with node counts and
wall-clock, checkpointed WIP commits. Retrograde analysis does not
fit a 9x9 full army, so the proof is forward: heuristic search
finds a mate line, bounded AND-OR search with mirror-canonical
transposition proves exactness. Search outcomes are
proven, disproven, or unknown: a candidate-limited or
attacker-restricted failure is unknown, never a disproof.
It may store a class-relative limited bound (above), never
an exact disproof bound. A proof is accepted only with its
complete strategy: extraction expands every defender reply,
and the strategy is verified independently before it is
reported (`strategy_entries`, `strategy_verified` in the
CLI); a rollout line alone proves no upper bound. Plain
df-pn is unfit for the bare
king and disabled (see RESEARCH.md).

## Usage

```
mkdir -p "$HOME/komaochi-checkpoints"
CHECKPOINT="$HOME/komaochi-checkpoints/19.ckpt" \
  cargo run --release --bin komaochi-test -- 19 15        # exact DTM up to depth 15
ROLLOUT=1 SEEDS=200 cargo run --release --bin komaochi-test -- 19 99  # mate lines
ENGINE=1 cargo run --release --bin komaochi-test -- 19 10   # heuristic search
cargo test --release
```

## Results

| handicap | DTM (plies) | nodes | time |
|---|---:|---:|---:|
| 19-piece | DTM = 20; >18 by King-Set exact18 disproof, <=20 by the published 20-ply strategy certificate (`docs/strategy-20.json`, independently verified by `tools/verify_strategy.py`); both-optimal 20-ply enumeration still open | 767,501,622 King-Set calls for the depth-18 exact disproof | 1300.755 s (Mac) |
| 10-piece | unsolved | | |
| fu-sanbyo | unsolved | | |
## Quoted guide (10-piece)

The only guide sequence is the quoted shitate procedure
78R, 76P, 75P, capture on the same square if an uwate pawn
has been pushed to rank 6 on any file, then 76R; the
quotation ends there, so nothing after 76R is defined
(`src/guide.rs`). The earlier eight-move guide is discarded
as a guide; the 19-piece certificate sequence in
`docs/strategy-20.json` is a proven strategy, not a guide.
Applying the quoted guide against every uwate legal reply
(uwate first) gives 44,100 branches: 44,083 reach the
undefined point after 76R (5,436 with the conditional
capture, 38,647 without; 2,614 distinct positions), 1 branch
breaks at 75P (the straight 7-file pawn captures on 7f
first), and 16 branches trigger the conditional capture
only after the pawn has pushed past rank 6, so the quoted
capture is unavailable there. No candidate expansion or
search is involved in this enumeration.

## Strong versus weak solving

The project goal is strong solving. Weak solving is only a
fallback where strong solving is certainly impossible, never a
redefinition of the goal. For the 19-piece handicap the material
signature alone has 81!/(60!*2!^4*9!) ~ 10^32.1 board
arrangements (a lower-bound estimate ignoring hands, promotion,
and legality), so retrograde over the whole signature is
certainly impossible. There the fallback is the exact DTM of
the initial position plus a complete strategy proof. Partial-signature strong
solving is not a goal either; effort goes to the exact DTM of
the initial position and a complete strategy proof.
