# Benchmarks

Formal benchmark: `cargo run --release --bin bench`.
Fixed positions, expected results from rules and known
values. Correctness mismatch is failure before speed.
Techniques enter one at a time (ablation) and are measured
on this same bench; regressions are recorded with numbers
or reverted.

| commit | date | techniques | case | expected | result | nodes | secs (median of 3) | nodes/s | peak mem |
|---|---|---|---|---|---|---:|---:|---:|---|
| 0d6f34a+bench | 2026-12-30 | baseline (cheap ordering, candidate, restrict) | 19-exact-depth9 | false | false | 391,866 | 0.665 | 588,894 | n/m |
| 0d6f34a+bench | 2026-12-30 | baseline | 19-exact-depth12 | false | false | 50,255,097 | 46.697 | 1,076,205 | n/m |
| 0d6f34a+bench | 2026-12-30 | baseline | 19-cand8-depth16 | false | false | 841,967 | 34.673 | 24,283 | n/m |
| 0d6f34a+bench | 2026-12-30 | baseline | 19-restrict-depth16 | false | false | 46,547,634 | 103.392 (1 run, stopped for UI priority) | 450,206 | n/m |

Known long value outside the bench: depth14 exact disproof
1,828,256,838 nodes / 1721 s. Depth9 node count here
(391,866) differs from the 407,346 in design notes because
ordering changed; result agrees.
| split | 2026-12-30 | file split only, behaviour unchanged | 19-exact-depth12 | false | false | 50,255,097 | 46.697 median pre-split; post-split single run recorded in commit | ~1.08M | n/m |
| zobrist | 2026-12-30 | file/rank tables + 128-bit mirror Zobrist TT key, incremental | 19-exact-depth9 | false | false | 391,866 | 0.531 | 738,298 | n/m |
| zobrist | 2026-12-30 | same (baseline same session: depth9 0.673, depth12 50.067) | 19-exact-depth12 | false | false | 50,255,097 | 31.559 (1 run) | 1,592,422 | n/m |
| attacked | 2026-12-30 | outward is_attacked (rays + neighbour/knight) | 19-exact-depth9 | false | false | 391,866 | 0.318 | 1,233,254 | n/m |
| attacked | 2026-12-30 | same | 19-exact-depth12 | false | false | 50,255,097 | 19.898 (1 run) | 2,525,623 | n/m |
| no-sort (rejected) | 2026-12-30 | skip attacker sort in exact search | 19-exact-depth12 | false | false | 56,344,725 (+12%) | 19.434 (1 run) | 2,899,268 | n/m |
| move-pack | 2026-12-30 | Move packed in u32 (equal-score sort order shifts nodes slightly) | 19-exact-depth9 | false | false | 389,739 | 0.312 | 1,249,014 | n/m |
| move-pack | 2026-12-30 | same | 19-exact-depth12 | false | false | 50,173,318 | 18.179 (1 run) | 2,759,987 | n/m |
| kings | 2026-12-30 | king squares threaded, no per-node board scans; bench prints table size | 19-exact-depth9 | false | false | 389,739 | 0.251 | 1,553,748 | table 133,918 |
| kings | 2026-12-30 | same | 19-exact-depth12 | false | false | 50,173,318 | 16.552 (1 run) | 3,031,181 | table 6,571,239 |
| depth0 | 2026-12-30 | depth-0 exact shortcut, no TT get/store except proven-0; leaves no longer poison repetition cleanliness | 19-exact-depth9 | false | false | 386,729 | 0.133 (median of 3; same-session baseline 0.275) | 2,912,870 | table 78,806 |
| depth0 | 2026-12-30 | same | 19-exact-depth12 | false | false | 23,024,117 | 14.299 (1 run; same-session baseline 16.771, nodes 50,173,318) | 1,610,174 | table 1,213,307 |
| nifu-scan | 2026-12-30 | pawn-file scan only when a pawn is in hand | 19-exact-depth9 | false | false | 386,729 | 0.126 (median of 5) | 3,061,413 | table 78,806 |
| nifu-scan | 2026-12-30 | same | 19-exact-depth12 | false | false | 23,024,117 | 13.410 (1 run) | 1,716,885 | table 1,213,307 |
| open-addr TT (rejected) | 2026-12-30 | linear-probing BoundTable replacing HashMap; same nodes | 19-exact-depth9 | false | false | 386,729 | 0.139 median vs 0.130 HashMap same session | 2,780,000 | table 78,806 |
| open-addr TT (rejected) | 2026-12-30 | same; load 0.5 also slower (0.139) | 19-exact-depth12 | false | false | 23,024,117 | 13.63-13.93 vs 13.50 HashMap same session | 1,690,000 | table 1,213,307 |
| target-tables (rejected) | 2026-12-30 | precomputed step targets + rays replacing file/rank arithmetic in movegen; same nodes | 19-exact-depth9 | false | false | 386,729 | 0.137 median of 5 vs 0.129 baseline same session | 2,820,000 | table 78,806 |
| target-tables (rejected) | 2026-12-30 | same | 19-exact-depth12 | false | false | 23,024,117 | 13.169 vs 13.162 baseline same session | 1,748,306 | table 1,213,307 |
| king-escape | 2026-12-30 | depth-0 gote nodes (18.0M of 23.0M at depth12) answer legal-move existence by early-exit king escape instead of full movegen; store() moved solver.rs to tt.rs for the 300-line pin | 19-exact-depth9 | false | false | 386,729 | 0.133 median of 5 | 2,906,795 | table 78,806 |
| king-escape | 2026-12-30 | same | 19-exact-depth12 | false | false | 23,024,117 | 4.794 (1 run; same-session baseline 13.162) | 4,803,119 | table 1,213,307 |
| hash-skip | 2026-12-30 | parents at depth 1 skip hash_after for depth-0 children; proven-0 key computed lazily in the rare mate case | 19-exact-depth12 | false | false | 23,024,117 | 4.509 (1 run) | 5,106,683 | table 1,213,307 |
| depth1-no-sort | 2026-12-30 | exact depth-1 sente nodes skip scoring and sort; children are leaves (+83 nodes: mate-in-1 found later in raw order) | 19-exact-depth9 | false | false | 386,729 | 0.126 median of 5 | 3,065,388 | table 78,806 |
| depth1-no-sort | 2026-12-30 | same | 19-exact-depth12 | false | false | 23,024,200 | 4.392 (1 run) | 5,242,165 | table 1,213,307 |
| drop-empties | 2026-12-30 | drop generation iterates empty squares collected in the board scan (nifu files in the same scan), move order unchanged | 19-exact-depth12 | false | false | 23,024,200 | 4.177 then 4.264 (1 run each; shared-CPU noise rising, depth9 median drifted 0.126 to 0.142 in the same period) | 5,512,421 | table 1,213,307 |
| board-attack (rejected) | 2026-12-30 | has_king_escape on a reused board copy instead of apply() clone per neighbour | 19-exact-depth12 | false | false | 23,024,200 | 4.182-4.336 vs 4.228 HEAD same session | 5,500,000 | table 1,213,307 |
| attack-tables (rejected) | 2026-12-30 | step/slide attack tables replacing piece_attacks in is_attacked; same nodes, tests green | 19-exact-depth12 | false | false | 23,024,200 | 4.73-4.82 vs 4.09-4.25 HEAD same session (alternating A/B, 3 pairs) | 4,800,000 | table 1,213,307 |
| coord-hoist | 2026-12-30 | king/sente coordinates hoisted out of scoring and legality loops, defender nearest-distance early exit at 1; same nodes | 19-exact-depth12 | false | false | 23,024,200 | 9.21 median vs 9.91 HEAD same session (alternating A/B, 3 pairs, shared-CPU load after VM restart; absolute secs not comparable to earlier rows) | 2,500,000 | table 1,213,307 |
| sente-no-sort (rejected) | 2026-12-30 | exact sente nodes at every depth skip scoring and sort, raw move order (retest after king-escape and coord-hoist); tests green | 19-exact-depth12 | false | false | 23,437,877 (+1.80% vs 23,024,200 HEAD) | 9.686 median vs 9.751 HEAD same session (alternating A/B, 3 pairs, shared-CPU load; pair wins 1 of 3) | 2,420,000 | table 1,213,418 |
| movegen-coord-hoist (rejected) | 2026-12-30 | piece coordinates/zone hoisted in pseudo_moves_into, empty file/rank arrays for drops, rank-based zone/dead helpers; same nodes, tests green, clippy has 16 pre-existing warnings | 19-exact-depth12 | false | false | 23,024,200 | 9.654 median vs 9.440 HEAD same session (alternating A/B, 3 pairs, slower in all 3, shared-CPU load) | 2,385,000 | table 1,213,307 |
| depth1-nostore (rejected) | 2026-12-30 | skip TT store at depth 1 (predecessor WIP, recovered and A/B tested); depth-1 bounds do serve repeat depth-1 and deeper queries | 19-exact-depth12 | disproven | disproven | 26,790,197 (+16.4% vs 23,024,200 HEAD) | 9.92 median vs 9.17 HEAD same session (alternating A/B, 3 pairs, slower in all 3) | 2,700,563 | table 721,443 vs 1,213,307 |
| soundness-outcome | 2026-12-30 | proven/disproven/unknown outcomes; limited failures store no disproof; KOMAOCHI3 checkpoints, v2 disproofs dropped on load; exact search unchanged | 19-exact-depth12 | disproven | disproven | 23,024,200 (unchanged) | see commit | | table 1,213,307 |

| clear-all cap (baseline) | 2026-12-30 | HashMap table cleared whole at capacity 262,144 entries | 19-exact-depth12-cap256k | disproven | disproven | 74,219,621 | 28.506 (median of 3) | 2,603,632 | table 177,868 after last clear |
| bucket TT | 2026-12-30 | fixed 4-entry buckets, depth-preferred in-bucket replacement, half-load growth to capacity; no whole-table clear | 19-exact-depth12-cap256k | disproven | disproven | 38,748,668 (-47.8% vs clear-all) | 14.569 (median of 3, -48.9%) | 2,659,692 | table 262,144 (full) |
| bucket TT | 2026-12-30 | same, uncapped; bucket collisions evict some bounds inside capacity (three-quarter load: 24,240,032 nodes; quarter load: 23,049,187 nodes but 10.195 s) | 19-exact-depth12 | disproven | disproven | 23,285,770 (+1.14% vs HashMap 23,024,200) | 9.946 (1 run; HashMap same session 9.692) | 2,341,260 | table 1,141,751 |

Historical cand8/restrict rows above record `false`: that is
a limited-search failure, now reported as unknown. It was
never a disproof.
| strategy-extract-verify | 2026-12-30 | candidate-limited (CAND=1) extraction in attacker-score order + independent every-defence verification; branching fixture, 2 king replies | proven | proven | 18 | <0.001 (median of 3) | | table 5 |
| bucket-index | 2026-12-30 | bucket index is the raw xor of the Zobrist words, no finaliser mix (keys already uniform); alternating A/B, 3 pairs, variant wins 2 | 19-exact-depth12 | disproven | disproven | 23,285,557 (-213) | 9.695 median vs 9.851 HEAD same session | 2,401,000 | table 1,141,676 |
| tt-upsert (rejected) | 2026-12-30 | single bucket scan on store (merge/fill/evict in one pass, growth only for new keys); same nodes, tests green except the 300-line pin (tt.rs 325) | 19-exact-depth12 | disproven | disproven | 23,285,557 | 10.166 median vs 10.049 bucket-index same session (alternating A/B, 3 pairs) | 2,290,000 | table 1,141,676 |
| class-bound | 2026-12-30 | class-relative limited bounds in TT and KOMAOCHI4 checkpoints; reused only inside containing class; exact search never reads them | 19-nocap-depth10 | unknown | unknown | 2,259,407 (predecessor 21.0M, table 0) | 5.442 median of 3 | 414,000 | table 125,343 |
| class-bound | 2026-12-30 | same, one depth pair deeper, checkpointed | 19-nocap-depth12 | unknown | unknown | 22,871,838 | 56.737 (1 run) | 403,000 | table 1,122,052 |
| nocap-fastpath | 2026-12-30 | allows_defender_capture allocation-free bare-king scan (8 neighbours, defended check) instead of legal_moves Vec per sente move | 19-nocap-depth10 | unknown | unknown | 2,259,407 (identical) | 1.439 median of 3 (was 5.442) | 1,570,000 | table 125,343 |
| nocap-fastpath | 2026-12-30 | depth14 resumed from KOMAOCHI4 checkpoint after /tmp tmpfs (512M) filled and killed first run at ~540s; checkpoint must live on disk, not tmpfs | 19-nocap-depth14 | unknown | unknown | 47,437,598 resumed run | 42.340 resumed run | 1,120,000 | table 9,075,594 |
| candidate-bound | 2026-12-30 | candidate failure memoises as identical-class bound (mirror-canonical selection, total-order tie-break, path penalty removed, KOMAOCHI5); candidate set changed, not a pure ablation vs the 841,967-node baseline | 19-cand8-depth16 | unknown | unknown | 872,309 | 42.801 median of 3 | 20,380 | table 180,889 |
| rank-plumbing | 2026-12-30 | candidate stage two reuses reply buffers, threads king squares into movegen/evaluate (no per-reply king rescan); scores and nodes identical; alternating A/B, 3 pairs, variant wins 3, nocap depth16 search running concurrently | 19-cand8-depth16 | unknown | unknown | 872,309 (identical) | 17.246 median vs 18.355 baseline same session (-6.0%) | 50,581 | table 180,889 |
| nocap-cand8-d18 | 2026-12-30 | resumed from retained KOMAOCHI5 checkpoint (table 214,113) after rank-plumbing; completed, not aborted; nocap depth16 search running concurrently | 19-nocap-cand8-depth18 | unknown | unknown | 2,209,232 resumed | 42.208 (1 run, under load) | 52,341 | table 645,021 |
| nocap-depth16 (aborted) | 2026-12-30 | checkpointed, node cap 3B; runtime restart killed first run at 25m, resumed 15m, table at 20M capacity evicting (checkpoint 536.6MB barely growing), stopped by judgement | 19-nocap-depth16 | unknown | unknown (aborted) | >40m total, nodes uncounted across restarts | | | checkpoint retained at ~/workspace/tmp/komaochi/nocap16.ckpt |
| eval-split | 2026-12-30 | evaluation split into material base + king confinement; ranking reuses base across king replies (capture delta exact), close-range scan is the radius-4 diamond; scores and nodes identical, unit test pins split vs whole on a 400-ply walk | 19-cand8-depth16 | unknown | unknown | 872,309 (identical) | 23.713 median of 3 vs 26.334 same session (-10.0%) | 36,786 | table 180,889 |
| cand-width probes | 2026-12-30 | upper-bound probes by candidate width, checkpointed on disk; width matters more than depth alone: greedy top-1 policy fails even at depth 40 in 277 nodes (escape/repetition line), top-2 exhaustive at depth 32 | 19-cand1-depth40 / 19-cand2-depth32 / 19-cand4-depth22 | unknown | unknown | 277 / 170,135 / 306,190 | 0.108 / 31.169 / 30.791 (1 run each, pre eval-split) | | table 270 / 117,822 / 90,853 |
| fixed-prefix probes | 2026-12-30 | published sequence, first k shitate moves fixed, tail exhaustive vs every uwate reply (strategy20 TARGET/FIXED_COUNT); fixed class only, failure is not a DTM disproof | 19-fixed18-k8/k7/k6/k5 | unknown | unknown (class fails) | 824 / 31,886 / 899,293 / 10,515,096 | k5 81.126 (1 run) | | strategy entries 212 / 254 / 593 / 31,072 |
| fixed-prefix probes | 2026-12-30 | same at target 16 | 19-fixed16-k7/k6/k5 | unknown | unknown (class fails) | 1,241 / 52,346 / 830,903 | | | strategy entries 188 / 161 / 1,064 |
| guided18 | 2026-12-30 | exact ONLY depth18, GUIDE=published 8 moves (ordering only), node cap 100M, checkpoint every 10M on disk; aborted at cap, checkpoint retained ~/workspace/tmp/komaochi/guided18.ckpt | 19-guided-depth18 | unknown | unknown (aborted) | 100,000,000 | 88.273 (1 run) | 1,132,830 | table 4,452,936, checkpoint 136MB |
| guide variants | 2026-12-30 | fixed-prefix class, 7 fixed moves + exhaustive tail, target 18: tokin 6c/8c/6b/8b, bishop 7th, pawn-first, 6-file, 5-file (+tokin-side) all fail; 6-file/5-file/tokin-6c also fail at target 20 tail 5 | 19-fixed18-variants | unknown | unknown (class fails) | 25,225-48,880 at 18; 470,629 / 531,988 / 712,669 at 20 | 0.08-0.25 each at 18 | | published 7-file geometry is load-bearing |
| cand16-d18 | 2026-12-30 | candidate width 16 at depth 18, node cap 3M, checkpoint every 500k on disk; aborted at cap, checkpoint retained ~/workspace/tmp/komaochi/cand16-d18.ckpt | 19-cand16-depth18 | unknown | unknown (aborted) | 3,000,000 | 171.700 (1 run) | 17,472 | table 331,604, checkpoint 11MB |
| guided18 bench | 2026-12-30 | formal bench case for guided exact depth 18 (published 8 moves ordering only), node cap 10M; aborted at cap, unknown is the pinned expectation | 19-guided-depth18-cap10m | unknown | unknown (aborted) | 10,000,000 | 14.530 (median of 3) | 688,253 | table 430,253 |
| stats-log | 2026-12-30 | measurement counters: rep_prunes=79,425, dirty-dropped disproof stores at depth>=4 = 101,252, gote-hand-nonempty nodes 20,012 of 23,285,557 (0.086%, hand-dominance not worth it) | 19-exact-depth12 | disproven | disproven | 23,285,557 (unchanged) | 10.202 (1 run, shared load) | 2,282,342 | table 1,141,676 |
| dirty-depth | 2026-12-30 | table lookup before path repetition check; result carries shallowest tainting path index, level k stores iff dirty >= k (was: any prune in subtree blocked every ancestor store); rep_prunes 79,425 -> 4,041, dirty-dropped ge4 101,252 -> 5,607 | 19-exact-depth12 | disproven | disproven | 21,084,547 (-9.45% vs 23,285,557) | 9.019 (1 run) | 2,337,798 | table 1,148,613 |
| tt-strength | 2026-12-30 | strength() was inverted (proven-0 scored 48, evicting disproven-14); now plain bound depth both sides, 3 cost-preferred slots + 1 always-replace | 19-exact-depth12 | disproven | disproven | 21,048,184 (-0.17% vs 21,084,547) | 8.743 (1 run) | 2,407,510 | table 1,150,828 |
| tt-strength | 2026-12-30 | same, under capacity pressure | 19-exact-depth12-cap256k | disproven | disproven | 29,370,230 (-24.5% vs 38,891,705 same session) | 18.333 (1 run) | 1,602,056 | table 262,143 |
| depth1-nostore (rejected again) | 2026-12-30 | skip TT store at depth<=1, retested after dirty-depth + tt-strength | 19-exact-depth12 | disproven | disproven | 25,178,240 (+19.6% vs 21,048,184) | 9.686 (1 run) | 2,599,457 | table 702,837; cap256k also worse (31,858,397 vs 29,370,230); reverted |
| axis-shuttle | 2026-12-30 | defender king shuttle {5a,5b} ordered first (AXIS=1 default; AXIS=0 off, AXIS=2 {5b,5c}); commutative sente sequences merge in TT | 19-exact-depth12 | disproven | disproven | 13,697,891 (-34.9% vs 21,048,184 AXIS=0; AXIS=2: 21,957,117, worse) | 5.705 (1 run) | 2,400,920 | table 741,481 |
| axis-shuttle | 2026-12-30 | same, depth14 exact disproof re-run checkpointed (was 1,828,256,838 nodes / 1721s before dirty-depth, tt-strength, axis) | 19-exact-depth14 | disproven | disproven | 113,026,884 | 54.383 (1 run) | 2,078,000 | table 5,754,253 |
| lto+ray | 2026-12-30 | release lto=fat/codegen-units=1/panic=abort; is_attacked ray first-piece kind test (no piece_attacks rescan); uchifuzume depth<1 exact + has_king_escape before reply generation | 19-exact-depth12 | disproven | disproven | 13,697,891 (identical) | 6.606 (1 run, shared load; wall-clock not comparable) | 2,073,504 | table 741,481 |
| exact16 probe | 2026-12-30 | exact ONLY depth16 (axis default), node cap 300M, checkpoint every 25M on disk; aborted at cap, checkpoint retained ~/workspace/tmp/komaochi/exact16-axis.ckpt (37.8MB, depth>=4 bounds); table 13.3M approaching 16.7M-slot cap, eviction thrash expected on resume | 19-exact-depth16 | unknown | unknown (aborted) | 300,000,000 | 202.369 (1 run, shared load) | 1,482,000 | table 13,311,919 |
| mate1-analytic | 2026-12-30 | exact mate-in-1 by escape-square coverage (moved piece / discovered / defended landing), survivors full-verified incl. stalemate; no depth-0 child nodes; tree above depth1 identical | 19-exact-depth12 | disproven | disproven | 2,045,547 (-85.1% vs 13,697,891; depth-0 leaves 11,652,344 eliminated) | 4.799 vs 6.072 MATE1=0 same session (-21%) | 426,271 | table 741,481 |
| axis-multi | 2026-12-30 | multi-anchor shuttle {5a,5b}>{5b,5c}>{5c,5d} (AXIS=3, new default) vs AXIS=1; tt demotion included in both | 19-exact-depth12 | disproven | disproven | 1,957,689 vs 2,054,338 (-4.7%) | 4.559 vs 4.701 (1 run each) | 429,390 | table 681,425 |
| axis-multi | 2026-12-30 | same at depth14, checkpointed | 19-exact-depth14 | disproven | disproven | 15,486,169 vs 17,376,526 (-10.9%) | 38.150 vs 39.803 | 406,000 | table 4,973,288 |
| depth1-nostore (rejected 3rd) | 2026-12-30 | re-ablation after mate1 analytic: skip depth<=1 store | 19-exact-depth12 | disproven | disproven | 2,060,518 (+0.3% vs 2,054,338) | 4.787 vs 4.701 | 430,433 | table 426,475 (smaller but nodes worse; default stays store) |
| exact16 | 2026-12-31 | exact ONLY depth16, TABLE_CAP=67108864, checkpoint every 20M on disk; disproven | 19-exact-depth16 | disproven | disproven | 117,453,782 | 340.024 (1 run) | 345,000 | table 31,829,049 |
| solver-tail fixed5 | 2026-12-31 | fixed-prefix probe with exact solver tail, hardest frontier root first, stops at first exact refutation (root 4/32, king 3b, tail 7 disproven); SFEN-memo tail took 10,515,096 nodes / 81.126 s for the same class failure | 19-fixed5-depth18 | unknown | unknown (class fails) | 138,667 | 0.776 (median of 3) | 178,773 | table 83,806 |
| solver-tail fixed4 | 2026-12-31 | fixed-prefix k=4 at target 18, exact solver tail 9, checkpointed (cap 200M, unused); hardest frontier root first and it refutes the class at once (root 1/37, king 5a, tail 9 disproven) | 19-fixed4-depth18 | unknown | unknown (class fails) | 1,598,863 | 5.3 (1 run, incl. process start) | ~300,000 | checkpoint ~/workspace/tmp/komaochi/fixed4-d18.ckpt |
| exact18 | 2026-12-31 | exact ONLY depth18, TABLE_CAP=134217728, checkpoint every 20M on disk (resumed from depth16 checkpoint copy); disproven, DTM = 20 | 19-exact-depth18 | disproven | disproven | 639,469,883 | 1164.728 (1 run, resumed) | 549,000 | table 127,419,240 |
| checkpoint-best | 2026-12-31 | best move persisted in KOMAOCHI5 trailing u16 (was padding; old files read as none, old readers ignore it); resume A/B, best intact vs zeroed: depth10->12 nodes identical, depth12->14 -503 nodes | 19-exact-depth12/14-resume | disproven | disproven | 1,814,416 both / 14,421,332 vs 14,421,835 | load noise, not claimed | | checkpoint entries 5,474 / 52,286, best nonzero 5,125 / 47,366 |
| killer (rejected) | 2026-12-31 | two killer moves per ply, +40k ordering bonus both sides (uwate-only identical; shitate cutoffs never fire in a disproof) | 19-exact-depth12 | disproven | disproven | 1,966,089 (+0.43% vs 1,957,682) | slower same session | | table 689,922; reverted |
| mate3-analytic (rejected) | 2026-12-31 | analytic mate-in-3 bypassing depth-2/1 nodes like mate_in_1 bypasses depth 0, repetition dirty honoured | 19-exact-depth12 | disproven | disproven | 354,832 | 22.6 vs 3.7 MATE3=0 same session (6x slower: depth-2/1 TT reuse lost) | | table 77,371; reverted |
| bucket-size (rejected) | 2026-12-31 | TT bucket 2 / 8 vs 4 | 19-exact-depth12 | disproven | disproven | 1,938,717 / 1,958,586 vs 1,957,682; cap256k 2,300,542 / 2,058,269 vs 2,092,016 | load-confounded | | bucket 4 kept |
| bench-median | 2026-12-31 | bench prints a median summary row per case (formal row value, no mental arithmetic) | 19-exact-depth12 | disproven | disproven | 1,957,682 (unchanged) | | | |
| hand-dominance (rejected) | 2026-12-31 | HAND_STATS=1 exact search counts nodes whose mirror-canonical board (turn ignored, an upper bound) was first seen with different hands; 0 variant nodes of 1,957,682 counted (0%), uwate-hand nodes 16,483; a Pareto hand-dominance or proof-piece table can never hit in this search, so neither is implemented; counter pinned by a positive-control unit test | 19-exact-depth12 | disproven | disproven | 1,957,682 (unchanged) | 3.547 (1 run, instrumented) | 551,902 | table 681,410 |
| pn-dn ordering (rejected) | 2026-12-31 | df-pn most-proving ordering, pn/dn estimated from child TT bounds (decisive 0/inf, deeper disproof raises pn/lowers dn, proven just past horizon lowers pn/raises dn, unseen neutral; OR smallest pn, AND smallest dn); both-sides strong 1,960,029 (+0.12%), weak/mid 1,963,154, shitate-only 1,964,559, decisive-only and uwate depth>=6 identical to baseline, gap-to-horizon variant best 1,952,718; best variant uwate-only dn at depth>=4 (depth==4 alone identical at depth12) 1,952,403 (-0.27%) and depth14 15,287,992 vs 15,491,176 (-1.31%), but per-move hash+TT lookup duplicates the child probe and most defender children are never searched (cutoff), so wall-clock loses; reverted, ordering unchanged | 19-exact-depth12 | disproven | disproven | 1,952,403 best variant vs 1,957,682 baseline | 4.155 median vs 3.686 baseline same session (alternating A/B, 3 pairs, pair wins 1 of 3, load noisy; depth14 25.039 vs 22.221, 1 pair) | ~470,000 | table 678,343 vs 681,410 |
| lazy-smp | 2026-12-31 | Lazy SMP shared TT: 1024 Mutex shards (no unsafe), helpers diversify by ordering jitter 0..255 only; axis/best-move diversity rejected in-session (+20% total nodes at 4 threads), jitter 64 and 1024 both ~1.91M total nodes vs 1.855M at 256, 256-shard RwLock slower than 1024-shard Mutex, shared table at 1 thread +7% wall vs local (5.055 vs 4.719 median); nodes sum every thread; alternating rotation, 3 rounds, shared-CPU load | 19-exact-depth12 | disproven | disproven | 1,855,582 total at 2 threads (-5.2% vs serial 1,957,682); 1,862,672 at 4 threads (-4.8%) | 5.572 median at 2 threads and 5.386 at 4 vs 7.012 serial same session (-20.5% / -23.2%) | 332,993 | table 686,967 (2 threads) |
| lazy-smp | 2026-12-31 | same, 2 alternating pairs; 2 threads win both pairs, 4 threads lose both (total nodes +4.6% and lock/cache contention on this VM) | 19-exact-depth14 | disproven | disproven | 15,447,965 and 15,445,474 total at 2 threads (-0.3% vs serial 15,491,176); 16,350,701 and 16,056,895 at 4 threads | 36.669 and 30.192 at 2 threads vs 40.188 and 37.871 serial; 41.607 and 40.310 at 4 threads | 421,280 | table 5,210,035 (2 threads); opt-in prove_within_smp / bench THREADS, serial default unchanged, 2 threads recommended here |
| mate1-mask+pin | 2026-12-31 | mate1 bitmask prefilter (static attack/aligned masks, unit-pinned vs step/slide geometry), depth-1 analytic mate-in-1 before ordering, pinned-piece legality filter replacing aligned-with-king apply+check; fmt/clippy/test gates green; alternating A/B 3 pairs vs 2de4192 (exact case filter is harness-only on both sides), variant wins 3 of 3 | 19-exact-depth12 | disproven | disproven | 1,957,682 (identical) | 3.498 median vs 4.922 baseline same session (-28.9%) | 559,651 | table 681,410 |
| 10/fu-sanbyo cases | 2026-12-31 | first formal rows for the next handicaps, exact depth 12; fu-sanbyo nodes match 19-piece but per-node cost is ~2.5x (hand drops in movegen/mate1) | 10-exact-depth12 | disproven | disproven | 1,844,452 | 3.575 (1 run) | 516,001 | table 690,200 |
| 10/fu-sanbyo cases | 2026-12-31 | same | fu-sanbyo-exact-depth12 | disproven | disproven | 1,956,477 | 8.944 (1 run) | 218,738 | table 681,090 |
| king-override (rejected) | 2026-12-31 | king-move legality by is_attacked_override on the destination (origin vacated, no apply copy), plus king-legality rule tests; nodes identical, but alternating A/B 3 pairs loses 2 of 3 at depth12 and 3 of 3 on fu-sanbyo; const-generic specialization of the override test also loses (3.644 median vs 3.404 base, 3 pairs); production reverted to apply+in_check, rule tests kept | 19-exact-depth12 | disproven | disproven | 1,957,682 (identical) | 3.751 median vs 3.579 base same session (+4.8%) | 521,927 | table 681,410 |
| king-override (rejected) | 2026-12-31 | same | fu-sanbyo-exact-depth12 | disproven | disproven | 1,956,477 (identical) | 9.013 median vs 8.720 base same session (+3.4%) | 217,070 | table 681,090 |
| anchor-shortcut | 2026-12-31 | uwate node with a legal axis-shuttle move: anchor first, rest raw, no defender_score/sort/shitate-square scan for children usually never searched (ordering only); scores split to ordering/scores.rs for the 300-line pin; alternating A/B 3 pairs, variant wins 3 of 3 | 19-exact-depth12 | disproven | disproven | 1,957,681 (-1) | 3.007 median vs 3.395 base same session (-11.4%) | 651,046 | table 681,410 |
| anchor-shortcut | 2026-12-31 | same, 2 alternating pairs (defender pawn drops made per-move defender scoring dominate) | fu-sanbyo-exact-depth12 | disproven | disproven | 1,956,477 (identical) | 5.948 median vs 9.009 base same session (-34.0%) | 328,900 | table 681,090 |
| guide-only | 2026-12-31 | legal guide is the sole shitate child (no candidate ranking while guide legal; illegal/absent guide falls through to cand2); class bounds disabled, failure unknown; parallel limited options now propagate and limited parallel failure is unknown | 10-guideonly-depth28-cap2m | unknown | unknown | 296 | 0.031 (median of 3) | 9,694 | table 70; guide class refuted almost immediately, cap unused |
| guide-cand2 | 2026-12-31 | same guide and depth, cand2+guide_admit (up to three shitate moves, two-ply ranking per shitate node); class completes below cap, failure unknown | 10-guide-cand2-depth28-cap2m | unknown | unknown | 296,234 | 18.793 (median of 3) | 15,763 | table 102,907; 1001x guide-only nodes for the same unknown |
| anchor-shortcut | 2026-12-31 | current exact rows re-measured after anchor shortcut (10-piece was pre-anchor, 1 run) | 10-exact-depth12 | disproven | disproven | 1,844,451 (-1 vs pre-anchor) | 1.447 (median of 3) | 1,274,450 | table 690,200 |
| anchor-shortcut | 2026-12-31 | same session re-measure | fu-sanbyo-exact-depth12 | disproven | disproven | 1,956,477 (identical) | 2.919 (median of 3) | 670,337 | table 681,090 |
| king-liberty | 2026-12-31 | king liberty mask (legal king destinations: own-piece blocked, attacked with origin vacated, undefended attacker capturable) replaces per-square neighbour attack test in king_confinement; mask pinned vs legal king moves on a 10-piece walk; exact nodes unchanged (10-exact-depth12 1,844,451) | 10-guide-cand2-depth28-cap2m | unknown | unknown | 224,682 (-24.2% vs 296,234) | 14.876 (median of 3, was 18.793) | 15,104 | table 55,175; adopted for the 10-piece candidate class |
| king-liberty | 2026-12-31 | same, 19-piece candidate row regresses slightly: bare-king positions gain little from exact liberty semantics and pay the override attack test on occupied neighbours too | 19-cand8-depth16 | unknown | unknown | 447,469 (+0.7% vs 444,467 same session) | 7.941 (median of 3 vs 6.805 1 run) | 56,352 | table 93,475; regression recorded, not hidden |
| re-ablation wiring | 2026-12-31 | bench ablation toggles (AXIS/MATE1/NOSTORE1/BEST/THREADS) now shared by 19/10/fu exact, 19-cand8 and 10-guide cases via apply_ablation/prove helpers; defaults unchanged, base rows identical | 10-exact-depth12 | disproven | disproven | 1,844,451 (identical) | 1.264 (median of 3) | 1,459,471 | table 690,200 |
| re-ablation axis | 2026-12-31 | AXIS=0 vs default multi-anchor (AXIS=3): axis adoption holds on 10-piece and guide class, weaker on fu-sanbyo nodes but alternating A/B wall-clock base wins 3 of 3 (1.65-1.74 vs 2.11-2.20 after uchifuzume prefilter); AXIS=1: 10-piece +1 node, fu-sanbyo 2,073,148 (+6.0%) | 10-exact-depth12 | disproven | disproven | 2,702,221 AXIS=0 (+46.5% vs 1,844,451) | 3.142 (median of 3) | 859,951 | table 1,196,487 |
| re-ablation axis | 2026-12-31 | same | fu-sanbyo-exact-depth12 | disproven | disproven | 2,025,058 AXIS=0 (+3.5% vs 1,956,477) | 2.150 (median of 3, sequential, load-confounded; alternating A/B above decides) | 941,761 | table 954,358 |
| re-ablation axis | 2026-12-31 | same, guide candidate class (1 run each) | 10-guide-cand2-depth28-cap2m | unknown | unknown | 465,847 AXIS=0 (+107% vs 224,682) | 27.323 (1 run vs 15.065 base) | 17,049 | table 237,070 |
| re-ablation mate1 | 2026-12-31 | MATE1=0: analytic mate-in-1 adoption holds on both handicaps, nodes -85% with it, wall-clock -35%/-20% (depth-0 leaves are cheap) | 10-exact-depth12 | disproven | disproven | 12,169,084 MATE1=0 vs 1,844,451 | 1.933 (median of 3 vs 1.264) | 6,295,750 | table 690,200 |
| re-ablation mate1 | 2026-12-31 | same | fu-sanbyo-exact-depth12 | disproven | disproven | 12,271,902 MATE1=0 vs 1,956,477 | 3.512 (median of 3 vs 2.813) | 3,493,991 | table 681,090 |
| re-ablation nostore1 (rejected again) | 2026-12-31 | NOSTORE1 on all three rows: nodes worse everywhere, table smaller; store-depth1 stays | 10-exact-depth12 | disproven | disproven | 1,848,555 (+0.22%) | 1.289 (median of 3) | 1,434,178 | table 394,185 |
| re-ablation nostore1 (rejected again) | 2026-12-31 | same | fu-sanbyo-exact-depth12 | disproven | disproven | 1,965,247 (+0.45%) | 2.798 (median of 3) | 702,465 | table 392,043 |
| re-ablation nostore1 (rejected again) | 2026-12-31 | same, guide class (1 run) | 10-guide-cand2-depth28-cap2m | unknown | unknown | 228,812 (+1.8% vs 224,682) | 15.358 (1 run) | 14,898 | table 39,723 |
| re-ablation best | 2026-12-31 | BEST=0: TT best-move ordering is node-neutral at depth 12 exact (10 identical, fu +7 nodes) and guide-identical; kept for checkpoint resume, where it measured -503 nodes | 10-exact-depth12 / fu-sanbyo-exact-depth12 / 10-guide-cand2-depth28-cap2m | disproven/disproven/unknown | same | 1,844,451 / 1,956,484 / 224,682 | 1.409 / 2.768 (median of 3) / 14.936 (1 run) | 1,308,976 / 706,781 / 15,043 | table 690,200 / 681,103 / 55,175 |
| re-ablation lazy-smp | 2026-12-31 | THREADS=2: no wall-clock win on 10-piece under shared-CPU load, fu-sanbyo -10.6% sequential median; total nodes +0.7% / -2.5%; serial default stays, 2 threads opt-in | 10-exact-depth12 | disproven | disproven | 1,857,459 total | 1.280 (median of 3 vs 1.264 serial) | 1,450,997 | table 790,270 |
| re-ablation lazy-smp | 2026-12-31 | same | fu-sanbyo-exact-depth12 | disproven | disproven | 1,906,909 total | 2.515 (median of 3 vs 2.813 serial) | 758,069 | table 684,824 |
| uchifuzume-prefilter | 2026-12-31 | purpose-specific pawn-drop legality: only the drop square in front of the opposing king can check, so only it pays apply+reply uchifuzume test (other pawn drops skip both); nodes identical everywhere, alternating A/B 3 pairs | fu-sanbyo-exact-depth12 | disproven | disproven | 1,956,477 (identical) | 1.670 median of 3 alternating runs vs 2.882 old (-42.1%) | 1,171,386 | table 681,090 |
| uchifuzume-prefilter | 2026-12-31 | same, alternating A/B 3 pairs: neutral where hand pawns are rare | 10-exact-depth12 | disproven | disproven | 1,844,451 (identical) | 1.397 median vs 1.404 old | 1,320,579 | table 690,200 |
| uchifuzume-prefilter | 2026-12-31 | same, alternating A/B 2 pairs | 10-guide-cand2-depth28-cap2m | unknown | unknown | 224,682 (identical) | 14.762/14.908 vs 15.324/15.194 old | ~15,100 | table 55,175 |
| drop-mask (rejected) | 2026-12-31 | drop targets as u128 bitboard (empty/nifu-file/dead masks, dead masks precomputed per owner/kind after a runtime const-fn call measured slower); nodes identical, alternating A/B 3 pairs vs pre-drop-mask base, variant loses 3 of 3 | fu-sanbyo-exact-depth12 | disproven | disproven | 1,956,477 (identical) | 1.870 median vs 1.735 base same session (+7.8%) | 1,046,434 | table 681,090; reverted |
| drop-mask (rejected) | 2026-12-31 | same, alternating A/B 3 pairs, variant loses 2 of 3 | 10-exact-depth12 | disproven | disproven | 1,844,451 (identical) | 1.460 median vs 1.426 base same session (+2.4%) | 1,262,963 | table 690,200; reverted |
| d143a83 | 2026-12-31 | 10-piece mate32 probe, thresholds declared before the run: same guide-cand2+guide_admit class and guide as depth28, node cap 2,000,000, checkpoint every 25,000 nodes, cut off at the cap or 240 s as unknown; class completes below the cap (aborted false), so the limited failure is unknown, never a disproof; nodes x4.68 vs depth28 (224,682) for +4 plies | 10-guide-cand2-depth32-cap2m | unknown | unknown | 1,051,773 | 69.883 (1 run) | 15,050 | table 307,534 |
| quoted-guide-cand2 | 2026-12-31 | 10-piece mate32 probe with only the quoted guide admitted (GUIDE=2h7h,7g7f,7f7e,7h7f,7h7f,7e7d: 76R duplicated so it is admitted whether or not the conditional capture consumed a shitate ply, then 74P as candidate; no invented guide move), CAND=2 GUIDE_ADMIT, node cap 2,000,000, checkpoint every 25,000 nodes at ~/workspace/komaochi-checkpoints/10-quoted-cand2-d32.ckpt; class completes below cap (aborted false), limited failure is unknown, never a disproof; +29.9% nodes vs the discarded invented-guide class (1,051,773), so the quoted guide alone does not close mate32 at cand2 | 10-quoted-guide-cand2-depth32-cap2m | unknown | unknown | 1,366,129 | 80.601 (1 run) | 16,949 | table 484,441 |
| quoted-guide-cand3 | 2026-12-31 | 10-piece mate32 probe, same quoted guide as cand2 row (GUIDE=2h7h,7g7f,7f7e,7h7f,7h7f,7e7d), CAND=3 GUIDE_ADMIT, resumed from retained checkpoint (251,596 entries) at ~/workspace/komaochi-checkpoints/10-quoted-cand3-depth32.ckpt, node cap 4,000,000, checkpoint every 25,000 nodes; cap reached (aborted true), so unknown, never a disproof; cand3 class does not close mate32 within 4M resumed nodes vs cand2 completing unknown at 1,366,129, checkpoint retained for resume | 10-quoted-guide-cand3-depth32-cap4m-resumed | unknown | unknown (aborted) | 4,000,000 resumed | 249.988 (1 run) | 16,001 | table 1,829,592 |
| quoted-guide-alt74-cand2 | 2026-12-31 | 10-piece mate32 probe, alternative pattern admitted instead of 76R first: GUIDE=2h7h,7g7f,7f7e,7e7d,7e7d,7h7f (74P duplicated so it is admitted whether or not the conditional capture consumed a shitate ply, then 76R), CAND=2 GUIDE_ADMIT, node cap 2,000,000, checkpoint every 25,000 nodes at ~/workspace/komaochi-checkpoints/10-alt74-cand2-d32.ckpt; class completes below cap (aborted false), limited failure is unknown, never a disproof; +6.4% nodes vs the quoted-guide cand2 class (1,366,129), so 74P-before-76R does not close mate32 at cand2 either | 10-alt74-guide-cand2-depth32-cap2m | unknown | unknown | 1,453,494 | 86.676 (1 run) | 16,770 | table 513,341 |
| quoted-guide-sideways-cand2 | 2026-12-31 | 10-piece mate32 probe, quoted guide plus rook-sideways-then-promote admitted after 76R/74P (GUIDE=2h7h,7g7f,7f7e,7h7f,7h7f,7e7d,7f6f,6f6c+), CAND=2 GUIDE_ADMIT, node cap 2,000,000, checkpoint every 25,000 nodes at ~/workspace/komaochi-checkpoints/10-quoted-sideways-cand2-d32.ckpt; class completes below cap (aborted false), limited failure is unknown, never a disproof; +36.1% nodes vs the quoted-guide cand2 class (1,366,129), so admitting 76R-66R-63R+ does not close mate32 at cand2 either; separate short rollout (SEEDS=2000, depth32, no guide) found an 18-ply cooperative mate line in 286/2000 seeds, pv 5a5b 5g5f 4c4d 5f5e 5c5d 5e5d 6c6d 7g7f 2c2d 8h4d 9c9d 4d5c+ 5b6a 5c6c 6a5a 5d5c+ 5a6a 6c6b, which is a single line, not a strategy and not guide-based | 10-quoted-sideways-guide-cand2-depth32-cap2m | unknown | unknown | 1,858,837 | 107.047 (1 run) | 17,365 | table 725,289 |
| quoted-guide-sideways5-cand2 | 2026-12-31 | 10-piece mate32 probe, quoted guide plus rook sideways to the 5-file then promote admitted instead of 74P (GUIDE=2h7h,7g7f,7f7e,7h7f,7h7f,7f5f,5f5c+: 76R duplicated so 56R/53R+ align whether or not the conditional capture consumed a shitate ply), CAND=2 GUIDE_ADMIT, node cap 2,000,000, checkpoint every 25,000 nodes at ~/workspace/komaochi-checkpoints/10-quoted-sideways5-cand2-d32.ckpt; class completes below cap (aborted false), limited failure is unknown, never a disproof; -42.5% nodes vs the quoted-guide cand2 class (1,366,129) and -57.7% vs the 6-file sideways class (1,858,837), so 56R-53R+ is the cheapest guide class so far but does not close mate32 at cand2 | 10-quoted-sideways5-guide-cand2-depth32-cap2m | unknown | unknown | 785,536 | 45.028 (1 run) | 17,445 | table 164,537 |
| quoted-guide-sideways5-cand2-d34 | 2026-12-31 | same class as the sideways5 depth32 row, target depth 34, node cap 2,000,000, checkpoint every 25,000 nodes at ~/workspace/komaochi-checkpoints/10-quoted-sideways5-cand2-d34.ckpt; class completes below cap (aborted false), limited failure is unknown, never a disproof; x2.22 nodes vs depth32 for +2 plies, so this class mates neither within 32 nor within 34, and depth36 extrapolates near 3.9M nodes | 10-quoted-sideways5-guide-cand2-depth34-cap2m | unknown | unknown | 1,740,586 | 99.148 (1 run) | 17,555 | table 426,228 |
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
