# Compiler architecture: what does the least work per token on one thread, and survives Rust

Labels: **[M]** measured here for this report, **[S]** read in source, **[P]** published by the authors (self-reported,
other hardware), **[X]** from `docs/EXPERIMENTS.md`, **[I]** my inference. `core` means commit 9679101. Paths without a prefix
are in `reference/`; `G/` = `go/src/cmd/compile/internal/`. Techniques already covered in `frontend.md` and `backend.md` are not repeated.

> **Supervisor's note (2026-12-22).** Conclusion 1 shows parity with other lean compilers, not a lower bound: the programs differ, and none
> of the systems compared was built to minimise work per token. How low a cold single-thread build can go is still **open** until the cycle attribution in
> `bottlenecks.md` is done. The batch split and the branch-free lexer are single prototypes on a loaded M1; repeat the split on x86.
> Prototypes: `experiments/batch_split` (patch against `core` at 9679101) and `experiments/lexer_branchfree`.

## 0. Conclusions

1. **`core` is already as lean per token as the leanest C compiler I could run.** ~370 instructions and ~140 cycles per token,
   against 503-643 and 106-177 for TCC on the same machine, and 2,411 and 611 for Clang's front end alone [M, 1.1]. No system
   I found does several times less work per token at a comparable job. The 302 ms is not a sign of a wrong architecture.
2. **Reorganising the passes does not help.** Splitting front end from codegen over batches of 1-128 functions, with
   byte-identical output, changed minimum body time by +1 to +9% and whole-program cycles by -0.6 to +1.9% [M, 1.3]. Keep the fused pass.
3. **The cost is instructions and branches, not data-cache capacity.** Cost per token is the same for a 0.5 MB and a 55 MB input
   [M, 1.2]. Smaller nodes, other tree layouts or tighter batching therefore cannot give a large win.
4. **The large single-thread wins come from not doing work:** unchanged functions (content-hash cache), unused dependency
   bodies (skip by bracket, never lex), and repeated instances (dedup before codegen). They need a few properties
   fixed now (section 9), which the present token format nearly has.
5. **Keep tokens-as-AST for bodies; do not add a tree or ZIR.** Rust needs bodies read twice mainly for generics, and
   the shared IR already serves that. Macros want tokens as input anyway.
6. **One IR, but it lacks four things** that traits, drops and borrow checking need: values whose class is unknown until
   inference ends, place/move/drop events, calls to unresolved trait methods, and cleanup edges. Add the first and third with traits.
7. **The most urgent weakness is not speed.** `fx` must know a value's register class when it emits an instruction
   (`cls`, `core/src/fx.rs:282`: an unresolved variable is an error). `parse()`, `collect()`, `into()` and closures all violate that.
   The generic-parameter machinery already in `core` is the likely fix (section 7).

## 1. Evidence: work per token

### 1.1 Lean compilers, measured on this M1 Pro [M]

`/usr/bin/time -l`, minimum or typical of 3 runs, process start-up subtracted, one thread, load average 3-8.

| Compiler | Input | Work included | instr/token | cycles/token |
|---|---|---|---|---|
| **core** (`d8`) | m1, 7.25M tokens | source to signed executable, type inference, register locals | **~370** | **~140** |
| `baseline/` (Box/Vec AST) | k100 | same language, naive codegen | ~795 | ~285 |
| TCC 0.9.28rc | generated C, 5.5M tokens | source to `.o`, locals in memory | 503 | 106 |
| TCC 0.9.28rc | its own source, preprocessed, 196k tokens | same | 643 | 177 |
| LuaJIT 2 | the same program as Lua, 4.8M tokens | source to bytecode only, untyped, includes GC | 482 | 147 |
| Apple Clang `-fsyntax-only` | the generated C | lex, parse, type check; **no code** | 2,411 | 611 |

- Caveats. The programs differ; tokens were counted by my regex tokeniser (`core` reports its own count); the generated C is
  unusually rich in arithmetic. Treat differences under ~1.5x as ties. The ordering against Clang is not in doubt.
- **TCC's design (no AST, no IR, code from a value stack) does not execute fewer instructions than ours.** It has higher IPC (4.7 on the
  generated file, 3.6 on its own source, 2.7 for `core`), so its cycles range from slightly better to slightly worse.

### 1.2 Where our cycles go

| Phase, m1, 1 thread | ms (`d8`, 3 runs) [M] | cycles/token at 3.2 GHz [I] |
|---|---|---|
| lex | 87-92 (76-78 in isolation) | 31 [M] |
| collect + signatures | 30-32 | 13 |
| bodies | 196-201 | 87 |
| link + write | 10-11 | 5 |

- **Flat across sizes** [M]: k10 (0.5 MB) 370 instr and 136-152 cycles/token over 3 runs; m1 (55 MB) 371 and 138-143. Lexing is 11.5 vs 12.1 ns/token,
  bodies 26-28 vs 27. If main-memory or L2 misses mattered, k10 (fits the 12 MB L2) would be clearly cheaper.
- **"A third of body time is cold branches and caches" (experiment 10) needs rereading** [I]. That test replayed the *same* function five
  times in a row, which also trains the branch predictor on that exact token sequence. No compiler sees that in practice. The
  leftover third is mostly the price of novel input, not waste that a reorganisation could recover. 1.3 agrees.
- **Token kinds are hard to predict** [M, k100]: a perfect guesser with the previous token gets 55% wrong, with two 42%, with four 32%. So
  each separate `match` on token kind costs mispredictions. We dispatch at least twice (character in the lexer, kind in the parser),
  more where `expr -> binary -> unary -> reshaped -> primary -> postfix` each re-examine the token.
- Repeatedly merging the commonest adjacent kinds: 5 merges leave 0.82 dispatches/token, 20 leave 0.65, 40 leave 0.54 [M].
- Profile [M, samply]: `lex` 25.6%, `Cg::go` 11.7%, then a long flat tail; no `fx` function exceeds 4.3%. Name lookup (`lookup`, `path`, `first`)
  is 7.6%. There is no hot spot to remove, so a big gain needs fewer steps per expression, not a faster step.

### 1.3 Two prototypes built for this report (scratch copies; the repo is untouched)

**Batch splitting** (question 2). `fx` for N functions into N retained bodies, then `cg` for the N. Output identical to unsplit.
Interleaved runs, 15 on k100 and 7 on m1; minima:

| N | off | 1 | 8 | 32 | 128 |
|---|---|---|---|---|---|
| k100 bodies, ms | 17.19 | 17.67 | 17.88 | 18.63 | 18.68 |
| m1 bodies, ms | 191.7 | 196.9 | 196.1 | 193.7 | 194.1 |
| m1 whole run, Mcycles | 998 | 1012 | 996 | 1008 | 992 |

`fx` is ~98 KB of machine code and `cg` ~43 KB; both fit the 192 KB L1 instruction cache together [M]. **On an x86 core with 32-64 KB
this may differ; repeat there.** It says nothing about splitting parsing from checking, which are not separable without a tree.

**Branch-free lexer.** simdjson-style: SIMD index first, then identifiers, keywords and punctuation all take one table probe that
returns the finished token; bracket matching without branches. Token stream verified identical on k100 and m1:

| m1 | ms | cycles/token | instr/token |
|---|---|---|---|
| SIMD classification only (4 bitmaps) | 6.3 | 2.7 | 11 |
| + extracting token starts | 25 | 10.5 | 21 |
| **current lexer** | **76** | **31** | **67** |
| branch-free path | 110 | 45 | 139 |

It removed branches but doubled instructions, and lost by 45%. One attempt with one tuning pass is not proof, but the ceiling is clear:
about 20 cycles/token (14% of the total) lie between the current lexer and bare token starts, and any real lexer must spend some of them.

### 1.4 Published figures

| System | Figure | What it includes | Transfers? |
|---|---|---|---|
| simdjson DOM (Skylake) | mean 8.3 instr/byte vs RapidJSON 18.7; stage 1 0.65-1.22 cycles/byte [P1] | full JSON parse, validation | index yes; ~10 token kinds, no names |
| simdjson On-Demand (Ice Lake) | 3.1 instr/byte vs 5.1 for its own DOM; RapidJSON 23.9 [P2] | **no intermediate tree; caller's expected type drives parsing** | the principle yes: it is what `fx` does with `want` |
| `core`, for scale | ~49 instr/byte total, ~9 in the lexer [M] | whole compiler | |
| TCC, Pentium 4 2.4 GHz | 859k lines/s, 29.6 MB/s = ~81 cycles/byte [P3] | headers re-read; mostly declarations | `core`: ~18 cycles/byte |
| Turbo Pascal | >30,000 lines/min on a 2 MIPS machine = ~4,000 instr/line [P4, textbook] | declare-before-use, no inference | `core`: ~1,710 instr/line [M] |
| Vox | 10M lines of fibonacci in 7.5 s [P] (`vox/readme.md:223`) | repetitive input, hardware not given | `core`: ~5M lines/s |
| Copy-and-patch, i7-7700HQ | >300 MB/s of machine code; 4.9-6.5x faster than Liftoff [P5] | input is typed, resolved, validated Wasm | codegen only, roughly 15-20% of our time [I] |
| Wizard-SPC study | 6 baseline compilers; SpiderMonkey ~3x faster than most others [P6] | same input type | single forward pass, no IR |
| TPDE vs Winch | IR-based 1.74x slower; 37% of time is building the IR, only 40% in TPDE [P7] | Wasm to CLIF to code | warns against *extra* IRs |

### 1.5 Which savings are not available to us

| Saving | Why it does not transfer |
|---|---|
| No separate item pass (TCC, Pascal) | relies on declaration before use; Rust items are unordered |
| Types known at every step (C, Pascal, Wasm) | no inference variables, no method lookup, no coercion sites |
| No IR (TCC, Liftoff, Winch) | borrow checking and drops need a CFG; generics would re-run the front end, ~3x dearer than from IR [X10] |
| Locals always in memory (TCC) | cheaper analysis but more code; `core` emits about half of baseline's code size [X11] |
| Input already parsed and resolved (Wasm, TPDE) | that work is ~80% of our time |
| Precompiled units (Turbo Pascal `.TPU`, Delphi) | **does transfer**: the speed came from recompiling only stale units as much as from the parser [P, prog21] |

## 2. Syntax representation

| Form | Evidence | For us |
|---|---|---|
| **Tokens + bracket skips** (now) | nothing written or read beyond 4 B/token | best when a body is parsed once |
| Compact postorder tree (Carbon) | 8 B/node, check walks it once "as byte code" [S `carbon/toolchain/docs/check/README.md:78`] | adds one store, load and dispatch per node; pays from about the second full read |
| Untyped IR (Zig ZIR) | exists so Sema never touches source [S `zig/lib/std/zig/Zir.zig:1-13`]; Zig re-analyses each generic instance, so it reads ZIR many times | we re-read typed IR instead, which is further along |
| Pre-digested tokens (fused `. id (`, `let id =`) | up to 35% fewer dispatches with 20 fusions [M] | cheap to try, but adds cases to the lexer and to every consumer (macros must see plain tokens) |

- **More than one read.** Causes in Rust: generic instances (served by IR), macro fragments, closures checked after other arguments, and
  parse retries. `core` already rewinds for patterns after initialisers, `match` and `for`, and looks ahead in `reshaped`, `stmt_end`
  and `is_tail`. These are bracket-skipping scans over cached tokens, cheap but a source of bugs. Watch `else if` chains: each link
  re-scans the rest, so cost is quadratic in chain length [I, from reading the code].
- **Macros.** `macro_rules` maps tokens to tokens, so token bodies are the natural currency; a tree must be bypassed or rebuilt. The breaking
  assumption is "position = token index in one file"; use one global token index space where each expansion owns a range.
- **Errors and tooling.** Recovery and formatting want a tree. Build one *on demand from the same tokens*, only for a file
  with an error or an IDE request. Do not make the batch path pay. This does mean two grammars; keep them honest by comparing them in tests.
- Warning: Roc is rewriting its canonical form from a recursive enum to a flat array with ids, partly so it can be cached on disk [P8].
  Our flat arrays are right; pointers in persistent data (`gbodies: *const Body`, `Obj` with `Vec`) are the same trap in small.

## 3. Pass structure

- **Fusing wins when passes re-traverse large data.** Scala's Miniphases fused tree passes: tree transformations 34-37% faster, 15-16% overall;
  instructions -10% but cycles -35%; memory accesses missing all caches -47%; L1 *instruction* misses -24%, not up [P9, Xeon E5-2680 v2, JVM].
- **Batching wins when data misses dominate.** The nearest controlled study is in databases: one test system, fused loops vs batches of ~1,000. Fused
  code runs fewer instructions and wins compute-bound queries; batches hide cache misses better; L1I misses were negligible in both [P10].
  We are compute- and branch-bound (1.2), so theory and our own test (1.3) both favour fused.
- Very large compilers are front-end bound: Clang ran 22 L1I misses per 1,000 instructions, 15 after layout optimisation, ~7% faster builds [P11].
  **At 141 KB for `fx` + `cg` we are below our L1I now, but traits, drops and borrowck could double that.** Keep rare paths `#[cold]` and out of line.
- I found no published measurement of fused vs split *per-function compiler* passes. The table in 1.3 may be the only one.

Rule: one pass per function per *representation change*. Analyses that only some functions need (borrowck, drop flags, optimisation) are
separate passes over IR, skipped by a flag computed during `fx`.

## 4. Execution model (only what constrains the single-thread design)

- **Phases with frozen tables also serve one thread:** no dependency tracking, no re-entrancy, plain array reads. Keep them.
- **Demand-driven queries cost the common case.** rust-analyzer's authors list "extra complexity, slower performance" [P12]; matklad later argued
  that not using queries is "simpler, faster, and simpler to make faster", and for coarse phases cut along language rules. He also states
  that Rust's macros and name resolution defeat per-file independence [P13]. rustc's parallel front end shows the limits of query sharing: ~30% faster on
  average with 8 threads, and no further gain at 32 on 48 cores [P14].
- **Queries are unavoidable in three places:** const evaluation in types, `impl Trait` hidden types, and import/macro fixpoints. `core` already has this
  form for constants and aliases (`state` fields). Keep it as local memoised recursion with cycle detection, never as the driver.
- TypeScript 7 runs several independent checkers (default 4) that may duplicate work rather than share it [P15]. Same lesson as our experiments 6 and 9.

## 5. IR: one, with four additions

Go keeps a single form for export, inlining and instantiation, and implements inlining by re-running the body reader [S `G/noder/writer.go:54-59`].
Carbon keeps one body per generic and evaluates a side table per instance (`frontend.md` T9). TPDE's 37% shows what a second IR costs. So: one IR.

| Need | Today | Add | When |
|---|---|---|---|
| Trait-method call | `GENF` index into `gcalls` = (fn, args) (`core/src/ir.rs`) | callee = (trait method, Self, args), resolved in `instantiate` through the impl index | **traits** |
| Value of unknown class | only `Tk::Param`, in memory; unresolved variable is an error | same treatment for inference variables; fix class in `finish` | **traits / closures** |
| Associated types | `subst` replaces parameters | normalise projections after substitution; cache per (projection, args) | **traits** |
| Drop elaboration | no record of moves | `MOVE`/`DROP` of a local or field path; one flag per conditionally moved local. Structured control flow lets a linear pass decide most | Drop |
| Borrow checking | constants folded, dead code dropped, types reduced | a *side list* of place events (borrow, use, move, kill, with position), emitted only for bodies holding references across statements, then discarded | later |
| Unwinding | calls fall through only | cleanup label per call, absent by default | before `Drop` meets panics |
| Optimisation | one forward pass, no SSA | optional pass building SSA from this IR; not part of the default path | later |

- A side list, not a second IR: most small functions would emit nothing, so the common path stays free [I].
- `size_of`-dependent folding and dead branches must stay *unfolded* for generic bodies, as `SIZEOF` does now.
- Dictionary view: rustc contributors propose making every trait proof an explicit argument in the IR, turning trait solving into elaboration; type equalities
  from associated types are the hard part [P16, unvalidated]. For us: record *which* impl or bound each call used, do not re-derive it later.

## 6. Generics at scale

| Strategy | Evidence | Verdict |
|---|---|---|
| Re-check per instance (C++, Zig) | 11.3 vs 3.7 units per instance [X10] | no; also wrong for Rust |
| **Copy IR, substitute** (now) | same table; the 3x is still a proxy | keep |
| Shape + dictionary (Go) | shapes are only underlying types, and basic-constraint pointers merge [S `G/noder/reader.go:961-1005`]. Builds regressed in 1.18-1.19 "largely due to" generics, recovered by "up to 10%" in 1.20 [P17] | no: slower code, dictionaries everywhere |
| rustc `-Zpolymorphize` | removed in 2024: no visible users, broke the "all bodies are monomorphic" invariant [P18]. It only dropped *unused* parameters | **lesson: never let partly generic bodies into codegen** |
| 2026 rustc proposal: share by layout, vtable arguments | claims up to half of instances removed, 30% to 2x on post-mono phases [P19, estimate, not a result] | watch |
| Machine-code templates patched per instance | nothing found for a comparable compiler; register class and size change the code | no |
| **Dedup before codegen** | Carbon fingerprints instances but only *after* emitting them, to handle recursion; compile-time effect not measured [S `carbon/toolchain/docs/coalesce_generic_lowering.md`] | do this, earlier |

Dedup key [I]: (generic fn, per parameter: size, align, class, sign where used; resolved callee ids). Compute it *before copying the IR*, from a per-generic
list of "facts this body depends on" gathered in `fx`. Self-recursion compares equal to itself; treat other cycles as distinct.
Instances that differ only by `T` behind a pointer should then cost a hash probe instead of a codegen.

## 7. Traits and inference with a cheap common case

- **rustc keeps pending obligations and skips them by one comparison.** Each lists the variables it waits on; the one-variable case is hit "up to 99% of
  the time" (`rustc_trait_selection/src/traits/fulfill.rs:325-365`, master, read 2026-12-22) [S]. Copy this: obligation = (trait, type, one variable), woken by that variable.
- **The solver's cost is mostly trivial questions:** ~800,000 "is it `Sized`?" queries for std; the new solver bypasses its cache for trivial cases because the
  cache itself is expensive; copying state for rollback went quadratic in one crate (~200x slower); pruning the cache key took another from 28 s to 14 s [P20].
  So: answer builtin traits on concrete types from a per-type bit set, never through a solver; undo log, not snapshots; small keys.
- **Closures break strict source order.** rustc checks non-closure arguments first, then resolves what it can, then closures
  (`rustc_hir_typeck/src/fn_ctxt/checks.rs:423-436`) [S]. With tokens this is a bracket skip and one rewind. But argument *evaluation* order must stay
  as written: a closure creation only captures, so its code can be emitted late if captures are recorded in position [I].
- **Sorbet** shows a pure forward pass is enough when signatures are mandatory: each binding visited at most once, no back-solving [P21]. Rust needs a
  bit more: `let x = s.parse().unwrap(); takes_u32(x)`.
- **Late classes.** Store such a value as we store a `T`: memory local, typed loads and calls (`CALLG`, `GRET`), class patched in `finish`. If most resolve
  within a statement the cost is a few extra loads. A method call or field on a still-unknown type stays an error, as in rustc.
- **Method probing.** Now `(type, name) -> one definition`. Change to `(head type constructor, name) -> list`, holding inherent and trait methods, with a separate
  list for blanket impls and for parameter bounds. One entry, no autoref ambiguity: same speed as today. It also removes the "two inherent impls cannot share a
  method name" bug. Trait-in-scope check only when a trait candidate wins.
- **Impl index:** `(trait, head constructor) -> impls`, frozen before bodies. Overlap checking runs per bucket.

## 8. Candidate architectures, ranked by single-thread gain on `m1`-like input

Gains are ceilings unless marked measured. Total now ~300 ms: lex ~80, items and signatures ~31, bodies ~195, link/write ~10.

**A. Skip-first (recommended addition to B).** `source -> SIMD structural scan: item boundaries and a hash per item -> lex and parse only items that are new,
used, or have changed dependencies -> bodies as in B -> cached code blobs for the rest -> link`.
- Gain: rebuild after a small edit, perhaps 30-50 ms instead of 300 [I: 6 ms scan measured, hashing and link assumed]. Unused dependency bodies cost ~3-10
  cycles/token instead of ~140 [I from 1.3]. **Cold build of all-used user code: nothing.**
- Cost: dependency tracking per function (signatures, layouts, consts, impl *absence*). Risk is stale output; needs a verify mode.
- Breaks on: macros (hash the expansion, not the call), `impl` anywhere changing method lookup, build-dependent `cfg`. User code must still be checked even if dead.

**B. Current, extended.** `source -> u32 tokens with bracket distances -> item walk -> frozen tables -> per function: tokens -> IR (late classes,
obligations) -> [drop, borrowck only if flagged] -> codegen; instances: key -> dedup -> substitute -> codegen -> link`.
- Gain: incremental only; ~0 from reordering (measured). Fewer dispatches per expression is the open question (E3), ceiling perhaps 10-15% of the total.
- Breaks on: nothing known, provided section 5 is done. Weak spots: closures, tree-quality error recovery.

**C. Tree or ZIR between parser and checker (Carbon, Zig).** `tokens -> postorder nodes -> check -> IR -> codegen`.
- Gain: none for one read; I expect +5-15% body time [I]. Best tooling, simplest closures and coercions, smaller functions.
- Breaks on: nothing. The safe fallback if B's rewinds become unmanageable; can be adopted per construct (closure bodies only).

**D. No IR for non-generic functions (TCC, Liftoff, Winch).** `tokens -> value stack -> machine code`, with IR kept for generic bodies.
- Gain: bounded by codegen, ~40-60 ms or 13-20% [I from X10], and TCC, which is exactly this, is not cheaper per token (1.1). Loses register locals and `br`/compare fusion.
- Breaks on: borrowck, drop flags, inlining, late classes. Two back ends. **Reject.**

**E. Whole-program data-parallel arrays (Hsu's GPU-style compiler).** `tokens -> many simple passes over all nodes`.
- Published claims are large but self-reported, for an APL-like functional language with no trait-like search [P22]. More passes, more instructions; its gain is from SIMD width.
- Breaks on: inference and trait selection, which are sequential and irregular. **Reject**, but keep the idea for lexing, brackets, layout and hashing.

**Verdict: B now, with A's invariants designed in, C as fallback for closures.** Confidence high for B over C, D and E; medium for A's size of gain.

## 9. Decisions expensive to reverse, most expensive first

1. **Late classes in `fx`.** Every emission site assumes a known class. Each construct added before this is fixed is another to revisit.
2. **Identity and position independence.** Cached or mmapped data must hold no pointers, no schedule-dependent ids, no absolute positions. Tokens nearly qualify:
   distances are relative and there are no offsets, but symbol ids are assigned in lexing order. Give each item its own symbol list, or hash by name.
3. **Location = global token index with ranges**, not index in one file. Needed by macros and multi-file crates. `report` re-lexing also assumes one source.
4. **Callee and type references in IR go through per-body tables** (like `gcalls`), so instantiation, dedup and caching rewrite a table, not instructions.
5. **Method and impl tables keyed by head constructor with candidate lists.** Cheap now, touches every lookup later.
6. **Dependency edges per function.** The *points* where `fx` reads a signature, layout, const or impl should go through few accessors, so recording can be added.
   Zig tracks value, type, layout, namespace-name and source-hash dependencies separately [S `zig/src/InternPool.zig:44-89`, `:422-446`].
7. **Cleanup edges and move events** in IR. Medium: additive if `Inst` has a spare operand or side table.
8. *Cheap to change later, do not agonise:* lexer internals, codegen direction, thread model, batch size, incremental linking (link + write is ~10 ms for 11 MB).

| Work avoided | Must be designed in now? |
|---|---|
| Reachability before codegen | no; a worklist exists for instances. User code must still be checked |
| Function cache | yes: items 2, 4, 6. Cranelift's was reported to help even cold builds, because modules contain similar functions [P23, no figures] |
| Precompiled std/dependencies | yes: item 2, plus generic bodies stored as IR. rustc's MIR-only rlibs remain a tracking issue [P24]; I could not establish why they stalled |
| Incremental linking | no |

## 10. Experiments, ranked by single-thread gain at stake

| # | Prototype | Size | Ceiling | Changes the decision if |
|---|---|---|---|---|
| E1 | Item scanner with hashes: SIMD braces, strings, comments; no tokens. Time it on m1, then link from cached blobs with one function changed | medium | ~85% on rebuilds | scan + hash > 40 ms: drop per-function hashing, use per-file |
| E2 | Count what a real crate uses of its dependencies: share of function tokens reachable from `main` (rustc `-Zprint-mono-items`) | small | proportional to unused share | > 70% used: skipping bodies is not worth the machinery |
| E3 | Fast path at `expr` entry for the ~10 commonest shapes (`id`, `id.id`, `id(`, `self.id`, literal, followed by a terminator), avoiding the six-level descent | small | 10-15% | < 5% on m1: the descent is not the cost; stop tuning `fx` structure |
| E4 | Instance dedup key on a generic-heavy workload (needs minigen support) | medium | up to the duplicate share of codegen | < 15% duplicates: skip it |
| E5 | Late classes: make unresolved variables memory locals with patched class; compile `let x = parse(); f(x)` | medium | none; must cost < 1% on m1 | > 3% slowdown or many special cases: use C for affected bodies |
| E6 | Obligations with one watched variable plus head-keyed method table, as step one of traits | part of traits | none; guard | m1 slows > 2%: common path is not isolated |
| E7 | Instruction-cache guard: rerun 1.3 on x86, and after traits | small | unknown | split wins > 5%: adopt batches; `Body` is already self-contained |
| E8 | A second lexer attempt: keep branches, but merge token-kind and identifier decisions | small | 14%, realistically 5% | < 5%: lexing is finished |
| done | Split `fx`/`cg` | | | no gain: rejected on M1 |
| done | Branch-free lexer | | | 45% slower: rejected in this form |

## 11. Failures and abandonments worth remembering

- rustc polymorphisation: half-generic bodies in the back end cost every later pass an invariant [P18].
- Roc: optimisation machinery inside monomorphisation (lambda sets, an external alias solver) became unmaintainable and forced most of a rewrite [P8].
- rustc's new trait solver: nearly four years; "quadratically or even exponentially slower" cases were the last obstacle [P25]. Trait solving fails by blow-up, not by constant factor.
- IDE lesson: laziness alone fails for Rust because the crate is the smallest lazy unit [P12].
- Ours: the uniform lexer and the batch split. Both looked right on paper.

## 12. Not verified

- I did not count mispredictions or cache misses directly; "branches, not caches" rests on flat scaling, IPC, and the null split result.
- TCC, LuaJIT and Clang ran on programs unlike m1. A Mini-to-C translation of m1 would make 1.1 exact.
- Real Rust has more method calls and generics than m1, so all shares here will move.
- Matthew Lugg's article on Zig's incremental internals refused automated access; I used Zig's source instead. No figures for Carbon's checker, Jai's design or `.TPU` internals.
- [P12], [P13], [P15]-[P21], [P23]-[P25] were read through a summarising tool or search excerpt. Check wording before quoting publicly. [P1], [P2], [P5]-[P7], [P9], [P10] were read as text.
- Scratch code (may be deleted): `/private/tmp/claude-502/s/217896321257/scratchpad/` (`proto/` split, `lb/` lexers, `meas/` inputs, `tccsrc/`).

## 13. Sources

P1 <https://arxiv.org/abs/1902.08318> tables 8, 12. P2 <https://arxiv.org/abs/2312.17149> table 4. P3 <https://bellard.org/tcc/>. P4 <https://web.cs.wpi.edu/~cs544/PLT12.5.html>.
P5 <https://arxiv.org/abs/2011.13127>. P6 <https://arxiv.org/abs/2305.13241>. P7 <https://arxiv.org/abs/2505.22610> 6.2.2. P8 <https://gist.github.com/rtfeldman/77fb430ee57b42f5f2ca973a3992532f>.
P9 <https://plg.uwaterloo.ca/~olhotak/pubs/pldi17b.pdf>. P10 <https://ir.cwi.nl/pub/28470/28470.pdf>. P11 LLVM `bolt/docs/OptimizingClang.md`.
P12 <https://rust-analyzer.github.io/blog/2020/07/20/three-architectures-for-responsive-ide.html>. P13 <https://matklad.github.io/2026/02/25/against-query-based-compilers.html>.
P14 <https://hackmd.io/@TKyxIWXBRqyDPLDPcP0qfg/parallel_front_end_mcp>. P15 <https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/>.
P16 <https://nadrieril.github.io/blog/2026/03/20/dictionary-passing-style.html>. P17 <https://go.dev/doc/go1.20>. P18 <https://github.com/rust-lang/compiler-team/issues/810>.
P19 <https://goals.rust-lang.org/2026/polymorphization.html>. P20 <https://donsz.nl/blog/optimizing-rustcs-next-trait-solver>. P21 <https://github.com/sorbet/sorbet/blob/master/docs/internals.md>.
P22 <https://scholarworks.iu.edu/dspace/items/3ab772c9-92c9-4f59-bd95-40aff99e8c7a> (abstract only). P23 Wasmtime release notes, search excerpt. P24 <https://github.com/rust-lang/rust/issues/38913>.
P25 <https://blog.rust-lang.org/2026/08/21/enabling-next-solver-on-nightly>. prog21: <https://prog21.dadgum.com/47.html> (search excerpt).
