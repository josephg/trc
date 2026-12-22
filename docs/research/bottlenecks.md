# What limits single-thread speed

M1 = M1 Pro, macOS, commit 9679101 (before the fuzz fixes), shared machine. leaf = Ryzen 7950X, commit 8ead3a9, idle, pinned, under `bench.lock`.
"Token" = all 7,245,057 tokens of m1; "body token" = the 5,483,090 inside function bodies (556,456 of 727,839 in k100).

## Conclusions
1. **Three front-end design changes together save about 8% of body cycles on the M1** (5% of whole-process cycles on Zen 4). That is under the 10% line set for
   this experiment, so the redesign stopped there. None is a new macro-architecture; each trims the present one.
2. **A profile-guided build (PGO) of the unchanged source saves more: 16% of body cycles on the M1, 8.5% of whole-process cycles on Zen 4.** Trained only on the
   small programs in `tests/`. It recovers most of what the redesigns do by hand: on top of PGO they add 1-2%.
3. No hot spot. ~340 instructions per token: front end (`fx`) ~182, lexer ~77, codegen ~58, the rest ~25-50 depending on file size.
4. ~39% of the front end's instructions are stack loads/stores, register moves and call/return. PGO removes 26% of the body pass's instructions; that this is mostly inlining is an inference from the larger code.
5. On Zen 4 the processor's front end is the largest loss (42% of slots), ahead of bad speculation (12%) and data (11%). Yet PGO raised L1i misses by 16% and was still
   faster: fewer instructions outweighed a larger code footprint.
6. Splitting the front end from codegen: no measurable difference on the M1 for batches of 1-4096.
7. Two lexer redesigns with identical tokens were slower than the current lexer.
8. The best cycles per body token measured for this design are 65 with one function repeated, against ~95 in sequence (k100). **No floor below that was demonstrated.** What the
   gap consists of is an inference: replay also re-warms data, symbol and type-table lines, and no control separated them from branch history.

## Design experiments
Code: `core/src/fx_fast.rs`, a copy of `fx.rs` from main at 729d017 (43b2935 plus docs) behind Cargo features. `core` itself is unchanged without them.
- (i) `regval`: expression values cross calls as two 64-bit words in registers. Shrinking the enum `E` to 16 bytes was not enough: Rust still passed it through memory (seen in
  the disassembly), and that version was 1% slower. True labels become 24 bits, so a function is limited to 16M labels (asserted).
- (ii) `flat`: one loop over operand, postfix and operator with an explicit operator stack, replacing expr -> binary -> unary -> primary -> postfix.
- (iii) `cold`: "is there anything to do?" checks inline at the call, rare arms in cold functions.
- `free`: drops the forced inlining used to keep variants comparable; used only for PGO.

M1, 1 thread, body pass, per body token. Instructions are exact; cycles are the minimum of 9 interleaved runs, change against base. Base: 302 instructions, 100-104 cycles on m1; 305 and 96 on k100.
| Variant | instructions m1 | cycles m1, change of min in each session | cycles k100 | code bytes fx + cg |
|---|---|---|---|---|
| (i) | +2.7% | -2.1, -1.2, -2.1, -1.7% | -1.9% | 111,052 + 50,404 |
| (iii) | -4.2% | -0.4, -0.2, -1.0, -0.9% | -0.6% | 117,588 + 50,504 |
| (i)+(ii) | -3.2% | -4.8, -4.0, -4.5, -3.5% | -4.5% | 126,792 + 51,080 |
| (i)+(ii)+(iii) | -10.7% | -8.1, -8.2, -8.2, -8.1% | -8.4% | 132,336 + 50,504 |
| PGO, unchanged source | -25.6% | -17.1, -15.9, -16.7, -16.2% | -16.6% | 387,848 + 94,372 |
| PGO, all three | -28.8% | -17.7, -17.8, -17.1, -18.3% | -18.0% | 303,920 + 97,124 |
| base | | | | 121,048 + 50,504 |

The later three sessions had 7 runs each. (ii) alone, measured once: -2.4% instructions, +0.9% cycles; it pays only with (i). The generated wrappers used for every variant cost 3.8% instructions
and 5% cycles by themselves when values stay in memory (`fast`), so (ii) and (iii) without (i) are understated. Machine load was 2-6 throughout: treat differences under ~1.5% as noise.

Zen 4 (leaf, commit 0bf2874, pinned, under the lock, 9 runs, medians), **whole process**, user mode, per token, m1:
| Variant | instructions | cycles | branch misses | L1i misses | bodies ms | total ms |
|---|---|---|---|---|---|---|
| base | 345 | 179.7 | 2.37 | 6.95 | 163.7 | 272.7 |
| (i) | +1.3% | -1.1% | +0.2% | -1.3% | -2.4% | -0.7% |
| (iii) | -3.0% | +3.2% | +0.2% | +7.7% | +4.6% | +3.3% |
| (i)+(ii) | -1.7% | -2.7% | +0.7% | +5.8% | -3.9% | -2.2% |
| (i)+(ii)+(iii) | -6.9% | -5.1% | +2.0% | +4.8% | -7.2% | -4.4% |
| PGO, unchanged source | -17.8% | -8.5% | +4.4% | +16.3% | -11.3% | -7.2% |
| PGO, all three | -18.8% | -10.3% | +6.9% | +12.2% | -14.1% | -8.3% |

k100 agrees within 1.5 points. An earlier leaf session at 9380834 gave -2.5% cycles for (i) and -2.9% for (i)+(ii). No variant reduced branch misses. They cannot be counted on the M1 without an administrator password.

Whole compiler on the M1, m1, 11 interleaved runs, minimum: 1 thread 283.7 ms base, 278.4 (i)+(ii), 252.8 PGO; 8 threads 73.5, 74.1, 69.7. The full combination was not timed this way.

**PGO training.** Profiles from k100, from the tests, and from a different generator (generics workload) gave -16.3%, -16.3% and -13.5% on m1, so this is not fitting to the benchmark.
Costs: a two-stage build; `llvm-profdata` matching rustc (rustup's `llvm-tools`; here merged on leaf with its nightly copy); code grows from ~171 KB to ~480 KB.

**Hot code**, whole compiler on k10, M1 (exact counts): bytes of distinct instructions that cover a share of all executed ones.
| Build | instructions per token | 90% | 99% | all executed |
|---|---|---|---|---|
| base | 341 | 28,640 | 63,328 | 136,724 |
| (i)+(ii) | 333 | 30,036 | 65,344 | 139,220 |
| (i)+(ii)+(iii) | 318 | 30,932 | 66,632 | 140,244 |
| PGO, unchanged source | 265 | 44,100 | 98,000 | 194,540 |
| PGO, all three | 254 | 44,264 | 97,488 | 185,336 |

So (iii) did not shrink hot code, its stated aim; it saved instructions instead.

**Coverage.** The flat loop takes every binary, postfix and operand position. Of 1.18M operands in m1, 65% (variables 32%, other paths 15%, integers 18%) are handled in it directly;
the rest (prefix operators, brackets, keywords, `self`, other literals) call the existing functions. Nothing is left out, so there is no cost to add back.
**Look-ahead.** For calls and struct literals the rescan of the path is gone: once the path is read, one token past the closing bracket decides. `reshaped` is still used
for bracketed and keyword operands, so `stmt_end` remains. Removing it needs values that can be retyped after emission, which was not tried.

**Checks.** Every variant gave byte-identical k10, k100 and m1 on the M1 at `-j 1`, and k100 and m1 on leaf. For (i)+(ii)+(iii), plain and PGO: tests/run, tests/panic and tests/run_generics 31 of 31;
`difftest --fuzz` 1000 (seed 9000), 200 of 600 lines (12000), 300 with panics (15000), no failures. The four tests/run_tier1 programs fail to compile on base as well. Compile-error messages were not compared.

### (iv) Merging IR building with temporaries: not built
Temporaries cost ~18 of 372 instructions per token (k10), ~5%. All of codegen is ~28 cycles per body token, 13 when warm. Removing *all* temporary handling at codegen's IPC would save about 7 cycles per token, and a merge
cannot remove it all because last uses are only known later. The estimate does not justify the coupling.

### Effect on traits (reasoning, not measured)
Traits need values whose type is unknown when emitted. (i) is neutral: the type stays a 32-bit id that can be an inference variable, but both words are now full, so a new field needs another
place. (ii) helps slightly: waiting operands sit in one array that could be revisited. (iii) is neutral, but its inline checks assume a value's shape is known from its tag; an "unknown yet" value needs its own tag and must take the slow path.

### What 2x, 3x and 5x would need
Body pass: 100 cycles today, 82-85 with PGO and all three changes, both measured. Even with every function as warm as an immediate repeat (65 on k100) the present instruction stream is only ~1.5x faster. So:
- **2x** needs about half the instructions *and* a smaller cold penalty. Nothing here demonstrates it.
- **3x and 5x** are not supported by any measurement here. TCC, with no inference and a simpler language, is reported at 106-177 cycles per token against ~137 for core (architecture.md).

### Recommendation
Adopt PGO as a release build step first. Take (i)+(ii)+(iii) only if they are wanted for the code itself: with PGO they are worth 1-2% on either machine. Judge later design changes on a PGO build, because plain builds
reward hand inlining that PGO does anyway.
Commands: `experiments/bottlenecks/ab.sh`, `pgo.sh`, `hot.py`, `leaf/variants.sh`.

## Zen 4 counters, m1, `-j 1`, user mode
| per token | lex | fx | cg | items | link | libc | total |
|---|---|---|---|---|---|---|---|
| instructions | 69 | 184 | 59 | 12 | 7 | 6 | 338 |
| cycles | 37 | 92 | 33 | 7 | 3 | 4 | 178 |
| branch misses | 0.84 | 0.83 | 0.56 | 0.07 | 0.03 | 0.02 | 2.36 |
| L1i misses | 0.03 | 4.56 | 1.79 | 0.15 | 0.00 | 0.13 | 6.7 |
| L1d demand fills | 0.12 | 0.76 | 0.13 | 0.09 | 0.03 | 0.05 | 1.2 |

Totals from `perf stat -r 7`, split from `perf record` samples by function ("other" omitted: 2.4 cycles). Kernel adds 19 instructions and 26 cycles.
Slots, whole process including kernel, one multiplexed run: useful 31%, front-end latency 27.5%, front-end bandwidth 15%, bad speculation 12%, back-end memory 11%, core 3%.
Commands: `experiments/bottlenecks/leaf/*.sh`.

## Exact instruction counts by purpose, M1, k10 (372 per token)
Every instruction of the unmodified binary counted by single-stepping (`experiments/bottlenecks/step/step.c`, `sym.py`, `purpose.py`). A source function decides the purpose,
so borders are a judgement. k10 is small: fixed costs weigh more than in m1.

| Phase, per token | Purposes, per token |
|---|---|
| lex 77 | token loop, dispatch 54; names 13; bitmaps 5; brackets 3 |
| front 182 | grammar walk 57; values and places 29; IR building 22; types 20; name lookup 19; calls 13; token access, look-ahead 12; per function 8 |
| codegen 58 | temporaries 18; select, encode 16; driver, labels 14; local registers 9 |

## Warm, cold and disturbed (M1, k100, cycles per body token, `EXP=replay,stress,split,order`)
| Replay of the last N functions | 1 | 16 | 64 | 256 | 1024 | never seen |
|---|---|---|---|---|---|---|
| cycles | 65 | 73 | 83 | 86 | 92 | 95-97 |

One function repeated, then one kind of state destroyed: nothing 56, L1d 61, branch history 68-73, L1i 88, history+BTB+L1i 100-103. The L1i case overstates what happens
in practice, where the compiler's code (~141 KB) mostly stays in the 192 KB cache. m1 in order: 104; functions shuffled: 127.
