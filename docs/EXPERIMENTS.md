# Experiment log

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
