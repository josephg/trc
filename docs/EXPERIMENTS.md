# Experiment log

The folders `experiments/` and `baseline/`, which this and other pages name, are no longer in the tree: `git show 69614be79:experiments/..` has them.

Machine: M1 Pro (8P+2E), 16 GB, macOS 27. `m1` = 1M code lines / 1.52M physical lines / 55 MB; `k100` = 1/10 of that.
Times are minima over interleaved runs, in ms, with other agents loading the machine (load average 4-6), so treat
differences below ~3% as noise. "1T/8T" = one/eight threads. All figures are end to end: source file in, signed executable out.

| # | Change | m1 1T | m1 8T | Verdict |
|---|---|---|---|---|
| 0 | First working version: fused token->IR body pass, forward codegen, 4-byte tokens, byte-loop lexer | 332 | 182 | baseline |
| 1 | Parallel lexing with cross-chunk bracket stitching | 314 | 101 | keep |
| 2 | SIMD (NEON) bitmap lexer: token-start bits, identifier length by count-trailing-zeros | 293 | 100 | keep; lexing 96 -> 79 at 1T, 20.5 -> 19.0 at 8T |
| 3 | Symbol table 6x denser (retry with a larger one if it fills) | 311 vs 313 | 95 vs 99 | keep; within noise, less memory |
| 4 | Map the source file over a zero-padded reservation instead of reading it | 309 vs 313 | 80 vs 94 (with 5) | keep; read phase 6.8 -> 0.35, lexer unaffected |
| 5 | Function signatures in parallel (const-dependent ones deferred to a serial pass) | same | sigs 16.8 -> 13.4 | keep; was limited by the type-table lock |
| 6 | Per-worker direct-mapped cache in front of the locked type table | 307 | 74 | keep; bodies 29.7 -> 27.0 |
| 7 | String literals laid out by first use in code order | - | - | keep; output is now byte-identical for every `-j`, and dead strings disappear |
| 8 | Signatures publish parameter lists once per 256 functions rather than one atomic bump each | - | fnsigs 5.6 -> 1.6 | keep; lesson: one contended counter on a line shared with hot read-only pointers cost 3.5x |
| 9 | Per-worker name lookup cache | 312 vs 315 | 68.4 vs 69.1 | keep; sigs 10.1 -> 8.4, bodies -2..5% |

## 10. Cost model for monomorphisation (decides how generics are built)

Redoing one phase 4 extra times per function on `k100`, 1T (body pass 17.66 ms in total):

| | ms per extra pass |
|---|---|
| parse + check + IR (`fx`) | 7.6 |
| codegen (`cg`, including a copy of the IR) | 3.7 |
| left over in the first pass: cold branches and caches | 6.4 |

An instance costs ~11.3 if a generic body is recompiled from tokens (C++ template style) and ~3.7 if the body is
checked once and only codegen runs per instance: 3x cheaper. Chosen: one IR per generic body, `T` opaque and held in
memory, plus a per-instance type substitution at codegen. This also resolves methods from the bounds, as Rust requires.

The left-over third says the first pass is limited by mispredicted branches and cold data more than by work done.

## 11. Fused core against a conventional compiler

`baseline/` is a separately written control: tokens -> Box/Vec AST -> resolve -> typecheck -> memory-operand IR -> naive
codegen, one thread, same language, same linker design. Wall time in ms, minimum of 7 interleaved process runs:

| | baseline | core 1T | core 8T |
|---|---|---|---|
| k10 | 9.2 | 6.7 | 5.1 |
| k100 | 63.4 | 32.3 | 14.2 |
| m1 | 626 | 302 | 80 |

2.1x on one thread while also doing register allocation (code is about half the size); 7.8x on eight.

## 12. Generics through one shared IR (choice made in 10)

Generic fns, structs, enums and inherent impls work. Cost to non-generic code on `m1`, minimum of 5 interleaved runs:
1T 305 -> 302 ms (no change). 8T 88 -> 97 ms, but at load average ~8 with medians 100 -> 110: **unresolved, re-measure on a
quiet machine**. No generic-heavy workload exists yet, so the predicted 3x cheaper instances are still a prediction.

Note: `m1` was re-frozen after experiment 1; the current file has 1,571,529 lines (55 MB), not 1.52M.

## 13. Fuzz failures: what they say about the design

Seven root causes fixed (731674e..bdf1af5), three of them silent miscompiles or a compiler hang. Most lie in two mechanisms: look-ahead
scans over raw tokens (`stmt_end`, `reshaped`, comma scans) and expected types or destinations pushed down too far. Cost on the loaded M1, `-j 1`:
m1 286.3 -> 291.8 ms, instructions level; output of m1 and k100 byte-identical. Within noise in total, but `bodies` was 2-4% slower in each comparison.

Look-ahead scans were also suspected of going quadratic on nested code. They do not for the three shapes tried (else-if chains to 4,000 arms,
nested `if` and parentheses to depth 400): ns/token falls or stays flat, because bracket distances make each skip O(1).

## 14. Cost of a generic instance, measured (tests the prediction in 10)

`minigen --profile generics` against the same program written out by hand; 3 seeds, `-j 1`, loaded M1, **preliminary**. An extra instance is
~1.5x cheaper than hand-written code in the body pass (1.9 against 2.8 us) and ~2x end to end, not 3x. With one instance per body the generic
form is ~1.6x **slower** in total (26 against 16 ms on seed 1). Whether that is the shared-IR design or its implementation is open.

## 15. `leaf`: a quiet x86-64 machine, and what its counters say

`leaf` (Ryzen 9 7950X, Linux, idle) runs `core` as a cross-compiler since 43b2935; output is byte-identical to the Mac's. Use
`tools/leaf.sh COMMIT[,COMMIT] k100 m1 -- -n 25 -j 1`. Always pin: at `-j 8`, spanning both CCDs costs 12% on m1. Port at 8ead3a9, minima in ms:

| m1 | -j 1 | 2 | 4 | 8 | 16 (8 cores + SMT) |
|---|---|---|---|---|---|
| total | 259.9 | 147.1 | 89.0 | 61.6 | 53.1 |

`baseline` takes 914 ms there, so `core` is 3.5x faster on one thread. Per token at `-j 1`: ~354 instructions, ~200 cycles, 2.8 branch misses,
7.2 L1i misses (`ic_tag_hit_miss.instruction_cache_miss`; the generic `L1-icache-load-misses` event reads ~30x lower, do not use it).
The kernel takes 12% of cycles (21,496 page faults). L1i is 32 KB there against 192 KB on the M1, so code size may matter more on x86.

**Cost of the fuzz fixes (13), now resolved:** 8ead3a9 (before) against 43b2935 (after), 25 interleaved runs: m1 261.0 -> 264.0 ms (+1.2%, medians
+1.0%), bodies +1.7%; k100 +1.5%. Instructions +0.7%, branch misses +0.1%, L1i misses +8%: the likely cause is more code in the hot path.

## 16. Can one thread be made much faster? (macro-architecture round)

Sources: `docs/research/architecture.md` (prior work), `docs/research/bottlenecks.md` (attribution, design variants), `experiments/footprint`,
`experiments/bottlenecks`. M1 body cycles unless noted.

| Idea | Result | Verdict |
|---|---|---|
| Split front end from codegen, batches of 1-4096 | M1: no gain; Zen 4: at best -0.7%, though L1i misses fall 35% | rejected; L1i misses are cheap |
| Lexer redesigns (three, identical tokens) | all slower | rejected |
| Values in registers + one flat expression loop + cold paths out of line | -8% | not adopted: 1-2 points once PGO is on; code on `worktree-agent-a15b2f31062f0c217` |
| Smaller code (opt-level s, inline limits, outlining) | -0.7% to +5% total | rejected |
| Profile-guided build, source unchanged | -16%; total 284 -> 253 ms at `-j 1`, 73.5 -> 69.7 at `-j 8` | open: owner's decision |
| In-place linking, huge pages (Linux) | Zen 4 m1 -6% total | adopted |

About 340 instructions per token: front end 182, lexer 77, codegen 58. No hot spot. The best demonstrated speed of this design is 65 cycles per body token,
fully warm, against ~95 in sequence. **Nothing tried supports 2x on a cold build**; this is a failure to find it, not a proof that it is impossible.
Section 10's "left-over third" is not explained by instruction-cache misses; branch history is the leading guess, not measured.

## 17. Generics, second round

Generic bodies are exact copies in an arena; every parameter-dependent type sits in one table (`ltres`), so an instance substitutes the table, not the IR; a method's
type arguments come straight from the receiver. 729d017 against d555648 on leaf, 21 runs (25 at `-j 8`), minimum total ms:

| | k100 | m1 | s1-k1 generic | s1-k1 by hand | s1-k8 generic | s1-k8 by hand | k100 -j 8 | m1 -j 8 | s1-k8 generic -j 8 |
|---|---|---|---|---|---|---|---|---|---|
| before | 25.25 | 264.2 | 24.59 | 13.84 | 49.14 | 66.29 | 6.96 | 61.1 | 39.1 |
| after | 24.33 | 247.3 | 18.20 | 13.60 | 35.76 | 63.43 | 7.05 | 61.7 | 17.0 |

One instance per body now costs 1.34x the hand-written form (was 1.78x). `T` always in memory is what remains inherent: ~30% more machine code per instance.

## Decision: the architecture traits are built on

Tokens as the AST, one fused pass per body, one IR, instances by table substitution. Before traits: values whose type is still unknown when emitted, and method tables keyed
by head type constructor. Fallback if look-ahead becomes unmanageable: a tree for the affected constructs only (architecture.md, candidate C).

## 18. Against Go and Clang on the same program

`experiments/go_compare` writes one synthetic program (structs, calls, loops, integer arithmetic; no generics or library) in Mini, Go and C.
M1, one thread, Go 1.26.3 (`compile -c=1`, `GOMAXPROCS=1`), Apple Clang, plain build of `core` at b2e0b12, machine shared (load 4-6). `core` includes linking and signing; the others stop at an object file.

| ms, minimum (empty program subtracted) | core | Go `-N -l` | Go default | Clang `-O0` |
|---|---|---|---|---|
| 2,880 lines | 0.5 | 63 | 70 | 31 |
| 30,333 lines | 8.6 | 729 | 818 | 319 |
| 595,109 lines (nothing subtracted) | 150 | 15,770 | 17,840 | 6,340 |

On its own `go/types` (24,024 lines, `-N -l`, dependencies prebuilt) Go takes 0.81 s, ~30,000 lines/s, much like the synthetic figure. This is not like for like:
Go also emits debug info, stack maps, write barriers and export data and always builds SSA; Mini has no library, macros, borrow checking or drops yet.

## 19. Profile-guided builds, and benchmarks that use them

`tools/pgo.sh` builds an instrumented compiler, runs it on 66 programs (`tests/run`, `panic`, `run_generics`, `run_traits`, and 16 from minigen
with seeds from 9000; never a benchmark input) and builds again. Sources of 23a91b4 (current main), minimum total ms, leaf 21 runs at `-j 1`
and 31 at `-j 8`, M1 21 runs on a shared machine (load 4-5, so its `-j 8` is only indicative):

| | leaf -j 1 plain | PGO | | leaf -j 8 plain | PGO | | M1 -j 1 plain | PGO | | M1 -j 8 plain | PGO |
|---|---|---|---|---|---|---|---|---|---|---|---|
| k100 | 24.73 | 22.61 | -8.6% | 7.32 | 6.86 | -6.3% | 28.49 | 25.78 | -9.5% | 8.32 | 8.11 |
| m1 | 252.1 | 229.5 | -9.0% | 62.4 | 58.9 | -5.7% | 282.2 | 255.3 | -9.5% | 85.8 | 79.6 |
| traits l1-k1-s1 | 16.52 | 14.69 | -11.1% | 6.15 | 5.98 | -2.8% | 18.87 | 16.77 | -11.1% | 11.56 | 10.93 |
| the same by hand | 13.06 | 11.45 | -12.3% | 3.93 | 3.67 | -6.6% | 15.20 | 13.12 | -13.7% | 5.50 | 5.24 |
| traits l2-k1-s1 | 18.18 | 16.33 | -10.2% | 6.98 | 6.93 | -0.7% | 20.03 | 17.89 | -10.7% | 13.94 | 13.48 |
| the same by hand | 14.78 | 12.97 | -12.2% | 4.78 | 4.26 | -10.9% | 17.08 | 14.70 | -13.9% | 6.61 | 6.38 |
| traits l1-k8-s1 | 20.91 | 18.66 | -10.8% | 8.41 | 8.23 | -2.1% | 24.16 | 21.36 | -11.6% | 18.87 | 13.04 |
| traits l2-k8-s1 | 23.08 | 20.76 | -10.1% | 9.57 | 9.37 | -2.1% | 26.33 | 23.53 | -10.6% | 22.66 | 18.77 |

leaf, m1, `-j 1`, user mode, per token: 341 -> 279 instructions (-18%), 179 -> 164 cycles (-8.9%), 2.39 -> 2.46 branch misses.
`baseline` gains about as much (m1 928 -> 851 ms on leaf, 610 -> 571 on the M1; trained on the 34 of 44 programs it accepted), so PGO against
PGO `core` is 3.8x faster on leaf, against 3.7x plain.

**The recent gains hold.** 729d017 -> b2e0b12, both PGO, 25 runs (41 at `-j 8`), first full recipe (44 programs, LTO):

| | k100 | m1 | s1-k1-g | s1-k1-h | s1-k8-g | s1-k8-h |
|---|---|---|---|---|---|---|
| -j 1, plain | 25.45 -> 24.55 | 265.5 -> 249.9 | 24.62 -> 18.18 | 13.98 -> 13.78 | 49.87 -> 36.44 | 66.67 -> 64.08 |
| -j 1, PGO | 23.14 -> 22.38 | 242.1 -> 227.7 | 21.59 -> 15.65 | 11.74 -> 11.65 | 44.96 -> 32.19 | 57.38 -> 55.22 |
| -j 8, plain | 7.23 -> 7.20 | 64.2 -> 63.8 | 11.50 -> 8.82 | 3.65 -> 3.67 | 39.57 -> 17.93 | 14.36 -> 14.45 |
| -j 8, PGO | 6.57 -> 6.65 | 58.1 -> 58.3 | 11.37 -> 8.47 | 3.24 -> 3.22 | 40.28 -> 17.66 | 12.91 -> 13.14 |

**Noise between builds.** Counts of a run at `-j 1` are exact, those of a parallel run are not, and any difference changes the binary. So parallel
runs contribute only functions that serial runs never enter, rounded to powers of two; value profiles are off. Rebuilding then gives the same
binary (6 of 6, and 3 of 3 for the current recipe, on leaf). What remains is chance: other minigen seeds, the same source.

| Spread of `-j 1` medians on leaf | k100 | m1 | generics k1 | generics k8 | traits l1, l2 |
|---|---|---|---|---|---|
| one binary, measured 2-3 times | 0.1% | 0.2% | 0.2% | 0.3% | 0.3%, 0.1% |
| 5 other seeds, full recipe | 0.7% | 0.6% | 1.5% | 1.8% | |
| 4 other seeds, current recipe | 0.4% | 0.3% | | 1.5% | 0.3%, 0.4% |

**Build time.** The two rustc runs are nearly all of it; the training programs are not worth cutting.

| Seconds | instrumented | minigen | programs, training, merge | final | check | total |
|---|---|---|---|---|---|---|
| leaf, first version (44 programs) | 6.2 | 0 | 0.6 | 10.3 | 0.1 | 17 |
| leaf, now (66 programs, traits) | 5.0 | 1.4 (new recipe only) | 0.7 | 8.7 | - | 16 |
| M1, first version (44 programs) | 10.4 | 0 | 3.6 | 16.5 | 1.3 | 32 |
| M1, now (66 programs) | 8.8 | 1.1 | 3.7 | 15.6 | - | 29 |

- Without link-time optimisation in either build, on leaf: 2.5 s less for the instrumented build and the same profile; 2.6 s less for the final
  build and the same speed (within 0.5% on four files). On the M1, 2-3 s less for each; two files the same, one generic file 1.5-2.5% slower, near the noise.
- Turn LTO and debug info off with rustc flags, never with cargo's profile settings. Those are part of the symbol names, so the profile silently fits
  nothing: the final build then takes half the time and is no faster than a plain one. `pgo.sh` stops when LLVM reports functions without a profile.
- Training with several threads changes no timing (under 0.5% at `-j 8`). It is kept, at 4 threads, so that parallel-only code is not treated as cold.
- An old profile saves 5 s but costs 0.8-1.5% two core commits later and 3-6% seven commits later. That counts against newer code, so: not used.
- Builds on cores 8-15 leave timings on cores 0-7 alone. With four builds running, medians move by +0.2% (k100) and +0.6% (m1) at `-j 1`, -0.1% and
  +0.3% at `-j 8`. So builds have their own lock. A comparison of three commits on k100 and m1 took 28 s in all, 14.6 s of it building.

Correctness of the PGO binary (23a91b4): the same bytes as the plain build for all 51 benchmark files at `-j 1` and 8 on the M1, and all tests pass.
For b2e0b12, also all 27 files of that time on leaf.

## 20. A benchmark with traits at real rates
`minigen --profile real`; rates, evidence and remaining misses are in SPEC 13.4. New default inputs: `r30`, `r100`, `r1m` (`bench/inputs/README.md`).

**How much the assumed number of instances matters.** The same 100 k program with `--instances F`. Core of 23a91b4, plain build, `-j 1`, minimum of 25 interleaved
runs on the shared M1 under load (load average 12), so differences under 3% mean nothing.

| F | mean K | fns after instantiation | code lines | total | ns per token | code |
|---|---|---|---|---|---|---|
| 0 | 1.08 | 7,965 | 94.5 k | 36.4 ms | 54.6 | 1.09 MB |
| **1** | 1.90 | 9,519 | 99.6 k | 40.6 ms | 56.9 | 1.40 MB |
| 2 | 3.69 | 13,089 | 110.2 k | 46.9 ms | 58.4 | 1.99 MB |
| 4 | 7.42 | 20,293 | 137.4 k | 66.0 ms | 64.0 | 3.44 MB |

- The file grows with F too, since more instances need more uses, so compare the time per token: doubling K costs 3%, four times K 13%. The measured
  applications have a mean K of 2.5-3.2, between the second and third row. So the choice of K moves the time per token by a few percent. Whether it changes the order of two designs
  was not tested; check with `--instances 2` when a change is about instantiation.
- For orientation, same conditions: r100 40.6 ms against k100 30.7 (56.9 and 42.1 ns per token). r1m 489 ms against m1 341 at `-j 1` (11 runs; 66.3 and 47.0 ns per token), 237 against 113 at `-j 8`.
  r1m gains 2.1x from 8 threads and m1 3.0x. Why is not investigated, and the machine was busy: measure on `leaf` with PGO builds before drawing conclusions.
- The two programs differ in more than traits (nodes per line, calls, literals), so the ratio r100 to k100 is **not** the cost of traits.

**Checks.** rustc accepts all programs, they exit with 0, and core prints the same: 360 programs of 300, 1,500 and 6,000 lines, 25 of 30,000 lines, 50 of 2,000 lines with `--instances` 0 and 3,
and r30, r100, r1m. The four files of the table give the same bytes at `-j 1`, 3 and 8. Output of the older profiles is unchanged (105 hashes).

**Difference between core and rustc found on the way (not fixed):** type arguments on an enum variant imported by name. `enum Opt<T> { None, Some(T) } use Opt::*; let y = None::<u32>;` is accepted by rustc; core says "type
annotations needed". The generator writes `Opt::<u32>::None`.

## 21. Closures and fn values
Design and the rejected alternatives: docs/design/closures.md. All numbers from the M1, which other work shared; not repeated on leaf (29 measures all features together).

Programs without closures, instructions at `-j 1` (minimum of 5), PGO builds trained on equal programs. "main" is 137525b, 23a91b4 plus the fix of the layout race.

| | k100 | m1 | s1-k1-g | s1-k8-g | s2-k4-g |
|---|---|---|---|---|---|
| closures against 23a91b4 | +0.75% | +0.69% | +0.75% | +1.69% | +1.62% |
| of this, main | +0.24% | +0.20% | -0.06% | +0.36% | +0.44% |
| closures against b2e0b12 (before traits) | +0.84% | +0.66% | -3.19% | -2.95% | -2.88% |

Times at `-j 1`, minimum of 21 interleaved runs: m1 250.5 ms (23a91b4), 250.1 (main), 249.6 (closures); 245.2 (b2e0b12) against 249.4 with its smaller
training set. s1-k8-g 33.0, 32.7, 33.0; 33.4 against 32.9. All but b2e0b12 on m1 (+1.7%) are within 0.5%, and all are below the noise of about 3%.

Closures against the same program with capture structs and traits written by hand (`target/bench/closures`), final recipe:

| | k1-s1 | k1-s2 | k1-s3 | k8-s1 | k8-s2 | k8-s3 |
|---|---|---|---|---|---|---|
| instructions | +19.0% | +20.9% | +19.9% | +2.3% | +1.2% | -1.2% |
| time | 11.13 -> 13.28 ms (+19%) | | | 15.06 -> 15.41 ms (+2%) | | |

The closure form has 60% (k1) and 39% (k8) of the lines, so it saves lexing and signatures; the bodies take longer (6.2 -> 9.4 ms for k1-s1).
- The analysis first allocated its tables per closure. Reusing them and merging places as they come saved about 3% (PGO, k1-s1).
- Training on closures (`run_closures`, two minigen programs) gives another 2.2-2.9% on closure code and changes nothing beyond noise elsewhere.
- The comparison with rustc on random closures (sizes of all closures and results) found what hand-written tests had not: captures of patterns, of slices of
  arrays, and of array elements under `move`.

Difference from the output of main: two of 11,167 functions of traits l2-k8-s1 (and similar in r100), because expected types now reach struct literals, so
a struct is built in place instead of copied. All other functions only move. Programs print the same.

## 22. Why programs with traits compiled slowly
Question: l1-k1 (every fn a trait's or bounded by one, one use per instance) took 28% longer than the same program written out by hand. Numbers marked *leaf* and *M1* must not be compared
with each other. Everything PGO unless it says plain; minimum of interleaved runs.

**Where the time went** (leaf, plain, cycle counters around each step, l1-k1-s1; body phase 72 M cycles, by hand 49 M; the other phases are equal).

| M cycles | traits | by hand |
|---|---|---|
| check + IR, non-generic fns | 29.4 (131 per token) | 34.2 (91 per token) |
| check + IR, generic fns | 14.4 (174 per token) | - |
| keep IR | 4.0, half of it page faults | - |
| codegen, non-generic | 9.0 | 14.2 |
| instantiate, codegen of instances | 3.5 + 10.2 | - |

Causes, largest first: bounds proved up to three times (method probe, call, codegen) and each time from scratch; type lists built on the heap and compared with `memcmp`; IR copied per instance;
every inference variable of a generic body substituted again per instance; one unsolved variable per method call that made `finish` scan the whole body.

**The control flatters hand-written code** (inferred). It holds 3-4 near copies of each fn, which the branch predictor learns: 0.49 misses per token (0.32 with 8 copies), against 1.08 in k100, 91 cycles per token against 115.
So equal time is not the target. My estimate of the least for l1-k1 is about 7% above the hand-written form.

**Tried.** Instructions, M1, plain, l1-k1-s1 unless stated.

| Idea | Effect | |
|---|---|---|
| Read kept IR in place, no copy per instance | k1 -0.4% time, k8 -1%, generics k8 -1.4% (leaf) | kept |
| Type lists of up to 8 on the stack, compared by hand | -4% | kept |
| Method probes use the shared selection cache; no variable for a known `Self` | -5% | kept |
| Bounds that are literally in scope, or on known types: no general selection | -1.5% | kept |
| Trait call on a known type goes straight to the impl's fn | -1.5% | kept |
| Kept IR holds each dependent type once, inferred ones resolved | k1 -0.3%, k8 more | kept |
| One block per kept body, larger callee cache, fast path for equal signatures | -0.5% each or less | kept |
| Huge pages for memory filled front to back (Linux) | not measured alone; hurts `-j 8` for tokens, off there | kept |
| Several threads: spin lock, counters on their own cache lines, instances claimed up to 32 at a time | instances 1.90 -> 1.03 ms at `-j 8` (M1) | kept |
| Type table in 16 parts | r1m, `-j 8`: signatures in parallel 10.5 -> 4.3 ms; `-j 1` unchanged | kept |
| Copy the code of an earlier instance with types of the same shape | cycles: traits k8 -1 to -3%, k1 0, generics **+1.5 to +3.5%** | dropped |
| Read impl headers in parallel | r1m, `-j 8`: 1-2 of 125 ms; 35 lines | dropped |
| Force `path_expr` inline | a third of the extra instructions of code without traits, no time | dropped |

**Result** on the M1 (load 3-7; under 3% is noise), against main at 21a80bf (with closures), equal training. Cycles at `-j 1`, ms at `-j 8`.

| | r30 | r100 | r1m | k100 | m1 | l1-k1 | l1-k8 | l2-k1 | l2-k8 | gen k1 | gen k8 | closures k1 | k8 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `-j 1` | -5.3% | -4.0% | -4.5% | +0.9% | +1.1% | -6.8% | -9.4% | -8.2% | -8.1% | -4.0% | -5.6% | -4.2% | -6.2% |
| `-j 8` | | 16.3 -> 11.8 | 154 -> 109 | 8.2 -> 8.0 | 66.9 -> 67.8 | 10.1 -> 7.1 | 16.6 -> 9.9 | | | | 20.9 -> 15.1 | 15.8 -> 7.2 | |

Closures at K=1 need 7% more instructions than by hand, before 15% (plain). Against b2e0b12, before traits, code without traits takes 1.1-1.6% more cycles, closures included.
On leaf, only up to 235700f, against main without closures: l1-k1 14.57 -> 12.97 ms (by hand 11.38 -> 10.79), l1-k8 18.58 -> 16.32, l2-k8 20.64 -> 18.30, gen k1 15.51 -> 13.86, gen k8 31.07 -> 27.62, k100 22.38 -> 22.13, m1 228.9 -> 227.9.
Measured on leaf since, as part of the whole only: 29.

**A race that produced wrong code.** Looking for output that depends on threads, 4 of 4500 parallel compilations of gen-s1-k1 were wrong, also with older compilers: a layout was stored in two parts (see traits.md, "What several workers share").
Two runs per file and thread count, as in `tools/check.sh`, miss that nearly always. ThreadSanitizer reports it in a single run, and found a second, harmless one.

**Left, by expected gain.** Collecting items and imports is serial, 24-28 ms of r1m at any `-j`: a fifth of the time at `-j 8`. Entering impls in the names table: 7-10 ms, serial; it includes one rehash of 2.7 ms. Instance arguments without a tuple when there is only one:
1-2 M cycles of l1-k1 (estimate). A closed list of bounds per impl, kept for all its methods; prefetching the next instances: not estimated.

## 23. Drop
Design, rejected alternatives and costs: docs/design/drop.md. In short: programs without `Drop` pay 0.5-0.6% more instructions (r100, r1m; PGO as shipped);
programs with it compile 4-5% more instructions than the same with clean-up calls by hand, and the result is smaller and as fast. Drop flags for all
tracked values instead of those that need one: code +5 to +10%.
**What tests missed.** The author's and an independent set of tests passed, and some 5,000 random programs, while a value moved on some paths only
lost its own `drop` whenever one of its fields was mentioned. The generator only ever moved values; once it also read, borrowed, matched and
assigned parts, it found that within minutes, and a bug on main without any `Drop`: a `move` closure that calls a method through a reference to part of a captured
variable captured that part twice and changed only one copy (`tests/run_closures/parts_by_reference.rs`). Generate uses of a value, not only its life.
On leaf: 29 (k100 and m1 against b2e0b12; Drop alone was not measured there).
**Checked again at the merge** (b081458, M1, PGO as shipped, minimum of 40 runs, 12 for the large files). Time against main before: r100 +1.8%, r1m +1.8%, k100 +1.7%, m1 +1.4%
at `-j 1`; -0.6%, +0.3%, +0.2%, +1.1% at `-j 8`. Against b2e0b12: **k100 +4.9%, m1 +4.2%** at `-j 1` (limit 5%: used up), +0.8%, +2.9% at `-j 8`.
Drops against clean-up by hand: k1-s1 14.49 against 13.47 ms (+8%), k8-s1 16.26 against 15.31 (+6%) at `-j 1`, but **6.97 against 5.80 (+20%) and 7.86 against 7.00 (+12%) at
`-j 8`**: 0.44 ms of that is lexing (1.59 against 1.15, although it is faster on one thread), the rest bodies. Not explained yet.
r100cd takes 44.5 ms where r100 takes 31.6, for about as many lines, but it also makes 41% more code: 22.6 ns per byte of code in both.

## 24. Macros
Design and rejected alternatives: [design/macros.md](design/macros.md). M1, instructions (user and kernel) at `-j 1`, minimum of several runs; the machine was shared (load 6-10).

**Programs without macros**, PGO against PGO, both trained on what main accepts (350bab9), mean of four sets of training programs:

| | r100 | r1m | k100 | m1 |
|---|---|---|---|---|
| main, million instructions | 261.35 | 2521.5 | 208.33 | 1901.7 |
| with macros | +0.37% | +0.51% | +0.46% | +0.42% |

One training set alone says anything from -0.1 to +1.3%. The aim was 0.3%, the limit 1%. The lexer needs 0.5-0.9% more, the rest is spread over the bodies.
Output is byte-identical to main for the 97 programs of `target/bench` that main compiles, at `-j 1` and `-j 8`.
What helped: shared state of macros behind one box, that of each worker behind another (-0.2%); one comparison instead of two on the path of variables (about -0.5%).
What did not: reading the `!` in the last branch of the lexer (+0.7% of lexing).

**Programs with macros** against the same program expanded by hand, PGO, macro programs in the training set:

| | r100m | k1-s1 | k1-s2 | k1-s3 | k8-s1 | k8-s2 | k8-s3 |
|---|---|---|---|---|---|---|---|
| million instructions | 468.8 | 78.3 | 74.0 | 77.3 | 149.9 | 145.6 | 126.0 |
| by hand | 444.1 | 58.2 | 52.8 | 56.6 | 123.9 | 118.9 | 98.4 |
| | **+5.6%** | +35% | +40% | +36% | +21% | +22% | +28% |

r100m has macros at the rates of real code; time 52.0 against 48.9 ms at `-j 1` (+6%), 17.8 against 15.5 at `-j 8` (+15%: items are expanded by one thread). The `k` programs are a stress test: k1 defines a macro
every 20 lines and uses it about twice, where real code has one definition in 1,100 lines.

The first version that passed all tests needed +18% on r100m and +33 to +66% on the others (plain builds; now +5.6%, +20 to +39%):

| Change | r100m | k1-s1 | k8-s1 |
|---|---|---|---|
| `stringify!` lexed the whole chunk again to find its tokens; now from the closest macro call on | -9.4% | not measured alone | |
| What a name means is remembered per scope; short copies in one loop | -0.6% | -12% with the row above | -8% with the row above |
| Table of names sized for expansions; closing brackets known in advance | -0.5% | 0 | -0.5% |
| Rules with one way to go on need no lists | -0.3% | -0.8% | -1.5% |
| Runs of tokens copied in blocks of 8 | -0.4% | -0.7% | -0.4% |

**Alternatives**, plain builds against the final version:

| Prototype | r100m | k1-s1 | k8-s1 | k8-s2 |
|---|---|---|---|---|
| Copy each body that has macros (lower bound for rewriting) | +0.9% | +0.6% | +0.4% | +0.6% |
| and parse the copy | +1.6% | +1.3% | +1.0% | +0.9% |
| Compile the rules at each call | +4.7% | +18% | +30% | +32% |
| Match twice (what matching costs) | +1.4% | +3.5% | +5.3% | |

**Bugs that only random programs found**: the text of tokens after a bracket that was opened before the closest call was lost (7 of 1,500 programs of `tools/macrofuzz.py`, introduced by the
first change in the table above, unseen by all other tests); `$e:expr` starting with `m!{..}` at the start of a statement was cut in two; a match arm `=> { r }.me(),` was rejected, in main too.

**Checked at the merge** (M1, PGO as shipped, load 7-9). Instructions against main before (350bab9): k100 +0.49%, m1 +0.61%, r100 +0.57%, **r1m +1.15%**; times equal within noise, except perhaps r1m
at `-j 1` (minimum +3%, median +1%). Macros against the hand-expanded twin: r100m 49.7 against 46.8 ms (+6%) at `-j 1`, 16.5 against 14.3 (+15%) at `-j 8`; k1-s1 5.75 against 3.96 (+45%),
2.91 against 1.79 (+63%); k8-s1 10.66 against 8.81 (+21%), 4.13 against 2.98 (+39%).

## 25. A workload with macros
**What there is.** `minigen --profile macros` is a stress test: every module defines 17 macros or more (operands, statements, items, types, patterns, a token muncher, a list
with callbacks, a macro that makes macros) and calls each `--uses` times. `real --macros` mixes calls and definitions into `real` at measured rates; `r100m` is made with it.
Rates, sizes and deviations: SPEC 13.4. With `--handwritten` both print the same program with everything expanded, made by a small text expander
in the generator (`tools/gen/src/macros/expand.rs`) that shares nothing with the compiler. The two forms have the same fns and print the same.

**Checked** with rustc 1.100.1 (debug assertions and overflow checks on): it accepts both forms, both exit with 0 and print the same, and main's compiler, which has no macros, prints the
same for the expanded form. 170 programs of profile `macros`, 150 of `real --closures --drop --macros`, 40 of `real --macros` with or without closures, seeds 1-3 at full size.
All other profiles still give the same bytes as before: 141 combinations of profile, options and seed, and the files in `target/bench` for r30, r100, r1m, r100c, r100cd and `drop`.

**What to compare.** The expanded twin bounds the cost of macros from both sides: a compiler that expands for free saves lexing and parsing the longer text. For rustc (metadata only, seconds):

| | code lines | parse | expand | sum | all |
|---|---|---|---|---|---|
| r100m | 98,787 | 0.138 | 0.159 | 0.297 | 4.1-4.3 |
| the same by hand | 135,154 | 0.204 | 0.060 | 0.264 | 4.1-4.4 |
| macros k8-s1 | 20,991 | 0.023 | 0.105 | 0.128 | 1.17 |
| the same by hand | 44,059 | 0.061 | 0.018 | 0.079 | 1.11 |

"Expand" includes derives and name resolution of imports, hence the time by hand. So macros at real rates cost rustc 12% more than parsing and expanding the same code written out, 60% in the stress test.
Main's compiler (M1, built without PGO, minimum of 30 runs, load 10, so only a first orientation) takes for the expanded forms at `-j 1` / `-j 8`: r100m 65.0 / 27.1 ms, k1 8.4-9.1 / 6.2-6.7 ms, k8 13.9-16.0 / 7.9-8.5 ms;
for r100cd in the same series 58.5 / 24.8 ms.

**A mistake on the way.** `macrostats.py` first skipped rows of rustc's table with averages above 999 (`1_204.5`), which hid exactly the largest macros: the generated program seemed to have 9% of its
code from macros when it had nearly half. It showed because the expanded file was twice as long as the shares allowed. Check a share against the total it is part of.

## 26. Winning back what traits, closures and Drop had cost
M1, PGO as shipped, main = af6c4df, old = b2e0b12 (before traits). The machine was shared (load 6-10), so minimum times are good to 2-3%.

**Where the extra time went** (k100 and m1, which use none of these features): bodies +7%, signatures +8% of 1 ms, the rest unchanged. Spread thin over the
body pass, no single cause: `method`, `path`, `pre`, `field` +0.4 to +0.7 points of the total each, `homes`, `go`, `cval` in codegen +0.5 to +0.8 each. A quarter to a third of it is not
code but training: trained on the programs that old accepts, main needs +2.6% instructions instead of +3.7%. Rather than take the checks out one by one,
work was removed that all programs paid for.

| Change | Effect | |
|---|---|---|
| Look a name up as a type only before `{` or if there is no such value: it mostly searched all globs in vain | instructions k100 -1.0%, r100 -0.7% (plain) | kept |
| No 3 KB array per fn, no heap list per search of globs | -2.1%, -1.5% | kept |
| Lexer: end of chunk checked per block, literal prefixes per string, token positions by a const parameter | -0.4%, -0.3%; r100 -0.3 to -0.7% time | kept |
| Variables and small numbers straight from `unary`: half of all operands | -3.8%, -2.6%; time -2%, -1.5% | kept |
| An allocator without locks for short lists (`heap.rs`) | cycles k100 0, r100 -2.4%, r100cd -3.5%; at `-j 8` k10 -10%, r100 -13%, k1-s1 -16% time | kept |
| Room for 12,288 names from 0.8 MB on, if several threads lex | r30, drop and closures k1-s1 at `-j 2` and 8: -10 to -15% time | kept |
| The counter of names on a cache line of its own | `-j 8`: lexing -14%, total k100 -3.4%, r100 -2.3% | kept |
| Worker threads that live as long as the process (`par.rs`) | `-j 8`: k10 -8%, k1-s1 -5%, k100 -3.5%, r100 -1% | kept |
| Instances added under 16 locks instead of one | `-j 8`: closures k8 -18%, drop k8 -10%, r100cd -9%, r100 -2% | kept |
| Up to 7 digits read at once | time 0 to +0.5% | dropped |
| Lists of a finished body without bounds checks | -0.5% instructions, time 0 to +0.5% | dropped |
| `homes` without a `Layout` per local | -0.2% instructions, time 0 to -0.2% | dropped |
| `homes` without `Vec::resize` | +0.3% instructions, time -0.1 to -0.4% | dropped |
| `Func` by reference in `call` | 0 | dropped |
| Train PGO on programs without traits, closures and Drop only | k100 -0.8%, r100 -0.7% instructions, r100cd +4.5% | dropped |
| All of `Fx` twice, with and without drops | not built: twice the code for at most 1% that is no longer missing | |

**Drop at `-j 8`** was slow for reasons that have little to do with drops:
- *Lexing.* Files under 1.64 MB got a table of 4,096 slots, room for 3,072 names. The programs with `Drop` have 3,250 names in 1.35 MB, so several threads found
  the table full and lexed the file again; the hand-written ones are 1.73 MB and got the next size. The same held for r30, closures and most of `traits/`. Code written by hand has
  a name per 130 bytes, not 400, so it would have been hit from about 0.4 MB on.
- *Bodies.* `malloc` on macOS makes new threads wait for each other for about a millisecond, and the body pass allocates more with drops. The rest was the one lock of the
  instance table, and starting threads.

**Result**, ms, minimum of 40 runs (m1 14, r1m 12), interleaved.

| | k10 | k100 | m1 | r30 | r100 | r1m | r100cd | drop k1-s1 | by hand | drop k8-s1 | by hand | closures k8 | l1-k1 | gen k8 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `-j 1` old | 3.10 | 24.65 | 281.9 | | | | | | | | | | | |
| main | 3.39 | 26.36 | 298.0 | 10.61 | 34.00 | 379.5 | 49.31 | 15.18 | 14.02 | 16.87 | 15.92 | 15.39 | 15.06 | 32.89 |
| now | 3.14 | 24.55 | 278.8 | 10.05 | 32.85 | 365.9 | 46.67 | 14.15 | 13.60 | 15.85 | 15.46 | 14.37 | 13.87 | 31.00 |
| `-j 8` old | 1.86 | 9.60 | 78.5 | | | | | | | | | | | |
| main | 2.03 | 9.61 | 80.6 | 5.52 | 13.43 | 122.8 | 19.60 | 7.27 | 6.10 | 8.30 | 7.28 | 9.64 | 7.08 | 15.94 |
| now | 1.52 | 8.21 | 72.0 | 3.88 | 10.65 | 109.9 | 14.97 | 4.54 | 4.55 | 5.44 | 5.53 | 6.14 | 4.42 | 10.01 |

Instructions at `-j 1` against old: k100 +3.9% before, -5.5% now; m1 +3.8%, -5.6%. Against main: r100 -8.1%, r1m -6.4%, r100cd -10.4%.
The features still cost what they did; about as much was saved elsewhere. All output is the same, byte by byte.

**Measuring.** `--reps` keeps threads and memory warm: it hides what a process pays once (threads, `malloc`, faults), which is most of what was found here for `-j 8`.
Use it to compare code on one thread, and `tools/bench.py` for everything else. A profile limited to one phase of many short runs showed `malloc` at once; total times had pointed to the phase only.
On leaf: 29. The allocator had a bug that only showed there.

## 27. Closing the known gaps
What was wrongly rejected or accepted, and why. Reference: rustc 1.100.1, `--edition 2021`.

| Gap | Cause | Now |
|---|---|---|
| 3% of the programs of dropfuzz rejected | "diverges" was read off the code (is this place reachable?), rustc goes by types; and what only `!` was given to stayed open | `Fx::div` follows rustc's rule; such types become `!` at the end |
| `Opt::None::<P>` | arguments were parsed and forgotten | used, or an error where there can be none |
| `_ = x`, `(a, b) = ..` | missing | `assign.rs`: a scan finds the `=` behind the group, then value, pattern, stores |
| seed 70008 | whether an expected `bool` is meant for the first operand of a comparison was asked without looking up a solved variable | looked up |
| `_` in types | only as a whole argument | everywhere in bodies |
| `Clone` and `Copy` by hand | `clone` was always a copy of the bits | calls, but only if the crate has such an impl |
| `1u8 + x.conv()` | the left type was pushed into the right operand | the few bodies where that decided something are read again without it |
| nested alternatives with a guard | the first match won | the arm is compiled once per choice, if several may match |

Added after macros were merged: `let .. else` (the pattern gets a place to go to; there the `else` runs with names and drops as they were before), and `$p {` with a `path` fragment, which
rustc takes in patterns, types and at the start of a statement only: such a fragment keeps its invisible brackets before a `{`, and paths can be read out of them.

**The fallback is `!`, not `()`.** Older notes and the task said `()`. rustc 1.100.1 takes `!` in every edition: `g(return 2)` with `impl A for ()` is E0277, "`!: A`".

**Not taken.** Pushing nothing into right operands at all would be simpler (not measured), but expected types also settle literals early, and all code would have open variables.
Making the tests for `!` cheaper (a compare before the lookup) saved nothing with a profile and cost 0.3% without.

**Cost**, instructions at `-j 1` against main, M1, minimum of 12 to 40 interleaved runs. The same directory for both: the path alone changes a plain build by up to 0.4%.

| | r100 | r1m | k100 | m1 |
|---|---|---|---|---|
| plain, two series | -0.02, +0.08% | -0.30, +0.08% | -0.04, +0.17% | +0.03, +0.17% |
| PGO, default seed | +0.76% | +0.72% | +0.51% | +0.62% |
| PGO, three other training seeds | +0.45, +0.50, +0.65% | +0.50, +0.46, +0.69% | +0.29, +0.32, +0.60% | +0.41, +0.43, +0.77% |
| after the merge of macros, against main with them: plain | +0.41% | +0.33% | +0.26% | +0.30% |
| the same, PGO, three training seeds | +0.58, +0.50, +0.39% | +0.63, +0.97, +0.93% | +0.50, +0.41, +0.34% | +0.52, +0.48, +0.33% |

With PGO the choice of training seed moves the result by 0.3%, so one build says little about a change of this size.

## 28. Collecting items in parallel
Design: [design/collect.md](design/collect.md). Before, one thread listed all items, resolved imports and read impl headers.

**Where the time went**, main, PGO, `-j 8`, ms: r1m items 10, imports 8-9, impls 12-13 (with 2.7 for growing the names table), discriminants 2.6, consts 4.3-5. r100m items 2.1-2.4 against 0.75
for r100: the difference is macros. In an experiment on r1m the walk without entering names took 8.6-9 of about 12 ms, entering its 44,522 names 0.9 (table presized; 2.5 in a table
four times larger). So a faster or sharded names table alone would have gained little; the walk itself had to be split.

**Result**, PGO, both trained on the same programs, M1, minimum / median of 40 interleaved runs, ms:

| | `-j 1` before | after | `-j 2` before | after | `-j 4` before | after | `-j 8` before | after |
|---|---|---|---|---|---|---|---|---|
| r1m | 388.6 / 402.5 | 381.5 / 399.3 | 228.2 / 234.7 | 213.9 / 221.7 | 144.1 / 149.4 | 126.1 / 130.4 | 107.1 / 110.6 | 85.2 / 88.8 |
| m1 | 273.5 / 283.0 | 277.6 / 284.6 | 156.3 / 163.0 | 151.0 / 158.0 | 94.9 / 96.7 | 86.9 / 88.5 | 65.4 / 67.5 | 55.9 / 57.5 |
| r100 | 32.1 / 33.6 | 32.5 / 33.7 | 18.7 / 20.2 | 18.2 / 19.9 | 12.6 / 13.4 | 12.0 / 13.1 | 9.8 / 10.2 | 9.1 / 9.7 |
| k100 | 25.7 / 27.1 | 25.7 / 26.8 | 14.9 / 16.3 | 14.5 / 16.2 | 9.4 / 10.1 | 9.5 / 10.0 | 6.8 / 7.0 | 6.4 / 6.6 |
| r100m | 50.3 / 50.9 | 50.6 / 51.2 | 29.9 / 30.2 | 29.0 / 29.4 | 19.3 / 19.7 | 17.8 / 18.3 | 16.8 / 17.2 | 15.2 / 15.6 |
| macros/k1-s1 | 6.0 / 6.5 | 6.3 / 6.7 | 4.6 / 4.9 | 4.4 / 4.9 | 3.5 / 3.8 | 3.1 / 3.6 | 3.1 / 3.5 | 2.7 / 3.2 |
| macros/k8-s1 | 11.6 / 12.1 | 12.0 / 12.6 | 7.5 / 7.9 | 7.4 / 7.9 | 5.2 / 5.6 | 4.8 / 5.2 | 4.2 / 4.7 | 4.0 / 4.4 |

On r1m at `-j 8` collecting went from 18.4 to 4.0 ms and signatures from 22.6 to 15.5, while lexing, which now has the walk in it, went from 11.9 to 13.8.

Time more than the same program expanded by hand (minimum, another series of 40):

| | `-j 1` before | after | `-j 8` before | after |
|---|---|---|---|---|
| r100m | 7% | 5% | 17% | 9% |
| macros/k1-s1, s2, s3 | 51, 56, 53% | 54, 63, 56% | 73, 77, 81% | 50, 58, 54% |
| macros/k8-s1, s2, s3 | 22, 24, 30% | 22, 24, 32% | 47, 49, 49% | 29, 33, 37% |

Instructions at `-j 1`, PGO, minimum of 7: r100 -0.11%, r1m -1.00%, k100 +0.05%, m1 +0.04%, r100m -0.21%, but macros/k1-s1 +2.4% and k8-s1 +1.7% (one training seed; see 27 on how much that moves).
**Slower at `-j 1`:** the programs of 23 thousand lines that consist of macros, by 0.3-0.5 ms (4-6%), in both series. Their expansions are listed and then copied, in many small lists.

**Designs compared** (plain builds, minimum of 25 runs, `-j 8`): a separate parallel pass for the walk instead of one in the lexer's worker 89.8 ms on r1m against 88.7, no difference beyond noise, so *tokens that are
still in the cache are not what makes this fast*, against what we had expected. Macros between items one after the other: r100m 17.3 ms against 16.2, k8-s1 4.9 against 4.1. A names table that grows: r1m 91.5 against 88.7.
Size of the chunks (PGO, 20 runs, `-j 8`), 64 KB to 1 MB: r1m 85.7-87.5 ms, m1 58.3 at 64 KB and 55.5-56.3 from 128 KB on.

**Tried and dropped**
- *Names table up to 3/4 full*, to save growing it for r1m: 2.4 ms less at `-j 8`, but bodies took 27M instructions more (1.4%). At 70% a lookup passes 3.8 other entries on average, at 35% 0.7. Now at most half full.
- *Chunks of 256 KB at `-j 1`*: 10M instructions more on m1 than 1 MB, for lists that grow and fresh pages.
- *Full `Func` and `Konst` records in the lists of a chunk*: 5M instructions more on m1. Memory touched for the first time costs about as much as the work on it, at some 10K instructions per page.

**What went wrong on the way**
- A build hung in `Fx::probe` at `-j 8`, which looked like two threads linking one entry twice. It was not a race: that binary was the profiling experiment, which walked the items twice and entered each trait item in
  the list of its name twice, so 78 lists of r30 were cycles; it hung the same at `-j 1`. In the real code those lists are made by one thread, from the numbers of the items. The tools now stop every run after 10 s,
  and `race.py` counts that as wrong.
- With chunks of a few bytes, m1 crashed: tokens of chunk `i` start `i` further on, and there was room for 1024 chunks. Real sizes stay below 512; now the number is limited.

**Checked at the merge** (M1, PGO as shipped, load 6-8, minimum of 10-30 runs, ms, before -> after). `-j 8`: r1m 100.4 -> 81.8, m1 60.9 -> 53.7, r100 9.67 -> 9.09, k100 6.85 -> 6.39,
r100m 16.8 -> 15.2 (by hand 13.9: +9%). `-j 1`: r1m 346 -> 342, m1 251.8 -> 252.8, r100 30.5 -> 30.6, k100 24.6 -> 24.6, macros/k1-s1 5.79 -> 6.03 (+4%). b2e0b12, same runs: k100 24.5 and 7.98, m1 250.3 and 66.4.
Peak memory on r1m 143 -> 153 MB. 445 programs give the same bytes as before at `-j` 1, 3 and 8, whole and cut into chunks of 40, 777 and 5000 bytes.

## 29. Linux again: a crash, page faults, and what limits 16 threads
Everything since closures had only run on the Mac. leaf (Ryzen 7950X, Linux 6.8, rustc 1.100.0), PGO, trained on the same programs within each table. "Main" is 69c1a32 with only the
crash fixed (19e151f), "now" is fdc9bf8.

**What was broken.** It built, and all tests passed, but with several threads nearly every file from 1.3 MB on (r30, r100, r1m, k100, m1, `drop/`, most of `traits/`) crashed or hung. `heap.rs` sorted freed blocks by size
only, so a block aligned to 16 bytes could be reused for `G`, which is aligned to 128. x86-64 writes such types with aligned vector moves and faults; arm64 does not care, so no test on the Mac could show it.
The bug is as old as the allocator (e2075de); 730a98b and 91590a0 did not crash in twenty runs of k100, by luck. Now whatever needs more than 16 bytes comes from the system.

**Checked** (now, PGO build on leaf, plain build on the Mac): 1,248 files (all of `tests/`, `target/bench` with traits, macros, drop, closures, generics) at `-j` 1, 2, 3, 8, 16, 32: 7,488 runs, output or error text
byte-identical to the Mac's. 818 reject tests: same verdicts and messages. `race.py`, 12 files at `-j` 2, 3, 8, 16, 32 for 70 s, 12,566 runs: none wrong. The programs themselves cannot run on leaf.

**Changes**, by `total` (minimum, or median where it says so), leaf:

| Change | Effect | |
|---|---|---|
| `-j 1` lexes the file as one chunk, not in pieces of 1 MB: with gaps between the chunks most tokens were outside of the part with huge pages | `-j 1`: k100 -2.3%, r100 -1.9%, m1 -4.2%, r1m -3.0%; M1 0 | kept |
| `-j` > 1: `MADV_POPULATE_WRITE` for the expected tokens of a chunk, instead of a fault per page | medians `-j 8`: k100 -4%, m1 -3%, r1m -1%; `-j 16`: k100 -7%, m1 -3% | kept |
| Tables whose size is known (items, names) and the output file: huge pages, and each thread gets its own part of them before anyone writes | r1m -4% at `-j 8`, -7% at 16; m1 -3%, -4% | kept |
| Each thread keeps generic bodies in 128 KB parts of the arena of its own | r1m -3% at `-j 8`, **-12%** at 16; r100 -6%, -10%; r100m +2%, +1% | kept |
| Huge pages for those tables without dividing them first | faults -8%, time 0 to +1% at `-j 8` | dropped |
| `heap.rs` populates 64 KB at a time | 0 | dropped |
| Expect 5/8 byte of tokens per byte of source, not 1/2; populate the mapped source too | 0 (noisy run) | dropped |

Why the third and fourth help: threads that fault close to each other wait for one another, and on a new huge page each of them clears 2 MB and all but one throw theirs away. That was 27% of the kernel's time for the arena
and 21% for the output on r1m at `-j 16`. The number of faults alone says little: see the first dropped line.

r1m, millions of cycles in the kernel (user cycles):

| | `-j 1` | 8 | 16 |
|---|---|---|---|
| 91590a0 | 181 (1630) | 484 (1907) | 1493 (2788) |
| main | 231 (1622) | 637 (1906) | 1805 (2838) |
| now | 200 (1612) | 371 (1845) | 720 (2643) |

**Result**, ms, minimum / median of 21 runs (25 against b2e0b12):

| | `-j 1` 730a98b | 91590a0 | main | now | `-j 8` 730a98b | 91590a0 | main | now |
|---|---|---|---|---|---|---|---|---|
| r100 | 28.4 / 28.6 | 28.5 / 28.7 | 29.3 / 29.4 | 28.8 / 28.9 | 9.07 / 9.41 | 9.04 / 9.33 | 7.70 / 7.90 | 7.37 / 7.63 |
| r1m | 324.7 / 327.8 | 325.5 / 328.2 | 333.8 / 336.4 | 326.1 / 327.2 | 96.2 / 97.2 | 96.4 / 98.1 | 73.5 / 74.0 | 67.2 / 68.1 |
| k100 | 21.6 / 21.8 | 21.9 / 22.0 | 22.7 / 22.8 | 22.3 / 22.3 | 6.22 / 6.41 | 6.09 / 6.47 | 5.51 / 5.81 | 5.25 / 5.65 |
| m1 | 222.6 / 223.8 | 224.5 / 225.6 | 237.5 / 238.7 | 228.2 / 229.9 | 54.8 / 55.7 | 55.0 / 56.2 | 45.1 / 45.5 | 42.8 / 43.6 |
| r100m | (no macros) | 54.4 / 55.1 | 55.6 / 56.0 | 55.1 / 55.5 | | 16.8 / 17.2 | 13.4 / 13.6 | 13.0 / 13.6 |

| against b2e0b12 | `-j 1` b2e0b12 | main | now | `-j 8` b2e0b12 | main | now |
|---|---|---|---|---|---|---|
| k100 | 22.4 / 22.5 | 22.3 / 23.2 | 21.9 / 22.0 | 6.64 / 6.95 | 5.53 / 5.80 | 5.24 / 5.58 |
| m1 | 227.1 / 228.5 | 235.6 / 236.6 | 225.5 / 227.8 | 56.2 / 56.7 | 44.7 / 45.1 | 42.5 / 43.2 |

("Main" was timed in an earlier series than the other columns; the old commits differed by up to 0.5% at `-j 1` and 3% at `-j 8` between the two.) All features together: -2% and -1% at `-j 1`, -21% and -24% at `-j 8`; the limit was +5%. Parallel collection made `-j 8` 9-24% faster than
91590a0, and `-j 1` 2-6% slower; of that 0-2% are left. On the M1 the four changes are neutral (11-21 runs, all medians within 1.3%, load 3-4).

**16 threads.** Now, minimum total, ms:

| | 1 | 2 | 4 | 8 | 16 on 8 cores | 16 on 16 cores | 32 |
|---|---|---|---|---|---|---|---|
| k100 | 24.5 | 14.2 | 8.8 | 5.8 | 4.6 | 5.2 | 5.6 |
| r100 | 28.6 | 17.1 | 10.7 | 7.2 | 6.5 | 7.3 | 8.1 |
| r100m | 55.5 | 31.4 | 19.1 | 13.1 | 11.7 | 13.3 | 14.9 |
| m1 | 229.1 | 126.2 | 70.5 | 42.7 | 35.6 | 35.2 | 32.8 |
| r1m | 325.5 | 182.7 | 105.2 | 66.7 | 57.4 | 59.0 | 54.7 |

Before the changes 16 threads lost on r100 (7.9 against 7.6 ms at 8) and gained little on r1m (71.0 against 73.6); now 10% and 15%. What still stops it:
- Two threads on one core share it: 43% more user cycles for the same instructions on r1m.
- The second half of the cores is on another chiplet. Only m1 and r1m gain from it, at 32 threads; the smaller files lose.
- Signatures hardly scale: 12.6 ms of r1m at 8 threads, 12.3 at 16. A fifth of the time there.
- The kernel still takes a fifth of all cycles at 16 threads.

**Left, larger, not started.**
- *After `total`.* The process as a whole takes longer than `total`: k100 at `-j 8` 7.3 ms against 5.3, r1m 76.8 against 67.2, as measured from outside (starting it included). Part of that is giving memory back at exit
  (not measured separately). Fewer pages, or an exit that does not make the caller wait, would show there.
- Signatures: consts, fields and discriminants in parallel.
- By default threads are not pinned, and 8 of them then take 7-18% longer than on one chiplet. The compiler could pin itself.
- Grow the parts of the arena, then use huge pages, for programs with macros (r100m has 2,400 more faults with the parts than without).
- glibc's `realloc` for lists above 64 KB: 69 calls of `mprotect` on r1m at `-j 8`. Not estimated.

**Measuring.** `perf` with call stacks, only the kernel's cycles, sorted by the first function in user space, showed all of the above at once, without kernel symbols (which need root). On leaf use `perf record -N`: without it perf
copies every binary to `~/.debug`. A crash there leaves a core dump in `/var/lib/systemd/coredump`, and writing it slows the machine for seconds.

## 30. Two more targets: x86-64 ELF and wasm32
Design: docs/design/targets.md. Prototypes on branch `targets-design`. "Main" is 927942d. Machines and rustc as in 29. The arm64 output is identical to that of main on 763 files.

**Compile time**, PGO, 182 training programs, leaf, 1 core pinned or 8; minimum ms of 25 runs (m1: 8), millions of user instructions at `-j 1`. "arm only": trained for arm64 only; the others are one binary, trained for all three.
| | main | arm64, arm only | arm64 | x86-64 | wasm |
|---|---|---|---|---|---|
| k100 `-j 1` | 22.54 | 22.56 | 22.42 | 22.66 | 27.12 |
| k100 `-j 8` | 5.58 | 5.54 | 5.56 | 5.61 | 6.38 |
| k100, instructions | 195.8 | 196.7 | 195.4 | 200.0 | 248.4 |
| r100 `-j 1` | 29.12 | 29.01 | 28.97 | 29.16 | 34.46 |
| r100 `-j 8` | 7.60 | 7.45 | 7.58 | 7.84 | 8.81 |
| r100, instructions | 249.0 | 250.0 | 249.0 | 253.4 | 311.4 |
| r100m `-j 1` | 56.62 | 56.30 | 56.29 | 56.89 | 65.33 |
| r100m `-j 8` | 13.78 | 13.88 | 13.85 | 13.75 | 15.85 |
| r100m, instructions | 459.5 | 460.8 | 459.9 | 466.6 | 557.5 |
| m1 `-j 1` | 231.5 | 232.8 | 231.0 | 235.1 | 278.4 |
| m1 `-j 8` | 45.42 | 45.45 | 45.74 | 46.51 | 53.63 |
| m1, instructions | 1931 | 1940 | 1927 | 1967 | 2440 |

On the M1 (before the last merge; instructions of main, arm64, x86-64, wasm): k100 237.6, 237.9, 241.9, 287.1; r100 286.9, 287.5, 290.8, 345.7; m1 2198, 2200, 2234, 2675. Text of the compiler on leaf: 2.88 MB main, 3.15 trained for arm64, 3.46 for all.

**Output**, bytes
| | arm64 | x86-64 | wasm |
|---|---|---|---|
| k100 | 1,182,209 | 1,399,696 | 1,230,749 |
| r100 | 1,477,697 | 1,838,208 | 1,642,265 |
| r100m | 2,626,833 | 2,946,204 | 2,656,852 |
| m1 | 11,343,729 | 13,352,880 | 11,773,660 |

**Parts of the cost.** Plain builds, arm64, on the Mac: walker behind a trait +0.05% instructions, target in fields of `G` +0.1-0.2%. Wasm: `nest` (spans of blocks and loops, kinds of locals) run twice instead of once: k100 +3.0%, r100 +2.8%, m1 +3.2%.
Reading the source instead of mapping it, to append the runtime, had cost 23 ms on m1: now only the last page is copied. Kinds of locals in the same scan as the nesting instead of one of its own was the other gain; together m1 293.7 -> 278.4 ms.

**Sizes not taken.** Forward jumps of x86-64 that would fit one byte: 15,151 of the first 20,000 in k100, 15,735 in r100. Bytes lost to fixed-width LEBs: k100 74.7 KB (6.1%), r100 89.2 KB (5.4%).

**Running time** on leaf, ms, best of 5 to the next 10 ms; wasm compiled ahead by wasmtime. All with overflow checks, `panic=abort`
| | ours | rustc `-O0` | rustc `-O2` | wasm: ours | rustc `-O0` | rustc `-O2` |
|---|---|---|---|---|---|---|
| fib | 50 | 60 | 40 | 70 | 80 | 70 |
| sieve | 40 | 140 | 30 | 50 | 70 | 30 |
| matrix | 30 | 180 | 10 | 70 | 450 | 150 |
| list of structs, generic | 140, now 122 | 100-117 | 50 | 50 | 100 | 20 |

The list had 113 M loads that could not be forwarded from the store buffer (rustc's: 23 M): 24-byte structs copied by 16 right after being written by 4 and 8. By 8: 495 -> 296 M cycles in user mode (rustc's `-O0`: 372). The rest of the 122 ms is the kernel's, for
fresh pages. For copies up to 64 bytes the code grew by 6-11%, up to 32 bytes by 4-7%; 32 was kept.

Machine code of three profile programs (about 5,000 lines each), rustc `-O0` for x86-64 against ours: 415, 628, 805 KB against 166, 201, 239 KB.

**Start of an ELF program**: `putchar` twice, 1000 runs, median us: ours 248 as PIE, 247 at a fixed address, clang dynamic 258, rustc 369, rustc with musl 106, clang with static glibc 146, two system calls without libc 76.

**Symbol versions.** A preloaded library printed what the loader had bound. Without version tables: `realpath` 0x185970, `pthread_cond_signal` 0x99c60, `memcpy` 0xba970, all three `GLIBC_2.2.5`. With `GLIBC_2.3`, `2.3.2`, `2.14`: 0x46730, 0x9b0a0 and the fast `memcpy`.
So the assumption in docs/research/zig-targets.md, that such references get the default version, does not hold for a file without any version table.

**Bugs found on the way.** By minigen: x86-64, checked small multiply with its destination in the frame compared a register with itself (1 of 1,200 programs). On main, all targets: aggregates by value in `extern "C"` do not follow C: `ldiv(6510, 100)` should print `A`, newline
and prints garbage. `cfg!` always said macOS. dropfuzz reported 5 differences on Linux that were none: rustc's program aborts and glibc drops its output; the tools now run it under `stdbuf`.

## 31. Files, cfg, crates and images
Design: docs/design/crates.md. Lab and scripts: `experiments/crates`; the compiler with images is `experiments/crates/image.patch` on top of the commit "Symbol table in levels". M1 Pro as above, leaf = 7950X, Linux, pinned to 8 cores, under the lock. (29 and 30 are other experiments.)

**Many small files** (1,032 files of core, alloc, std, 14.1 MB, median 4.5 KB; us per file, warm cache)
| | `-j 1` | 2 | 4 | 8 |
|---|---|---|---|---|
| macOS `open`, `read`, `close` | 17.1 | 10.6 | 6.5 | 14.0 |
| macOS `mmap` of each | 19.0 | | 6.8 | |
| leaf `open`, `read`, `close` | 9.0 | | | 1.3 |
| leaf `mmap` of each | 8.0 | | | 2.0 |

On macOS `open` is 13.9 of it and gets slower with more than 4 threads, `stat` 1.2. On leaf `open` 2.1, `read` 2.2, `close` 0.7, the rest first touches of the buffer.

**Loading crates** (lab: read, lex, find `mod`, decide cfg; ms, minimum of 15). core: 330 files, 14.4 MB, 2.11M tokens, 23,740 cfgs, 1,145 items off.
| | macOS `-j 1` | 4 | 8 | leaf `-j 1` | 8 |
|---|---|---|---|---|---|
| core, files | 30.5 | 11.1 | 11.1 | 27.6 | 8.8 |
| core, the same as 32 equal files | 25.2 | 9.5 | 8.5 | 25.8 | 8.0 |
| core, one file | 24.8 | | | 26.1 | |
| std, 212 files | 7.5 | 2.5 | 2.7 | 5.5 | 1.20 |
| std, 32 equal files | | 1.35 | 1.08 | 4.5 | 1.04 |

The earlier estimate of 17 ms for lexing std was too low for one thread: core alone is 25 ms, of which more than half is `core::arch`. At most 2, 3 or 4 threads in `open` at a time: no gain.

**cfg and symbols in levels, on single files** (leaf, PGO, same 182 training programs, total in ms, minimum of 20-30; main is 19e151f)
| | r100 `-j` 1, 8 | r1m | k100 | m1 |
|---|---|---|---|---|
| main | 29.11, 7.74 | 331.98, 73.64 | 22.75, 5.55 | 237.39, 45.16 |
| cfg | 29.24, 7.71 | 334.30, 73.96 | 22.81, 5.51 | 237.95, 45.40 |
| *second run:* cfg | 29.11, 7.67 | 334.26, 74.02 | 22.83, 5.52 | 238.95, 45.42 |
| symbols in levels | 29.25, 7.67 | 335.01, 73.86 | 23.00, 5.56 | 239.15, 45.57 |
| images (prototype, not used) | 29.26, 7.74 | 335.43, 74.04 | 22.95, 5.61 | 238.13, 45.58 |

Instructions for cfg on the M1, `-j 1`: +0.14 to +0.32%.
The levels do away with lexing again when the table is full. Two names that collide 16 times in a row go one level up, so a name is always in the same place, whoever is first.

**Images.** Library: minigen, profile real, seed 7: 482K lines, 2.39M tokens, 24.5K fns, 4.6K impls; image 17.4 MB. Plain builds on the M1, PGO on leaf; "total" of `--time`, ms, minimum of 20.
| | macOS `-j` 1, 8 | leaf `-j` 1, 8 |
|---|---|---|
| empty program | 0.49, 0.61 | 0.48, 0.63 |
| the same with the image | 0.91, 1.00 | 0.68, 0.83 |
| image read instead of mapped | 2.76, 2.87 | 6.99, 7.13 |
| mapped with `MAP_POPULATE` | | 2.57, 2.76 |
| program that reaches 1,308 fns of it (1,857 instances) | 5.74, 2.46 | 6.01, 2.60 |
| the same, image read | 6.94, 4.36 | 11.23, 8.79 |
| reaches 16,488 fns (22,581 instances) | 58, 15 | 53.1, 12.7 |
| the library's source as one file | 110.4, 28.2 | 100.0, 23.5 |

Page faults: 35-43 more for the image alone; 800 (16 KB pages) and 700 (4 KB) more for the program with 1,308 fns. The earlier estimate for mapping, 0.12-0.29 ms, holds on leaf (0.20) and with symbols, names and types joined; on macOS it is 0.42 from a file of its own and 0.2 from the compiler's own file.
Images inside the executable (three copies, 54 and 60 MB): wall time of an empty program 4.06 and 4.17 ms (macOS, without and with), 1.06 and 1.03 (leaf).

*Correct?* `split.sh` makes a library of each test program and calls its `main` from another: of 179, 87 give the same output as whole programs at `-j` 1 and 8, 90 use macros, which images do not hold yet, 2 write to statics and stop with a bus error. Programs are the same bytes for `-j` 1, 2, 8 and
for images made at `-j` 1 and 8, though the images differ (numbers of symbols).

**The real library after expansion** (`rustc -Zunpretty=expanded`, counted by scripts)
- core: 33,300 fns (15,500 in the source), 8,919 trait impls of 274 traits, 555 inherent impls; alloc 3,089 fns, 1,398 trait impls. So the 24,300 fns for all of std are those of the source.
- Impls per (trait, head of the type) in core: 4,843 lists, 4,179 with one entry, 64 with more than 16; `Shl` and `Shr` for `&_` 314, `From` for `Simd` 117. 81 impls for a bare parameter.
- A list of 314 costs 6.7 ns per entry and question (`From`-like trait, K impls and K calls: bodies 0.55 ms against 0.22 with K heads; K = 1000: 3.9 against 0.55). The check for overlaps is quadratic: 9.2 ms for 1000 impls of one head.
- Equal on macOS arm64, Linux x86-64 and wasm32: without `core::arch` 16,086 items of 16,504, 16,302 and 16,205. In alloc no line differs between macOS and wasm.
- Tokens, MB: source of core, alloc, std for one target 10.6, 10.1, 4.6, all files that any of the three needs 16.2. Expanded for macOS 9.0 without `core::arch`, 12.9 with. (std was expanded without its dependencies, so its share, 0.2-0.3M tokens, is approximate.)
- Compressed: expanded tokens 9.0 MB: lz4 0.98, zstd -3 0.84, zstd -19 0.58, xz 0.49. The generated image 17.4 MB: 4.8, 4.3, 3.2, 2.8. zstd unpacks 1.25 GB/s: 14 ms.

**Tried and dropped**
- *Reading an image*, or mapping it with all pages present: see above. First touches cost the program with 1,308 fns 0.7-1.0 ms, less than either.
- *Only as many threads for bodies as the program has work for*: with the work in the image, `-j 8` was no faster than `-j 1` (55 ms). Now all threads look for instances.

**What went wrong on the way**
- On leaf 35 of 600 compiles with an image crashed or reported false type errors, at `-j 1` as well; on macOS none. Not a race: a section was mapped at an address rounded up to 16 KB, and its rounded length then reached up to 12 KB beyond the reservation, over whatever came next. macOS reserves at multiples of 16 KB, so it could not happen there. After the fix none of 600.

## 32. Privacy, and several files

**What was built.** Privacy as in rustc (SPEC 4.5) and `mod x;` (SPEC 4.7, docs/design/crates.md "As built"). A program cut into files gives the same bytes as in one file, for every `-j` and every size of chunks.

**Cost for one file.** PGO against PGO, leaf, pinned, 30 runs, fastest total in ms, main 63aac12 against b6adcd4 (both steps):
| | `-j 1` | | | `-j 8` | | |
|---|---|---|---|---|---|---|
| r100 | 29.10 | 29.71 | +2.1% | 7.44 | 7.64 | +2.7% |
| r1m | 334.1 | 340.7 | +2.0% | 69.5 | 70.7 | +1.8% |
| k100 | 22.76 | 23.25 | +2.2% | 5.50 | 5.66 | +2.9% |
| m1 | 234.5 | 240.3 | +2.5% | 44.0 | 45.3 | +3.0% |
| r100m | 57.92 | 58.60 | +1.2% | 14.08 | 14.41 | +2.3% |

User instructions at `-j 1`: r100 254.8M, 260.1M (+2.1%), r1m 2,581M, 2,640M (+2.3%).
Privacy alone (measured before the files): +1.6, +1.6, +1.4, +2.0, +1.1% at `-j 1`; +1.7, +0.5, +1.8, +1.1, +1.9% at `-j 8`. This is over the 1% that was planned and was accepted.
Why: a check at each field, method and path, each only a compare and a branch not taken, but at the most frequent places there are, and a word more in the tables of names and fields. `collect` is 5 to 10% slower, bodies about 1%.
No single place stands out in a profile. What helped was to keep the visibility in the word that is read anyway, to decide "visible everywhere" by one compare, and to look for ambiguous globs only when an answer is not in the cache of names.

**Many files.** The same programs cut with `tools/cutfile.py`, same build:
| | files | `-j 1` one file | tree | `-j 8` one file | tree |
|---|---|---|---|---|---|
| r100 | 335 | 29.97 | 35.60 (+19%) | 7.56 | 8.77 (+16%) |
| r1m | 4,050 | 342.1 | 402.6 (+18%) | 71.3 | 86.0 (+21%) |

About 15 us per file, nearly all in the kernel: r1m needs 2% more user instructions and 129M to 271M in the kernel (`open`, `read`, copying, page faults). Before the table of symbols grew in steps and the text region got whole
pieces and huge pages, r1m took 433 ms.

**Bugs found on the way.** `#[cfg(off)] mod m {` cut by a chunk was skipped only up to its `{`. One module too many was closed, and the walk to the root ran past it for ever, with memory growing: the lock-up of the Mac. All walks to the root now end at module 0.
A `\` at the end of a line in a string was not known, and the rest of the string was silently lost.

**Checks.** `tools/check.sh --leaf`: all passed, same hashes on both hosts. All 353 independent cases (`spec_files*`, `spec_privacy*`, `spec_cfg*`) agree. `filefuzz` normal, `--vis`, `--flat` clean on several seeds.
Against main, 1,574 files on three targets at `-j` 1 and 8 differ only where main was wrong about privacy.

## 33. The targets finished: C ABI, glibc's names, wasm heap
Branch `targets` at 716cf60 against main. PGO builds, leaf, pinned, `-j 1`, median ms.

| | main | targets |
|---|---|---|
| k100 | 22.72 | 22.84 (+0.5%) |
| r100 | 29.14 | 29.22 (+0.3%) |
| m1 | 234.8 | 236.3 (+0.6%) |
| r1m | 336.4 | 339.0 (+0.8%) |

Before calls of C fns were marked in the IR, every typed call looked at its callee: +0.7% to +1.2% (r1m). Output for arm64 is identical for 518 programs without C aggregates.

One binary trained for all three targets, median ms and M instructions:
| | arm64 | x86-64 | wasm |
|---|---|---|---|
| k100 `-j 1` | 22.48, 195.6 | 22.73, 200.1 | 26.59, 244.1 |
| r100 `-j 1` | 29.05, 249.5 | 29.14, 253.9 | 33.82, 307.1 |
| m1 `-j 1` | 234.5, 1928 | 236.5, 1968 | 275.6, 2392 |
| m1 `-j 8` | 43.5 | 44.1 | 50.2 |

x86-64 is within 1.5%, wasm 16-18% slower. Giving wasm locals their numbers in one pass instead of three saved 1.8% of the instructions of r100. The generator is 25% of the time for wasm, spread evenly.

**C ABI.** `tools/abifuzz.py`: per seed 16 signatures with 0-16 parameters, structs of 1 to over 150 bytes, nested, with arrays, directly, through fn pointers, from generic fns, both ways, clang `-O0` or `-O2`. The generator itself was tested with rustc.
arm64 1,360 seeds, x86-64 4,900, wasm 2,340: no failure.

**glibc.** A program that takes the address of all names that 2.17 has, on glibc 2.39 under `LD_DEBUG=bindings`: 2,741 bound, each to the version in the table; `malloc_get_state` and `malloc_set_state` no longer exist there. Zig's own table, asked by linking the
same names for 2.17, gives the same version for all 2,739 it has (it has no libanl). Nothing ran on an old glibc.

**wasm.** Second reading found: names of the runtime (`flush`, `panic`, `umul`) caught extern fns of the program; two declarations of one name with different types made an invalid module; `calloc` overflowed; an error above 55 parameters; the search for
hops was quadratic. No wrong code. `wasm-tools validate` accepts k100, r100m, r100cd, m1 and r1m for both wasm targets. 20,000 locals, 400 nested `if`s, 150 nested loops, 3,000 arms, 20,000 branches in one fn and memory up to 4 GB behave as on arm64.
600,000 random calls of malloc, realloc, calloc and free (1.3 GB in all) stay under 60 MB.

**Fuzzing, no failure that is ours**
| | x86-64 (leaf) | wasm (leaf) |
|---|---|---|
| minigen | 1,800 | 300 |
| dropfuzz | 1,763 | 1,307 |
| macrofuzz | 2,655 | 1,880 |
| race, 30 s | 0 of about 1,030 | 0 of about 1,030 |

Twelve programs of dropfuzz never end, with rustc either (same first megabyte). The script had kept their output in memory, now limited to 20 MB.

## 34. A core of our own, operators, iterators, `?`, derives, inlining
Prototype on branch `core-design`, steps 1 to 4 of it on `core-1`; decisions and state: docs/design/core.md, which also has the tables of derives, inlined loops and inference patterns.

**What it costs programs that do not use it.** PGO builds, leaf, pinned, `-j 1`, median ms, 792fe88 (main) against 13da0c6 (`core-1`):

| | before | after |
|---|---|---|
| r100 | 30.00 | 30.46 (+1.5%) |
| k100 | 23.20 | 23.49 (+1.3%) |
| r1m | 344.5 | 349.5 (+1.5%) |
| m1 | 242.8 | 247.9 (+2.1%) |

The prototype had cost +1.0 to +1.9% (minima, 63aac12 against 94afd65), with the same bytes for 387, 387 and 385 programs (arm64, x86-64, wasm) and the same errors for 909 rejected ones. M instructions on the Mac, plain builds, `-j 1`:

| | main | core-1, `--no-core` | default: scan, not loaded | core loaded, not used |
|---|---|---|---|---|
| r100 | 336.1 | 336.9 | 339.7 | 357.3 |
| k100 | 281.2 | 279.6 | 282.7 | 300.1 |
| m1 | 2579 | 2578 | 2601 | 2674 |
| empty | 18.4 | 18.7 | 18.7 | 29.5 |

Core as text is 11M; the rest of the last column grows with the program and is not explained. The first guess, "one of the names occurs", loaded core in all three benchmarks: they define `Some`, `Result` or `Option` of their own. It has to look at how a name is used.

**Counts.** `mirpaths.py` builds 23 crates of the cargo registry to MIR, `mircount.py` and `corenames.py` count: 32,633 fns, 7,210 (22%) of them derived. `infer.py` counts patterns in the source, 241,703 lines. Calls of core and alloc: 45,174 of 1,365 names;
the first 8 names have 55%, 28 have 74%, 90 have 87%.

**Inference.** `pat.py` runs 89 programs, one per pattern, against rustc. First run 64; after items missing in core, coercions and two changes to inference 81, with generic aliases of main 82. The other 7 need features.

**Inliner.** Cost per 1000 lines is linear in the instructions spliced in: 200-300 ns each. r100, everything up to 40 instructions: 2,950 fns, 54,000 calls taken, 112K instructions become 670K, and 294K after optimising; text 1478K -> 920K.
Checks: all test programs, r100, k100, r1m, m1 and the variants of r100 give the same output with and without; 341 fuzzed programs too; on wasm all of `tests/run*` and `tests/core` that `--core` can compile.

What went wrong in it, for whoever writes the real one:
- A hint to codegen (compare and branch in one, address of a call) is only valid for a value with one use *in all*; forwarding makes more.
- A value in a loop that has parts: a part that is not set again in a round keeps the old one. Parts need a mark where the aggregate is born, or live ranges are too short.
- Values that a threaded jump skips are used after the branch.
- A cast between two types of 64 bits is not nothing: arm64 made a sign extension from 32.
- Replacing by a copy needs an order: only definitions earlier than the use, or two copies replace each other for ever.
- wasm: no jump into a loop. *Falling* into a loop's label comes from outside of it.
- wasm: a call through the generic path takes the type of a constant argument to be 32 bits.

**Tried and dropped**
- *Inline every fn up to N instructions*: N = 8 doubles compile time, 40 multiplies it by 4 to 6, programs get 2-4% faster.
- *Derives as text*: 20% of r100 at the rate of real code.
- *Error types of `?` taken as equal if unknown*: rejects valid closures.

## 35. Numbers and the rest of the lexer (branch `numbers`)
**Floats** live in vector registers, numbered 32 to 63 in the same register sets as the integers, so the allocator needs no second copy of anything: a kind has a bit for "float", and a temporary asks for a register of its class.
Literals are read by the `parse` of the standard library that the compiler is built with, which rounds exactly, once as `f64` and once as `f32`; 80,000 random ones, many next to the middle between two floats, are as in rustc (`tools/litfuzz.py`).

**The runtime** is written in the language and compiled by the compiler itself (`core/src/lib/routines.rs`), and its machine code is a table in the compiler. A program gets the routines it calls, as instances. That needs no assembler, no second source per target, and
constants use the compiler's own arithmetic for the same operations. The price: after a change of codegen the table must be made again, twice, until it stays.

**`i128` and `u128`** are values in memory, like structs, that operators take apart into halves. `+`, `-`, comparisons, logic and shifts by constants are a few steps in place; `*`, `/`, `%`, other shifts and conversions from and to floats are routines. An integer
literal is a scalar until its type is known. If it turns out to be wide, the fn starts again with that variable bound from the start, which happens in no program without wide integers and costs those with them one more pass for some fns.

**Lexer.** Literals are checked where they are read, so nothing that decodes them later can stop early: an unknown escape used to drop the rest of the string silently. Doc comments are the expensive part, as they are in all real code: each must have something behind it, and no bare CR.

**Patterns** of floats and wide integers go through `exh.rs` as all others; bounds are 128 bits there. As in rustc, floats are never exhaustive without a pattern that takes everything.

**Cost** for programs without any of it, PGO, leaf, pinned, `-j 1`, median ms: 31470d8 (main) against d58fcf5.

| | before | after |
|---|---|---|
| k100 | 24.96 | 25.27 (+1.2%) |
| m1 | 258.2 | 261.3 (+1.2%) |
| r100 | 31.79 | 32.11 (+1.0%) |
| r1m | 362.3 | 367.1 (+1.3%) |

At `-j 8` between +0.4% and +1.0%. All of it is in the lexer (+6% there, bodies +-0.5%); the aim had been under 1% in total.

**C ABI against clang.** `tools/abifuzz.py` finds no difference on arm64 and wasm. On x86-64, 14 of 100 programs with 128-bit integers differ from clang 18, and rustc differs from clang in the same calls: we do what rustc does. The cause was not looked into.

**Intrinsics and the methods of numbers.** The IR has one op for all that takes a word and gives a word (`UN`: count, reverse, round, root), a rotation and a move between register files; the rest is bodies in core. x86-64 without extensions has no `popcnt`, `lzcnt` and rounding: shifts and a routine.
Programs that use none of it pay for a larger image of core only: 75a9367 against c470d8f, PGO, leaf, `-j 1`, median ms: k100 26.44 / 26.40, m1 272.5 / 272.1, r100 33.44 / 33.56, r1m 378.9 / 380.2.

**Atomics.** arm64 has an instruction for each (LSE), x86-64 for exchange, add and compare-and-exchange; the others are loops in core. Orderings are kept for loads, stores and fences, where they cost: a sequentially consistent store is `xchg`, others are plain on x86-64.
For read-modify-write the weaker forms were left out, on x86-64 they are the same instruction. `tests/run_libc/20_threads.rs` has four threads count, lock, publish and do what Dekker's lock needs.

**How much of this real code has** (corpus of SPEC 13.1 without two crates that were not at hand, 705,211 code lines, by text; `experiments/measure/numbers.py`), per 1000 code lines, against the new benchmark `r100n`:

| | Corpus | r100n |
|---|---|---|
| `f32`, `f64` / float literals | 1.58 / 2.08 (57% of these in jiff) | 1.67 / 1.22 |
| `i128`, `u128` | 0.71 | 0.55 |
| `checked_*` / `saturating_*` | 0.71 / 0.45 | 0.63 / 0.50 |
| zeros, ones, rotate, swap / bytes | 0.21 / 0.54 | 0.64 / 0.32 |
| `Atomic*` / orderings | 0.51 / 0.76 (78% in tokio) | 0.68 / 0.86 |

`wrapping_*` is 0.59 in the corpus and 24 in all `r*` files, whose checksums are made with it. Casts to 128 bits and to floats are more frequent than they should be.

Time (5abe8c6, PGO, leaf, median ms, `-j 1` / `-j 8`): r100n 67.9 / 16.6, r100m 67.2 / 16.0, r100 33.9 / 8.8. No older version compiles r100n.

**Constants shared by value.** `&CONST` is one object if the value holds no `UnsafeCell` and nothing that needs drop (`ceval::holds`, once per constant), else a copy. e5f2d64 against 5abe8c6, PGO, leaf, `-j 1`, median ms:
k100 26.52 / 26.57, m1 275.8 / 273.1, r100 33.76 / 33.98, r1m 385.1 / 386.8, r100m 67.35 / 67.18.

**libm.** 1,150 results of the functions of `f64` and 1,056 of `f32`, bit for bit against rustc: on macOS all equal; on Linux all but `cbrt`, which rustc takes from compiler_builtins and not from glibc (it is in core now); on wasm 11 differ by one unit in the last place,
since wasi-libc has newer algorithms than rust-lang/libm, and `acosh` of a negative number is NaN here and -1.6 there. Text of core for this: 246 KB; the image for wasm grows by 0.2 MB, others by nothing to speak of.
`%` in a closure whose operands only turn out to be floats later: the body is read again (`Fx::rems`), as for pointers that turn out fat.

## 36. Several crates, images, core as an image
Branch `crates`. Design and what was built: docs/design/crates.md. PGO, leaf, unless stated.

**Single files pay** for the new layer below them (f301351, with core in an image, against fe218ae with core as text; medians of 30, %):

| | r100 | r1m | k100 | m1 | r100m |
|---|---|---|---|---|---|
| `-j 1` | +3.2 | +2.4 | +2.9 | +3.4 | +2.9 |
| `-j 8` | +2.7 | +0.8 | +3.0 | +0.5 | +1.7 |

This is more than the 1-2% that were the goal. Counted for m1 at `-j 1`: user instructions +1.1%, page faults equal, user cycles +5%. The same binary with `--no-core` runs 1% fewer instructions than main and still takes 3% more cycles. So the larger part seems to be the layout of the
code, which changes from build to build: the build before (456e3d6 against d49ade6) had +0.6% on m1 and +1.0% on r1m at `-j 1`. Tried since: 8 builds of each version from the same PGO profile, with the functions in another random order, m1 at `-j 1`, user cycles. As linked +4.4%, median of the 8 orders +2.6% (r100 +3.1 / +2.0, k100 +4.0 / +2.3); one version alone varies by 1.2-2.2%
over the orders. So nearly half was layout and 2-2.6% is work: lookups of new names in the image, and method calls whose name some trait of core also has. Since core has macros, each statement asked if it was one: now only where a macro can begin (a9ea2e3: -0.3% instructions on m1; time -0.7%, less than the noise of layout). The crates alone, before core came in (f34e6ce against e77ea7b): +0.9 to 1.4% at `-j 1`, +0.1 to 2.7% at `-j 8`.

**What core below everything cost at first**: 4-6%. Found and removed:
- *Tokens lost their huge pages* (`-j 1`): the reservation started with those of the image. 6,700 more page faults on m1, 9 ms. Now the first token of the program is on the start of a huge page.
- *One struct with a bound* (`FlatMap<I, U: IntoIterator, F>`) made the check of all types in signatures necessary, 2 ms on m1, 4 on r1m. Now it is noted whether a type with bounds is applied at all.
- What did not matter: mapping the image. `setup` takes the same 0.2 ms (`-j 1`) and 0.4 ms (`-j 8`) with and without core.

An empty program: 0.65 ms with core below it, 0.59 with `--no-core` (Mac, plain build). As text, core cost 1.0-1.1 ms.

**Programs of several crates** (`tools/cratebench.py`, f301351, whole processes started from Python, minimum of 7, ms):

| | `-j 1` | `-j 8` |
|---|---|---|
| `fn main() {}` | 1.3 | 1.4 |
| one line, calls one fn of a library of 1.5M lines | 1.7 | 3.4 |
| calls all of that library | 303 | 67 |
| makes the library (136-142 MB) | 376 | 126 |
| 8 crates of 45K lines, each uses all before it: first / last library | 14 / 39 | 7 / 25 |
| the program on top | 70 | 20 |
| all nine one after the other (153-178 MB of libraries) | 277 | 151 |
| the 8 crates do not use each other: program, first time (makes the common image) | 211 | 118 |
| the same again | 70 | 20 |

- The last of the chain takes 3 times as long as the first, because it writes all below it again. That is the price of "one image has everything". With std (17 MB) below each crate of a large tree this will show. Ways out: sections that name a place in the file of the image below, or files that share blocks.
- A library is only checked, its bodies are compiled in the program that uses them. So a workspace compiles a body once per program, not per crate; a second program does the work again.

**Correctness.** Each test of the suite as library and driver behaves as the whole program does (`tools/split.py`, 508 on the Mac, 509 on leaf, 259 on wasip1, no exceptions). Programs are the same for every `-j` and both hosts; the images are not above `-j 1` (symbols are numbered by schedule).

**tests/ui** (with `--shim`, aux crates now built): 6,305 of 18,682 relevant pass (1fc6c03).

**Found by the way**
- 305 tests with auxiliary crates showed checks that are missing in general and were hidden by "no crates": E0277 for `[NonCopy; n]`, order and number of generic parameters, E0659 in imports, E0200.
- A pattern of a private field: `exh.rs` compared a visibility that still had a flag in it. Only `split.py` saw it.

## 37. Features without library design (branch `surface`)
Order and what each unlocks: docs/research/upstream-tests.md. Tests: `tests/run_surface`, `tests/reject_surface`. Cost: M user instructions at `-j 1`, PGO, leaf, against the commit before.

| Feature | r100 | r1m | k100 | m1 | tests/ui passed (with shim) |
|---|---|---|---|---|---|
| before | 261.4 | 2,653 | 207.9 | 2,047 | 4,640 |
| attributes | +0.2% | +0.2% | +0.2% | +0.2% | 4,963 |
| `repr` (main before it: 5,017) | +0.2% | +0.2% | +0.2% | +0.2% | 5,035 |
| patterns, exhaustiveness | +0.1% | +0.1% | +0.3% | +0.3% | 5,152 |
| statics, `const { }`, promotion (medians in time, -j 1) | +0.6% | 0.0% | +0.9% | | 5,799 |
| the same with main 31470d8 | +0.2% | -0.1% | -0.3% | -0.1% | 6,363 of 18,682 |
| const generics (medians in time, -j 1) | +0.6% | +0.9% | +0.7% | +1.0% | 7,292 of 18,683 |

**Attributes.** Those that occur in most files are found by symbol number, all others by text in a cold fn, so the table of predefined symbols does not grow. Positions in bodies cost one compare per element of a list. `feature` accepts nearly every name: a list of what is known would be 600 names of the
compiler and as many of the library, and what a feature allows is an error of its own where it is used. The exceptions are those that change meaning silently (`never_type_fallback`, `no_core`, two of the patterns of 2024).
Most of what tests/ui still wants here is `define_opaque` (360 tests, with `type X = impl T`), then attributes of rustc's own.

**`repr`.** Unaligned loads and stores need nothing on any of the three machines: arm64 `ldur` or an address computed first, x86-64 `movups`, wasm's alignment is a hint. Only the reference to a packed field must be found: places inside packed structs are
listed per fn, with their type and what alignment they still have, only if the crate has a packed struct. Alignment above 16 would need frames that align themselves.

**Patterns.** Each pattern leaves a list of nodes behind while it is read (what kind, how long with its parts, part of what). At the end of a `match` one pass over these settles nearly all: an arm that takes everything, or a bit per variant whose parts take everything.
The rest waits for the end of the body, when types are known, and goes through the algorithm of rustc (a matrix taken apart by columns), without its search for unreachable arms, which is only a lint. So the check costs nothing measurable in the benchmarks. `tools/patfuzz.py`
found no difference to rustc in 200 programs with 30,000 matches, neither in which are exhaustive nor in which arm is taken.
Text is compared in words of 8, 4, 2 and 1 bytes with immediates after its length: no call, and constants can be evaluated through it. A decision tree would test less often than arm after arm, but has not been needed.

**Statics and constants.** Evaluation is on demand, from any thread, under one lock. An object of a static exists before its value, so that statics can point to each other in circles; one of which only the address was needed gets its value when the outermost
evaluation ends. The value is published by a new pointer in the table, never by changing the object: other threads may be reading it. Promotion looks at the tokens of an operand of `&` before compiling it (is this constant, by rustc's rules?), and only operands of `&` pay.
A `const { }` or promoted value in a generic fn becomes a constant with the parameters of the fn. Constants in branches that are not taken must have a value too: a mark in the IR says where such a branch begins, and only bodies that have one are read again.
An error is reported at the statement that ran: `Fx::marks` has where each begins, which only constants fill in.
Imports are only what code refers to that `main` gets to (`link::live`), as after a linker's garbage collection. The search cost 5% of the time of m1, so it is left out if all names are in every libc.
Statics of `extern` blocks are reached through the slots that calls to imported fns use anyway; in data the loader puts the address itself.

**Const generics.** A constant argument is a type: `Tk::Val(type, value)`, interned like any other, so instances, unification, selection, coherence and images need no code of their own. The length of an array is either a number or, with bit 31, such a type (a parameter, a variable, a value),
so programs without const generics see a compare per array type. Lists with constants are marked by a bit in the position of the list (`GC`): only these are looked at when arguments are checked. `N` in a body is `op::ACONST` with the parameter, as an associated constant is.
Arrays in core (`core::array`) are generic over the length since then: `==`, order, `Hash`, `Debug`, `for` by value, `map`, `from_fn`. `Default` stays a macro for 0 to 32, as in Rust.
The first version cost 5-8% (r100: 279.4 to 300.3 M instructions), and not because of constants: `array::IntoIter` was the first type of core with a `Drop`, and one such type turns on the tracking of moves for all bodies. That `Drop` only drops what
the iterator holds, which does nothing as long as no type outside core has one. So a `Drop` marked `#[rustc_drops_only_contents]`, which only core may write, does not set `G::dr`; only `needs_drop` asks the types themselves then (`has_glue`). Without the mark, as for a guard of `RefCell`, it is set.

**`impl Trait`.** As an argument it is a parameter without a name behind the others. In a result it is `Tk::Proj` of an entry in the table of associated types that
belongs to the fn, with the fn's parameters as arguments. Bodies treat it as they do a parameter: its bounds are put into scope when the type first turns up (`know`),
and its values are in memory. Bodies are checked in parallel and in any order, so what it is comes out only when all are done. Hence bodies in which one turns
up are kept, as generic ones are, and compiled afterwards as an instance without arguments; from then on `subst` puts in the type behind. All others are compiled
at once, as before, so programs without it pay nothing but a test of a flag. The type behind one of another crate is found by checking that body when it is needed.
Auto traits are the one thing that leaks: a bound such as `impl A: Send` is taken to hold, noted with the bounds in scope, and looked at after all bodies (`leaked`).

**Associated types with parameters** (core/src/gat.rs). Lifetimes are erased, so `type Item<'a>` is an ordinary associated type, and that is most of them. With types or constants
the arguments of the projection are a pair, those of the trait and a tuple of its own, and only what takes a projection apart had to learn of it. In a generic body such a
type may have arguments that are not known yet (`m.go(k)` where `M::Out<K, 3>` is expected): there is nothing more to resolve then, so it is compared part by part, as an opaque type is.

**`impl Trait` in the result of a trait's fn.** The walk that finds the items of a trait makes an associated type without a name for each `impl` behind the `->`. The rest is what associated types with parameters do already. An impl
says what they are by the type of its fn: the two signatures are laid side by side, and where the trait has its nameless type the impl's type is entered. A provided fn has its result read a second time, as that of an ordinary fn, which
gives the opaque type its body defines.

**Labelled blocks** are loops that are not run again: the same code for `break`, another check for those without a label.

**Let chains, `if let` guards.** A condition is a list of parts with one label to leave to. What makes it more than that is edition 2024's order of drops: temporaries of the scrutinee go before `else`, those of a block's tail before its
locals. The edition is that of the crate the code comes from, so bodies of library crates that are read again in the final program keep theirs.

**`offset_of!`** is written in core as in the real one, `builtin # offset_of(..)`; it is the address of the field in a value at address 0, made with the same instructions as any place, so generic types need nothing more.

**Unions** are structs with one bit in `Adt::repr`: all offsets 0, nothing to drop, nothing known to be valid. Items in fns are found by looking at all tokens of a file; the word `union`, which
is no keyword, is one more comparison there. `u.a = x` is safe and `u.a += 1` is not, which only shows behind the place: the few tokens after an access outside of `unsafe` are looked at.
`tools/abifuzz.py` makes unions too: no difference to clang on arm64 (400 programs) and wasm (400). On x86-64 (500) the programs that differ from clang 18 are those in which rustc does too, but for one; that one (seed 9469) is clang 18
putting an integer on the stack behind an `i128` that did not fit, though a register is left; rustc and we use the register, and rustc's program only happens to find the right bit there. **Derived `Copy` and `Clone`** now need fields that have them.

**Variadic extern fns.** The extra arguments go with a call like type arguments, so calls of other fns look as before; how they are passed is decided with the rest of the C ABI, in `cabi.rs`. `tools/abifuzz.py`
now also calls variadic fns with up to 14 of them: 200 programs on wasm and 100 on arm64 macOS (`snprintf`) without a difference to clang.

**Specialization.** Which impl specializes which is found where overlaps are looked for, and only in a crate with the feature: each impl then has the number of the nearest one above it. Selecting an impl costs the same as before
unless two fit; an item that is missing is looked up along that chain. The parameters of the impl above that only its bounds settle (`I: Iterator<Item = &'a T>`) need the bounds on associated types looked at before the others.

**Expected types of arguments.** rustc unifies the result of a call with what is expected of it in a trial, and coerces each argument to what its parameter would be then, after which the parameter has
this type anyway. So `Fx::expect` binds the type arguments before the arguments are read, if they occur in one of them; the trial is not needed. A type without a size for an argument passed by value
stays a hint, and so does a number for a result that is a bare parameter, since in `1u8 + f(..)` it is only the type of the left operand. 101 of 108 small programs do the same as with rustc (SPEC 6.3
has where more is accepted). It costs programs without use for it 0.2 to 1.1% at `-j 1`.

**Undefined behaviour in constants.** The interpreter's memory has a bit per byte for "not set", and a value in a register one for each of its bytes, as unions are moved in registers although only a part is set. An object that is
finished has a list of ranges, empty for most. Values are looked at once, when a constant is done, not at every move. Two old bugs came to light since accesses outside of an object are no longer let pass: a block with `let` in the
type of a constant (`[u8; { let n = 3; n }]`) left its variables behind, so that the value went to the wrong one, and variables of fat type had room for one half only.

**The real core compiles** (`tools/realcore.py`): 198 items are blanked, 153 of them for `f16` and `f128`, which have no code here, against 2,555 runs that ended in the middle before. What it took were some thirty small things rather than one large: what bounds
and expected types say, in which order, was most of it. Of 14 first programs on it (arm64 macOS) those with `for` over a range, `Cell`, `try_from`,
`"12".parse()` and a failing `assert!` do what they should. The others do not yet: all that can panic with a message lack `panic_impl` (a `#[panic_handler]`), `write!` with arguments never ends, `Option<NonZeroU32>` has no niche, and `split` stops because a derived `Debug` has no real `fmt` here yet.

**`?` on any type.** `Option` and `Result` keep their own code. For all others `branch` and `from_residual` are called, as rustc does for every type; that would be two calls and a value in memory at each `?`, as nothing is inlined here.

**The `Fn` traits by impls.** A callable type had been one of four things that the compiler knows. Now what calls a value of a parameter type asks for the instance (`FSHIM`): the shim of a type with impls puts the arguments into a tuple and calls the method. The other way round,
`f.call((1, 2))` on a closure takes the tuple apart (`FSPREAD`). Closures are called with their arguments one by one as before, so programs without such impls pay for none of this. A vtable of `dyn Fn` has a slot for each of the three traits, one more than before.

**Closures in constants.** The evaluator runs the body kept for the closure, with the address of what it captured as first argument; a call through a parameter looks through references for the closure or fn item, as code generation does.

**Trait aliases** are traits with one impl for all types, made when their bounds are read: `impl<T: B + C, ..> A for T`. Selection, implied bounds and errors then need no new rule. Three places had to know them: `use` (methods come from the traits behind the alias), `dyn` (replaced by what is behind it) and the check of lifetimes, whose head ends at `;`.

**Found on the way**: a comparison borrows what is on its right also when the left side is a number (`22 == *x` with `i32: PartialEq<T>` was a move out of `*x`); `&(impl Tr + ?Sized)` in an argument did not take types without a size, as only the written list of parameters was searched for `?`; and a body of a library that is read again keeps to the features of its own crate, for which the image now holds them.

**A fn that knows what its `impl Trait` is**: `let x: u32 = f(n - 1)` inside `f` had been an honest error, as values of an opaque type are kept as those of a type parameter are, `u32` in a register. Now such a body is read twice: first with the opaque type, of which only the bounds are known, and if it is taken for another type there, again with one type variable for both. So most bodies cost nothing, and no value has to change its form.

**Items in types.** The blocks of array lengths, const arguments and discriminants may hold items, like bodies. The heads of items are searched for a `{` after `;`, `=`, `<` or `,`, a pass over tokens that have just been skipped.
**`no_implicit_prelude`** is a bit of the module and one like a feature of the crate: the prelude is only asked about modules if some module has it. **The real core** compiles in 198 runs of tools/realcore.py, nearly all that is taken out being f16 and f128.

**Constants in signatures.** `fn f() -> [u8; S.n()]` needs the signature of `n` while signatures are read. So they are read in two rounds: what fails for want of another comes last, one by one, and the evaluator asks for a signature it lacks (`ceval::early_sig`, `G::sigs`). With one thread, that is for small programs, there was no second round before.

**`&raw` of a temporary** (E0745) is decided by the tokens of the operand: a variable, a static, `*x`, or a part of something that is reached through a reference. The type of a part is only looked at if what it is taken from has no name: then that is read once more on its own (`Fx::raw_place`).

## 38. What unused features cost at `-j 1` (branch `crates-2`)
User cycles and instructions, leaf, PGO, `-j 1`, minimum of 7, against 4e0b906 (before attributes). d6b253d is what this was put on.

| | 05a014e | d6b253d | with this | d6b253d: instructions | with this |
|---|---|---|---|---|---|
| m1 | +9.1% | +14.7% | **+9.9%** | +17.0% | +13.5% |
| k100 | +10.9% | +16.5% | **+11.0%** | +16.8% | +13.3% |
| r100 | +9.8% | +14.5% | **+11.8%** | +14.6% | +12.0% |
| r1m | +9.2% | +12.9% | **+11.1%** | +14.6% | +12.0% |

Part of the cost was not more work but waiting: a struct written in parts of 4 bytes and then copied or read as 8 or 16 has to leave the store buffer first (`ls_bad_status2.stli_other:u`). k100 had 2.78 M such stalls at 4e0b906, 3.25 M at 05a014e, 1.85 M with the first three steps below.
Points of cycles that each step took off the distance to 4e0b906, in the order made, measured on 05a014e's successor 1beb850. One run each, so half a point means little.

| Step | m1 | k100 | r100 | r1m |
|---|---|---|---|---|
| The lexer notes no item keywords; `Collect::body` looks for them, 16 tokens at a time. `scoped` without recursion, ranges out of `expr1` | 2.9 | 2.2 | 1.4 | 1.2 |
| `E`, an expression's type and value, is two words instead of four parts; labels of a pending bool are in a table beside it | 0.7 | 0.8 | 0.7 | 0.4 |
| `&Func` instead of copies of it, variables are `E`, `pre` returns what it does not change | 1.9 | 1.5 | 1.3 | 2.0 |
| The code generator reads instructions by reference | 0.9 | 1.5 | 1.5 | 1.3 |

No gain, left out: remembering that a name does not exist; lists of types filled in place; copying runs of a string at once, and a table of which fns have code for the linker; `E` with a packed `V` (+6% instructions).
What is left is not explained. 8 to 9 points of instructions came between 05a014e and d6b253d, after the measurements above, and nobody has looked for them yet. Random function orders, to tell layout from work, have not been run for this.
Where the 8 to 9 points of instructions between 05a014e and d6b253d came from: nearly all were there at 75a9367, that is with floats, 128-bit integers and the whole lexical grammar. On m1, in points of the instructions of 4e0b906 (cycles in brackets):

| | lexer | bodies | code | items | rest |
|---|---|---|---|---|---|
| 05a014e | 0.7 (1.7) | 5.7 (7.8) | 0.2 (0.7) | 0.3 (0.0) | 0.5 |
| d6b253d | 5.9 (3.9) | 7.8 (9.1) | 0.7 (0.8) | 0.9 (0.6) | 0.7 |
| with the steps above | 2.9 (2.2) | 6.8 (7.4) | 0.8 (0.5) | 1.3 (0.4) | 1.1 |

Two more steps, together about 1 point of cycles on all four files: string literals without `\` and CR are copied as a whole, not character by character through a closure; and a bit per name (`G::patsym`, 2) says if an inherent impl on a type that is neither struct nor enum has a fn of that name, so most calls of methods need not ask.
Against 4e0b906: m1 +10.0% cycles (+13.4% instructions), k100 +11.4% (+13.0%), r100 +12.0% (+12.0%), r1m +11.0% (+11.9%). In the same run 05a014e was at +10.4, +11.4, +9.8 and +9.9%: m1 and k100 are back at that level, r100 and r1m 1 to 2 points above it. The goal, half of the whole loss, is not reached.
Tried and worse: looking for CR and bytes above 127 in the lexer's blocks, to save the second pass over the text. That pass is 0.2% of the instructions; one more value alive in the lexer's loop cost 1.3%, as it has more of them than there are registers. The pass before the lexer instead of after it: no gain.
What is left is mostly in bodies, spread over many places without a single large one: methods look through longer lists since core declares its traits, calls and paths know more cases. Random function orders, to tell layout from work, have not been run for this.

## 39. Cost of `?Sized` for code without it (branch `core-2`)
PGO, leaf, `-j 1`, medians of 20, ms:

| | r100 | k100 | r100c |
|---|---|---|---|
| before | 33.91 | 26.17 | 43.43 |
| step 1 | 34.23 | 26.25 | 43.67 |
| step 1, `is_open_ptr` constant `false` | 33.86 | 26.02 | 43.40 |

So all of it was the question "thin or fat by instance?" in `cls` and `rv`, which every value passes, and not the layout of the code. Now `cls` asks in generic bodies only and `rv` not at all: such pointers are put together where they are made. In a second run (before 33.79, 25.92, 42.96) steps 1 and 2 together take 33.81, 25.80 and 43.06.

## 40. FreeBSD on x86-64 (branch `freebsd`)
`x86_64-unknown-freebsd` as fifth target. How it works: docs/design/targets.md, "FreeBSD". Code generator, C ABI, layouts and runtime routines are those of x86-64 Linux; new are about 45 lines in `elf.rs`, a row in `target.rs`, a table of names.
Where a choice was open:

| Choice | Taken | Why |
|---|---|---|
| `elf.rs` for both, or a file per system | one; a table `Os` and a few places that ask for FreeBSD | same segments, relocations and version tables |
| Entry point: `__libc_start1`, or what it does | `atexit`, `main`, `exit` by ourselves | `__libc_start1` is there since 14.0 only, and does nothing more for a dynamic program |
| Release of the table of names | 14.4, from the libraries themselves | what rustc's own builds link against, so a name means the same as there. Of the names that 12.0 has too, eight have another version or library since, so nearly all programs still start on 12.0. The lists in FreeBSD's sources need its build to be read right |
| Names newer than the table | no version | the loader then takes the only one there is; tried with `memalignment` of 15 |
| `name@VERSION` in `link_name` | supported, on Linux too | the crate libc uses it for `qsort_r` |
| Release in the note | 12.0 | the oldest that has the versions of nearly all names; nothing in the kernel tells it from later ones for our programs |
| Exports | only `environ` and `__progname`, one hash bucket | libc needs them from the program |

What the first look would have got wrong, found in the sources of the loader and `crt1.o` and not by trial: without `DT_HASH` every reference fails, since the loader learns the number of symbols from it; without the program's `environ` libc does not load; without
the note a program gets the behaviour of very old releases (before 7.0 and 8.0) for some signals and `mmap`. With these known the first program ran at the first attempt.

**Tests** run on a server that has other things to do, so nothing is compiled there: `tests/remote.sh` sends 40 programs at a time, runs them one by one with limits and low priority in a directory that disappears afterwards, and brings back what they print. rustc has no
library for FreeBSD on our machines, so its results for the host count. Three tests had to say more: `malloc` aligns up to 8 bytes to 8 only, `stdout` is `__stdoutp`, and libm's last digits differ (up to 2 units; `21_libm` allows that). `run_macros/q3` prints which system it is and is left out.
On FreeBSD 15.1: 447 programs of `tests/run*`, `panic` and `core`, and 32 of `tests/crates`, all right; also with writable and executable memory forbidden, with ASLR on and off, and started through the loader. Not tried: other releases, other fuzzers' programs, the compiler itself there.

**Cost for the others**: none. On the same sources (452 files, 440 for wasm, all but `run_freebsd`, whose `name@VERSION` is new for Linux) the output for the four older targets has the same hash as before. Time against main (6cd3ac1), leaf, PGO, minimum of 15: r100 35.88 -> 35.90 ms at `-j 1`, 9.18 -> 9.16 at `-j 8`; k100 26.85 -> 26.86, 6.82 -> 6.80; r1m 405.0 -> 405.8, 81.0 -> 82.3, whose medians are 82.95 and 83.05.

**The compiler there** (`tools/freebsd_host.sh`): compiled by the rustc that the system had, it worked at the first start; the only thing that would have failed, the flags of `mmap`, had been seen while reading. The proof is that 467 programs (454 for wasm) come out with the same bytes for all five targets as on macOS, with
`-j` 1, 2 and 4, and 1,882 rejected programs with the same messages. Programs of several crates, cargo (1.98) with derust as rustc, 200 damaged libraries and the tests of files, privacy and `cfg` pass as well.
rustc is not asked there: expected results come from here. One early run of the script did ask it, about 1,882 wrong programs, as the mirror still had an older `reject.sh`; now each step first compares the commit of the mirror with HEAD.
A plain build on a small, slow machine: r100 96 ms at `-j 1`, 32 at `-j 4`; k100 74 and 24. No comparison with other systems follows from that; the time is spent in the same phases in about the same proportions.

## 41. Formatting and `println!` (branch `fmt`)
**Size and speed of a small program.** Hello world is 33,137 bytes (an empty `main` 33,073; rustc -O 471,712) and compiles in 1.05 ms on the M1 Pro. The 1.05 ms are for text without arguments. One `println!("{} {}", 1, "x")` adds 0.7 ms of bodies to an empty program, floats 1.7, `{:?}` of a float, a string and a tuple 3.2 (M1 Pro, not PGO, loaded):
what a program uses of `fmt` is compiled again for each program. Compiled code of core in the image would remove it; not tried.

**Compile time**, leaf, PGO, d7bc854 against 5f33332 before it, median of 25, ms:

| | k100 | r100 | r100m | r100n |
|---|---|---|---|---|
| `-j 1` | 28.08 -> 27.96 | 38.00 -> 38.30 | 70.55 -> 71.54 | 73.56 -> 74.20 |
| `-j 8` | 7.30 -> 7.49 | 10.01 -> 10.32 | 22.53 -> 22.67 | 23.66 -> 23.99 |

So programs that print nothing pay -0.4% to +1.4% at `-j 1` and +0.6% to +3.1% at `-j 8`; the aim was 0. 0.1 ms of it is in imports and headers, from a larger core; the rest is in bodies and was not explained.
**With formatting**: `r100f`, which is `r100n` with 4.3 derives of `Debug` and 2.5 formatting macros per 1000 lines, takes 80.73 ms against 74.99 (+7.7%) at `-j 1` and 26.49 against 23.94 (+10.7%) at `-j 8`, +6.4% in instructions. The aim was +2%. IR and code grow by 5%, so most of it is more program;
about 3 ms are the parts of `fmt` that each program compiles once (floats above all), which weigh more at `-j 8`, probably because they turn up late, one after the other.
**`--panic-messages`**: r100n +1.5% instructions, 74.43 -> 75.68 ms (minimum); r100f +0.8%.

**Run time** (`bench/runtime`, M1 Pro, loaded, user time against rustc `-O2`): `print` 2.5 times, `format` 12.4 times (of `-O0`, whose std is optimised, 4.4 times). One flaw was found with `perf` and removed: `[MaybeUninit::uninit(); N]` was filled byte by byte, 41% of the time of printing floats on x86-64.
What is left is flat: many small fns of core that are not inlined.

**The image of core** differed from one time to the next, by padding in one kind of record (`Niche`, `Lx`) and by the order of threads. Now one thread makes it, in 40 to 50 ms once per installation, and the padding is a field. Two compilers that make it at the same time: the first file stays (`tests/first.sh`).
## 42. What programs pay for features they do not use (branch `lean`)
Between fdc9bf8 and 627880b0 compiling `r100`, `k100`, `r1m` and `m1` got 27 to 34% slower at `-j 1` and 22 to 52% at `-j 8` (simbox), though none of them uses what came in between. `tools/creep.sh` measures this from now on, tests/compile_speed.tsv keeps the account (up to 28 December 2026 a file that is only in git's history, before d94c6d786). (The numbers at `-j 8` are only good to about 8%, see section 45; that it got much slower stands.)

**Where it goes.** The counters of the 7950X on r100 at `-j 1`, old and new: operations retired 265 -> 341 M (+28%), cycles +32%. The shares hardly move: waiting for instructions 49 -> 52% of all slots, wrong guesses 15 -> 13%, waiting for data 9.5 -> 8.7%, useful 28 -> 27%. So the compiler does more, and does it as well as before. No single place stands out. In instructions, without the lexer (M, under valgrind): types +8, code generation +5.5, method calls +11 (half of it was waste, see below), layouts +5, items +5, expressions +4, the frame of a fn +3; the rest is a hundred fns with less than 2 each.
The target does not matter: fdc9bf8 always made arm64 code, and the new compiler takes the same time for arm64 and x86-64.

**What helped**
| Step | Gain |
|---|---|
| All tables cut from one reservation instead of 70 `mmap` | 0.10 ms per run at `-j 1`, 0.16 at `-j 8` (7950X). On simbox, with the next step, the kernel's part of r100 at `-j 8` falls from 152 to 65 M cycles: the threads waited for each other's `mmap` |
| At `-j` > 1 one thread lays out core's image while the others lex | r100 -3%, k100 -6.7% at `-j 8` (7950X) |
| LLVM orders blocks by ext-tsp (a flag in `tools/pgo.sh`) | -2.5% on r100 and k100; fdc9bf8 gains it too |
| UTF-8 is checked only where a file is not ASCII | -0.6% instructions |
| Imports: no walks over all of them for names and globs that only core has | -1.3% at `-j 8` (not proven, section 45) |
| Methods: if the type's own method comes first by the rules, no search through the traits (`Fx::at_once`); `len` of arrays | -1.0 to -1.4% cycles; r100 looked up 3552 of its 26,000 methods twice, m1 14,387 calls of `len` in seven steps each |

**What did not**
| Idea | Result |
|---|---|
| `Fx` for several fns, then `cg` for them, 100 to 5000 instructions of IR at a time | misses of the instruction cache -9 to -25%, cycles at `-j 1` 0 to -1.4%, time the same; r100 at `-j 8` +11 to +28% (part of it may be the clock, section 45) |
| A short path in front of `unary` and `binary_since` for variables, small numbers and plain types | -1.0 to -1.9% instructions, time -0.1 to +0.5% |
| Hot and cold code in sections of their own, functions split, other limits for what counts as cold | no better than ext-tsp alone, some worse |
| No tail duplication, partial inlining, functions aligned to 64, no unrolling, vectors of 128 bits | within 0.5% |
| No vectorising | +3.4 to 4% |
| `opt-level = "s"` | +21% |
| No walk through all tokens for calls of item macros, if no macro of core that can be called has its name here | -0.3% instructions, no time |
| A look for non-ASCII text inside the lexer's blocks of 64 | lexer 10% slower |

**Lessons.** Count work, not cache misses. What paid was work done twice: `tools/prof.sh` does not show it, but the number of calls of each fn in callgrind, old against new, does.
Calls of each fn are now close to what they were, so what is left is that each visit does a little more; no single change will bring it back.
A short way has to do all that the long way did. `len` of an array gave the constant and forgot the array, so that `[D(1), D(2)].len()` dropped nothing: the outputs differed, the difference looked harmless in one place, and only running all tests showed it. Core compiled as a library by several threads, and the build with assertions, found two more faults, in the image that is loaded beside the lexer. So: `tools/check.sh` after each step, not after several.
Timings of one machine do not hold for another: the `mmap`s cost 5% on the 7950X and 25% on simbox. (The 25% are from `-j 8` without a pause, section 45. What stands are the 87 M cycles in the kernel, about 2.4 ms of 15.)


## 43. Programs that use the newer features (branch `newbench`)
**Programs.** `minigen --profile modern` (`n100`, `n1m`; `bench/inputs/README.md`) and `tools/featstress.py`, one program per feature. Output equal to that of rustc 1.100.1 for 101 generated programs
of 300 to 6000 lines, for `n100` and for `n1m`. No `Vec`, `Box` of the real library or `async` in the profile yet.

**Rates.** `experiments/measure/src/bin/features.rs` counts features in a corpus of 747,015 lines of crates and in the generated file. Per 1000 code lines, corpus / `n100` where they differ most:
literals 79 / 292, string literals 35 / 81, struct literals 14 / 54, `let` 65 / 127, arithmetic 21 / 55, comparisons 18 / 40, casts 8 / 18, `len` and `is_empty` 11 / 26 (denser in `n100`);
`?` 30 / 17, index 8.9 / 3.7, `where` predicates 8.7 / 2.4, `unwrap` 5.7 / 1.5 (thinner). So no tuning to these. Measured before one last small change of the generator.

**Times.** 91bc2d24 (main at 3cacdf17), PGO, simbox, `-j 1`, minimum, ms:

| | total | lex | collect | sigs | bodies | link | ns per token |
|---|---|---|---|---|---|---|---|
| `r100` | 52.9 | 8.3 | 2.0 | 3.7 | 36.4 | 0.5 | 74 |
| `n100` | 148.1 | 10.1 | 3.1 | 5.8 | 122.6 | 3.0 | 189 |

Same build, `tools/leaf.sh`, minimum of 15, total ms (ns per token), `-j 1` / `-j 8`: `r100` 54.0 (76) / 18.3 (26); `r1m` 559 (76) / 144 (20); `n100` 146.9 (188) / 47.0 (60); `n1m` 1486 (192) / 392 (51).
So ten times the program costs ten times as much, and `-j 8` helps `n1m` 3.8 times. Of the 47 ms of `n100` at `-j 8`, 26 are bodies.

rustc 1.100.1 (flags of SPEC 9): 2841 ms for `r100`, 5421 for `n100`; with `-Zthreads=8` 1277 and 2497. `r100` to `n100`: user instructions 330M to 759M, instructions per cycle 1.47 to 1.19, page faults
2260 to 6155.

**Where it goes** (an instrumented build without PGO, so shares only; bodies 157 ms there). Front end of plain fns 93.5 ms, 13 us per fn (`r100` 5.9); their code 22 ms; 10,321 instances of fns of core
15.7 ms; 7516 instances of the program's own 15.2 ms; generic fns checked once 7 ms; closures 3 ms. All instances are a fifth of bodies.

**Quadratic.** `Fx::probe` and `trait_item` walk all traits that have a method of the name, and ask for each whether it is in scope before whether there is an impl: 77 to 94% of `box_dyn`, `dyn_calls`,
`gats`, `impl_trait_arg` below, where 2000 traits share a method name; 2% of `n100`. `overlaps` (28%) and `find_impl` (12%) in `traits_std`: many impls of one trait.
Then, linear: the table of types (`Ids::seek`) 3.4% of `n100` against 1.7% of `r100`, cache misses; the kernel 9.8%, for page faults.

**Per feature.** One copy is a small group of items that uses the feature a few times; "beyond plain" is what it takes more than as many tokens of `plain` (31.3 ns each). us:

| program | copies | tokens per copy | per copy | beyond plain |
|---|---|---|---|---|
| gats | 2000 | 318 | 463.15 | 453.21 |
| box_dyn | 2000 | 240 | 446.75 | 439.25 |
| dyn_calls | 2500 | 240 | 412.40 | 404.87 |
| impl_trait_arg | 2500 | 165 | 58.04 | 52.86 |
| adapters | 1500 | 245 | 58.27 | 50.61 |
| traits_std | 2000 | 357 | 60.70 | 49.54 |
| assoc_bounds | 1800 | 343 | 55.83 | 45.11 |
| macro_items | 900 | 269 | 41.89 | 33.48 |
| option_methods | 1500 | 199 | 31.33 | 25.12 |
| const_eval | 1200 | 211 | 28.75 | 22.16 |
| derive_ord_hash | 1500 | 226 | 28.20 | 21.14 |
| impl_trait_result | 2000 | 158 | 21.90 | 16.97 |
| display_write | 2000 | 209 | 20.40 | 13.87 |
| str_methods | 2500 | 220 | 20.64 | 13.74 |
| slices | 2500 | 214 | 15.60 | 8.89 |
| derive_debug | 2000 | 179 | 14.00 | 8.41 |
| const_generics | 2000 | 315 | 17.85 | 8.01 |
| question_mark | 2500 | 302 | 16.64 | 7.17 |
| wide_integers | 3000 | 126 | 9.73 | 5.77 |
| for_loops | 3000 | 160 | 10.67 | 5.64 |
| operators | 2500 | 252 | 13.32 | 5.42 |
| derive_copy_eq | 3000 | 186 | 10.47 | 4.63 |
| patterns | 3000 | 342 | 14.33 | 3.61 |
| statics | 3000 | 216 | 10.37 | 3.59 |
| macros_2 | 2000 | 140 | 7.80 | 3.43 |
| panic_messages | 3000 | 122 | 7.00 | 3.17 |
| slice_patterns | 3000 | 191 | 7.37 | 1.37 |
| let_else | 3000 | 155 | 6.20 | 1.33 |
| floats | 3500 | 138 | 5.34 | 1.01 |
| let_chains | 2500 | 135 | 5.08 | 0.84 |
| plain | 4000 | 146 | 4.58 | -0.01 |
| unions_repr | 3000 | 290 | 8.73 | -0.36 |
| cfg_attributes | 3500 | 333 | 5.03 | -5.41 |

**With the real library (`n100l`).** `--with lib,async`: `Vec`, `String`, `format!`, `Arc`, `Box<dyn Error>` and `async fn`; only `BTreeMap` is a stand-in. Same output as with rustc for 46 programs of 300 and 3000 lines.
Per 1000 code lines, corpus / `n100l`: `Vec` as a type 7.1 / 6.1, methods of `Vec` and `String` 9.4 / 9.6, `vec!` 2.1 / 3.5, `String` 1.7 / 3.8, `to_string` and `to_owned` 1.3 / 3.7, `format!` 2.0 / 0.9, `Rc` and `Arc` 3.3 / 2.4 (nearly all
`Arc` in both), `Box` 2.0 / 2.0, `Box<dyn ..>` 0.95 / 1.12, `async fn` 0.46 / 0.34, `.await` 0.73 / 0.51. Corrected against `n100`: `?` 30 / 22 (was 17), arithmetic 21 / 40 (was 55), `let` 65 / 101 (was 127). Still too many: literals that
are no strings 79 / 237, struct literals 14 / 42; too few: index 8.9 / 3.9, `unwrap` 5.7 / 1.3. That is not a matter of rates: the generated fns are small and seldom find a value of the right type in scope.

**A day of landings.** d4919af9 (23 December, 18:52) against e6653438 (that night), both PGO with one training set, leaf (Ryzen 9 7950X, governor `powersave`), alone, runs interleaved, minimum of 15 (45 for small
programs, 5 for those over 20 MB), total ms. "Saves" is e6653438 against itself with `--no-precompiled`. d4919af9 has no `Arc`, so cannot compile `n100l`.

| | d4919af9 `-j 1` | e6653438 | | d4919af9 `-j 8` | e6653438 | | precompiled saves `-j 1` | `-j 8` |
|---|---|---|---|---|---|---|---|---|
| `empty` | 0.59 | 0.65 | +10% | 0.76 | 0.86 | +13% | 0.01 (-2%) | -0.01 (+1%) |
| `hello` | 1.14 | 0.83 | -27% | 1.37 | 1.03 | -25% | 2.02 (-71%) | 2.35 (-70%) |
| `print` | 3.11 | 1.18 | -62% | 3.55 | 1.38 | -61% | 2.57 (-69%) | 2.91 (-68%) |
| `format` | 4.41 | 1.47 | -67% | 3.77 | 1.78 | -53% | 3.85 (-72%) | 3.53 (-66%) |
| `vec_tree` | 3.44 | 2.65 | -23% | 2.86 | 3.16 | +10% | 1.96 (-43%) | 0.58 (-16%) |
| `vec_map` | 3.16 | 2.54 | -20% | 2.86 | 3.09 | +8% | 1.98 (-44%) | 0.96 (-24%) |
| `k10` | 3.90 | 4.46 | +14% | 1.94 | 2.17 | +12% | 0.01 (-0%) | 0.01 (-0%) |
| `r30` | 12.6 | 14.2 | +13% | 4.16 | 4.58 | +10% | -0.08 (+1%) | -0.14 (+3%) |
| `k100` | 28.1 | 32.0 | +14% | 6.90 | 7.66 | +11% | -0.07 (+0%) | 0.05 (-1%) |
| `r100` | 37.6 | 42.7 | +14% | 9.44 | 10.4 | +11% | -0.04 (+0%) | 0.19 (-2%) |
| `r100c` | 46.9 | 53.9 | +15% | 12.0 | 13.4 | +12% | -0.01 (+0%) | 0.18 (-1%) |
| `r100cd` | 54.1 | 59.3 | +9% | 13.4 | 14.1 | +5% | -0.06 (+0%) | 0.62 (-4%) |
| `r100m` | 69.4 | 75.6 | +9% | 21.3 | 23.1 | +8% | 2.74 (-3%) | 2.74 (-11%) |
| `r100n` | 71.4 | 77.3 | +8% | 22.9 | 24.2 | +6% | 3.93 (-5%) | 2.27 (-9%) |
| `r100f` | 78.3 | 79.8 | +2% | 24.9 | 25.1 | +1% | 5.80 (-7%) | 2.29 (-8%) |
| `n100` | 106 | 111 | +5% | 30.6 | 31.7 | +4% | 8.79 (-7%) | 3.12 (-9%) |
| `n100l` | - | 121 | - | - | 35.9 | - | 10.2 (-8%) | 3.13 (-8%) |
| `m1` | 279 | 327 | +17% | 53.3 | 59.7 | +12% | -1.51 (+0%) | 0.60 (-1%) |
| `r1m` | 416 | 471 | +13% | 86.2 | 94.2 | +9% | 3.73 (-1%) | 2.38 (-2%) |
| `n1m` | 1137 | 1235 | +9% | 282 | 301 | +7% | 30.0 (-2%) | 23.2 (-7%) |
| `n1ml` | - | 1277 | - | - | 329 | - | 29.6 (-2%) | 23.7 (-7%) |

What prints or uses the library a lot gained; what uses nothing new lost 13 to 17% at `-j 1`. `r100`: user instructions 320M to 355M, page faults 2636 to 3368, instruction cache misses 402k to 583k; bodies 25.7 to
29.1 ms, link 0.41 to 1.16. Against fdc9bf8, before the features (`tools/creep.sh`): `r100` +51% at `-j 1`, +47% at `-j 8`; `k100` +44% and +43%.

rustc 1.100.0 on leaf, `n100l`: metadata 3362 ms, default 4818, `codegen-units=1` 5686, `-Zthreads=8` 2365; ours 121 and 35.9.

**Where `n100l` spends what `r100` does not** (e6653438, leaf, `-j 1`; much the same number of tokens, 770k and 714k). 42.7 to 121 ms: bodies +71 (of that instances of generic fns after the batches +23), link +3.5,
sigs +1.9, lex +1.3, collect +1.1. User instructions 372M to 885M, page faults 3368 to 9010, code 1.78 to 4.61 MB, types 13,778 to 43,491. By source: `glob.rs` +15, `fx.rs` +15, `util.rs` +8.5, kernel +7, `cg.rs` +5, `drops.rs` +3.
- 26,807 instances after the batches with 2.52 MB (94 bytes each), `r100` 4374 with 0.63 MB. Most time in `next`, closures, `from_iter`, `drop`, `digest`, `new`, `index`: small fns.
- `subst`, `inst`, `norm`, `intern_list` with their temporary lists (`Few`): together about +12 ms. 359,000 steps of `subst` for 64,000 different (type, arguments), 215,000 lists interned for 27,000 different.
- `cells` and `has_glue`: 133,000 and 138,000 calls for 793 and 705 types, from `seek` in `ceval.rs`, each walks all fields (241,000 `parts`). Remembering both per type, tried in a copy: `n100l` -2.8% of user instructions
  (1059M to 1030M, build without PGO), `n100` -0.8%, `r100` 0, same output.

merge-next12 (01c5d9cf, with the index of section 44) against e6653438, simbox, PGO of two different training sets, minimum of 9, `-j 1` / `-j 8`: `r100` 56.3 to 54.7 / 13.5 to 13.3 ms, `n100` 145.2 to 146.7 / 40.9 to 41.2, `n100l` 158.0 to 155.6 / 45.4 to 45.6. **Of the numbers at `-j 8`, all from simbox without a pause, nothing holds (section 45): the differences are 0.5 to 1.5%, chance alone makes up to 7%.**

**With the features of that day** (e6653438, leaf, us per copy beyond `plain` at 26.9 ns per token): `gats` 295, `box_dyn` 285, `dyn_calls` 219, `vec_box_dyn` 183, `vec_sort` 138 (much code: 177 bytes per token), `async_trait` 81,
`vec_many_types` 71, `async_fn` 48, `traits_std` 47, `adapters` 44, `impl_trait_arg` 35, `arc_rc` 32, `box_dyn_error` 25, `vec_one_type` 18, `panic_messages` 13, `string` 7.7, `format_string` 5.8.
Twice the copies cost 4.7 times in `gats` and `box_dyn`, 4.3 `dyn_calls`, 4.0 `vec_box_dyn`, 3.8 `impl_trait_arg`, 3.6 `traits_std`, 3.0 `assoc_bounds`, 2.5 `async_trait`; the others are linear (up to 2.25). Before the index of section 44.

**Run time** (`bench/runtime/vec_*.rs`, leaf, user ms, derust / rustc `-O0` / `-O2`): sort 783 / 464 / 71, map 259 / 122 / 46, matrix 641 / 518 / 16, tree 1323 / 395 / 142. `-O` of that build changes nothing here. rustc's
`-O0` calls a library that was compiled with optimisation, ours makes `Vec` without.

With the index of section 44 (merge-next15, Mac, no PGO): twice the copies cost 1.7 to 2.2 times as much in all eight that grew faster before (`gats`, `box_dyn`, `dyn_calls`, `vec_box_dyn`, `impl_trait_arg`, `traits_std`,
`assoc_bounds`, `async_trait`).

## 44. Programs with many traits and impls (branch `featopt`)
`tools/featstress.py --grow COMPILER` makes a program per feature in four sizes and prints how the time grows with each doubling. Two searches were linear in the size of the program and ran once per call or impl: all traits' items of one name, all impls of a trait for one kind of type.
Lists of more than 64 entries are now sorted once, by the kinds of types in them (`crowd.rs`); shorter ones are read as before. `-Z crowd-items=N` and `-Z crowd-impls=N` set the two limits.

| Program (leaf, `-j 1`, plain build) | before | after |
|---|---|---|
| dyn_calls | 695 ms | 37 ms |
| gats | 707 | 40 |
| box_dyn | 666 | 86 |
| impl_trait_arg | 101 | 28 |
| traits_std | 110 | 49 |
| assoc_bounds | 77 | 52 |

The worst growth per doubling fell from 5.79 to 2.23. n100, r100, k100, m1 have no such lists: within 0.5% at `-j 1` (PGO).
The limit hardly matters: 16 to 256 are within 3% on these programs. 16 made n100 sort the names that core itself has often, 0.12% of its instructions.
What it finds is what the old search found: with limits of 0 and of 4 billion the outputs and errors are the same for all tests.

**The rest of n100** (114,381 lines with traits, closures, iterators, formatting). Its profile is flat: past code generation (9%) and the lexer (6.5%) no fn has more than 2.2% of the instructions. Together the steps below take 1.4% of the instructions (plain build, M1) and, on leaf with PGO, 0.9% of the time at `-j 1` and 2% at `-j 8`; r100 -0.4%.

| Step | Gain |
|---|---|
| Whether a type has a cell or drop glue in it is kept per type; each constant in a body asked for all types in its type again | -1.15% instructions |
| `G::exploding` collects arguments only of fns that have many instances | -0.3% |
| `trait_bounds` takes a used `Fx`, not a new one per trait (131 on n100) | 0.1 ms |
| One binary search per kind in long lists, our own hash for the objects of fns | box_dyn -6% |

| Idea | Result |
|---|---|
| Page faults | The 17,000 once counted were of the run that made core's image. A second run has 7,800, a quarter of them the output and moved lists: nothing to gain in one place |
| Instances of equal code share it | Much: 11,700 of n100's 22,700 instances and 13,900 of n100l's 28,300 have the code of another one, down to their calls: 37% of the bytes of all instances of n100l, at most some 8 of 121 ms if it were known beforehand. (An earlier count said 2.9%: it had left out the instances.) Many are fns such as `cast`, `as_ptr`, `new_unchecked`, `deref`, which are better put in place at the call. Not built: count again after that |
| A used `Fx` after each error in `each` and `retry` | no time on n100: it has few of them |
| Liveness in `async` bodies reads only loops again (`Fx::states`) | async_fn -1.7%, taken out |
| Remembering `select` within a body | not tried: what has no open variable is already remembered for all bodies |

**Types worked out again** (`n100l`, 113,509 lines). `subst` and `intern_list` take 8% of the time, but little of it can be spared: of 252,000 steps of `subst` 160,000 are a parameter by itself and 66,000 could be
looked up by type and list of arguments, of which 22,000 would be hits. A third of the lists are the types of generic bodies, once per instance (`Ir::instance`): 18% hits in a cache of 256, not built. Built: `Fx::intern_app`,
a cache for applied types as there was for tuples, 85% hits on `n100l`, 90% on `r100`; -0.2% instructions.

**What had been inlined into the fns that everything goes through.** Each feature made `primary`, `match_` and `ty_unsized` larger, and the compiler inlined parts of them that were fns of their own before: `ty_unsized` grew from 303 bytes and
a frame of 72 to 44,807 and 456, with the lookup through globs in it four times. `#[inline(never)]`, one after the other (simbox, PGO, 21 and 31 runs, median at `-j 1`): `match_` n100l 0, k100 -1.8%, r100 -1.5%, m1 -1.5%;
then `lookup_globs`, `clash`, `outside`, `tpath1`, `if_`, `rv`, `path_expr` and `block_` together n100l -2.1%, n100 -1.7%, r100 -1.8%, k100 -2.0%, m1 -1.2%, r1m -1.0%; nothing sure at `-j 8`. No gain: `call_fin`; `coerce_refs` with
`coerce_fn` and `reify`. `tools/creep.sh` prints the frames.

**What a panic has to drop** (`Fx::note_due`, `Fx::elab`). Both made the whole list again at each call, so a fn with n values took n^2 steps, also for values that were moved long ago. Now `Stack` knows from where on it has changed,
and `elab` from which node on the state of a path has. ms on an M1 (plain build, `-j 1`), before, after, and with `-C panic=abort`:

| One fn, lines | | before | after | abort |
|---|---|---|---|---|
| `let b = Box::new(..); let v = Vec::new(); drop((b, v));` | 4000 | 2603 | 14 | 8 (61 before) |
| `let a = g();`, all alive at the end | 4000 | 210 | 4 | 4 |
| `let a = match h() { Some(s) => s, None => return };` (the code itself is quadratic) | 500 | 840 | 39 | 9 |
| the second in an `async fn` | 2000 | 70 | 2.7 | 2.5 |

On `n100l`, whose fns are small, unwinding costs 65 instead of 80 of 1,060 million instructions. The rest is spread: larger code, tables, linking.

**Constants per type** (`ceval::depends`). With the real library a program evaluates `SizedTypeProperties::LAYOUT` for each type that it puts in a `Box` or `Vec`: 690 times 18 us on `n100l`. Its value depends on the size and alignment alone.
Constants whose parameters reach them only through such numbers are now looked up by these. 12,000 types with a `Layout` each: 204 -> 26 ms for bodies; `n100l` with `--image` 200 -> 188 ms in all (M1, plain build, `-j 1`).

**Lookups that the real library makes longer.** Millions of instructions with the real std, `-j 1` (`n100l`; `lay`, which asks layouts of many types):
which names are raw somewhere is a bit per name (`r#try` in the library made each name of a pattern look at the text): 1378 -> 1362; what the prelude
has, globs of globs there, and which fns are unstable go through `Fx::cached`: 1362 -> 1345, `lay` 354 -> 341.
Counted, but not built: substituting the types of an instance only when they are read (86 % of them are), and remembering what they become (14 % would be
found among the last 4096). What `n100l` still pays over our own core is 1.34 times the instances and 1.47 times the code, else spread below 1 ms per fn.

**Still more than linear.** Programs written for it, ms on an M1 (plain build, `-j 1`), before and after:

| Program | size | before | after | |
|---|---|---|---|---|
| Modules with `pub use mI::*` each, all in one | 500 | 40 | 13 | a module without globs of its own is not kept in the list of a search |
| | 1000 | 206 | 29 | |
| | 4000 | 8091 | 377 | still quadratic: each name asks each module |
| One `async fn` with as many `.await`s | 400 | 25 | 13 | `Fx::states` works on whole sets |
| | 1600 | 385 | 74 | |
| `let v = g()?;`, each with a destructor | 400 | 12 | 12 | each exit drops all that is alive: the code itself is quadratic. At 800 "function too large" |
| One module with that many items, `use ffi::*` | 8000 | 19 | 19 | linear |

## 45. The clock: why the same compiler was up to 10% slower at `-j 8` (branch `clock`)

**What it looked like.** `tools/creep.sh` gave `n100` at `-j 8` +11.1% for one batch of changes, with the same instructions and no difference at `-j 1`, while `n100l` got 3.5% faster in the same run. Hours later the same build was again
slower than its successor. So it seemed to belong to that build: an unlucky layout of code or data, such as two busy values in one cache line. That was wrong.

**What it is.** simbox (Ryzen 7 5800X, 8 cores) cannot keep all cores at full speed for long. When a compilation with 8 threads starts right after another one, its cores run at 4.0 GHz; 20 ms later they would run at 4.5 GHz.
Whoever starts at once pays for the one before. The work is the same to within a percent, only the clock differs (`n100`, 60 runs each, all cores counted from outside, M per run):

| | total, ms | clock, GHz | user cycles | kernel cycles | user instructions |
|---|---|---|---|---|---|
| `-j 8`, one after the other | 70.0 | 4.02 | 1415 | 360 | 1467 |
| `-j 8`, 20 ms of pause | 61.7 | 4.50 | 1423 | 377 | 1468 |
| `-j 4`, one after the other | 89.4 | 4.59 | 1287 | 220 | 1457 |
| `-j 4`, 20 ms of pause | 89.5 | 4.59 | 1287 | 221 | 1457 |
| `-j 1`, one after the other | 267.7 | 4.77 | 1187 | 142 | 1446 |
| `-j 1`, 20 ms of pause | 268.2 | 4.77 | 1188 | 143 | 1446 |

**Why it looked like a property of the build.** `creep.sh` took the lowest of 15 runs, which is right when disturbances are rare. Here the disturbed state was the normal one: without a pause most runs take 66 to 72 ms, and now and then one gets
about 61. Whether such a one is among 15 is chance. Drawn from 240 recorded runs of one build, the lowest of 15 against the lowest of another 15 differs by more than 5% in 13% of all cases (95% range -6.8 to +7.3%); with a pause the range is
-1.5 to +1.5%. That the same build came out slow twice was such a chance, too.

**How it was found**, with what was ruled out on the way (`n100`, `-j 8`):

| Question | Answer |
|---|---|
| Does it follow the build? | No. 120 runs per side in random turns: +1.8% instead of +11%; the build that `creep.sh` gave 67.8 ms had a minimum of 61.4 on the same night |
| The training of the PGO build? | No, the same with two of them |
| Where the library's image lies in memory? | No. Four images made separately agree within 1% |
| An image that was only just written? | No. As fast as an old one in each 5 s of its first minute |
| Where the compiler's file lies in memory? | No. Eight copies, half of them dropped from the page cache and read again: medians of 62.3 to 62.8 ms |
| Huge pages that the kernel refuses? | No. 35 given and none refused in every run, no compaction |
| Two values in one cache line? | No. Then the cycles would differ, and they are the same |

All these comparisons came out clean, and that was the clue. They ran under `perf stat`, and under it each run took 61 to 65 ms; without it, in the same random turns, 61 to 88. The measuring took the effect away. Even `perf stat -e task-clock`, which
uses no counter of the processor, did so. A parent process that waits, another priority, other cores, no randomised addresses, an empty environment: none of these changed anything. What was left is that `perf` takes some time to start. A plain `sleep` before the
compiler did the same: 5 ms helped halfway, 20 ms fully, and it did not matter whether that time was slept or spent in a loop on one core.

**To take away.**
- Look at all runs, not at their minimum: one picture of the distribution shows two states at once. The minimum is only good if the undisturbed state is common.
- Compare a build with itself first. If that differs, nothing else is worth comparing.
- Time and cycles are two things. With the clock beside the time (cycles / task-clock) this would have been seen on the first day.
- If a tool makes the effect vanish, the tool is the best clue there is.

**What was changed.** `tools/creep.sh`, `tools/bench.py` and `tools/layouts.py phases` wait 30 ms before each run, and `creep.sh` prints the clock of both sides. The proof, for three builds: the minimum of 15 runs, what `creep.sh` says of the second against the first, with the old program and the new one by turns, `-j 8`:

| | old program | new program | `-j 1` |
|---|---|---|---|
| `n100`, e318fce5 to 25383ddc | +7.6, -4.9, +6.2, +5.4, +6.2% | +2.4, +0.4, +2.4, +0.6, 0.0% | +2.2% |
| `n100l`, the same | +5.9, -1.7, -0.7, +3.9, +3.4% | +2.7, +1.4, +1.3, +2.0, +4.3% | +1.8% |
| `n100`, 25383ddc to 98645b55 | -7.1, +1.4, -2.8, +4.8, -1.9% | -0.7, -0.7, -1.6, -0.7, -1.1% | -1.0% |
| `n100l`, the same | -6.1, -2.6, -0.4, -1.3, +2.0% | -1.0, -0.7, -3.1, -1.4, +0.2% | -1.2% |
| `n100`, 25383ddc to itself | +2.6, -0.1, +4.4, +0.9% | -1.0, -0.8, +0.2, +1.0% | |
| `n100l`, the same | +3.2, +1.9, -1.5, -2.5% | +0.1, -1.3, -0.8, +0.4% | |

With the pause, the clock was 4.52 to 4.58 GHz on both sides every time. So +11% and -7% were the clock; what is true is the 1 to 2% that `-j 1` shows as well. One thing is left open: with the old program 25383ddc came out slower than e318fce5 four times
of five for `n100`, more often than chance alone would have it. Work of 1 to 2% more could cost some clock too.
30 ms are enough after a long load as well: right after 45 s of compiling on all 16 threads `n100` took 62.0 ms at 4.56 GHz, and in the 10 s that followed 61.4 to 64.4.

**What it means for older numbers.** Those at `-j 1` and `-j 4` stand: the clock stays the same there. At `-j 8` on simbox, a difference below about 8% that rests on the minimum of 9 to 15 runs proves nothing, in either direction. One row of the account of that time was measured again: 9d36fec2 against fdc9bf8 `r100` -9.7% instead of -4.5%, `k100` -3.9 instead of -2.1, `m1` +1.5 instead of +1.9, `r1m` +3.9 instead of +4.1. So
the account as a whole holds, what does not are the steps between its rows. Claims in this file that rest on such small differences are marked: section 42 (imports at `-j 8`, several fns at a time, the cost of `mmap`) and merge-next12 in section 43.
Numbers from leaf (16 cores) were not checked again: whether its clock does the same is not known.

## 46. Eight threads: twenty percent more cycles, and huge pages that were zeroed three times (branch `pages`)

At `-j 8` `n100` took 20% more cycles in user mode than at `-j 1` and three times as many in the kernel, for the same instructions. Where they went (98645b55, simbox, M cycles per compilation; "eight at once": eight separate
compilers at `-j 1`, one per core, so what they cost more is the machine's price for eight busy cores, which share the L3 cache and the memory):

| | `-j 1` | eight at once | `-j 8` |
|---|---|---|---|
| `r100`, user | 252 | 286 | 283 |
| `r100`, kernel | 40 | 73 | 80 |
| `n100`, user | 1224 | 1342 | 1400 |
| `n100`, kernel | 110 | 149 | 311 |

So for `r100` nearly all of it is the machine. For `n100` two thirds of the user's part are; more branches are guessed wrong (16.7 to 18.1 M), and the L3 cache is asked more (7.6 to 9.3 M). The kernel's part was ours: 111 M of the 201 M more were spent in
`clear_page_erms`, which zeroes new memory.

**Three times the same page.** simbox gives huge pages to everybody (`/sys/kernel/mm/transparent_hugepage/enabled` is `always`; many distributions have `madvise`, leaf too). When eight threads write to the same new 2 MB, each of them zeroes a page of its own, one
is put in place, and the others are thrown away. `util.rs` knew that and marks the common reservation `MADV_NOHUGEPAGE`. But the arena, 16 GB, is larger than what that reservation serves and got a mapping of its own without the mark.
A list of page faults by address did not settle it, as regions of small pages that are hardly used look the same. `/proc/vmstat` did: it counts pages that are allocated, and huge pages that are mapped. What is in the first and not in the second was thrown away:

| `n100` | huge pages mapped | pages allocated besides them |
|---|---|---|
| `-j 1` | 18 | 9,312 |
| `-j 8` | 34 | 52,459 |
| `-j 8`, arena marked | 11 | 26,582 |

So the 23 huge pages of the arena cost about 50 more that nobody used. Medians of 9 to 11, simbox:

| | time | kernel, M cycles |
|---|---|---|
| `n100` `-j 8` | -3.2% | 365 to 305 |
| `n1m` `-j 8` | -4.7% | 2254 to 1603 |
| `m1` `-j 8` | -2.7% | 362 to 358 |
| `r1m` `-j 8` | +0.3% | 492 to 519 |
| `n100` `-j 4`, `-j 2` | -0.4%, +0.3% | 198 to 204, 138 to 139 |
| `r100` `-j 8`, `-j 4`, `-j 2` | -0.7%, +0.2%, +0.7% | 79 to 83, 61 to 66, 51 to 52 |

Two threads keep huge pages: marked, `n100` lost 2.2% there. The peak of memory is 1 MB lower. On leaf the kernel's cycles stay the same. No huge pages at all would cost `n100` 2.8% at `-j 1`.
Dropped: the heap's parts of 1 MB from the marked reservation too, which also saves an `mmap` each: nothing (305 against 304 M).
