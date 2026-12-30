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
