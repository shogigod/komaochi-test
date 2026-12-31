# Research: solving standard handicaps

## Known results

No published exact DTM for the 19-piece handicap (bare king)
was found in Japanese or English search. Handicap literature
covers joseki and practical play; the bare king is noted as
not much worse than the 10-piece handicap in practice because
the king is mobile and nifu is hard to force. Sources:

http://ja.wikipedia.org/wiki/将棋の手合割

## Problem shape

Strong solving of the 19-piece signature is certainly
impossible: 81!/(60!*2!^4*9!) ~ 10^32.1 board arrangements
alone. The goal is therefore the weak fallback: exact DTM of
the initial position plus a complete strategy proof. This is
not tsume-shogi: sente moves need not check, and the shortest
forced mate may include non-checking preparatory moves. Any
search restricted to checking moves would be unsound here.

Measured state: exact DTM > 18 (639,469,883 nodes, 1164.728 s, table 127,419,240; depth16 was 117,453,782 nodes, 340.024 s, table 31,829,049; depth14 was 113,026,884 nodes, 54.383 s
with dirty-depth GHI handling, TT strength fix and defender
axis-shuttle ordering; the predecessor run took
1,828,256,838 nodes / 1721 s), so DTM >= 20 if mate is forced at all
(mate lands on a sente move). A 16-ply mate line exists
against one defence (rollout, 1/2000 seeds: 5a5b 5g5f 5b4b
7g7f 4b5b 8h3c+ 5b6c 7f7e 6c7b 7e7d 7b8b 3c5e 8b7b 7d7c+
7b8a 7c8b) and 18-ply rollout lines exist, but a single
line is not a strategy. Earlier text claiming "DTM is 16 or 18" was
wrong and is retracted. Candidate-limited AND-OR at CAND=8
fails to prove 16 (841,967 nodes, 34.7 s); that failure is
unknown, not a disproof. Widening the candidate count is
blind search and is stopped.

Soundness correction (2026-12-30): candidate-limited and
attacker-restricted failures were stored in the table and
checkpoints as disproven bounds. They are not disproofs.
Outcomes are now proven / disproven / unknown in type and
CLI; limited failures store no exact bound; checkpoint
format is now KOMAOCHI5, and version-2 files load proven bounds only,
dropping possibly contaminated disproofs. Older checkpoint
files must not be used as exact evidence. A candidate
strategy proves an upper bound only through complete
verification against every defender reply
(verify_strategy), which is the order of work: upper-bound
strategy first, lower-bound disproof after. Extraction is
implemented (`extract_strategy`): sente moves are read back
by re-proving children in attacker-score order, every
defender reply is expanded, a position counts as covered
only after its subtree succeeds, and the extracted map is
returned only if independent verification against every
defence passes. The CLI reports the entry count and
verification result with every proof; the bench case
`strategy-extract-verify` pins the branching fixture
(2 king replies, gold-drop mate against each, 18 nodes).
Upper bound proved (2026-12-30): DTM <= 20 by the published
20-ply fixed-move strategy (shitate 2h7h 7g7f 7f7e 7e7d 7d7c+ 7c7b
7h7c+ 8h3c+ on even plies 2..16, exhaustive mate search for
plies 18..20 against every uwate reply). Certificate:
`docs/strategy-20.json` (241 strategy entries), generated
by `src/bin/strategy20.rs`, verified PASS by the independent
`tools/verify_strategy.py` (own SFEN parser and move generation,
482 nodes, 21 checkmate terminals, 0 stalemate terminals:
a pure checkmate certificate, independent of the
stalemate rule). Rule convention throughout: the side with no legal
move loses (stalemate_is_win in
the certificate JSON), the standard shogi-AI convention. Combined with DTM > 18:
DTM = 20 exactly. The 19-piece handicap is weakly solved
with exact DTM.

Uwate moves first in handicap shogi (the standard
rule); code and docs use UWATE/SHITATE throughout.

Strategy-fixed line enumeration (2026-12-31): shitate plays
the 241-entry certificate strategy at every shitate node and
uwate branches over every legal reply
(`enumerate_strategy_lines`, `STRATEGY_LINES=1` in the optimal
binary). All 1,660,319 lines mate, none undefined or
unfinished: 1,944 end at 12 plies, 38,478 at 18, and
1,619,897 at the full 20 (by first move: 5a4a 251,287;
5a4b 407,815; 5a5b 397,572; 5a6a 217,571; 5a6b 345,652).
A 20-ply line here is longest resistance against the known
strategy, not yet both-sides-optimal in the exact
per-position DTM sense: the certificate move is not fastest
at every node it reaches, so filtering these lines to exact
optimality still needs the per-position DTM classification.

## Methods surveyed

- Retrograde / tablebases (chess 7-piece, xiangqi cloud
  database, checkers 10-piece): exact for closed material
  signatures, infeasible at 10^32. The transferable idea is
  layered attractor labelling on the reachable subgraph,
  i.e. memoised DP with exact bounds, which the current
  transposition table already implements.
- Proof-number search and df-pn (Allis 1994; Nagai 2002):
  the standard for tsume-shogi and brinkmate, also used in
  checkers and Go. OR node pn = min, dn = sum; AND node
  swapped. Df-pn keeps numbers in a transposition table,
  expands most-proving nodes, bounded memory. Known issues:
  infinite loops on graphs, over/underestimation; TCA and
  SNDA address them for tsume-shogi. Heuristic initialisation
  of pn/dn (df-pn+) cuts nodes severalfold in Go solvers.
- Threat-space / lambda search: null-move threat sequences,
  combined with df-pn for shogi brinkmate. Threats here are
  confinement patterns, not checks, so the lambda order must
  be redefined around king mobility, not checking sequences.
- Alpha-beta engine search: finds mate lines (rollout and
  engine both do) but proves nothing by itself.

Sources:

https://algorithm.tamnd.com/df-pn/

https://cdn.aaai.org/ojs/7534/7534-13-11064-1-2-20201228.pdf

https://www.cs.huji.ac.il/~jeff/aaai10/02/AAAI10-027.pdf

http://ijcai.org/Proceedings/07/Papers/387.pdf

https://gps.tanaka.ecc.u-tokyo.ac.jp/rinko/2006summer/20060425_soeda.pdf

## Chosen formulation

Bounded df-pn for "mate within 16 plies", all legal moves:

- Node key includes remaining depth; leaves at depth 0 are
  disproved unless gote is mated. This makes the graph a DAG
  in depth and removes infinite loops by construction.
- Heuristic initial pn/dn from king confinement and remaining
  depth (df-pn+ style), so most-proving selection uses the
  same signal that makes rollout find 16-ply lines, instead
  of blind candidate truncation.
- Transposition table checkpointed to disk periodically and
  resumed; WIP commits at least every 10 minutes.
- If a strategy proves mate within 16, DTM = 16 (with
  DTM > 14), the strategy tree as proof. If 16 is
  disproved exactly, DTM >= 18 and an upper-bound strategy
  at some larger depth is still owed before any exact DTM
  can be claimed; exact bounded search is the
  fallback only after a measured 10x speedup on depth 12
  (currently 46 s, ~1.1M nodes/s).

## Brinkmate formulation (main-seat research)

The closest known formulation is brinkmate search (Nagai
2011, df-pn+): attacker move generation restricted to
checks, moves attacking the king's 15-neighbourhood, major
piece promotion or moves near the king, and captures near
the king; non-checking attacker moves carry a cost penalty;
defender pass verifies a threat (tsumero). A strategy found
under restriction is a complete upper-bound proof because
the defender keeps all legal moves. Plain df-pn without
restriction or cost is presumed why a 90 s run found
nothing. Lower-bound disproof, if needed, requires all
legal moves and a measured 10x speedup first. Known
10-piece handicap lines run 24-28 plies: drive the king to
the edge, dragon and horse cannot cover nine squares alone.

https://ipsj.ixsq.nii.ac.jp/record/78247/files/IPSJ-GPWS2011001.pdf

https://kousokubougin.hatenablog.com/entry/2017/06/16/232010

https://en.wikipedia.org/wiki/10-Piece_handicap

Plain df-pn as implemented in proof.rs is unfit for the
bare king and is disabled in the CLI: unbounded cyclic
graph with unmarked in-progress nodes, pn/dn initialised
(1, 1) with no confinement heuristic, no attacker
restriction, non-checking-move cost, or defender-pass
threat test. It is reference code only until a bounded,
df-pn+ brinkmate formulation replaces it.

## No-defender-capture strategy class (Hy/Ember, 2026-12-30)

Upper-bound proof starts from the strategy class where every
sente move leaves the defender king no capturing reply, so
the defender hand stays empty and AND branching is king
moves only. The filter is hard, applied before candidate
extraction (`NOCAP=1`); sente restriction is sound for an
upper bound, and failure inside the class says nothing
about DTM. Class-relative limited bounds are stored in the
table and KOMAOCHI4 checkpoints, reused only when the
stored class is a subset of the current class, and never
read by exact search. Measured: nocap depth 10 unknown,
2,259,407 nodes, 5.442 s median of 3 (predecessor without
class bounds: 21.0M nodes, table 0); nocap depth 12
unknown, 22,871,838 nodes, 56.737 s, table 1,122,052.
The capture filter was then made allocation-free for a bare
king (8-neighbour scan, no legal_moves Vec per sente move):
depth 10 identical nodes, 5.442 s to 1.439 s median.
Depth 14 unknown: first run died at ~540 s when its
checkpoint filled the 512M /tmp tmpfs (exit 101); resumed
from the KOMAOCHI4 checkpoint on disk it finished unknown,
47,437,598 resumed nodes, 42.340 s, table 9,075,594.
Checkpoints must live on disk, never tmpfs. Explosion is
~10.1x per two plies, so depth 16 is ~2.3B nodes: run it
checkpointed with a node cap, and in parallel pursue the
main line: a strong AB engine (YaneuraOu, used not copied)
proposes the candidate sente tree, the independent verifier
proves it against every legal defender reply. (Upper bound
since proved by the fixed-move strategy: DTM <= 20, above.)

## Strong-engine candidate generation (attempted 2026-12-30)

YaneuraOu (material edition, MATERIAL_LEVEL=9, AVX2) was
built from the local clone and used, not copied, over USI
on the 19-piece SFEN. It does not search this position:
`go depth 24` and `go mate` both return depth 1, score 0,
bestmove 5a4a immediately. A bare-king handicap position is
outside what its AB search treats as a game (material
evaluation has nothing to optimise and the position is
effectively terminal for it). So the candidate sente tree
cannot come from YaneuraOu AB as-is; options are its df-pn
mate solver on check-only subproblems, a NNUE edition with
a real evaluation file, or our own confinement-guided
candidate extraction (already wired) feeding the
independent every-defence verifier. The verifier side is
ready; candidate quality is the open problem.

## Best move in BoundTable (implemented)

Entry holds key, proven, disproven, limited bound, class
and the proving/refuting move as a u16 in mirror-canonical
orientation (24 bytes; ordering tries it after the guide
and axis-anchor signals). The checkpoint trailing u16,
padding in early KOMAOCHI5 files, now carries that best
move: format and size unchanged, old files read as no best
move, old readers ignore the field, so ordering survives
resume. Measured resume effect (checkpoint at one depth,
exact search two plies deeper, best field intact vs zeroed):
depth10 -> 12 nodes identical (1,814,416 both, 5,125 of
5,474 saved entries carry a best move); depth12 -> 14
14,421,332 vs 14,421,835 nodes (-503, -0.0035%; 47,366 of
52,286). The gain is real but tiny against guide/anchor
ordering; persistence is kept because it costs nothing,
not as a speedup claim. A per-depth killer remains
unimplemented.

## Candidate class bounds (2026-12-30)

Candidate truncation is now a strategy class too. Selection
is a deterministic function of the position alone: it runs
in the mirror-canonical orientation (the transposition-key
orientation), scores are mirror-invariant, ties break by
packed move in a total order, and the old path-repetition
penalty is removed, so a candidate failure is a
path-independent bound for its exact class (filters plus
candidate limit, encoded in u16; KOMAOCHI5 checkpoints).
Reuse is identical-class only for candidate bounds, because
adding a filter or changing the limit re-ranks and the new
top-k need not subset the old; a filter-only bound still
answers any query whose move set it covers, candidate
queries included. Limits above 16383 encode as filter bits
alone, so no stored candidate bound can alias them, and
store() refuses to write under that encoding. Exact search
never reads any of it. Measured: cand8 depth 16 unknown,
872,309 nodes, 42.801 s median of 3 (pre-bound baseline
841,967 nodes, 34.673 s, but the candidate set changed
with the path penalty and tie-break, so this is not a pure
ablation); nocap+cand8 depth 16 unknown, 858,276 nodes,
43.335 s, table 178,380. The nocap filter barely binds
inside the candidate top-8. A nocap+cand8 depth-18 run
(node cap 2M, checkpoint every 500k nodes on disk) was
interrupted by a service restart; its checkpoint
(table 214,113) is retained on the VM disk under
~/workspace/tmp/komaochi/ and the run resumes from it.
Ranking cost (~20k nodes/s) is now the candidate-search
bottleneck, not node count: stage two evaluates every
defender reply for a 24-move pool. (Upper bound since
proved by the fixed-move strategy: DTM <= 20, above.)

Depth 16 in the nocap class was attempted checkpointed
with a 3B node cap and stopped by judgement: a runtime
restart killed the first run at 25 minutes, the resumed
run ran 15 more, and the table sat at its 20M-entry
capacity evicting (checkpoint stuck at ~536.6MB), so the
search was thrashing rather than closing. Outcome unknown,
checkpoint retained. Nocap exhaustive deepening is not the
main line; candidate extraction plus independent
verification is.

Candidate width probes (2026-12-30, checkpointed): cand1
depth 24/32/40 unknown in 25/33/277 nodes, cand2 depth
24/28/32 unknown in 5,077/38,756/170,135 nodes, cand4
depth 22 unknown in 306,190 nodes, cand4 depth 24 aborted
at a 600k node cap, cand8 depth 20 aborted at a 400k cap
(checkpoints retained under ~/workspace/tmp/komaochi/).
The greedy top-1 policy does not mate within 40 plies
against its best defence line, so depth alone does not
close the upper bound; width (or better ranking) is the
binding constraint. Ranking was then sped up without
changing any score: evaluation splits into a material base
reused across king replies (exact capture delta) plus a
king-confinement part whose close-range scan is the
radius-4 diamond; cand8 depth 16 nodes identical,
26.334 s to 23.713 s median of 3 same session. The upper
bound DTM <= 20 stands by the fixed-move strategy above;
remaining is exact DTM in {16, 18, 20}.

## Fixed-prefix and guided probes at 18/16 (2026-12-30)

The published fixed sequence does not shorten: with the
first k shitate moves fixed and the tail exhaustive against
every uwate reply (`strategy20` TARGET/FIXED_COUNT), mate
within 18 fails for k = 8, 7, 6, 5 (824 / 31,886 / 899,293 /
10,515,096 nodes; k = 5 took 81.126 s) and mate within 16
fails for k = 7, 6, 5 (1,241 / 52,346 / 830,903 nodes).
Failing tail positions have the king escaped to the far
side (files 1-2) while the attack is built on the 7-file;
the fixed class is exhausted at these depths, which says
nothing about DTM itself. The solver tail
(`probe_fixed_prefix`, hardest frontier root first, exact
MateSolver tail with checkpoint and node cap) then closed
the remaining prefix lengths cheaply: k = 5 at 18 refutes
at root 4/32 (king 3b, tail 7 disproven) in 138,667 nodes,
0.776 s median of 3, against 10,515,096 nodes / 81.126 s
for the SFEN-memo tail; k = 4 at 18 refutes at root 1/37
(king 5a, tail 9 disproven) in 1,598,863 nodes, ~5.3 s,
checkpoint retained at ~/workspace/tmp/komaochi/fixed4-d18.ckpt.
So no prefix of the published sequence of length >= 4
forces mate within 18; a DTM <= 18 strategy, if one
exists, must depart from the published moves by ply 8 at
the latest.
Guided exact search (`ONLY=1`, GUIDE = the published eight
moves, ordering only, node cap 100M, checkpoint every 10M
nodes on disk) at depth 18 aborted unknown: 100,000,000
nodes, 88.273 s, table 4,452,936, checkpoint retained at
~/workspace/tmp/komaochi/guided18.ckpt (136MB). Backtracking
around the guide does not close 18 within that budget;
extending the cap without a better guide or ranking is
blind search and is not the main line. The 20-ply
certificate still verifies independently
(`tools/verify_strategy.py docs/strategy-20.json`: PASS,
482 nodes, 21 checkmate + 0 stalemate terminals, 241 entries).
Guide variants in the same fixed-prefix class (7 fixed
moves, exhaustive tail, target 18) also all fail: tokin to
6c/8c/6b/8b instead of 7b (44,833 / 35,949 / 39,231 /
44,298 nodes), bishop promoted 7th instead of dragon
(48,880), pawn before rook swing (31,886, same as base),
and the whole sequence shifted to the 6-file or 5-file
(28,271 / 25,225; tokin-side variants 35,074 / 31,577).
The 6-file, 5-file and tokin-6c variants fail even at
target 20 with a 5-ply exhaustive tail (470,629 / 531,988 /
712,669 nodes), so the published 7-file form is not an
arbitrary representative: its geometry is load-bearing.
Candidate width 16 at depth 18 (node cap 3M, checkpointed)
also aborted unknown: 3,000,000 nodes, 171.700 s, table
331,604, checkpoint retained at
~/workspace/tmp/komaochi/cand16-d18.ckpt. Ranking cost
(~17k nodes/s) makes width alone an expensive lever;
guide/ranking quality, not cap extension, is the open
problem for DTM <= 18.

Exact depth 16 probe (2026-12-30, after the axis/dirty-depth
merge): ONLY mode, node cap 300M, checkpoint every 25M nodes
on disk, aborted unknown at the cap in 202.369 s (shared
load, ~1.48M nodes/s), table 13,311,919 entries approaching
the 16,777,216-slot default capacity. Depth12 -> depth14
grew 13,697,891 -> 113,026,884 nodes (8.25x); naive
extrapolation puts depth 16 near 0.93B nodes before
eviction thrash, so closing it is a checkpointed resume
from ~/workspace/tmp/komaochi/exact16-axis.ckpt, not a fresh
run. DTM in {16, 18, 20} unchanged until it closes.

Exact depth 16 disproof (2026-12-30, after mate1-analytic
and axis-multi): ONLY mode, TABLE_CAP=67108864 (table
31,829,049 entries), checkpoint every 20M nodes on disk at
~/workspace/tmp/komaochi/exact16.ckpt. Outcome disproven,
117,453,782 nodes, 340.024 s (~345k nodes/s;
mate1-analytic trades nodes for per-node cost). Growth
depth14 -> depth16 is 15,486,169 -> 117,453,782 nodes
(7.58x), so naive extrapolation puts exact depth 18 near
0.89B nodes and roughly an hour at this rate, with a
table plausibly above 100M entries: run it checkpointed
with TABLE_CAP=134217728 and resume, never fresh. The
root bound was re-read from a copy of the checkpoint
(nodes 1, disproven, table 2,860,997 loaded bounds),
confirming the checkpoint carries the depth-16 root
disproof; that is a consistency check of the retained
checkpoint, not an independent re-proof. DTM in {18, 20}.

## Status: 19-piece closed, DTM = 20

Exact depth 18 is disproven (639,469,883 nodes, 1164.728 s,
table 127,419,240; BENCHMARKS.md row `exact18`), and the
20-ply strategy certificate proves DTM <= 20, so DTM = 20
exactly and the 19-piece handicap is weakly solved. Every
earlier "DTM in {16, 18, 20}" / "DTM in {18, 20}" above is
superseded; those sections are the dated probe record, not
the current state.

The certificate is pinned twice: the independent
`tools/verify_strategy.py` (own SFEN parser and move
generation; PASS, 482 nodes, 21 checkmate terminals, 0
stalemate terminals, 241 entries) and `tests/certificate.rs`
in the `cargo test` gate, which parses the same JSON with
the library SFEN parser (`Position::from_sfen`, strict,
round-trip pinned in `tests/rules.rs`), resolves each USI
move against the legal moves of its position, and verifies
against every uwate defence at depth 20 and not at 18.
Verification memoises on (position, depth); without it the
482-node DAG re-expands into a tree (26 s in release).

The lower half has no comparably compact certificate in
the repository: it rests on the exact depth-18 search and
its retained checkpoint outside the repo. A defender
survival strategy for 18 plies would branch over every
shitate move and is not expected to be compact; none is
claimed. Next targets are the 10-piece handicap and
fu-sanbyo, formal benchmark and upper-bound strategy
first, no blind searching.

## Speed techniques surveyed 2026-12-31

Multilingual survey (shogi tsume df-pn, chess mate search,
AND-OR search, tablebases) distilled; each candidate enters
only by formal-bench ablation, nodes primary.

| technique | verdict here |
|---|---|
| proof/disproof pieces, hand dominance | measured, rejected: 0 same-board/different-hands nodes of 1,957,682 at depth12 exact, so such a table can never hit here (BENCHMARKS.md) |
| TT entry shrink, cluster, two-tier replacement | entry already 24B with 128-bit key; bucket 2/8 measured, 4 kept |
| killer/history ordering | measured, rejected (+0.43% nodes) |
| analytic mate-in-3 | measured, rejected (6x slower, TT reuse lost) |
| df-pn pn/dn ordering | measured, rejected: best variant -0.27% nodes at depth12 but wall-clock loses to per-move TT lookup (BENCHMARKS.md) |
| GHI separation | dirty-depth already separates path-tainted bounds |
| Lazy SMP shared TT | measured, kept opt-in: 1024 Mutex shards, jitter-only diversity; 2 threads win depth12/14 wall-clock, 4 threads lose at depth14 on this VM (BENCHMARKS.md); separate-TT split stays rejected |
| bitboard attack generation | candidate for check/interpose only; attack tables already rejected |
| mirror canonical key | already in |
| retrograde from mate frontier | candidate for verification, state set must close |

Sources:

https://komorinfo.com/blog/proof-piece-and-disproof-piece/

https://ipsj.ixsq.nii.ac.jp/record/11464/files/IPSJ-JNL4310015.pdf

https://algorithm.tamnd.com/df-pn/

https://komorinfo.com/blog/and-or-tree-ghi-problem/

https://emericbraud.github.io/en/posts/6-lazy-smp/

https://www.chessprogramming.org/Mate_Distance_Pruning

https://algorithm.tamnd.com/retrograde-analysis/

## 10-piece cooperative mate line (2026-12-31)

One cooperative line mates in 18 plies, inside the 32-ply
target: `5a5b 5g5f 4c4d 5f5e 5c5d 5e5d 6c6d 7g7f 2c2d 8h4d
9c9d 4d5c+ 5b6a 5c6c 6a5a 5d5c+ 5a6a 6c6b`. Uwate cooperates
throughout, finally walking the king into the promoted
bishop and promoted pawn net; the last move is check with
no legal uwate reply. Rollout reproduction is deterministic
in count: 286/2000 seeds at depth 32 return this 18-ply
line. `tests/cooperative.rs` pins it in the gate by resolving
every move against the legal moves of its position and
asserting check plus zero replies at the end, so the line is
verified by the rules rather than trusted from the search.

This is a single line, not a strategy and not an upper
bound: it says nothing about any other uwate reply, and it
does not follow the quoted guide (no 78R/76P/75P/76R). Its
use is as a reverse-analysis seed: the mating net is a
promoted bishop on 6b with a promoted pawn on 5c covering
the king's flight squares around 6a, reached by opening the
bishop diagonal with 76P and capturing through 54P. The
exhaustive-defence mate-32 question under the quoted guide
and candidate width 2 remains unknown, as the bench rows
record; closing it needs the guide or ranking improved,
not this line repeated.

## 10-piece sideways-to-5-file guide (2026-12-31)

Admitting 56R then 53R+ after the quoted 76R, with no 74P
intervening (`GUIDE=2h7h,7g7f,7f7e,7h7f,7h7f,7f5f,5f5c+`,
the duplicated 76R aligning 56R/53R+ whether or not the
conditional capture consumed a shitate ply), is the
cheapest mate-32 candidate class measured: cand2 completes
unknown in 785,536 nodes / 45.028 s, -42.5% against the
quoted guide alone (1,366,129) and -57.7% against the
6-file sideways class (1,858,837). The same class at
depth 34 also completes unknown, 1,740,586 nodes /
99.148 s (x2.22 for +2 plies), so it mates neither within
32 nor within 34; both are limited-class failures, never
disproofs, and no strategy certificate exists yet. Next
levers in order: cand3 at depth 32 in this class (the
quoted-guide cand3 class aborted at 4M nodes, this class
starts 42.5% cheaper), a guide extension past 53R+, and
depth 36 (extrapolated near 3.9M nodes at cand2).
Checkpoints retained under ~/workspace/komaochi-checkpoints/
(`10-quoted-sideways5-cand2-d32.ckpt`, `-d34.ckpt`).

## Cooperative enumeration, sideways guide (2026-12-31)

Complete path enumeration with shitate fixed to a guide and
uwate branching over every legal move, identical states
merged with path counts added (`src/cooperative.rs`). The
guide is the quoted conditional guide (78R, 76P, 75P,
conditional capture, 76R), then rook sideways on rank 6 to
a target file and promotion on rank 3 of that file; after
the promotion the guide is undefined and non-mating
branches stop as undefined. This generalises the
representative cooperative lines ending 56R-53R+ and
36R-33R+ (both pinned legal in `tests/cooperative.rs`);
it is a solver-side candidate, not an exact procedure.
Mate counts are paths mating within 32 plies (the guide
ends by ply 14 at the latest).

| Target file | Mate paths | Undefined | Illegal | Capture unavailable | Total paths |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 0 | 5,225,338 | 2,875,827 | 16 | 8,101,181 |
| 2 | 0 | 5,315,387 | 2,908,821 | 16 | 8,224,224 |
| 3 | 0 | 5,429,980 | 2,912,795 | 16 | 8,342,791 |
| 4 | 0 | 5,410,375 | 3,057,584 | 16 | 8,467,975 |
| 5 | 0 | 5,486,870 | 3,098,559 | 16 | 8,585,445 |
| 6 | 14 | 5,658,138 | 3,102,491 | 16 | 8,760,659 |
| 8 | 0 | 5,724,918 | 3,010,704 | 16 | 8,735,638 |
| 9 | 0 | 5,635,970 | 2,977,875 | 16 | 8,613,861 |

Only the 6-file promotion (66R, 63R+) mates at all under
this fixed guide: 14 paths, all at ply 12, first-move
distribution 4c4d: 8, 5a4b: 3, 5a5b: 3. The 5-file and
3-file promotions of the representative lines mate in
zero branches against exhaustive uwate replies, so those
lines are cooperative prefixes, not mating guides; a
finishing guide after promotion is still missing, and
the undefined mass (about two thirds of paths) is where
it must act. Illegal paths are mostly the promotion or
sideways move blocked or the guide pawn/rook captured.

## Cooperative enumeration, finishing templates (2026-12-31)

`enumerate_sideways_guide_finish` extends the sideways
guide past the promotion by fixed finishing templates
(USI with `T` for the target file); after the last
template the guide is again undefined. Complete path
enumeration against every uwate reply, as before.
Probed targets 3, 5, 6 with `TcTb`, `TcTb,TbTa`, and
`Tc5c,5c5b` (target 1 `TcTb`/`TcTb,TbTa`/`TcTb,Tb5b`/
`Tc5c,5c5b`/`Tc5c` all mate in zero paths):

| Target | Finish | Mate paths | Mate plies | Undefined | Illegal | Total paths |
| ---: | --- | ---: | --- | ---: | ---: | ---: |
| 3 | TcTb | 120,524 | 14: 117,348; 16: 3,176 | 56,414,986 | 3,289,823 | 59,825,349 |
| 3 | TcTb,TbTa | 120,524 | 14: 117,348; 16: 3,176 | 351,068,156 | 12,089,866 | 363,278,562 |
| 3 | Tc5c,5c5b | 0 | | 148,757,596 | 44,875,876 | 193,633,488 |
| 5 | TcTb | 0 | | 36,199,803 | 5,281,087 | 41,480,906 |
| 5 | TcTb,TbTa | 3,736 | 16: 1,212; 18: 2,524 | 150,269,257 | 21,332,146 | 171,605,155 |
| 6 | TcTb | 14 | 12: 14 | 44,527,704 | 4,862,161 | 49,389,895 |
| 6 | TcTb,TbTa | 14 | 12: 14 | 213,061,911 | 19,585,847 | 232,647,788 |

Capture-unavailable is 16 and stalemate 0 in every row.
The 3-file guide is transformed by one finishing step:
33R+ alone mates in zero branches, 3c3b after it mates in
120,524 paths (0.20% of paths), first-move distribution
led by 5a4b: 34,159 and 5a4a: 34,135, with all 14 uwate
first moves represented. Adding 3b3a adds no mate path.
The 5-file guide needs both steps (53R+, 5c5b, 5b5a) for
its 3,736 mates; the 6-file mates remain the 14 promotion
mates, so its finishing steps add nothing. Undefined is
still about 94% of paths even in the best row, so a
conditional finishing guide (king-file dependent) is the
next lever, not another fixed step. Exact counts for the
3-file `TcTb` row are pinned in `tests/cooperative.rs`.

## Cooperative enumeration, king-file finish (2026-12-31)

Finishing templates now admit `K`, the uwate king's file
at that stage, beside `T`. The conditional finish `TcKb`
steps the promoted rook onto the king's file on rank b
(diagonal one square, or vertical when `K = T`); where
the king is more than one file away the step is illegal
and the branch stops there, so illegal absorbs most of
the former undefined mass. Complete enumeration against
every uwate reply, mate paths within 32 plies:

| Target | Finish | Mate paths | Mate plies | Undefined | Illegal | Total paths |
| ---: | --- | ---: | --- | ---: | ---: | ---: |
| 1 | TcKb | 244,182 | 14: 240,150; 16: 4,032 | 824,462 | 72,032,762 | 73,101,422 |
| 2 | TcKb | 192 | 14: 192 | 3,656,681 | 65,848,854 | 69,505,743 |
| 3 | TcKb | 732,400 | 14: 699,736; 16: 32,664 | 7,734,402 | 51,358,531 | 59,825,349 |
| 4 | TcKb | 0 | | 13,784,382 | 34,328,629 | 48,113,027 |
| 5 | TcKb | 0 | | 15,197,437 | 26,283,453 | 41,480,906 |
| 6 | TcKb | 14 | 12: 14 | 14,415,051 | 34,974,814 | 49,389,895 |
| 8 | TcKb | 0 | | 3,964,265 | 69,564,470 | 73,528,751 |
| 9 | TcKb | 0 | | 1,144,536 | 76,839,840 | 77,984,392 |

Capture-unavailable is 16 and stalemate 0 in every row.
The king-file condition is the lever the fixed templates
lacked: target 3 mates in 732,400 paths (1.22% of paths,
x6.08 the fixed `TcTb` row's 120,524), first-move led by
5a4b: 161,421 and 5a4a: 161,157, all 14 first moves
represented; target 1, which mated in zero paths under
every fixed finish probed, mates in 244,182. Targets
4/5/8/9 still mate in zero, and target 6 keeps only its
14 promotion mates. The remaining mass is now illegal,
not undefined: a finish that first slides along rank c
or b toward the king file (instead of demanding the king
already be within one file) is the next lever, as is a
second conditional step after `TcKb`. Exact counts for
the target-3 `TcKb` row are pinned in
`tests/cooperative.rs`. This is a solver-side candidate
guide, not an exact procedure.

## Cooperative enumeration, slide-first and second step (2026-12-31)

Probed the two levers named above against every uwate
reply, targets 1/3/5/6: slide-first `TcKc` (dragon slides
along rank c to the king file) alone and with `KcKb` or
`KcKa` after it, and a second conditional step after
`TcKb` (`KbKa`, `KbKc`, `KbTb`). Mate paths within
32 plies; capture-unavailable is 16 and stalemate 0 in
every row:

| Target | Finish | Mate paths | Undefined | Illegal | Total paths |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | TcKc | 294 | 7,922,098 | 65,179,014 | 73,101,422 |
| 1 | TcKc,KcKb | 8,310 | 181,374 | 83,226,268 | 83,415,968 |
| 1 | TcKb,KbKc | 244,182 | 56,188 | 72,876,176 | 73,176,562 |
| 3 | TcKc | 1,420 | 20,176,193 | 39,647,720 | 59,825,349 |
| 3 | TcKc,KcKb | 32,100 | 793,210 | 84,743,474 | 85,568,800 |
| 3 | TcKb,KbKc | 732,480 | 118,833 | 59,124,703 | 59,976,032 |
| 5 | TcKc | 454 | 21,824,050 | 19,656,386 | 41,480,906 |
| 5 | TcKc,KcKb | 454 | 1,032,584 | 66,314,515 | 67,347,569 |
| 5 | TcKb,KbKc | 458 | 117,773 | 41,510,112 | 41,628,359 |
| 6 | TcKc | 96 | 23,531,604 | 25,858,179 | 49,389,895 |
| 6 | TcKc,KcKb | 96 | 1,036,246 | 77,423,450 | 78,459,808 |
| 6 | TcKb,KbKc | 92 | 117,510 | 49,414,518 | 49,532,136 |

`TcKc,KcKa` mates exactly the `TcKc` count at every
target, and `TcKb,KbKa` / `TcKb,KbTb` add nothing over
`TcKb` alone. Slide-first is decisively worse than the
king-file step: at target 3 it mates 32,100 paths against
`TcKb`'s 732,400, because the dragon on rank c does not
close the king's rank-b escapes and uwate gets an extra
move. The second step `KbKc` is the only addition that
mates more: +80 paths at target 3 (732,480, mate plies
14: 699,736; 16: 32,744), +458 at target 5 (its first
nonzero king-file finish), +78 at target 6, and it cuts
undefined from 7,734,402 to 118,833 at target 3, the
rest becoming illegal where the king has left the file
the template names. Exact counts for the target-3
`TcKb,KbKc` row are pinned in `tests/cooperative.rs`.
The remaining illegal mass says the template language,
not the step choice, is the limit: a finish that names
the dragon's own current square (so the second step
follows the dragon wherever the king went), or a drop
finish such as `P*Kb`, is the next lever. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, dragon-file and drop finishes (2026-12-31)

Finishing templates now admit `D`, the shitate dragon's
file at that stage, beside `T` and `K`; a drop template
such as `P*Ka` needed no placeholder. Probed the two
levers named above against every uwate reply, targets
1 and 3, after `TcKb`. Mate paths within 32 plies;
capture-unavailable is 16 and stalemate 0 in every row:

| Target | Finish | Mate paths | Undefined | Illegal | Total paths |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | TcKb,DbDc | 244,182 | 81,672 | 72,850,692 | 73,176,562 |
| 1 | TcKb,DbDa | 244,182 | 81,672 | 72,850,692 | 73,176,562 |
| 1 | TcKb,P*Ka | 244,182 | 0 | 72,932,364 | 73,176,562 |
| 1 | TcKb,P*Kc | 244,182 | 80 | 72,932,284 | 73,176,562 |
| 1 | TcKb,DbDc,DcKb | 244,182 | 339,140 | 72,884,372 | 73,467,710 |
| 3 | TcKb,DbDc | 732,480 | 165,910 | 59,077,626 | 59,976,032 |
| 3 | TcKb,DbDa | 732,400 | 165,990 | 59,077,626 | 59,976,032 |
| 3 | TcKb,P*Ka | 732,400 | 0 | 59,243,616 | 59,976,032 |
| 3 | TcKb,P*Kc | 732,400 | 4,176 | 59,239,440 | 59,976,032 |
| 3 | TcKb,DbDc,DcKb | 732,480 | 776,496 | 59,184,591 | 60,693,583 |

Neither lever mates more. `DbDc` reproduces exactly the
`KbKc` mate count at target 3 (732,480; mate plies
14: 699,736, 16: 32,744) with more undefined
(165,910 against 118,833), so following the dragon
instead of naming the king's file buys no mate the
king-file template missed; at target 1 it adds nothing
over `TcKb` alone (244,182). `DbDa` loses the 80 mates
`DbDc` gains at target 3. Pawn drops on the king file
(`P*Ka`, `P*Kc`) mate in zero additional paths at both
targets: `P*Ka` is illegal in every surviving branch
(undefined 0), so the hand, the square, or the pawn-drop
mate rule blocks it everywhere the guide reaches. A
third step `DcKb` after `DbDc` also adds nothing. The
best finish remains `TcKb,KbKc` at target 3. Exact
counts for the target-3 `TcKb,DbDc` row are pinned in
`tests/cooperative.rs` as the `D` regression. The next
lever is not another step after `TcKb` but the first
finish itself in the branches where `TcKb` is illegal
(king more than one file from the target): a template
that branches on king distance, or a different target
chosen by the king's file. This is a solver-side
candidate guide, not an exact procedure.

## Cooperative enumeration, fallback finishes (2026-12-31)

One finishing stage may now list alternatives separated
by `|`; the first legal alternative is played, so a stage
branches on king distance instead of going illegal when
the king is more than one file from the target. Probed
against every uwate reply; capture-unavailable is 16 and
stalemate 0 in every row:

| Target | Finish | Mate paths | Undefined | Illegal | Total paths |
| ---: | --- | ---: | ---: | ---: | ---: |
| 3 | TcKb\|TcKc, DbDc\|DcKb | 841,934 | 23,594,673 | 53,090,044 | 77,526,667 |
| 3 | TcKb\|TcKc, DbDc\|DcKb, DcKb\|DbDc | 842,564 | 3,811,814 | 76,392,071 | 81,046,465 |
| 3 | TcKb\|TcTb, DbDc\|DbDa | 853,004 | 343,389,893 | 11,323,241 | 355,566,154 |
| 3 | TcKb\|TcKc\|TcTb, DbDc\|DcKb\|DbDa | 917,078 | 288,711,713 | 16,985,224 | 306,614,031 |
| 1 | TcKb\|TcKc, DbDc\|DcKb | 2,049,294 | 12,111,992 | 68,456,290 | 82,617,592 |
| 1 | TcKb\|TcKc, DbDc\|DcKb, DcKb\|DbDc | 2,049,948 | 1,097,730 | 80,443,428 | 83,591,122 |
| 5 | TcKb\|TcKc, DbDc\|DcKb | 680,728 | 12,901,700 | 37,912,646 | 51,495,090 |
| 6 | TcKb\|TcKc, DbDc\|DcKb | 179,596 | 18,434,928 | 44,886,582 | 63,501,122 |

Fallback is the largest lever so far. Target 1 mates
2,049,948 paths (mate plies 14: 240,444; 16: 1,765,634;
18: 43,870; first move led by 5a4b: 336,529), x8.4 its
`TcKb,KbKc` count, because far-king branches slide along
rank c and mate at ply 16 instead of stopping illegal.
Target 5 jumps from 458 to 680,728 and target 6 from 92
to 179,596 under the two-stage fallback; target 3 gains
least in relative terms (732,480 to 842,564) and its
best probed row adds a `TcTb` third alternative for
917,078 at the cost of 288,711,713 undefined paths.
Priority order matters: slide-first `TcKc|TcKb` at
target 3 mates only 141,506. Exact counts for the
target-1 three-stage row are pinned in
`tests/cooperative.rs`. The next lever is the same
fallback idea one stage earlier (sideways/promotion
illegal branches) or a fourth fallback stage. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, fourth and fifth fallback stages (2026-12-31)

Extended the alternating fallback finish
(`TcKb|TcKc`, then `DbDc|DcKb` / `DcKb|DbDc` alternating)
to four and five stages, against every uwate reply;
capture-unavailable is 16 and stalemate 0 in every row.
Rows with a `TcTb` third alternative were started but
not finished in the slot and are not recorded here:

| Target | Stages | Mate paths | Undefined | Illegal | Total paths |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 4 | 2,056,616 | 7,551,262 | 80,810,788 | 90,418,682 |
| 1 | 5 | 2,061,170 | 59,720,306 | 82,466,020 | 144,247,512 |
| 3 | 4 | 856,926 | 27,164,691 | 78,075,698 | 106,097,331 |
| 5 | 4 | 691,994 | 29,471,562 | 52,276,884 | 82,440,456 |
| 6 | 4 | 198,173 | 39,140,677 | 64,273,288 | 103,612,154 |

Returns diminish sharply: at target 1 the fourth stage
adds 6,668 mates (ply 20) over the three-stage
2,049,948 and the fifth adds 4,554 (ply 22), while
undefined explodes because surviving branches keep
branching. Target 3 gains 14,362 over its three-stage
842,564, target 5 gains 11,266 over its two-stage
680,728, and target 6 gains 18,577 over its two-stage
179,596. More alternating stages are not the lever;
the illegal mass (king or dragon off the named ranks,
captures of the dragon, pawn blocks) and the choice of
target by king file are. Exact counts for the target-1
five-stage row are pinned in `tests/cooperative.rs`,
replacing the three-stage pin so the suite does not
grow another full enumeration. This is a solver-side
candidate guide, not an exact procedure.

## Cooperative enumeration, illegal paths by stage (2026-12-31)

`CoopEnumeration` now also counts illegal paths by guide
stage (0-4 quoted guide, 5 sideways, 6 promotion, 7+
finishing templates). Probed every target file with the
three-stage fallback finish (`TcKb|TcKc`, `DbDc|DcKb`,
`DcKb|DbDc`) against every uwate reply; capture-unavailable
is 16 and stalemate 0 in every row:

| Target | Mate | Undefined | Illegal stage 5 | 6 | 7 | 8 | 9 | Total |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 2,049,948 | 1,097,730 | 59,798 | 2,816,028 | 62,303,091 | 3,277,372 | 11,987,138 | 83,591,122 |
| 2 | 276 | 1,221,373 | 49,916 | 2,858,904 | 52,194,089 | 8,926,632 | 21,702,529 | 86,953,736 |
| 3 | 842,564 | 3,811,814 | 40,018 | 2,872,776 | 36,724,701 | 13,452,548 | 23,302,027 | 81,046,465 |
| 4 | 24,331 | 3,554,241 | 30,118 | 3,027,465 | 23,042,871 | 17,891,817 | 15,976,162 | 63,547,022 |
| 5 | 684,301 | 3,620,117 | 19,949 | 3,078,609 | 16,493,414 | 18,320,673 | 12,651,472 | 54,868,552 |
| 6 | 191,660 | 3,872,094 | 9,677 | 3,092,813 | 22,721,365 | 19,062,726 | 18,162,841 | 67,113,193 |
| 8 | 13,919 | 4,996,497 | 9,425 | 3,001,278 | 54,521,437 | 9,868,669 | 24,662,665 | 97,073,907 |
| 9 | 840 | 1,370,224 | 19,339 | 2,958,535 | 66,500,524 | 4,755,285 | 14,935,890 | 90,540,654 |

Stage 2 contributes exactly 1 illegal path at every
target. The sideways stage 5 and promotion stage 6 are
small (under 3.1M each); branches die overwhelmingly at
stage 7, the first finishing template, even with the
`TcKb|TcKc` fallback: 62,303,091 of target 1's
80,443,428 illegal paths never get a legal first finish,
so in those branches the dragon is gone, off rank c, or
blocked from both named squares. Target choice by king
file cannot recover stage-7 mass at the best target
unless the first finish itself gains alternatives that
do not assume the dragon on rank c (for example a drop
or a bishop/horse move). Targets 2 and 9 mate almost
nothing (276 and 840) despite similar totals, so mate
mass is concentrated at targets 1, 3, 5. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, stage-7 third alternative (2026-12-31)

Probed a third alternative at the first finishing stage
(target 1, single finishing stage so the counts are
immediate): `TcKb|TcKc|TcTb` and `TcKb|TcKc|1c2b`,
against every uwate reply. Both give identical counts:
mate 244,476 paths (ply 14: 240,444; ply 16: 4,032),
undefined 69,914,326, illegal 2,942,604 (stage 7:
66,777), capture-unavailable 16, stalemate 0, total
73,101,422. Against `TcKb` alone (mate 244,182,
undefined 824,462, illegal 72,032,762) the fallback
alternatives rescue almost all stage-7 illegal mass
into undefined, but mate only 294 more paths: the
rescued branches are far-king branches where a dragon
step to rank b does not mate. Adding the usual
follow-up stages (`DbDc|DcKb`, `DcKb|DbDc`) after
`TcKb|TcKc|TcTb` did not finish within about
3.5 minutes in this slot and was killed, consistent
with the undefined explosion seen at target 3
(343,389,893 undefined with a `TcTb` third
alternative). A third alternative that merely keeps
the dragon alive is therefore not the lever; the
first finish needs an alternative that mates or
checks in far-king branches (for example a drop or
bishop/horse move), not another dragon step. This is
a solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, stage-7 checking alternatives (2026-12-31)

Probed the checking alternatives named above as the third
alternative at the first finishing stage (target 1, single
finishing stage), and also ahead of the slide
(`TcKb|P*Kb|TcKc`, `TcKb|8hKa+|TcKc`), against every uwate
reply. The single-stage baseline `TcKb|TcKc` already mates
244,476 paths (ply 14: 240,444; ply 16: 4,032), so the
+294 over `TcKb` alone (244,182) comes from the slide
itself, not from a third alternative. Capture-unavailable
is 16 and stalemate 0 in every row:

| Finish | Mate paths | Undefined | Illegal stage 7 | Total paths |
| --- | ---: | ---: | ---: | ---: |
| TcKb\|TcKc | 244,476 | 7,678,012 | 62,303,091 | 73,101,422 |
| TcKb\|TcKc\|P*Kb | 244,476 | 8,153,038 | 61,828,065 | 73,101,422 |
| TcKb\|TcKc\|P*Kc | 244,476 | 8,318,893 | 61,662,210 | 73,101,422 |
| TcKb\|TcKc\|8hKa+ | 244,476 | 7,680,344 | 62,300,759 | 73,101,422 |
| TcKb\|TcKc\|TcTb | 244,476 | 69,914,326 | 66,777 | 73,101,422 |

Pawn drops on the king file (`P*Kb`, `P*Kc`) and the
bishop promotion `8hKa+` mate in zero additional paths,
whether placed after the slide or ahead of it (the
ahead-of-slide rows give identical counts to the
after-slide rows), and they rescue under 0.7M of the
62,303,091 stage-7 illegal paths into undefined, against
62,236,314 rescued by the dragon step `TcTb`. Shitate's
hand in these branches holds at most pawns (uwate has
only king and pawns), so no gold/silver drop exists to
try, and the bishop diagonal to 1a is blocked or
non-checking wherever the slide is blocked. The stage-7
mass is therefore not recoverable by a checking
alternative in the current template language; the next
lever is a template that names the king's rank as well as
its file, or a target chosen by the king's file before
the sideways stage. This is a solver-side candidate
guide, not an exact procedure.

## Cooperative enumeration, king-rank alternative (2026-12-31)

Finishing templates now admit `r`, the uwate king's rank
letter at that stage, and `d`, the shitate dragon's rank
letter, beside `T`, `K`, and `D`. The king-rank step is
`TcTr`: the dragon slides along the target file onto the
king's rank and checks along that rank (naming the king's
square itself, `TcKr`, is not a legal move). Probed as the
third alternative at the first finishing stage, single
stage, against every uwate reply; capture-unavailable is
16 and stalemate 0 in every row:

| Target | Finish | Mate paths | Undefined | Illegal stage 7 | Total paths |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | TcKb\|TcKc | 244,476 | 7,678,012 | 62,303,091 | 73,101,422 |
| 1 | TcKb\|TcKc\|TcTr | 245,034 | 64,693,991 | 5,286,554 | 73,101,422 |
| 1 | TcTr | 558 | 64,889,860 | 5,335,161 | 73,101,422 |
| 3 | TcKb\|TcKc\|TcTr | 802,380 | 52,483,325 | 3,626,833 | 59,825,349 |

`TcTr` is the first stage-7 alternative that both mates
more and rescues most of the illegal mass: at target 1 it
adds exactly the 558 mates `TcTr` alone mates (all at ply
14; total mate plies 14: 241,002, 16: 4,032) and cuts
stage-7 illegal by 57,016,537 paths, which become
undefined rather than illegal. Priority ahead of the
slide (`TcKb|TcTr|TcKc`) gives identical counts. At
target 3 the same finish mates 802,380 paths (plies 14:
768,116; 16: 34,264), 69,980 over `TcKb` alone. The
rescued undefined mass (64,693,991 at target 1) means
follow-up stages after `TcTr` will branch over far more
surviving paths than after `TcKb|TcKc`; whether a second
stage can convert that mass without exploding is the
next question, and it needs the checkpointed enumeration
before it is run. Exact counts for the target-1 row are
pinned in `tests/cooperative.rs`, replacing the dragon-
file pin (the `D` placeholder stays covered by the
fallback pin). This is a solver-side candidate guide, not
an exact procedure.

## Cooperative enumeration, second stage after TcTr (2026-12-31)

Probed second finishing stages after `TcKb|TcKc|TcTr` at
target 1, against every uwate reply; capture-unavailable
is 16 and stalemate 0 in every row, total paths
226,442,782 and states expanded 376,942 in every row:

| Stage 8 | Mate paths | Undefined | Illegal stage 8 |
| --- | ---: | ---: | ---: |
| DbDc\|DcKb | 2,049,852 | 130,144,164 | 86,086,369 |
| DdKb\|DdKd | 2,056,755 | 212,468,327 | 3,755,303 |
| DdKd | 252,027 | 214,134,279 | 3,894,079 |
| DdKb\|DdKd\|DbDc\|DcKb | 2,056,755 | 212,550,320 | 3,673,310 |

The dragon-relative stage `DdKb|DdKd` (dragon onto the
king's file on rank b, else along its own rank to the
king's file) converts the mass `TcTr` rescued: two
finishing stages mate 2,056,755 paths (plies 14: 241,002;
16: 1,772,489; 18: 43,264; first move led by 5a4b:
337,088), within 4,415 of the five-stage fallback's
2,061,170, and stage-8 illegal falls from 86,086,369
under the standard `DbDc|DcKb` to 3,755,303. `DdKd`
alone mates only 252,027, so `DdKb` is the converting
alternative; appending `DbDc|DcKb` after it adds zero
mates and only rescues 81,993 illegal paths into
undefined. The remaining undefined mass (212,468,327)
is branches where the dragon step to rank b is legal
but does not mate; a third dragon-relative stage
(alternating `DdKb`/`DdKd` by where the dragon stands,
or naming the king's rank again) is the next probe, and
it will branch over that mass, so it needs the
checkpointed enumeration. Exact counts for the
`DdKb|DdKd` row are pinned in `tests/cooperative.rs`,
replacing the single-stage `TcTr` pin. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, third stage DdKc (2026-12-31)

Probed third finishing stages after
`TcKb|TcKc|TcTr`, `DdKb|DdKd`, against every uwate
reply; capture-unavailable is 16 and stalemate 0 in
every row. Target 1 total paths 327,249,776 and states
expanded 914,740 in every target-1 row:

| Target | Stage 9 | Mate paths | Undefined | Illegal stage 9 |
| ---: | --- | ---: | ---: | ---: |
| 1 | DdKb\|DdKd | 2,068,827 | 100,290,897 | 212,972,352 |
| 1 | DbDc\|DcKb | 2,057,661 | 35,838,237 | 277,436,178 |
| 1 | DdKa\|DdKd | 2,068,839 | 100,909,721 | 212,353,516 |
| 1 | DdKc\|DdKd | 2,125,833 | 100,852,727 | 212,353,516 |
| 3 | (none, two stages) | 1,025,024 | 129,380,682 | - |
| 3 | DdKb\|DdKd | 1,037,516 | 52,120,952 | 131,490,608 |

`DdKc|DdKd` is the converting third stage: three
finishing stages mate 2,125,833 paths at target 1
(plies 14: 241,002; 16: 1,772,489; 18: 111,822;
20: 520; first move led by 2c2d: 342,709), 64,663
over the five-stage fallback's 2,061,170 and 69,078
over the two-stage finish, while repeating
`DdKb|DdKd` or stepping to rank a adds only about
12,000 and the standard `DbDc|DcKb` under 1,000.
Rank c works because the dragon, having stepped to
rank b at stage 8 without mating, checks along rank
c's file coverage one step back; rank a overshoots.
At target 3 the same two-stage finish mates only
1,025,024, so target 1 stays the mass centre. The
stage-9 illegal mass (212,353,516) is branches where
the dragon is captured or off the named ranks; a
fourth stage naming the bishop or a pawn drop is the
next probe. Exact counts for the `DdKc|DdKd` row are
pinned in `tests/cooperative.rs`, replacing the
two-stage pin. This is a solver-side candidate guide,
not an exact procedure.

## Cooperative enumeration, bishop/pawn rescue and fourth stage (2026-12-31)

Probed rescuing the stage-9 illegal mass (212,353,516
paths under `TcKb|TcKc|TcTr`, `DdKb|DdKd`, `DdKc|DdKd`
at target 1) with bishop/pawn alternatives appended to
stage 9, and adding a fourth finishing stage after it,
against every uwate reply; capture-unavailable is 16 and
stalemate 0 in every row, and mate is 2,125,833 paths
(plies 14: 241,002; 16: 1,772,489; 18: 111,822;
20: 520; first move led by 2c2d: 342,709) in every row:

| Variant | Undefined | Illegal stage 9 | Illegal stage 10 | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline (three stages) | 100,852,727 | 212,353,516 | - | 327,249,776 | 914,740 |
| stage 9 + `P*Kb` | 102,006,274 | 211,199,969 | - | 327,249,776 | 914,740 |
| stage 9 + `8hKa+` | 100,852,727 | 212,353,516 | - | 327,249,776 | 914,740 |
| stage 9 + `P*Kb\|P*Kc\|8hKa+` | 104,395,198 | 208,811,045 | - | 327,249,776 | 914,740 |
| fourth stage `DdKb\|DdKd` | 172,564,739 | 212,353,516 | 34,783,974 | 433,745,762 | 1,144,907 |
| fourth stage `P*Kb\|DdKb\|DdKd` | 173,522,753 | 212,353,516 | 33,825,960 | 433,745,762 | 1,144,907 |
| stage-9 rescue, then `DdKb\|DdKd` | 172,564,739 | 208,811,045 | 58,553,002 | 453,972,319 | 1,167,200 |

No variant mates one additional path. `8hKa+` is never
the first legal alternative where both dragon moves are
illegal (identical counts to baseline), pawn drops rescue
at most 3,542,471 illegal paths into undefined, and a
fourth dragon step is played (total paths and states
grow, stage-10 illegal appears) yet mates in zero of the
surviving branches. The three-stage finish has therefore
saturated this template family: the remaining mass is
branches where the dragon is captured, blocked, or too
far from the king for any named one-step finish, and the
next lever is earlier in the guide (the sideways target
or the stage-7/8 choice), not a later finish. The pinned
counts in `tests/cooperative.rs` are unchanged. This is
a solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, stage-7 rank-a alternative (2026-12-31)

Probed stage-7/8/9 alternatives around the three-stage
finish (`TcKb|TcKc|TcTr`, `DdKb|DdKd`, `DdKc|DdKd`,
mate 2,125,833 at target 1), against every uwate reply;
capture-unavailable is 16 and stalemate 0 in every row:

| Variant | Mate paths | Undefined | Illegal stage 7 | 8 | 9 | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| stage 8 `DdKc` first | 320,199 | 125,645,205 | 5,286,554 | 3,699,115 | 201,312,084 | 339,139,000 | 920,466 |
| stage 8 `DdKa` first | 2,125,833 | 101,565,613 | 5,286,554 | 3,699,115 | 212,353,756 | 327,906,714 | 916,140 |
| stage 8 `DdKr` first | 2,125,833 | 100,852,727 | 5,286,554 | 3,755,303 | 212,353,516 | 327,249,776 | 914,740 |
| stage 9 `DdKr` second | 2,125,833 | 100,852,727 | 5,286,554 | 3,755,303 | 212,353,516 | 327,249,776 | 914,740 |
| stage 7 `TcTa` fourth | 2,382,263 | 303,297,624 | 213,907 | 3,764,096 | 226,177,843 | 538,711,576 | 1,057,589 |

`TcTa` is the converting alternative the saturation
result missed: sliding the dragon along the target file
to rank a, where no earlier alternative is legal, cuts
stage-7 illegal from 5,286,554 to 213,907 and mates
256,430 more paths (plies 14: 241,002; 16: 1,772,489;
18: 367,260; 20: 1,512), all of the gain at ply 18 or
later through the existing `DdKb`/`DdKc` stages. By
contrast `DdKc` ahead of `DdKb` at stage 8 collapses
mate to 320,199 (rank b must come first), `DdKa` first
mates no more, and `DdKr` is never the first legal
alternative at either stage (counts identical to
baseline). Exact counts for the `TcTa` row are pinned in
`tests/cooperative.rs`, replacing the previous pin. The
next probe is a fifth stage-7 alternative or a fourth
finishing stage after `TcTa`, since undefined mass is
now 303,297,624. This is a solver-side candidate guide,
not an exact procedure.

## Cooperative enumeration, fourth stage DdKc (2026-12-31)

Probed a fourth finishing stage after `TcKb|TcKc|TcTr|TcTa`,
`DdKb|DdKd`, `DdKc|DdKd` (mate 2,382,263, undefined
303,297,624 at target 1), and a fifth stage-7 alternative,
against every uwate reply; capture-unavailable is 16 and
stalemate 0 in every row:

| Variant | Mate paths | Undefined | Illegal stage 10 | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline (three stages) | 2,382,263 | 303,297,624 | - | 538,711,576 | 1,057,589 |
| fourth stage `DdKb\|DdKd` | 2,382,263 | 1,188,411,766 | 92,363,808 | 1,516,189,526 | 1,555,285 |
| fourth stage `DdKc\|DdKd` | 6,758,408 | 1,140,826,992 | 135,572,437 | 1,516,189,526 | 1,555,285 |
| stage 7 + `TcTd` fifth | 2,382,263 | 303,297,624 | - | 538,711,576 | 1,057,589 |

Repeating the rank-c step is the converting fourth stage:
four finishing stages mate 6,758,408 paths (plies 14:
241,002; 16: 1,772,489; 18: 367,260; 20: 4,340,865; 22:
36,792; first move led by 2c2d: 790,897), 4,376,145 over
three stages, while a rank-b fourth stage is played yet
mates in zero additional paths. Rank c therefore stays
the working rank once the dragon is past rank b, and the
alternating b/c pattern is wrong; a fifth stage repeating
`DdKc|DdKd` again is the next probe, since undefined mass
is now 1,140,826,992. `TcTd` as a fifth stage-7 alternative
is never the first legal alternative (counts identical to
baseline), so stage-7 illegal 213,907 is not a blocked
rank-a slide. Exact counts for the `DdKc|DdKd` fourth-stage
row are pinned in `tests/cooperative.rs`, replacing the
three-stage pin. This is a solver-side candidate guide, not
an exact procedure.

## Cooperative enumeration, fifth stage DdKc (2026-12-31)

Probed a fifth finishing stage repeating `DdKc|DdKd`
after `TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, `DdKc|DdKd`,
`DdKc|DdKd` (mate 6,758,408, undefined 1,140,826,992 at
target 1), against every uwate reply; capture-unavailable
is 16 and stalemate 0:

| Variant | Mate paths | Undefined | Illegal stage 11 | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline (four stages) | 6,758,408 | 1,140,826,992 | - | 1,516,189,526 | 1,555,285 |
| fifth stage `DdKc\|DdKd` | 22,247,107 | 4,570,119,252 | 2,119,001,690 | 7,079,972,175 | 2,967,615 |

The third rank-c repetition converts again, and more
than the second: five finishing stages mate 22,247,107
paths (plies 14: 241,002; 16: 1,772,489; 18: 367,260;
20: 4,340,865; 22: 15,381,295; 24: 144,196; first move
led by 6c6d: 2,491,009), 15,488,699 over four stages.
Each repetition roughly triples mate paths while
undefined mass quadruples, so a sixth repetition is the
next probe; its enumeration will expand well over
2,967,615 states, so it needs the slot reserved for it
alone. Exact counts for the fifth-stage row are pinned
in `tests/cooperative.rs`, replacing the four-stage pin.
This is a solver-side candidate guide, not an exact
procedure.

## Cooperative enumeration, sixth stage DdKc (2026-12-31)

Probed a sixth finishing stage repeating `DdKc|DdKd`
after `TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, then
`DdKc|DdKd` three times (mate 22,247,107, undefined
4,570,119,252 at target 1), against every uwate reply;
capture-unavailable is 16 and stalemate 0. The probe
ran on the optimised enumeration (packed first move,
FxHash frontier, no USI allocation in guide matching;
the fifth-stage pin reproduced exactly in 71 s first):

| Variant | Mate paths | Undefined | Illegal stage 12 | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline (five stages) | 22,247,107 | 4,570,119,252 | - | 7,079,972,175 | 2,967,615 |
| sixth stage `DdKc\|DdKd` | 73,501,941 | 17,332,988,034 | 11,785,578,886 | 31,679,674,677 | 6,685,965 |

The fourth rank-c repetition converts again, and more
than the third: six finishing stages mate 73,501,941
paths (plies 14: 241,002; 16: 1,772,489; 18: 367,260;
20: 4,340,865; 22: 15,381,295; 24: 50,898,822; 26:
500,208; first move led by 8c8d: 7,990,275),
51,254,834 over five stages. Each repetition roughly
triples mate paths while undefined mass roughly
quadruples, so a seventh repetition is the next probe;
its enumeration expands well over 6,685,965 states
(sixth took 175 s), so it needs the slot reserved for
it alone and further speed work first. Exact counts
for the sixth-stage row are pinned in
`tests/cooperative.rs`, replacing the five-stage pin.
This is a solver-side candidate guide, not an exact
procedure.

## Cooperative enumeration speed, sixth pin rerun (2026-12-31)

Early-exit legality in the enumeration hot path: the guide
move is found among pseudo-legal moves and only the match
is checked for full legality, mate/stalemate after a guide
move is `has_any_legal_move` (king escape first, then any
legal non-king move) instead of generating every legal
move, and frontier maps reserve capacity before merging.
The sixth-stage pin reproduced exactly (mate 73,501,941;
undefined 17,332,988,034; illegal stage 12 11,785,578,886;
total 31,679,674,677; 6,685,965 states) in 124.66 s,
against 175 s for the same enumeration before. A seventh
`DdKc|DdKd` repetition extrapolates to roughly 15M states
and about 280 s at this rate, so it fits a slot started
immediately with no control variant. This is a solver-side
candidate guide, not an exact procedure.

## Cooperative enumeration, seventh stage DdKc (2026-12-31)

Probed a seventh finishing stage repeating `DdKc|DdKd`
after `TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, then
`DdKc|DdKd` four times (mate 73,501,941, undefined
17,332,988,034 at target 1), against every uwate reply;
capture-unavailable is 16 and stalemate 0. The probe
enumeration took 270.86 s over 14,624,095 states:

| Variant | Mate paths | Undefined | Illegal stage 13 | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline (six stages) | 73,501,941 | 17,332,988,034 | - | 31,679,674,677 | 6,685,965 |
| seventh stage `DdKc\|DdKd` | 207,258,071 | 62,975,271,365 | 61,910,276,923 | 139,365,991,061 | 14,624,095 |

The fifth rank-c repetition converts again, and more
than the fourth: seven finishing stages mate 207,258,071
paths (plies 14: 241,002; 16: 1,772,489; 18: 367,260;
20: 4,340,865; 22: 15,381,295; 24: 50,898,822; 26:
133,134,610; 28: 1,121,728; first move led by 8c8d:
23,653,349), 133,756,130 over six stages. Mate paths
roughly triple per repetition while states roughly
double, so an eighth repetition extrapolates to roughly
32M states and about 600 s, beyond one slot at the
current rate; speed work or a checkpointed enumeration
that can span slots is the next lever, not another
repetition started blind. Exact counts for the
seventh-stage row are pinned in `tests/cooperative.rs`,
replacing the six-stage pin. This is a solver-side
candidate guide, not an exact procedure.

## Cooperative enumeration speed, allocation-free guide (2026-12-31)

Removed per-reply allocation from the enumeration hot path:
finishing-template substitution is byte-by-byte into a stack
buffer (was a `Vec<String>` of alternatives, five `replace`
allocations each), stages 5/6 build their USI on the stack
(was `format!`), pseudo moves for guide matching reuse a
per-chunk buffer, and uwate replies use `legal_moves_into`
with reusable buffers (was two fresh vectors per state).
Exact pins reproduced in release: target 3 `TcKb,KbKc`, mate 732,480, in 1.70 s; target 1
fallback finish, mate 2,061,170, in 1.98 s. The seventh-stage
pin (270.86 s before) was not rerun in this slot, so the
speedup factor on the large frontier is unmeasured; rerun it
first next slot, and only then judge whether an eighth
`DdKc|DdKd` repetition fits one slot or still needs a
checkpointed enumeration spanning slots. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, seventh pin rerun fails (2026-12-31)

Reran the seventh-stage pin in release after the
allocation-free guide change: it does not reproduce.
Mate is 190,062,329 against the pinned 207,258,071,
undefined 51,820,838,370 against 62,975,271,365,
illegal 59,178,289,285 against 76,183,461,609, total
111,189,190,000 against 139,365,991,061, states
13,307,424 against 14,624,095, in 158.10 s. The
divergence is not confined to the seventh stage: mate
at ply 16 is 1,852,814 against 1,772,489, illegal
stage 7 is 213,047 against 213,907, stage 8 is
7,492,065 against 3,764,096, and illegal stages 2, 5
and 6 appear (1; 59,798; 2,816,028) where the pin has
none. The target-1 fallback pin still reproduces
exactly (mate 2,061,170, 2.42 s), so the regression is
specific to this template family or to large frontiers.
The pin is left unchanged: expected values are never
rewritten from implementation output. Next slot bisects
the allocation-free change against the previous commit
with a smaller stage count of the same family (for
example the four-stage count 6,758,408) before any
eighth repetition is attempted. This is a solver-side
candidate guide, not an exact procedure.

## Cooperative enumeration, seventh pin divergence root cause (2026-12-31)

The allocation-free change is not a regression; it fixed
a substitution bug and thereby changed the guide. The old
code substituted template placeholders with sequential
`replace` calls in the order `T`, `K`, `D`, `r`, `d`. When
the uwate king stands on rank d, `TcTr` first became
`1c1d` and the final `d` replacement then rewrote that
result as the dragon's rank, giving `1c1c` (dragon just
promoted on rank c): illegal, so the guide fell through
to `TcTa`. The byte-by-byte substitution is simultaneous,
so `r` now means the king's rank as documented, including
rank d. A unit test pins exactly this case (king on 5d,
dragon on 1c, `TcTr` plays 1c1d).

Correction to the previous entry: illegal stages 2, 5 and
6 did not appear from nowhere. Their counts 1, 59,798 and
2,816,028 sum to 2,875,827, exactly the pinned illegal
total 76,183,461,609 minus the pinned stages 7-13 sum
76,180,585,782; those early stages were in the pin total
but never asserted individually.

A four-stage probe under the corrected substitution
(`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, then `DdKc|DdKd`
twice, target 1) mates 5,963,554 against the old-semantics
6,758,408, undefined 931,394,549 against 1,140,826,992,
illegal 309,534,833, total 1,246,892,952, in
10.83 s over 1,452,468 states, so the divergence is
already present at the first finishing stage, as the
rank-d mechanism predicts. All historical counts for
templates containing `r` were measured under the buggy
substitution and are not comparable with corrected counts.
The seventh-stage pin still encodes the old semantics and
is left unchanged in this slot; next slot reruns the
seventh stage in full (158.10 s last time, mate
190,062,329) capturing the complete distribution and
re-pins it under the corrected, documented semantics,
rather than copying totals alone. This is a solver-side
candidate guide, not an exact procedure.

## Cooperative enumeration, seventh stage re-pinned corrected (2026-12-31)

Reran the seventh-stage enumeration in full under the
corrected simultaneous substitution, capturing the complete
distribution (147.84 s test time, 13,307,424 states). Totals
reproduce the previous rerun exactly: mate 190,062,329,
undefined 51,820,838,370, illegal 59,178,289,285,
capture-unavailable 16, stalemate 0, total 111,189,190,000.
Mate by ply: 14: 241,002; 16: 1,852,814; 18: 267,566;
20: 3,569,980; 22: 14,008,463; 24: 46,663,724;
26: 122,376,628; 28: 1,082,152 (sums to the mate total).
First move led by 8c8d: 22,030,415. Illegal by stage:
2: 1; 5: 59,798; 6: 2,816,028; 7: 213,047; 8: 7,492,065;
9: 226,650,708; 10: 72,303,186; 11: 1,399,184,920;
12: 9,269,844,647; 13: 48,199,724,885 (sums to the illegal
total). `tests/cooperative.rs` now pins these corrected-
semantics counts, replacing the old sequential-replace pin
(mate 207,258,071), which is not comparable. An eighth
`DdKc|DdKd` repetition extrapolates to roughly double the
states (~27M) and about 300 s, so it fits a slot started
immediately; whether it still converts at the same rate
under corrected semantics is the next probe. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, eighth stage OOM and wave merge (2026-12-31)

Probed an eighth finishing stage repeating `DdKc|DdKd`
after the seven-stage corrected-semantics finish (mate
190,062,329, undefined 51,820,838,370 at target 1),
against every uwate reply. The enumeration was OOM-killed
(signal 9, 6 GiB shared-memory limit) after about 140 s,
before printing any counts, so no eighth-stage numbers
exist yet; the seventh-stage pin is unchanged. The peak
was structural, not the frontier alone: every chunk map
was held simultaneously with the merged next frontier and
the drained states vector, roughly three copies of a
~10M-state frontier. Expansion now runs in waves of one
chunk per thread (16 chunks per thread per stage), merging
and dropping each wave's chunk maps before expanding the
next, bounding duplicate chunk maps to about 1/16 of the
frontier; counts merge exactly as before. Verified only on
the small exact pins in this slot (see commit message);
the eighth-stage probe itself is the next slot, started
immediately. This is a solver-side candidate guide, not an
exact procedure.

## Cooperative enumeration, eighth stage DdKc (2026-12-31)

Probed an eighth finishing stage repeating `DdKc|DdKd`
after the seven-stage corrected-semantics finish (mate
190,062,329, undefined 51,820,838,370 at target 1),
against every uwate reply; capture-unavailable is 16 and
stalemate 0. The previous attempt OOM-killed; this run
added, on top of the wave merge, reserving the next
frontier up front (no doubling peak), shrinking the
drained states vector at half capacity, and reserving
chunk maps at chunk size instead of twice it. Peak RSS
observed about 3.8 GiB. The enumeration took 304.37 s
over 27,014,210 states:

| Variant | Mate paths | Undefined | Illegal stage 14 | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline (seven stages) | 190,062,329 | 51,820,838,370 | - | 111,189,190,000 | 13,307,424 |
| eighth stage `DdKc\|DdKd` | 540,247,025 | 186,655,523,943 | 194,477,391,289 | 440,851,451,558 | 27,014,210 |

The sixth rank-c repetition converts again, and more
than the fifth: eight finishing stages mate 540,247,025
paths (plies 14: 241,002; 16: 1,852,814; 18: 267,566;
20: 3,569,980; 22: 14,008,463; 24: 46,663,724; 26:
122,376,628; 28: 348,199,400; 30: 3,067,448; first move
led by 8c8d: 63,770,549), 350,184,696 over seven stages.
Illegal by stage sums to 253,655,680,574 with stage 14
at 194,477,391,289; earlier stages are unchanged from
the seventh-stage pin, as they must be. Mate paths
roughly triple per repetition while states roughly
double, so a ninth repetition extrapolates to roughly
54M states and about 610 s, beyond one slot and likely
beyond memory at the current state size; a packed state
representation or a checkpointed enumeration spanning
slots is the next lever, not another repetition started
blind. Exact counts for the eighth-stage row are pinned
in `tests/cooperative.rs`, replacing the seven-stage
pin; the pin rerun and full `cargo test` were not run
in this slot. This is a solver-side candidate guide,
not an exact procedure.

## Cooperative enumeration packed frontier key (2026-12-31)

Packed the frontier DP key from 112 bytes to 72
(`src/cooperative/packed.rs`): board cells are under 64,
so 6 bits per square is 486 bits in eight words, whose
26 spare bits hold stage, reached-rank-6, turn and the
19-bit first move; hands take one word at 21 bits per
owner (pawn 5, lance/knight/silver/gold 3, bishop/rook
2). A unit test pins the 72-byte size and exact
round-trip including maximal hand counts and the
no-first-move sentinel. Exact pins reproduced in
release: target-1 fallback finish mate 2,061,170 in
2.42 s, target-3 `TcKb,KbKc` second step in 2.17 s.
The eighth-stage pin rerun (304.37 s probe, peak RSS
about 3.8 GiB unpacked) was not run in this slot, so
the packed peak and any speed change on the large
frontier are unmeasured; rerun it first next slot
before judging whether a ninth `DdKc|DdKd` repetition
fits memory, and note it still extrapolates beyond one
slot in time, so a checkpointed enumeration spanning
slots remains the other lever. This is a solver-side
candidate guide, not an exact procedure.

## Cooperative enumeration, eighth pin rerun packed (2026-12-31)

Reran the eighth-stage pin in release after packing the
frontier key from 112 bytes to 72: exact reproduction in
298.53 s (304.37 s unpacked probe) over 27,014,210
states, mate 540,247,025, undefined 186,655,523,943,
illegal 253,655,680,574, capture-unavailable 16,
stalemate 0, total 440,851,451,558, with the same
mate-by-ply, mate-by-first (led by 8c8d: 63,770,549)
and illegal-by-stage distributions. The packed key is
therefore count-neutral on the large frontier, not only
on the small pins. Peak RSS was not measured in this
slot (the process-group sampler returned 0), so the
memory saving against the unpacked ~3.8 GiB peak stays
unmeasured; do not claim it. A ninth `DdKc|DdKd`
repetition still extrapolates to roughly double the
states and about 600 s, beyond one slot in time
regardless of memory, so a checkpointed enumeration
spanning slots (save frontier plus accumulators per
stage, resume in the next slot) is the next lever
before a ninth repetition is attempted. Full
`cargo test` was not run in this slot. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration checkpointed across slots (2026-12-31)

Implemented the stage-boundary checkpoint the eighth-pin
rerun called for, instead of starting a ninth `DdKc|DdKd`
repetition blind: `enumerate_sideways_guide_finish_checkpointed`
(`src/cooperative/checkpoint.rs`) saves the packed frontier
(72-byte key plus `u128` path count per state) and all
accumulators after every stage, atomically by temp-file
rename, and resumes an existing checkpoint only when the
stored target file and finishing templates match the
requested guide exactly; a mismatch is an error, never a
silent restart or a mixed frontier. `max_stages` bounds
stages expanded per call, so a time-budgeted caller stops
at a stage boundary with the checkpoint already saved.
The gated binary `src/bin/cooperative.rs`
(`CHECKPOINT=<path> cooperative <target> <max-stages|->
<template,...>`) is the entry point; the architecture test
pins it to the checkpoint gate. Verified: a new test stops
target 6 after three stages (`next_ply=6`, frontier
non-empty), resumes in a fresh call, and reproduces the
plain enumeration exactly (mate 14, total 8,760,659), and
refuses a different guide; the binary smoke run did the
same across two processes (complete, mate 14, 0.72 s
resume). Clippy and the architecture gate are green; the
target-1 fallback pin reproduces exactly. Full
`cargo test` was not run in this slot. Next slot runs the
ninth repetition checkpointed in two calls (15 stages,
then resume for the last stage) with the eighth-stage
templates plus one more `DdKc|DdKd`, target 1; per-stage
save cost on the large frontier is unmeasured, so watch
the first call's elapsed time against the 298.53 s
eighth-stage baseline. This is a solver-side candidate
guide, not an exact procedure.

## Cooperative enumeration, ninth repetition checkpointed part 1 (2026-12-31)

Started the ninth finishing stage (eighth-stage templates
plus one more `DdKc|DdKd`, target 1) checkpointed, capped
at 15 stages and 370 s so the slot could still record and
finish. The cap fired (exit 124) during the stage after
ply 28; the saved checkpoint
(`~/workspace/komaochi-checkpoints/coop-target1-ninth.ckpt`,
1.8 GiB, outside the repo) holds ply 28, frontier
21,961,931 states, states expanded 24,784,708, mate so
far 537,179,577 (plies 14-28, led by 8c8d: 62,592,719),
illegal so far 249,670,269,002, capture-unavailable 16,
stalemate 0, undefined not yet counted (it is tallied
only when the guide ends). Per-stage checkpoint saves
are not free: 14 stages plus saves exceeded 370 s where
the whole eighth enumeration without saves took
298.53 s, so cumulative frontier writes (88 bytes per
state, frontier growing to ~22M) dominate the difference.
Two stages remain (ply 28 to 30, 30 to 32). Before
resuming, note `load` reads the whole 1.8 GiB checkpoint
into memory beside the frontier map; a streaming load
is the safer first step next slot, then resume one
stage at a time from the same checkpoint path with the
same nine templates. No ninth-stage counts exist yet;
nothing is pinned. This is a solver-side candidate
guide, not an exact procedure.

## Cooperative enumeration, ninth repetition part 2 (2026-12-31)

Made checkpoint load streaming before resuming: the
reader (`src/cooperative/checkpoint/reader.rs`) reads
fixed-size fields through a 1 MiB `BufReader`, so load
memory is the frontier map plus the buffer instead of
the whole 1.8 GiB file beside the map; save uses a
1 MiB `BufWriter` for the same reason. Trailing and
truncated checkpoints are still refused, pinned in the
resume test. Resumed the ninth finishing stage from
the ply-28 checkpoint for one stage (278.83 s including
streaming load of 21,961,931 states and the save):
next ply 30, frontier collapsed to 4,263,805 states,
checkpoint now 358 MiB at the same path
(`~/workspace/komaochi-checkpoints/coop-target1-ninth.ckpt`),
mate so far 1,470,696,228 (ply 30 alone 933,516,651;
led by first move 8c8d: 173,806,387), illegal so far
1,039,918,207,602, capture-unavailable 16, stalemate 0,
states expanded 46,746,639. One stage remains (ply 30
to 32); with a 4.3M frontier it should finish in one
call next slot, giving the exact ninth-stage counts to
pin. No ninth-stage counts are pinned yet. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, ninth repetition complete (2026-12-31)

Resumed the ninth finishing stage from the ply-30
checkpoint (4,263,805 frontier states) for the final
stage: complete in 50.19 s including streaming load,
next ply 32, frontier empty, checkpoint now 1.6 KiB at
the same path
(`~/workspace/komaochi-checkpoints/coop-target1-ninth.ckpt`),
states expanded 51,010,444 in total. Exact ninth-stage
counts, pinned in `tests/cooperative.rs` replacing the
eighth-stage pin (pin rerun and full `cargo test` not
run in this slot; the enumeration itself is the source
and every distribution below sums to its total):

| Variant | Mate paths | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| eighth stage | 540,247,025 | 186,655,523,943 | 253,655,680,574 | 440,851,451,558 | 27,014,210 |
| ninth stage | 1,479,228,096 | 641,938,244,617 | 1,059,114,851,334 | 1,702,532,324,063 | 51,010,444 |

Mate by ply: 14: 241,002; 16: 1,852,814; 18: 267,566;
20: 3,569,980; 22: 14,008,463; 24: 46,663,724;
26: 122,376,628; 28: 348,199,400; 30: 933,516,651;
32: 8,531,868 (sums to the mate total). First move led
by 8c8d: 177,114,073. Illegal by stage adds stage 15:
805,459,170,760 to the eighth-stage distribution
(sums to the illegal total); capture-unavailable 16,
stalemate 0. The seventh rank-c repetition converts
938,981,071 more mate paths, almost all at ply 30, but
undefined mass still grows faster in absolute terms
(+455,282,720,674): repeating `DdKc|DdKd` widens the
tree faster than it closes it. Nine templates is also
the structural cap (`finish.len() <= 9`, 32 plies), so
there is no tenth repetition in this scheme; the next
lever is a different guide shape for the undefined mass
or another target file, not more repetitions. This is
a solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, ninth stage at target 3 part 1 (2026-12-31)

Applied the target-1 nine-template finish unchanged
(`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, then seven
`DdKc|DdKd`) to target file 3, checkpointed, capped at
240 s so the slot could still record and finish. The cap
fired (exit 124) during the stage after ply 26; the saved
checkpoint
(`~/workspace/komaochi-checkpoints/coop-target3-ninth.ckpt`,
873,766,972 bytes, outside the repo) holds ply 26,
frontier 9,929,153 states, states expanded 9,338,479,
mate so far 88,244,607 (plies 14: 768,116; 16: 266,556;
18: 43,091; 20: 906,424; 22: 4,988,588; 24: 17,679,050;
26: 63,592,782; led by first move 8c8d: 15,443,158),
illegal so far 35,757,559,506 (stage 13 alone
28,833,929,552), capture-unavailable 16, stalemate 0,
undefined not yet counted (it is tallied only when the
guide ends). Three stages remain (ply 26 to 28, 28 to 30,
30 to 32); resume from the same checkpoint path with the
same nine templates, one stage at a time if needed. No
target-3 ninth-stage counts exist yet; nothing is pinned,
and full `cargo test` was not run in this slot. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, ninth stage at target 3 part 2 (2026-12-31)

Resumed the target-3 nine-template finish from the ply-26
checkpoint for one stage: complete in 144.19 s including
streaming load, next ply 28, frontier 17,680,123 states,
checkpoint now 1.5 GiB at the same path
(`~/workspace/komaochi-checkpoints/coop-target3-ninth.ckpt`),
states expanded 19,267,632, mate so far 262,997,348
(ply 28 alone 174,752,741; led by first move 8c8d:
44,206,502, then 7c7d: 43,531,493), illegal so far
156,545,678,860 (stage 14 alone 119,383,025,726),
capture-unavailable 16, stalemate 0, undefined not yet
counted (tallied only when the guide ends). A second
one-stage resume (ply 28 to 30) was capped at 170 s and
the cap fired (exit 124) before the stage boundary, so
the ply-28 checkpoint is unchanged and no ply-30 counts
exist. Two stages remain (ply 28 to 30, 30 to 32); the
next slot should give the ply-28-to-30 stage a full
budget instead of splitting it. Nothing is pinned, and
full `cargo test` was not run in this slot. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, ninth stage at target 3 complete (2026-12-31)

Resumed the target-3 nine-template finish from the ply-28
checkpoint (17,680,123 frontier states) for the last two
stages in one call: complete in 283.20 s including
streaming load, next ply 32, frontier empty, checkpoint
now 1.6 KiB at the same path
(`~/workspace/komaochi-checkpoints/coop-target3-ninth.ckpt`),
states expanded 42,964,183 in total. Exact target-3
ninth-stage counts (every distribution sums to its total;
total includes capture-unavailable 16):

| Target | Mate paths | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,479,228,096 | 641,938,244,617 | 1,059,114,851,334 | 1,702,532,324,063 | 51,010,444 |
| 3 | 892,834,975 | 372,515,258,140 | 680,766,216,434 | 1,054,174,309,565 | 42,964,183 |

Mate by ply: 14: 768,116; 16: 266,556; 18: 43,091;
20: 906,424; 22: 4,988,588; 24: 17,679,050;
26: 63,592,782; 28: 174,752,741; 30: 615,290,547;
32: 14,547,080 (sums to the mate total). First move led
by 7c7d: 140,953,134, then 8c8d: 136,231,034. Illegal
by stage adds stage 15: 518,837,326,326 (stage 14:
124,766,236,974; sums to the illegal total);
capture-unavailable 16, stalemate 0. Target 3 mates
fewer paths than target 1 (892,834,975 vs 1,479,228,096)
on a smaller tree, so the mate share is similar
(0.085% vs 0.087%) and the undefined share is lower
(35.3% vs 37.7%): moving the target file does not close
the undefined mass. Nine templates is the structural cap
(32 plies), so the next lever is a different guide shape
for the undefined mass, not another target file or more
repetitions. Not pinned as a test: a second nine-stage
pin would double the heavy cooperative suite for a
variant already recorded here; full `cargo test` was not
run in this slot. This is a solver-side candidate guide,
not an exact procedure.

## Cooperative enumeration, stage-10 guide shapes (2026-12-31)

Probed different guide shapes at the fourth finishing
stage (stage 10) instead of repeating `DdKc|DdKd`, at
target 1 after `TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`,
`DdKc|DdKd`, against every uwate reply, checkpointed
through the gated binary (about 10 s per variant,
1,452,468 states in every row; capture-unavailable 16
and stalemate 0 in every row, and every row sums to
the same total 1,246,892,952):

| Stage 10 | Mate paths | Undefined | Illegal stage 10 |
| --- | ---: | ---: | ---: |
| `DdKc\|DdKd` (baseline) | 5,963,554 | 931,394,549 | 72,303,186 |
| `DdKa\|DdKd` | 3,149,379 | 523,880,550 | 482,631,360 |
| `DdKb\|DdKc\|DdKd` | 2,467,217 | 940,074,107 | 67,119,965 |
| `P*Kb\|DdKc\|DdKd` | 5,904,318 | 932,893,094 | 70,863,877 |
| `DdKc\|P*Kb\|DdKd` | 5,963,554 | 932,833,858 | 70,863,877 |
| `DdKc\|DdKa\|DdKd` | 5,963,554 | 936,320,380 | 67,377,355 |

No shape beats the rank-c repetition. Rank a or rank b
ahead of rank c collapses mate (the dragon must land on
rank c first, as at stage 8), a pawn drop ahead of the
dragon steals 59,236 mate paths while rescuing
1,439,309 illegal paths into undefined, and rescue
alternatives after `DdKc` (pawn drop, rank a) mate in
zero additional paths: they only move illegal mass
into undefined, which then branches wider at the next
stage. The undefined mass is therefore not closable by
reordering or rescuing at a late stage; the next lever
stays earlier in the guide (the stage-7/8 choice or the
sideways target chosen by king file), not a late-stage
shape. Full `cargo test` was not run in this slot (no
code changed). This is a solver-side candidate guide,
not an exact procedure.

## Cooperative enumeration, early-stage shapes and `P*Kc` (2026-12-31)

Probed stage-7/8 guide shapes at target 1 with four
finishing templates (stages 7-10), checkpointed through
the gated binary, about 9-13 s per variant;
capture-unavailable 16 and stalemate 0 in every row.
Baseline stages are `TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`,
`DdKc|DdKd`, `DdKc|DdKd`:

| Variant | Mate paths | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline | 5,963,554 | 931,394,549 | 309,534,833 | 1,246,892,952 | 1,452,468 |
| stage 7 rank c first | 5,727,274 | 931,466,863 | 311,076,877 | 1,248,271,030 | 1,460,908 |
| stage 7 `P*Kb` first | 5,930,782 | 867,519,730 | 309,013,175 | 1,182,463,703 | 1,387,441 |
| stage 8 skip rank b (`DdKc\|DdKd`) | 4,155,954 | 980,139,617 | 295,344,793 | 1,279,640,380 | 1,496,851 |
| stage 8 `P*Kb` first | 6,106,708 | 1,042,015,395 | 868,715,794 | 1,916,837,913 | 1,642,500 |
| stage 8 `P*Kc` first | 21,691,373 | 949,283,448 | 351,675,554 | 1,322,650,391 | 1,536,587 |
| stage 7 `P*Kc` first | 5,957,748 | 928,464,392 | 313,480,261 | 1,247,902,417 | 1,438,412 |
| stage 9 `P*Kc` first | 5,963,554 | 968,094,293 | 419,361,179 | 1,393,419,042 | 1,478,616 |
| stage 8 `DdKb\|P*Kc\|DdKd` | 6,052,017 | 949,283,448 | 350,143,859 | 1,305,479,340 | 1,516,988 |
| stage 8+9 `P*Kc` first | 21,691,693 | 985,924,121 | 358,899,792 | 1,366,515,622 | 1,550,292 |

Rank-a rescues at stage 7 and a rank-c rescue at stage 8
mate in zero additional paths (5,963,554, as baseline);
stage-8 `P*Ka` first is likewise identical to baseline,
so it is never the played move. The one real lever is
`P*Kc` as the first alternative at stage 8 exactly:
mate paths rise 3.64x to 21,691,373 (1.640% of paths,
against 0.478% baseline) on a similar-sized tree, with
mate by ply 14: 241,002; 16: 1,850,848; 18: 15,440,064;
20: 4,126,963; 22: 32,496 (sums to the mate total), so
the gain lands mainly at ply 18, the `DdKc` stage after
the drop. The same drop one stage earlier or later, or
behind `DdKb`, gains almost nothing, and repeating it
at stage 9 adds only 320 mate paths; `P*Kb` first at
stage 8 raises absolute mate only by widening the tree
(1.92B total paths, mate share down to 0.319%). Next
slot extends the stage-8 `P*Kc` guide past four
templates (more `DdKc|DdKd` repetitions, checkpointed)
to see whether the 3.64x mate gain survives to the
nine-template cap. Full `cargo test` was not run in
this slot (docs only, no code changed). This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, stage-8 `P*Kc` extended (2026-12-31)

Extended the stage-8 `P*Kc|DdKb|DdKd` guide at target 1
past four finishing templates toward the nine-template
cap (`TcKb|TcKc|TcTr|TcTa`, `P*Kc|DdKb|DdKd`, then
seven `DdKc|DdKd`), checkpointed through the gated
binary. The four-template prefix first reproduced the
previous slot exactly (mate 21,691,373, undefined
949,283,448, illegal 351,675,554, 1,536,587 states,
11.60 s), pinning the guide spelling. The nine-template
run then advanced in stage-boundary checkpoint steps:
12 stages in 80.49 s to ply 24 (frontier 7,925,875
states), then one resumed stage in 106.45 s to ply 26
(frontier 15,234,308 states, checkpoint
`~/workspace/komaochi-checkpoints/coop-target1-s8pawnc-ninth.ckpt`).
Undefined is 0 so far because it is tallied only when
the guide ends; capture-unavailable 16, stalemate 0.

| Through ply | Mate paths | Illegal paths | States expanded |
| --- | ---: | ---: | ---: |
| 24 | 83,330,025 | 11,436,155,151 | 6,335,569 |
| 26 | 207,894,322 | 59,717,242,247 | 14,261,444 |

Mate by ply through 26: 14: 241,002; 16: 1,850,848;
18: 15,440,064; 20: 4,126,963; 22: 14,013,233;
24: 47,657,915; 26: 124,564,297 (sums to the mate
total). Against the baseline nine-template guide's
mate by ply, the `P*Kc` lead shrinks as repetitions
accumulate: 3.64x at four templates, 1.251x through
ply 24 (83,330,025 vs 66,603,583), 1.100x through
ply 26 (207,894,322 vs 188,980,211). The drop mainly
front-loads mates the baseline converts two to eight
plies later; whether any lead survives to ply 32 is
still open. Next slot resumes the checkpoint for
ply 26 to 28 (frontier 15,234,308 states; the ply-24
to 26 stage took 106.45 s including checkpoint load,
so cap the stage and keep the checkpoint). Full
`cargo test` was not run in this slot (docs only, no
code changed). This is a solver-side candidate guide,
not an exact procedure.

## Cooperative enumeration, stage-8 `P*Kc` through ply 28 (2026-12-31)

Resumed the stage-8 `P*Kc|DdKb|DdKd` nine-template guide
at target 1 from the ply-26 checkpoint for one stage:
complete in 209.46 s including checkpoint load, next ply
28, frontier 26,641,801 states, checkpoint now 2.2 GiB at
`~/workspace/komaochi-checkpoints/coop-target1-s8pawnc-ninth.ckpt`.
Mate paths through ply 28: 563,599,304 (ply 28 alone
355,704,982; led by first move 8c8d: 65,561,683, then
7c7d: 58,121,358), illegal so far 258,094,764,913 (stage
14 alone 197,304,821,614), capture-unavailable 16,
stalemate 0, undefined 0 so far (tallied only when the
guide ends), states expanded 29,495,752 in total. The
mate-by-ply distribution sums to the mate total. Against
the baseline nine-template guide through ply 28
(537,179,611 = 188,980,211 through ply 26 plus
348,199,400 at ply 28), the `P*Kc` lead keeps shrinking:
3.64x at four templates, 1.100x through ply 26, 1.049x
through ply 28. Two stages remain (ply 28 to 30, 30 to
32); the frontier is now 26,641,801 states and the last
stage took 209.46 s, so the next slot should give the
ply-28-to-30 stage a full budget and keep the checkpoint
if capped. Whether any lead survives to ply 32 is still
open. Full `cargo test` was not run in this slot (docs
only, no code changed). This is a solver-side candidate
guide, not an exact procedure.

## Cooperative enumeration, stage-8 `P*Kc` complete (2026-12-31)

Resumed the stage-8 `P*Kc|DdKb|DdKd` nine-template guide
at target 1 from the ply-28 checkpoint for the last two
stages: ply 28 to 30 in 326.22 s (frontier 4,859,157
states, checkpoint 408 MiB), then ply 30 to 32 in
54.39 s, complete, frontier empty, checkpoint now
1.6 KiB at the same path
(`~/workspace/komaochi-checkpoints/coop-target1-s8pawnc-ninth.ckpt`),
states expanded 60,996,710 in total. Exact counts
(every distribution sums to its total; total includes
capture-unavailable 16):

| Guide | Mate paths | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline nine | 1,479,228,096 | 641,938,244,617 | 1,059,114,851,334 | 1,702,532,324,063 | 51,010,444 |
| stage-8 `P*Kc` nine | 1,522,580,102 | 666,183,970,372 | 1,081,411,610,687 | 1,749,118,161,177 | 60,996,710 |

Mate by ply: 14: 241,002; 16: 1,850,848; 18: 15,440,064;
20: 4,126,963; 22: 14,013,233; 24: 47,657,915;
26: 124,564,297; 28: 355,704,982; 30: 950,245,426;
32: 8,735,372 (sums to the mate total). First move led
by 8c8d: 178,983,198, then 7c7d: 163,879,061. Illegal
by stage ends at stage 15: 819,242,474,982 (sums to the
illegal total); stalemate 0. The `P*Kc` lead survives
to ply 32 but only as 1.029x mate paths
(+43,352,006) on a 1.027x larger tree, with undefined
also up 1.038x (+24,245,725,755): the drop mostly
front-loads mates and widens every mass, it does not
close the undefined mass. The early 3.64x four-template
gain was therefore a timing effect, not a better guide
shape at the cap. Next lever is not this drop; it stays
a different early guide shape or king-file-conditional
sideways target. Not pinned as a test (a second
nine-stage pin would double the heavy cooperative
suite for a variant recorded here); full `cargo test`
was not run in this slot (docs only, no code changed).
This is a solver-side candidate guide, not an exact
procedure.

## Cooperative enumeration, rank-a and pawn-drop ranks (2026-12-31)

Probed untried early shapes at target 1 with four
finishing templates (stages 7-10), checkpointed through
the gated binary, about 10-12 s per variant;
capture-unavailable 16 and stalemate 0 in every row, and
each total below is mate + undefined + illegal + 16.
Baseline stages are `TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`,
`DdKc|DdKd`, `DdKc|DdKd`:

| Variant | Mate paths | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline | 5,963,554 | 931,394,549 | 309,534,833 | 1,246,892,952 | 1,452,468 |
| stage 8 `P*Kd` first | 5,949,769 | 943,860,473 | 331,032,708 | 1,280,842,966 | 1,473,424 |
| stage 8 `P*Ke` first | 5,978,041 | 953,439,978 | 320,995,385 | 1,280,413,420 | 1,677,658 |
| stage 8 `P*Kf` first | 6,037,675 | 1,087,289,129 | 369,967,571 | 1,463,294,391 | 1,840,832 |
| stage 7 `P*Kd` first | 5,957,748 | 928,464,392 | 313,480,261 | 1,247,902,417 | 1,438,412 |
| stage 7 `TcKa` first | 5,963,554 | 931,394,549 | 309,534,833 | 1,246,892,952 | 1,452,468 |
| stage 8 `DdKa` first | 5,966,942 | 935,874,203 | 309,669,923 | 1,251,511,084 | 1,461,503 |
| stage 8 `DdKc\|DdKb\|DdKd` | 4,157,650 | 978,633,785 | 296,307,721 | 1,279,099,172 | 1,497,804 |
| stage 9 `DdKa` first | 6,628,534 | 1,281,336,385 | 270,884,179 | 1,558,849,114 | 1,440,376 |
| stage 8+9 `DdKa` first | 6,624,054 | 1,271,045,053 | 273,121,031 | 1,550,790,154 | 1,452,131 |

No variant closes the undefined mass. Stage-7 `TcKa`
is never the played move (every count identical to
baseline) and stage-7 `P*Kd` reproduces the earlier
stage-7 `P*Kc` row exactly, so the drop rank there does
not matter. Rank c before rank b at stage 8 collapses
mate even with a rank-b fallback (-1,805,904), confirming
rank b must precede rank c at that stage. The largest
absolute mate gain is rank a first at stage 9 exactly
(+664,980, 1.111x), but on a 1.250x larger tree with
undefined up 1.376x, so mate share falls from 0.478%
to 0.425%: like the stage-8 `P*Kc` drop, it widens
every mass rather than converting undefined paths, and
adding it at stage 8 as well gains nothing further.
Pawn drops behind rank c at stage 8 (`P*Ke`, `P*Kf`)
likewise raise absolute mate only by widening. Next
lever stays a king-file-conditional sideways target or
another structural change, not rank order or drop rank
within the current template language. Full `cargo test`
was not run in this slot (docs only, no code changed).
This is a solver-side candidate guide, not an exact
procedure.

## Cooperative enumeration, king-file-conditional sideways target (2026-12-31)

Target codes 0 and 10 now choose the sideways file from
the uwate king's file at stage 5: 0 is the far edge
(file 1 when the king is on files 1-5, else file 9), 10
is the king's own file (file 6 when the king is on file
7, where sideways would be the identity). From stage 6
on, `T` is the shitate rook's actual file, so promotion
and finishing templates follow the chosen file without
storing it in the state; unit tests pin both choices and
the stage-6 follow. Probed both codes with the baseline
four finishing templates (`TcKb|TcKc|TcTr|TcTa`,
`DdKb|DdKd`, `DdKc|DdKd`, `DdKc|DdKd`), checkpointed
through the gated binary; capture-unavailable is 16 and
stalemate 0 in every row, and each total is
mate + undefined + illegal + 16:

| Target | Mate paths | Mate share | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 (fixed baseline) | 5,963,554 | 0.478% | 931,394,549 | 309,534,833 | 1,246,892,952 | 1,452,468 |
| 0 (far edge) | 5,250,565 | 0.451% | 855,841,752 | 301,914,686 | 1,163,007,019 | 2,161,994 |
| 10 (king file) | 973,593 | 1.109% | 38,131,953 | 48,718,759 | 87,824,321 | 845,280 |

Far-edge choice does not beat fixed target 1: mate share
falls and states expanded rise 1.49x, because mirroring
to file 9 splits the frontier without converting
undefined paths (73.6% against 74.7%). King-file choice
is the opposite shape: mate share more than doubles to
1.109% and undefined share falls to 43.4%, but absolute
mate is only 973,593 because most branches die illegal
early (stage 8 alone 15,800,111 of 48,718,759 illegal)
on a tree 14x smaller. Whether king-file's share
advantage survives extension toward the nine-template
cap, where fixed target 1 reaches 1,479,228,096 mate
paths, is the next probe; its frontier is far smaller,
so the extension is cheap. Full `cargo test` was not
run in this slot (only the new unit test, green). This
is a solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, king-file target extended (2026-12-31)

Extended target 10 (king-file sideways choice) from four
finishing templates toward the nine-template cap
(`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, then seven
`DdKc|DdKd`), checkpointed through the gated binary in
stage-boundary steps: 12 stages in 23.00 s to ply 24
(frontier 2,172,575 states), one resumed stage in
26.19 s to ply 26 (frontier 3,965,958), one more in
51.04 s to ply 28 (frontier 6,892,729 states, checkpoint
579 MiB at
`~/workspace/komaochi-checkpoints/coop-cond10-ninth.ckpt`).
The four-template prefix reproduced the previous slot
exactly (mate 973,593, undefined 38,131,953, illegal
48,718,759); note mate by ply mixes stages, because
branches skipping the conditional capture reach each
finishing stage two plies earlier, so ply-22 mate in the
extended guide (506,543) includes stage-11 mates the
four-template guide never plays. Undefined is 0 so far
(tallied only when the guide ends);
capture-unavailable 16, stalemate 0, illegal so far
7,711,093,245, states expanded 8,521,522.

| Through ply | Target 10 mate | Target 1 mate | Ratio |
| --- | ---: | ---: | ---: |
| 24 | 4,433,024 | 66,603,583 | 0.067 |
| 26 | 8,344,844 | 188,980,211 | 0.044 |
| 28 | 26,408,211 | 537,179,611 | 0.049 |

Mate by ply through 28: 14: 399,446; 16: 186,014;
18: 55,841; 20: 315,220; 22: 506,543; 24: 2,969,960;
26: 3,911,820; 28: 18,063,367 (sums to the mate
total). First move led by 8c8d: 4,853,149, then
2c2d: 3,466,464. The four-template mate-share advantage
(1.109% against 0.478%) does not survive extension:
absolute mate is only about a twentieth of fixed
target 1 at every ply, because most king-file branches
die illegal before the repetitions can convert them
(illegal already 7.71B paths against 26.4M mate).
Two stages remain (ply 28 to 30, 30 to 32); the
frontier is 6,892,729 states and the last stage took
51.04 s, so the next slot resumes the checkpoint for
ply 28 to 30 and completes if the frontier shrinks.
Full `cargo test` was not run in this slot (docs only,
no code changed). This is a solver-side candidate
guide, not an exact procedure.

## Cooperative enumeration, king-file target complete (2026-12-31)

Resumed target 10 (king-file sideways choice) from the
ply-28 checkpoint (6,892,729 frontier states) for the
last two stages in one call: complete in 114.60 s
including streaming load, next ply 32, frontier empty,
checkpoint now 1.6 KiB at the same path
(`~/workspace/komaochi-checkpoints/coop-cond10-ninth.ckpt`),
states expanded 18,804,868 in total. Exact counts
(mate-by-ply and illegal-by-stage each sum to their
totals; total includes capture-unavailable 16):

| Guide | Mate paths | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| target 1 nine | 1,479,228,096 | 641,938,244,617 | 1,059,114,851,334 | 1,702,532,324,063 | 51,010,444 |
| target 10 nine | 54,507,353 | 16,868,273,833 | 30,120,875,876 | 47,043,657,078 | 18,804,868 |

Mate by ply: 14: 399,446; 16: 186,014; 18: 55,841;
20: 315,220; 22: 506,543; 24: 2,969,960; 26: 3,911,820;
28: 18,063,367; 30: 26,370,402; 32: 1,728,740 (sums
to the mate total). First move led by 8c8d: 9,973,104,
then 2c2d: 7,242,053. Illegal by stage ends at stage
15: 21,802,088,951 (stage 14: 6,401,020,419; sums to
the illegal total); stalemate 0. King-file choice ends
at 0.037x the mate paths of fixed target 1 on a 0.028x
tree, mate share 0.116% against 0.087%, undefined
share 35.9% against 37.7%: the share advantage is real
but small at the cap, and the absolute mate mass is
lost to early illegal death, so neither conditional
target closes the undefined mass. The conditional-target
line is closed; the next lever is a different early
guide shape within the fixed-target family, not another
sideways-file choice. Not pinned as a test (a further
nine-stage pin would multiply the heavy cooperative
suite for a variant recorded here); full `cargo test`
was not run in this slot (docs only, no code changed).
This is a solver-side candidate guide, not an exact
procedure.

Interaction probe in the same slot: target 10 with the
stage-8 `P*Kc|DdKb|DdKd` template at four finishing
templates, checkpointed, complete in 5.41 s. Mate
1,157,557 (1.189x the target-10 four-template
973,593), undefined 36,910,862, illegal 46,338,462,
total 84,406,897, states 862,213, capture-unavailable
16, stalemate 0; mate by ply 14: 399,446; 16: 186,014;
18: 214,261; 20: 340,764; 22: 17,072 (sums to the
mate total). Unlike fixed target 1, where the drop
widened every mass, here it converts: undefined and
illegal both fall in absolute terms while mate rises.
Whether that conversion survives extension to the
nine-template cap is open and is the next probe; the
frontier is small, so the extension is cheap.

## Cooperative enumeration, king-file `P*Kc` complete (2026-12-31)

Extended target 10 with the stage-8 `P*Kc|DdKb|DdKd`
template to the nine-template cap (`TcKb|TcKc|TcTr|TcTa`,
`P*Kc|DdKb|DdKd`, then seven `DdKc|DdKd`), checkpointed
through the gated binary in one call: complete in
227.26 s, next ply 32, frontier empty, checkpoint now
small at
`~/workspace/komaochi-checkpoints/coop-cond10-s8pawnc-ninth.ckpt`,
states expanded 19,976,830. Exact counts (mate-by-ply
and illegal-by-stage each sum to their totals; total
includes capture-unavailable 16):

| Guide | Mate paths | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| target 10 nine | 54,507,353 | 16,868,273,833 | 30,120,875,876 | 47,043,657,078 | 18,804,868 |
| target 10 + stage-8 `P*Kc` nine | 55,191,132 | 17,234,634,546 | 29,855,554,175 | 47,145,379,869 | 19,976,830 |

Mate by ply: 14: 399,446; 16: 186,014; 18: 214,261;
20: 340,764; 22: 506,591; 24: 2,987,091; 26: 3,943,627;
28: 18,199,995; 30: 26,657,399; 32: 1,755,944 (sums to
the mate total). First move led by 8c8d: 10,033,604,
then 2c2d: 7,295,062. Illegal by stage ends at stage
15: 21,739,757,821 (stage 14: 6,261,561,626; sums to
the illegal total); stalemate 0. The four-template
conversion does not survive extension: mate rises only
1.013x (+683,779), mate share is flat (0.117% against
0.116%), undefined rises 1.022x in absolute terms
(+366,360,713) while illegal falls 0.991x
(-265,321,701), on a 1.062x larger tree. The drop
converts illegal paths, not undefined ones, once the
repetitions run to the cap.

Same-slot four-template probes on target 10
(checkpointed, about 6-7 s each; capture-unavailable
16, stalemate 0, each total is mate + undefined +
illegal + 16):

| Variant | Mate paths | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: |
| baseline | 973,593 | 38,131,953 | 48,718,759 | 87,824,321 | 845,280 |
| stage-8 `P*Kc` | 1,157,557 | 36,910,862 | 46,338,462 | 84,406,897 | 862,213 |
| stage-9 `DdKa` first | 1,140,817 | 86,928,578 | 32,802,340 | 120,871,751 | 825,210 |
| stage-8 `P*Kc` + stage-9 `DdKa` | 1,323,546 | 79,711,097 | 46,082,350 | 127,117,009 | 859,090 |

Rank a first at stage 9 raises mate 1.172x alone and
1.143x on top of the pawn drop, but undefined more
than doubles in both cases: like fixed target 1, it
widens the tree instead of converting undefined paths,
so extending it to the cap is not the next lever.
Neither conditional target nor these early-shape
variants close the undefined mass; the next lever
stays a different early guide shape within the
fixed-target family. Not pinned as a test (a further
nine-stage pin would multiply the heavy cooperative
suite for a variant recorded here); full `cargo test`
was not run in this slot (docs only, no code changed).
This is a solver-side candidate guide, not an exact
procedure.

## Cooperative enumeration, bishop-promotion insertion (2026-12-31)

Probed interactions and a different early shape at target 1
with four finishing templates unless noted, checkpointed
through the gated binary; capture-unavailable is 16 and
stalemate 0 in every row, and each total is
mate + undefined + illegal + 16. Baseline stages are
`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, `DdKc|DdKd`,
`DdKc|DdKd`. The bishop variants put `8h3c+` (or `8h2b+`,
`8h1a+`) first at stage 7, ahead of the baseline
alternatives; "insert" then replays the baseline sequence
from stage 8 (`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`,
`DdKc|DdKd`), so the dragon templates follow the dragon's
actual square instead of assuming it moved at stage 7:

| Variant | Mate paths | Mate share | Undefined | Illegal | Total paths | States |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| baseline | 5,963,554 | 0.478% | 931,394,549 | 309,534,833 | 1,246,892,952 | 1,452,468 |
| stage-7 `P*Kb` + stage-8 `P*Kc` | 21,591,492 | 1.766% | 875,697,661 | 325,435,382 | 1,222,724,551 | 1,449,337 |
| stage-7 `8h3c+` first, baseline follow | 11,169,288 | 1.035% | 517,632,081 | 550,716,336 | 1,079,517,721 | 869,417 |
| stage-7 `8h2b+` first, baseline follow | 4,160,233 | 0.317% | 860,533,640 | 448,909,414 | 1,313,603,303 | 1,347,042 |
| stage-7 `8h1a+` first, baseline follow | 3,916,153 | 0.285% | 909,804,183 | 462,581,665 | 1,376,302,017 | 1,376,124 |
| stage-7 `8h3c+` + stage-8 `P*Kc`, baseline follow | 15,883,715 | 1.284% | 522,278,166 | 699,392,387 | 1,237,554,284 | 946,901 |
| `8h3c+` inserted, 4 templates | 169,704,706 | 4.472% | 2,362,127,305 | 1,263,324,271 | 3,795,156,298 | 2,978,795 |
| `8h3c+` inserted, 5 templates | 199,180,632 | 0.983% | 17,077,450,550 | 2,983,163,854 | 20,259,795,052 | 6,771,853 |

Stage-7 `P*Kb` on top of stage-8 `P*Kc` keeps mate near
the drop alone (21,591,492 against 21,691,373) while
undefined falls from 949,283,448 to 875,697,661, so that
pair converts rather than widens. The bishop shape is far
larger: promoting on 3c specifically (2b and 1a collapse)
and then replaying the baseline dragon sequence mates
169,704,706 paths at four templates, 28.5x baseline
absolute and 9.4x its mate share, with undefined share
down from 74.7% to 62.2%; mate by ply 14: 496;
16: 37,026,088; 18: 127,262,553; 20: 5,413,633;
22: 1,936 (sums to the mate total). The tree is 3.04x
larger in paths because the bishop move checks less often
than the dragon move it precedes, so uwate replies branch
more; share, not absolute count, is the comparison. The
fifth template already shows the usual dilution (mate
share 0.983% as undefined branches), so whether the
inserted guide's advantage survives extension to the
nine-template cap (bishop, `TcKb|TcKc|TcTr|TcTa`,
`DdKb|DdKd`, then six `DdKc|DdKd`, ending at ply 32) is
the next probe, run stage-bounded from a fresh checkpoint
for that exact guide. Not pinned as a test yet (the cap
extension decides whether this shape is kept); full
`cargo test` was not run in this slot (docs only, no code
changed). This is a solver-side candidate guide, not an
exact procedure.

## Cooperative enumeration, bishop insertion extension OOM (2026-12-31)

Started the nine-template extension of the inserted
`8h3c+` guide at target 1 (`8h3c+`,
`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, then six
`DdKc|DdKd`) from a fresh checkpoint, stage-bounded to
12 stages. The run was OOM-killed during the stage after
the ply-22 checkpoint save, so no complete counts exist
for the extension and the same command must not simply
be rerun. The saved checkpoint
(`~/workspace/komaochi-checkpoints/coop-s7bishop-insert9.ckpt`,
1.6 GiB) header records next ply 22, frontier
18,737,217 states, states expanded 6,060,606, mate so
far 198,862,648, undefined 0 (tallied only at guide
end), illegal 2,826,881,312, capture-unavailable 16,
stalemate 0. Mate by ply: 16: 37,026,088;
18: 127,262,553; 20: 5,413,633; 22: 29,160,374 (sums
to the mate total; the ply-14 and ply-22 small mates
of the four-template guide come from branches skipping
the conditional capture, which reach each stage two
plies earlier and are not yet tallied here). First move
led by 8c8d: 20,330,816. Illegal by stage ends at
stage 11: 1,658,212,171 (stage 10: 1,017,591,011).
The frontier at ply 22 is already 18.7M states against
6.77M states expanded for the whole five-template
guide, so the extension's cost is memory, not time:
the next step is reducing peak memory in frontier
expansion (the frontier map, the collected state vector,
and the next map coexist) before resuming this
checkpoint, not another guide variant. Full
`cargo test` was not run in this slot (docs only, no
code changed). This is a solver-side candidate guide,
not an exact procedure.

## Cooperative enumeration, frontier memory reduction (2026-12-31)

The ply-22 frontier of the bishop-insertion extension
(18,737,217 states) OOM-killed with an 88-byte frontier
entry (72-byte dense-board key + `u128` path count) in
every hash-map bucket, beside the collected state vector
and the next frontier map. The board is sparse (30 pieces
at the start, captures only move pieces to hand), so the
key now stores an 81-bit occupancy bitmap plus one 6-bit
cell per occupied square: six words, 48 bytes, with
hands, stage, flag, turn and first move in the remaining
bits. Frontier path counts narrow from `u128` to checked
`u64` (terminal accumulators stay `u128`), so an entry is
56 bytes against 88, and chunks per wave shrink
(`threads * 64`) so the per-thread chunk maps coexisting
with the state vector and next map are smaller. The
checkpoint format is now version 2 (`KCOOPCK2`, six-word
keys, `u64` counts); version-1 checkpoints convert on
load, so the saved ply-22 frontier
(`~/workspace/komaochi-checkpoints/coop-s7bishop-insert9.ckpt`,
guide `8h3c+`, `TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, then
six `DdKc|DdKd`) resumes in place instead of restarting.
At 18,737,217 states the state vector is about 1.05 GB
against 1.65 GB before, and a 33.5M-bucket frontier map
about 1.9 GB against 3.0 GB. Verification: the inserted
four-template guide (`8h3c+|TcKb|TcKc|TcTr|TcTa`,
`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, `DdKc|DdKd`)
reproduced the recorded counts exactly in 25.39 s (mate
169,704,706, undefined 2,362,127,305, illegal
1,263,324,271, states 2,978,795), and the cooperative
unit tests including a version-1 key conversion test are
green. Full `cargo test` was not run in this slot. Next
slot resumes the ply-22 checkpoint for one stage and
reports the frontier size and peak memory before going
further. This is a solver-side candidate guide, not an
exact procedure.

## Cooperative enumeration, ply-22 resume OOM again (2026-12-31)

Resumed the ply-22 bishop-insertion checkpoint
(18,737,217 frontier states, guide `8h3c+`,
`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, then six
`DdKc|DdKd`) for one stage with the 56-byte entry.
The process was OOM-killed after 129.32 s at
5,718,472 KiB maximum RSS (5,147,268 KiB sampled
mid-run), so the entry-size reduction alone does not
make this stage fit: the loaded frontier map, the
collected state vector (about 1.05 GB), the next
frontier map reserved to the input size (33.5M
buckets, about 1.9 GB), and chunk maps coexist, and
a next frontier larger than the reserve would rehash
into 67M buckets beside the old table. The checkpoint
is unchanged (1.6 GiB, version 1, next ply 22); no
counts from this stage exist and the same command
must not simply be rerun. The next step is a sharded
expansion: expand the input once in chunks, append
successor entries to on-disk shard files chosen by
successor hash, then sort and deduplicate one shard
at a time and stream it into the version-2 checkpoint,
so peak memory is bounded by one chunk plus one shard
instead of two full frontier maps. Full `cargo test`
was not run in this slot (docs only, no code changed).
This is a solver-side candidate guide, not an exact
procedure.

## Cooperative enumeration, sharded frontier expansion (2026-12-31)

Implemented the sharded expansion the ply-22 OOM called
for. A saved frontier above 2,000,000 states now streams
from the checkpoint in 131,072-state chunks (one wave per
thread), each chunk deduplicates in its own map as before,
and successor entries (56 bytes) append to 64 on-disk
shard files beside the checkpoint, chosen by successor
hash so duplicates share a shard. Then one shard at a
time is read, sorted, deduplicated with path counts
summed, and streamed into the next version-2 checkpoint;
the frontier count is patched into a placeholder before
the atomic rename, so a crash mid-stage leaves the old
checkpoint intact and leftover shards truncate on rerun.
Peak memory is one wave of chunk maps plus one shard,
independent of frontier size; the stage budget and
run-to-end both hold across sharded stages, and a
frontier that shrinks to the threshold continues on the
in-memory path. Plain (uncheckpointed) enumeration is
unchanged and still holds its frontier in memory.
Verification: unit test for shard dedup summing duplicate
states, and the checkpoint resume integration test run
with the threshold temporarily lowered to 10 so the
sharded path produced the resumed counts exactly against
the plain enumeration (threshold restored to 2,000,000);
`cargo fmt --check` and clippy with `-D warnings` green.
Full `cargo test` was not run in this slot. The ply-22
bishop-insertion checkpoint
(`~/workspace/komaochi-checkpoints/coop-s7bishop-insert9.ckpt`,
18,737,217 states) was not resumed in this slot; the next
slot resumes it for one stage and reports frontier size,
shard volume and peak memory. This is a solver-side
candidate guide, not an exact procedure.

## Cooperative enumeration, ply-22 sharded resume (2026-12-31)

Resumed the ply-22 bishop-insertion checkpoint
(18,737,217 frontier states, guide `8h3c+`,
`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, then six
`DdKc|DdKd`) for one stage through the sharded
expansion. It completed in 250.01 s at 444,792 KiB
maximum RSS, against the 5,718,472 KiB OOM kill of
the in-memory resume, so peak memory is now bounded
by chunk plus shard as designed. The checkpoint is
version 2 at next ply 24, frontier 41,018,980 states
(2.189x the ply-22 frontier), 2.2 GiB on disk; shard
files were removed by the run, so total shard volume
was not measured (the last shard seen mid-dedup was
65 MiB and the streamed output 2.2 GiB). Counts so
far: mate 384,190,852 (mate by ply 16: 37,026,088;
18: 127,262,553; 20: 5,413,633; 22: 29,160,374;
24: 185,328,204, summing to the mate total),
illegal 31,482,432,683 (illegal by stage sums to
this, ending at stage 12: 28,593,923,959),
undefined 0 (tallied only at guide end),
capture-unavailable 16, stalemate 0, states
expanded 24,797,823. First move led by 6c6d:
44,153,952 mate paths, then 8c8d: 41,299,326.
The frontier more than doubled in one stage, so the
remaining stages to ply 32 will be disk- and
time-bound through the sharded path, not memory.
This extension is not the main line, though: the
effective shape is rook promotion, and the sideways
rook target must be chosen per position as a file
the uwate king is not on and from which the king
cannot defend the promotion square on the next move,
not the king's own file and not the bishop
insertion. The next slot pivots the guide to that
per-position target choice instead of resuming this
checkpoint as the main line; this checkpoint stays
as a measured fallback. Full `cargo test`
was not run in this slot (docs only, no code
changed). This is a solver-side candidate guide, not
an exact procedure.

## Cooperative enumeration, per-position undefendable target (2026-12-31)

Implemented target code 11, the per-position sideways
choice: at stage 5 the rook moves to the file nearest
the uwate king (smaller file on a tie, file 7 excluded
as the identity) that the king is not on, whose sideways
move is legal, and from which the king cannot defend
the promotion square Tc -- no uwate reply to the
sideways move, including staying put, leaves the king
next to Tc ready to capture the dragon. Chebyshev
distance at least 3 from Tc is undefendable by geometry;
distance 2 is checked exactly against every legal king
reply, since blockers can close the approach. Unit tests
pin the representative choices 7f5f against a king on 8b
and 7f3f against a king on 6b, an exactly-undefendable
distance-2 file closed by own pawns, the blocked-rook
illegal case, and promotion following the chosen file.
Enumerated code 11 with four finishing templates
(`TcKb|TcKc|TcTr|TcTa`, `DdKb|DdKd`, `DdKc|DdKd`,
`DdKc|DdKd`), checkpointed, complete in 22.58 s: mate
5,430,060 (by ply 14: 131,098; 16: 1,409,579; 18:
317,285; 20: 3,116,326; 22: 455,772, summing to the
mate total), undefined 946,585,067, illegal 335,994,508
(stage 5 only 2,001; stage 6: 3,021,457; stages 9-10:
322,262,592), capture-unavailable 16, stalemate 0,
states expanded 4,312,155, total 1,288,009,651. Against
the fixed target-1 baseline with the same templates
(mate 5,963,554 of 1,246,892,952, share 0.478%), code 11
mates fewer paths (0.422% share) on a slightly larger
tree at four templates, so the undefendable promotion
alone does not convert undefined paths at this depth;
the nearest-file tie-break keeps the dragon close to
the king for the finishing stages. The next slot
extends code 11 to the nine-template cap for comparison
with fixed target 1 there (mate 1,479,228,096) before
judging the tie-break. `cargo fmt --check`, clippy with
`-D warnings`, and the cooperative unit tests are green;
full `cargo test` was not run in this slot. This is a
solver-side candidate guide, not an exact procedure.

## Cooperative enumeration, code 11 nine-template OOM (2026-12-31)

Started the nine-template extension of code 11 (the
per-position undefendable sideways target: `TcKb|TcKc|TcTr|TcTa`,
`DdKb|DdKd`, then seven `DdKc|DdKd`) from a fresh checkpoint.
The process was OOM-killed (exit 137) during the stage after
the ply-24 checkpoint save, so no complete counts exist and
the same unbounded command must not simply be rerun: the
sharded expansion only engages when resuming a saved frontier
above 2,000,000 states, while a fresh in-memory run keeps
expanding in memory past that threshold. The saved checkpoint
(`~/workspace/komaochi-checkpoints/coop-cond11-ninth.ckpt`,
948 MiB, version 2) header records next ply 24, frontier
17,742,132 states, states expanded 15,116,751, mate so far
57,952,966 (by ply 14: 131,098; 16: 1,409,579; 18: 317,285;
20: 3,116,326; 22: 10,963,850; 24: 42,014,828, summing to
the mate total), undefined 0 (tallied only at guide end),
illegal 10,163,147,302 (illegal by stage sums to this,
ending at stage 12: 8,425,286,659), capture-unavailable 16,
stalemate 0. First move led by 8c8d: 6,333,318. Against
fixed target 1 at ply 24 in its nine-template run the mate
mass was already far larger, so code 11 is not obviously
converting more; the exact comparison needs completion.
Next slot resumes this checkpoint one stage at a time (the
resume engages the sharded path) toward ply 32, and should
also make a fresh checkpointed run stop or shard once the
frontier passes the threshold instead of OOM-killing.
Full `cargo test` was not run in this slot (docs only, no
code changed). This is a solver-side candidate guide, not
an exact procedure.

## Cooperative lines stored as procedures (2026-12-31)

Counts alone do not record a mate, so the shortest
cooperative lines are now stored as procedures in
`tests/cooperative_lines.rs`: all 14 distinct 12-ply
lines of the 10-piece handicap under the 6-file
sideways guide (shitate 2h7h, 7g7f, 7f7e, 7h7f, 7f6f,
6f6c+; uwate first). Representative:
`5a5b 2h7h 4c4d 7g7f 5b4c 7f7e 4c5d 7h7f 4d4e 7f6f 5d5e 6f6c+`.
The test replays every line against the legal moves
of its position, requires checkmate (in check, no
legal reply; not stalemate), and ties the set to the
exhaustive enumeration: 14 mate paths, all at ply 12,
first-move distribution 4c4d: 8, 5a4b: 3, 5a5b: 3,
identical for the stored lines, so the set is
complete for this guide, not a sample. No line is a
strategy; uwate cooperates on every move. The next
step for longer guides is the same treatment per ply
and first move: retain a representative USI line (or
parent references that reconstruct one) during
enumeration instead of counts only, starting with the
14-ply mates. Separately, the code-11 nine-template
checkpoint at ply 24 still needs a sharded resume,
and a fresh checkpointed run must shard or stop once
the frontier passes the threshold rather than
OOM-killing, pinned by a lowered-threshold test.

## Pages deploy verified at the real URL (2026-12-31)

Verified the deployed site, not only the repository
files: the index at the Pages URL returns 200 with the
board directly under the title and both handicap
sections below it (19-piece DTM = 20; 10-piece, all 14
shortest 12-ply cooperative lines), no link to any
JSON file (the JSON files are still shipped as data
for the replay script), and kanji piece faces in the
deployed script (including 玉 for the uwate king and
龍/馬 for promoted rook/bishop). A DOM-stub replay of
the deployed-shape page data selected each of the 14
cooperative lines and stepped it ply by ply to
"Checkmate in 12 plies" (14/14), and the 19-piece
longest line to "Checkmate in 20 plies".
`cargo fmt --check`, clippy with `-D warnings`, and
the cooperative_lines and architecture tests are
green; full `cargo test` was not run in this slot.
The code-11 nine-template checkpoint resume was not
started in this slot: available memory was under
1 GiB at check time, so the sharded resume waits for
a slot with memory headroom rather than risking
another OOM.

## Representative 14-ply cooperative line extracted (2026-12-31)

Counts alone do not record a mate, so representative-line
extraction is now implemented (`representative_mate_line`):
depth-first search over every uwate reply against the
fixed guide, king moves first, dead states memoised by
position, stage, rank-6 flag and ply, returning one
concrete USI procedure mating at exactly the requested
ply. For the target-1 guide with finishing stage
`TcKb|TcKc|TcTr` (241,002 mate paths at ply 14) it
returns, instantly:

`5a4a 2h7h 4a3a 7g7f 3a2a 7f7e 2a1a 7h7f 1a1b 7f1f 1b2a 1f1c+ 3c3d 1c2b`

The test replays the extracted line move by move against
the legal moves and requires checkmate at ply 14, so the
procedure is verified, not just counted. The same
extraction applies per ply and guide for longer mates;
per-first-move representatives and the code-11
nine-template checkpoint resume (948 MiB at ply 24;
available memory was about 1 GiB this slot, so the
sharded resume still waits for memory headroom) remain
next. `cargo fmt --check`, clippy with `-D warnings`,
and the cooperative_lines and architecture tests are
green; full `cargo test` was not run in this slot. No
line is a strategy; uwate cooperates on every move.

## Optimal 20-ply line enumeration, resumed (2026-12-31)

Definition unchanged: a line is both-sides-optimal iff
every successor's exact DTM is `remaining - 1` (shitate
fastest, uwate longest-resisting at every position).
Resumed the enumeration from
`~/workspace/komaochi-optimal20.ckpt` (16,998,301
entries) with the certificate strategy hint (241
entries), the fixed guide ordering, and
`TABLE_CAP=40000000`, time-boxed to 260 s. The root
lower bound again answered from the table, and the
whole run went into classifying the first root
successor 5a6b: mate-within-17 is still undecided
after roughly 105M further nodes (21 checkpoint saves
at the 5M-node interval). The checkpoint grew to
18,102,052 persisted entries (553 MiB), so the next
slot resumes from strictly more exact bounds; it must
not restart from the depth-18 checkpoint. No optimal
lines are obtained yet, so count, full line record,
and Pages replay remain pending; nothing here claims
5a6b is or is not optimal. If further slots still do
not classify 5a6b, the ordering inside the
within-17 disproof (uwate escape moves first at AND
nodes) is the lever, not a larger node cap alone.
Docs only in this slot; full `cargo test` was not run.

## Optimal 20-ply enumeration, Lazy SMP bound (2026-12-31)

Resumed `~/workspace/komaochi-optimal20.ckpt`
(10,828,260 entries) with the certificate strategy hint
(241 entries), the fixed guide ordering,
`TABLE_CAP=40000000`, and Lazy SMP (`THREADS=4`,
`SMP_SECONDS=150` per bound). The root depth-18 lower
bound answered Disproven from the table (1 node). The
first root successor 5a6b then consumed the whole time
box: mate-within-17 is still Unknown after 89,612,118
summed thread nodes (32,777,678 / 19,482,343 /
19,614,561 / 17,737,535), so 5a6b is neither classified
optimal nor excluded, and no optimal lines are obtained
yet. The checkpoint grew to 11,786,291 persisted entries
(360 MiB) and is the resume state; do not restart from
an older checkpoint. Note the initial save after the
root bound was refused (10,460,838 in-memory entries
would have shrunk the 10,828,260-entry file): loading
into a capped table drops entries, and the shrink guard
is what kept the file intact until the SMP bound pushed
the persisted count past the loaded count. Raising
`TABLE_CAP` is the lever if a future slot sees the
refusal persist after a full bound. `cargo test
--release --test optimal --test architecture` green
(5 tests, including the SMP time-box abort test); full
`cargo test` was not run in this slot.

## Optimal 20-ply enumeration, table-pinned ordering (2026-12-31)

Resumed `~/workspace/komaochi-optimal20.ckpt`
(11,786,291 entries) with the certificate strategy hint
(241 entries), guide `2h7h,7g7f,7f7e,7h7f,7f5f,5f5c+`,
`TABLE_CAP=40000000`, Lazy SMP `THREADS=4`,
`SMP_SECONDS=150`. Root depth-18 disproven from the table
(2 nodes); first successor 5a6b mate-within-17 is still
Unknown after 102,712,399 summed thread nodes. Checkpoint
grew to 13,395,347 persisted entries (409 MiB); resume
from it, never from an older file. No optimal lines yet,
so count, full record, and Pages replay remain pending;
nothing here claims 5a6b is or is not optimal.

Enumeration order changed so the slot is not spent on the
first legal move alone: successors the table already pins
to DTM `remaining - 1` go first, table-excluded successors
are skipped without a search, and undecided successors go
by highest disproven bound then lowest proven bound (the
root escape from the depth-18 disproof should carry a high
disproven bound and be classified early). Successor bounds
at remaining >= 18 are logged, and complete root lines are
logged as soon as a first move's suffixes finish, so an
aborted slot still records them. Completeness is unchanged:
every non-excluded successor is still classified exactly.
`cargo test --release --test optimal --test architecture`
green (5 tests); full `cargo test` was not run in this slot.
Next slot: run the enumeration and read the
successor-bounds log first; if no root successor has a high
disproven bound, the depth-18 escape bound was not stored
(GHI-dirty or evicted) and ordering by bound cannot help.

## Strategy-fixed 20-ply lines enumerated and recorded (2026-12-31)

SHITATE fixed to the known 241-entry certificate strategy,
UWATE branching over every legal reply: 1,660,319 lines in
total, by length 12 plies 1,944, 18 plies 38,478, exactly
20 plies 1,619,897; undefined 0, unfinished 0. The 20-ply
lines by first UWATE move: 5a4a 251,287; 5a4b 407,815;
5a5b 397,572; 5a6a 217,571; 5a6b 345,652 (sum 1,619,897).
The complete 20-ply list regenerated this slot is about
160 MB of USI text, SHA-256
`44bf9d5d24c6e38b40c8af2cd92929968fdd2ac30568d7c85f1ba3c6ddbe39d5`,
with the command
`CHECKPOINT=... STRATEGY=docs/strategy-20.json STRATEGY_LINES=1 DTM=20 cargo run --release --bin optimal`.
Pages now states the count, the first-move table, the hash,
and the regeneration command (the full list is too large to
list on the page), and offers one representative 20-ply
line per first UWATE move for board replay; the
representatives are pinned by
`strategy_lines_19_piece_representatives` (legal replay to
checkmate, verbatim in `docs/app.js`), and the length
distribution by `strategy_lines_19_piece_distribution`.
This is longest resistance against the fixed known
strategy, not yet the exact both-sides-optimal set:
SHITATE fastest at every position still needs the exact
per-position DTM filtering (`optimal_lines`), whose first
root successor 5a6b mate-within-17 remains undecided in
`~/workspace/komaochi-optimal20.ckpt`. Next slot: resume
that exact filtering from the checkpoint; do not relabel
the strategy-fixed count as both-sides-optimal.

## Optimal 20-ply enumeration, proven-bound ordering (2026-12-31)

Resumed `~/workspace/komaochi-optimal20.ckpt`
(13,395,347 entries) with the certificate strategy hint
(241 entries), guide `2h7h,7g7f,7f7e,7h7f,7f5f,5f5c+`,
`TABLE_CAP=40000000`, Lazy SMP `THREADS=4`,
`SMP_SECONDS=120`. Root depth-18 disproven from the table
(1 node). Root successor 5a5b, carrying disproven 17, was
classified first and is optimal: mate within 19 proven
(1,322 nodes) and within 17 disproven, both from stored
bounds. At remaining 19 after 5a5b, the certificate move
2h7h is the only successor proven within 18; many others
are disproven within 16 with proven 99 (cannot mate
faster, may tie or escape). The old ordering checked
9g9f first (disproven 16) and its mate-within-18 bound
stayed Unknown after 89,116,468 summed thread nodes, so
no optimal lines yet. Checkpoint grew to 14,486,718
persisted entries (443 MiB); resume from it. Ordering
changed: undecided successors sort by lowest proven
bound before highest disproven bound, so a successor
already proven within `remaining - 1` is classified
before tie-or-escape candidates; completeness unchanged.
Next slot: rerun and read whether 2h7h's within-16
disproof settles; do not relabel the 1,619,897
strategy-fixed lines as both-sides-optimal.

## Optimal 20-ply enumeration, hint ordering reaches depth (2026-12-31)

Resumed `~/workspace/komaochi-optimal20.ckpt`
(15,141,185 entries) with the certificate strategy hint
(241 entries), guide `2h7h,7g7f,7f7e,7h7f,7f5f,5f5c+`,
`TABLE_CAP=40000000`, Lazy SMP `THREADS=4`,
`SMP_SECONDS=150`. The hint-first ordering works: root
5a5b (pinned, proven 19 / disproven 17) then 2h7h
classified optimal from stored bounds (within 18 proven,
within 16 disproven, 30 nodes), and enumeration recursed
to remaining 3-7 with thousands of suffix lines counted
at intermediate nodes (e.g. 1,979 lines at one
remaining-6 node), 131,182 nodes total. It still returns
no complete enumeration: a successor classified DTM 3
has no optimal move at
`6k2/3+P5/6+B2/9/9/9/PP1PPPPPP/2R6/LNSGKGSNL b -`
(remaining 3, shitate to move), so either a stored table
bound for that subtree is unsound (GHI / canonical-key
collision) or the parity pinning in `table_pinned` /
`successor_is_optimal` misclassifies at small remaining.
That position is the next slot's first target: solve it
fresh without the checkpoint table and compare bounds.
Two fixes landed with this entry: `Unknown` from a
time-boxed bound now sets `aborted` instead of silently
excluding the successor (a partial set could otherwise
pass as complete), and an empty optimal set logs its
SFEN. Checkpoint saving was refused throughout: loading
15,141,185 entries into the capped table drops to
14,998,395 in memory, below the file, so the shrink
guard refuses every save and new bounds are lost;
raising `TABLE_CAP` past the load drop or fixing the
load-side eviction is required before longer runs.
`cargo fmt --check` and `cargo test --release --test
optimal --test architecture` green (7 tests); full
`cargo test` was not run in this slot. The 1,619,897
strategy-fixed lines remain not both-sides-optimal.

## Analytic mate-in-1 missed escape beyond king; checkpoint v6 (2026-12-31)

The refuting position from the previous slot,
`6k2/3+P5/6+B2/9/9/9/PP1PPPPPP/2R6/LNSGKGSNL b -`, is mate
in 1 by 7h7a, not DTM 3: the horse on 3c covers 2b/3b/4b,
and the rook on 7a covers 4a and 2a. Root cause in
`mate_in_1`: escape-square attack tests used the king still
on 3a, blocking the rook's line to 2a, although the king
vacates 3a to escape there. `has_king_escape` already used
the king-move override; `mate_in_1` now uses
`is_attacked_override` / `piece_attacks_override` with
`Some((king, u))` for the escape set, the capture-defence
test, moved-piece coverage, and discovered coverage.
Regression pinned by
`optimal_lines_rook_covers_escape_beyond_king`.

Consequences: every disproven bound written by a search
with analytic mate-in-1 may be false (a missed mate turned
proofs into failures; proven bounds stay sound, since a
failure never became a proof). Checkpoint format is now
KOMAOCHI6 with the version-5 layout; pre-v6 files load
proven bounds only, disproven and limited bounds drop, and
the shrink-guard baseline becomes the loaded keep-eligible
count so the first v6 save is not refused over dropped
entries. `~/workspace/komaochi-optimal20.ckpt` therefore
resumes as proven bounds only: the root depth-18 disproof
and all successor disproofs must be re-searched with the
fixed mate-in-1 before any both-sides-optimal enumeration
can complete; do not relabel the 1,619,897 strategy-fixed
lines. The DTM = 20 claim itself predates analytic
mate-in-1 (depth-18 disproof commit before the mate1
commit in history), so it does not depend on the buggy
code. `cargo test --release --test optimal --test
checkpoint --test architecture` green (12 tests) and
`--test verification` green earlier this slot; full
`cargo test` was not run. Next slot: resume the optimal
enumeration from the proven-only checkpoint with
`TABLE_CAP=40000000`, strategy hint, and Lazy SMP; expect
the root bound to re-search rather than answer from table.
