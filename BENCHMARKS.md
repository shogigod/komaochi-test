# Benchmarks

Formal benchmark: `cargo run --release --bin bench`.
Fixed positions, expected results from rules and known
values. Correctness mismatch is failure before speed.
Techniques enter one at a time (ablation) and are measured
on this same bench; regressions are recorded with numbers
or reverted.

## Legacy solver record (2026-12-30 to 2026-12-31, summarised)

The formal-bench ablation table for the legacy AND-OR
solver (about 130 rows) was moved out of this file on
2027-01-01; it is old record, not current guidance.
What it established, in brief: mirror-Zobrist TT keys,
analytic mate-in-1, axis-shuttle ordering, king-liberty
masks, and the uchifuzume prefilter were adopted;
open-addressing TT, target tables, drop masks, king-move
override legality, depth-1 no-store, pn/dn ordering,
hand-dominance tables, killer moves, and mate-in-3
analytic shortcuts were measured and rejected. Legacy
exact depth12 ended at 1,957,682 nodes; the 10-piece
guide-candidate classes did not close mate32 within
their caps (unknown, never disproof). The legacy solver
remains in the tree as the King-Set capture fallback.

## King-Set rows (2027-01-01)

| commit | date | techniques | case | expected | result | nodes/calls | secs | per sec | notes |
|---|---|---|---|---|---|---:|---:|---:|---|
| kingset e7816f8 | 2027-01-01 | King-Set solver: need-mask grouped defender-king search, tiered fixed TT (main 2304MiB / d2 384MiB on Mac), bulk mate-in-1, incremental mirror-canonical Zobrist, deferred capture fallback; nodes are solver calls | 19-kingset-depth12 | disproven | disproven | 2,402,595 | 0.467 (1 run, Mac) | 5,144,743 | fallbacks 13,677 |
| kingset e7816f8 | 2027-01-01 | same | 19-kingset-depth14 | disproven | disproven | 18,898,742 | 4.644 (1 run, Mac) | 4,069,497 | fallbacks 160,292 |
| kingset e7816f8 | 2027-01-01 | same; fallback ratio 0.250 | 19-kingset-depth16 | disproven | disproven | 132,491,688 | 89.637 (1 run, Mac) | 1,478,092 | fallbacks 1,362,974 |
| kingset e7816f8 | 2027-01-01 | same; fallback ratio 0.468, evictions 131,475,683; with the verified strategy-20 upper bound and parity this fixes DTM = 20 | 19-kingset-depth18 | disproven | disproven | 767,501,622 | 1300.755 (1 run, Mac) | 590,043 | main TT 28,593,120 entries, d2 TT 10,066,328, fallbacks 8,676,746 |
| kingset e7816f8 | 2027-01-01 | same solver, small TT for VM memory pressure (main 512MiB / d2 128MiB, legacy cap 8,388,608), fresh checkpoint; +67% calls vs Mac row from TT thrash (evictions 305,271,856), fallback ratio 0.416; warm-checkpoint exact18 recheck afterwards: 2 calls, 15.182 s including checkpoint load | 19-kingset-depth18-vm | disproven | disproven | 1,280,008,081 | 1761.793 (1 run, VM) | 726,537 | main TT 13,310,300/511MiB, d2 TT 3,355,440/127MiB, checkpoint 834,442,364 B |
| kingset rewrite | 2027-01-01 | escape-destination set-cover (axis first, TT prefilter) + hand-dominance fallback pre-check + safe-d1 (>=7 uncovered neighbours; cover bound 6) + cross-depth TT; VM, TT main 512MiB / d2 128MiB, fresh checkpoint, depth plus mask5 probe; baseline at cd5f934 same config: d12 2,402,600 calls / 1.725 s / fallbacks 13,430, d14 18,920,001 / 12.857 s / fallbacks 154,517 (ratio 0.149) | 19-kingset-depth12-vm | disproven | disproven | 3,468,471 | 1.461 (1 run, VM) | 2,374,000 | fallbacks 146, dominance skips 4/4 |
| kingset rewrite | 2027-01-01 | same; ablation d14: set-cover off 13.011 s / fallbacks 142,265, dominance off 10.117 s, safe-d1 off 9.931 s, cross-depth off 10.073 s / 28,747,607 calls | 19-kingset-depth14-vm | disproven | disproven | 27,407,765 | 9.849 (1 run, VM) | 2,783,000 | fallbacks 2,595 (ratio 0.000), dominance skips 150/150, evictions 479,226 |
| kingset rewrite | 2027-01-01 | same; baseline all-flags-off same config: 137,531,380 calls / 129.350 s / fallbacks 1,352,044 (ratio 0.282) | 19-kingset-depth16-vm | disproven | disproven | 211,698,999 | 93.380 (1 run, VM) | 2,267,000 | fallbacks 29,553 (ratio 0.000), dominance skips 2,758/2,758, evictions 37,770,637 |

## rem=19 candidate bench (formal, minutes scale)

The exact-depth rows above measure only the King-Set
probe itself; they never enter optimal enumeration, so
the near-root candidate unit (return-to-5a bundle probe
`w(B_M,17,{5a})`, then the main mate-within-18
judgement) was unmeasured. `rem19-bench` measures that
unit directly at one rem=19 node (root king move 5a4a),
skipping the exact18 re-proof and the root probes:

```bash
CHECKPOINT=<copy of a warm checkpoint> \
KINGSET_CKPT_SECS=3600 \
STRATEGY_JSON=docs/strategy-20.json \
./target/release/kingset 17 rem19-bench
```

Candidates default to `9g9f,8g8f,2h7h` (legal-move order
head plus the strategy reply; override with
`KINGSET_BENCH_CANDIDATES`). The TT stays warm across
candidates, so later rows show incremental cost. Each
row splits bundle vs main wall time, calls, and
fallbacks. A seeded child (strategy certificate ub)
is checked first and costs no search. Deadlines bound
the run: `KINGSET_BENCH_TOTAL_SECS` (default 300) and
`KINGSET_BENCH_CANDIDATE_SECS` (default 180). Expiry
is reported as unknown, never a disproof, and stores
no partial bound. `KINGSET_BENCH_BUNDLE_DEPTH`
(default 17) and `KINGSET_BENCH_SKIP_BUNDLE=1` support
the growth-curve and bundle-premise ablations.

Mac run 2027-01-01 (warm depth-16 checkpoint, TT main
2304MiB / d2 384MiB, seed checked after the bundle
probe in that version): `9g9f` bundle unknown at the
180.002 s candidate cap (538,476,544 calls, 157,001
fallbacks), `8g8f` unknown after the remaining
120.000 s (277,639,168 calls, 65,208 fallbacks),
`2h7h` unrun (total budget exhausted). Totals:
816,115,712 calls, 302.079 s, evictions 157,917,797,
fallback ratio 0.000, calls_by_d d1+d2 = 88.5%, and
d=17/d=16/d=15 calls of 2/6/5: both probes died in
the first few shitate replies of the bundle board.
One bundle probe therefore costs more than 2.7x the
whole exact16 search (197,792,116 calls, 63.507 s).

Fixes after that run (same day): seed bounds checked
before the bundle probe; bundle results persisted in
the enum checkpoint; depth-tiered TT (shallow d=3..4
1792MiB, deep d>=5 512MiB, d2 384MiB; checkpoint
format v4, older files refused) so the shallow flood
cannot evict deep bounds; evictions split by tier and
tt_hits in the report line; axis priority restricted
to 5a-5d; safe-d1 lifted into the d=2 uwate node.
Bulk-at-d<=4 hybrid set-cover was measured and
rejected as the default (VM exact14, TT shallow
384MiB + deep 128MiB + d2 128MiB, fresh: threshold 6
gives 28,956,144 calls / 19,702 fallbacks vs
threshold 4 giving 27,284,118 calls / 2,558
fallbacks; the pre-fix baseline at TT 512/128MiB was
27,407,765 calls / 2,595 fallbacks). The threshold
stays env-tunable (`KINGSET_SET_COVER_MIN_D`) for the
d=17 shape.

Mac measurements after those fixes (2027-01-01, fresh
checkpoints, production table sizes unless noted; single
runs, thermal spread about +-10% on exact14 repeats):

| case | result | calls | seconds | notes |
|---|---|---:|---:|---|
| exact14 (tiered TT) | disproven | 27,144,244 | 11.672 / 11.063 / 9.421 (repeats) | fallbacks 2,558, evictions 16,100 (all d2) |
| exact14 SAFE_D1=0 | disproven | 27,178,262 | 10.809 | safe-d1 lift is not the regression |
| exact14 CROSS_DEPTH_TT=0 | disproven | 28,476,680 (+4.9%) | 8.107 | cross-depth double probe was the wall-clock regression; own-tier-first early exit implemented afterwards, calls unchanged (VM exact14 27,284,118 before/after) |
| exact14 after early exit (Mac) | disproven | 27,144,244 (unchanged) | 7.755 / 9.901 (repeats) | own-tier-first probe, other tier skipped once resolved; vs pre-exit repeats 11.672 / 11.063 / 9.421, CROSS_DEPTH_TT=0 8.107, pre-tiering 7.571; single runs, thermal spread about +-10%, so unit cost is back near the pre-tiering level within noise |
| bundle 9g9f depth15 | bundled (disproven) | 223,132,751 | 101.918 | fallbacks 63,495, evictions main 5,809 / deep 1,895 / d2 23,456,203, tt_d2 99.35% full, d1+d2 = 88.1% of calls, dominance skips 7,849/7,849. Depth-15 disproof is necessary, not sufficient, for non-optimality; depth 17 extrapolates to roughly 14-18 min per candidate (growth 8.2-8.7x per 2 plies, extrapolation) |
| main 9g9f mate-within-18 (skip bundle) | unknown at cap | 1,265,659,904 | 600.015 | evictions 253,616,568 (d2 248,789,046), tt_main 68.1% occupied in this shape vs 15% in bundle shape, fallback ratio 0.000. The main judgement is not cheaper than the bundle probe |
| bundle depth15, TT1024/D2 1152 | bundled | 213,111,359 (-4.5%) | 156.795 (+54%) | evictions_d2 3,692,088; fewer calls and evictions, much worse wall clock |
| bundle depth15, TT1280/D2 896 | bundled | 214,429,488 | 143.646 (+41%) | evictions_d2 6,523,878. Enlarging d2 at the shallow table's expense is rejected: random-access unit cost into larger tables dominates |

Conclusion from these rows: fallback is eliminated and
deep bounds are protected, but enumeration unit cost is
still depth-17/18 class per candidate. Production
enumeration is on hold pending a structural improvement
(certificate sharing between candidates or a shared
exact-DTM DP); see README status.
