# How fast are the programs we compile, and what would make them faster?

Research, December 2026. Labels: **[M]** measured here, **[D]** derived from measurements here, **[P]** published by others, **[G]** a guess. State of the compiler: a80f86a.

## The short answer

- **Our programs take 3.7 times as long as with rustc at `opt-level=2`** [M: x86-64, cycles, geometric mean of 15 small programs]. The range is wide: from 1.06 (following pointers) to 23 (chains of iterators). The median is 4.0. On arm64 it is 3.0 (a rough number, the machine was busy), on wasm 3.6.
- **Part of that is overflow checks.** We always check, a release build of rustc does not. With checks on both sides we are at 3.1.
- **Can half a dozen optimisations bring 3x down to 1.5x? Yes, on these programs.** A prototype with six of them brings 3.1 down to 1.43 with checks on both sides, or 3.7 down to 1.70 against a plain release build [M].
- **It holds on programs the prototype had not seen.** Three more were written after it was finished: 4.08 before, 1.40 after, against a plain release build [M].
- **For 50% more compile time? Not shown.** The prototype takes 2 to 5.8 times as long on one thread, depending on how much it inlines, and 1.5 to 4 times on eight [M]. It is a first version that goes over everything about ten times. I expect a careful design to cost 25% to 60% [G]. This is the open question, and the first thing to settle.
- **Two of them are the point: inlining small functions, and splitting structs into registers.** Together they are 1.9x of the 2.2x. Neither does much without the other.
- **They make programs smaller.** Code of our large benchmarks shrinks to between 0.43 and 0.73 of its size with cautious inlining [M]. That gives some of the compile time back.
- **For a game** the picture is better than the average: the particle step goes from 6.0 to 1.1, the ray tracer from 8.5 to 1.4, the n-body step from 2.3 to 1.0 [M].

<!-- figure: programs -->

## What to build, in order

"Faster" is the time of the programs before, divided by the time after: the geometric mean over the 15 programs, then the programs that gain most. All numbers in that column are for x86-64. "Compile time" is for one thread.

### Recommended

| | What it does | Programs faster | Compile time | Effort | How it fits in | Evidence |
|---|---|---|---|---|---|---|
| 1. Inline small functions | Puts the body of a small function in place of the call: methods of core, closures, derived functions, operators, getters | 1.35x alone, 1.9x with 2; up to 5x (iterators, vectors) | Prototype with 2: +100% to +480%. A careful design: +25% to +60% [G] | Large: 500 to 800 lines with 2 | Between the IR and code generation. Needs the IR of small callees before their callers: a first round for functions with few tokens | Measured prototype; without inlining LLVM's own code is 2.1x slower |
| 2. Split structs into registers | A struct, tuple, `Option` or slice whose address goes nowhere becomes one local per field. Then known values are passed on, and tests with a known outcome go away | 1.09x alone, 1.41x after 1; up to 4x | Part of 1. In the prototype +28% to +37% for the splitting alone | Part of 1 | The same pass. Uses the layouts, needs no liveness | Measured prototype |
| 3. Keep floats in float registers | A float that lives across a jump now goes through an integer register and back | 1.07x; 2.1x ray tracer, 1.3x particles | About 0 [G] | Small: about 10 lines | Give such a temporary its type when it gets a home (`cross_local`) | Measured prototype, on top of 1 and 2 |
| 4. Division by a constant without a division | Multiply and shift instead | 1.02x; 1.2x arithmetic modulo a prime, 1.1x iterators | About 0 [G] | Small: about 60 lines | Where the IR is built, or in the pass of 1 | Measured prototype, on top of 1 and 2 |
| 5. Do not compute twice within a block | Remembers what was loaded, computed or checked since the last label: field loads, bounds checks, addresses | 1.01x to 1.03x; 1.16x interpreter, 1.15x n-body | 5% to 10% together with 7 | Small: about 60 lines | A table of 32 entries, emptied at each label and, for loads, at each store | Measured prototype, on top of 1 and 2 |
| 6. Stop copying arrays | An array of constants is read where it is, not built on the stack each time. An array with only constant indices is split like a struct. `for x in [..]` does not copy the array | 1.09x [D]; 2.6x SHA-256, 1.5x game of life, others nothing | Less code, so about 0 or negative [G] | Medium: 150 lines [G] | Constant arrays to read-only data while the IR is built; the rest in 2 | Hand edits of two programs |
| 7. Move fixed work out of loops | What does not change in a loop is computed before it: only innermost loops, only what always runs | 1.02x; 1.4x matrices | See 5 | Small: about 60 lines | The pass of 1 knows the loops | Measured prototype; LLVM without it is 1.01x slower, matrices 1.18x |
| 8. A switch for overflow checks | `-C overflow-checks=off`, as in release builds of rustc | 1.05x; 1.3x matrices, 1.2x calls and integer loops | Slightly negative [G] | Small: about 20 lines | `ADD` becomes `WADD` and so on when the IR is built | Measured prototype; for LLVM it is worth 1.19x |

### Worth doing later

| | What it does | Programs faster | Compile time | Effort | How it fits in | Evidence |
|---|---|---|---|---|---|---|
| 9. Better instruction selection | Index and scale in the address, operands from memory, no copy before and after each float operation, no `push` and `pop` around a multiplication | 1.05x to 1.15x [G] | -2% to +3% [G] | Medium, once per target | In `x64.rs` and `arm64.rs`, by looking at the next instruction as it does now for comparisons | Seen in the hot code; see "What is left" |
| 10. Better `match` | A table of jumps or a binary search instead of a chain of comparisons | 1.0x to 1.2x, interpreters only [G] | About 0 [G] | Small to medium: 100 lines | Where `match` is built | Go measured up to about 20% on large switches [P] |
| 11. Follow a tag through a join | `Some(x)` made on one path and tested after the paths meet: the test is dropped even if the value differs | 1.0x to 1.1x, parsers and iterators more [G] | +3% to +10% [G] | Medium | An extension of 2: copies a block with its values | Seen in the hot code of `parse` and `iter` |
| 12. Small structs in registers across calls | Results of up to two words in registers, floats in float registers | 1.0x to 1.05x after 1 [G] | About 0 [G] | Medium: calls, glue and function pointers | The calling convention of functions that are not `extern "C"` | Go's change to registers gave about 5% [P] |

### Not recommended

| | Why not |
|---|---|
| Vectorisation | Large, one design per target. LLVM without it is 1.02x slower on these programs, with one exception: with AVX, `iter` runs twice as fast [M] |
| Unrolling loops | LLVM without it: no difference [M] |
| More registers for values that cross no call | Tried in the prototype: no measurable gain [M] |
| A global register allocator | Together with instruction selection the backend is worth at most 1.4x [D]. Do 9 first and measure again |
| Link-time optimisation, larger units | For rustc 0% to 1% on these programs, which are one file each [M]. We see the whole crate anyway |
| An optimised core compiled in advance | Most of core that matters is generic or tiny. It has to go into the caller, so a ready copy does not help. Its IR in a ready form would help compile time [D] |

## What the steps bring together

<!-- figure: steps -->

Time against rustc with the same checks, geometric mean, cycles on x86-64 [M]:

| | Against rustc |
|---|---|
| Now | 3.09 |
| Splitting structs only | 2.84 |
| Inlining only | 2.29 |
| Both | 1.62 |
| Both, and 3, 4, 5, 7 | 1.43 |
| Both, 3 to 7 (6 from hand edits of two programs) [D] | about 1.31 |

Against a plain release build of rustc, multiply by 1.19. The last row is then about 1.56, and about 1.5 with overflow checks off [D].

## How much to inline

The limit is the number of IR instructions of a body that may be taken in. Functions of core, closures and derived functions had a limit of 100 in every row, so the first row takes in only those. Compile time is for profile-guided builds, median of 9 runs, relative to the compiler without the pass [M].

| Limit for other functions | Programs, against rustc with checks | Compile time, traits (`r100`) | No traits (`k100`) | Eight threads (`r100`, `k100`) | Code size (`r100`, `k100`) |
|---|---|---|---|---|---|
| No pass | 3.08 | 1.0 | 1.0 | 1.0, 1.0 | 1.0, 1.0 |
| 0 | 2.22 | 2.2 | 2.4 | 1.5, 1.6 | 0.96, 0.95 |
| 8 | 1.95 | 2.1 | 3.0 | 1.5, 1.9 | 0.45, 0.69 |
| 16 | 1.54 | 2.9 | 3.5 | 1.8, 2.1 | 0.47, 0.68 |
| 40 | 1.43 | 4.0 | 5.4 | 2.3, 3.0 | 0.55, 0.88 |
| 100 | 1.38 | | | | |

The large ones behave the same: `r1m` (50 MB) 2.0, 2.6 and 3.5 times at limits 8, 16 and 40, `m1` (55 MB) 3.1, 3.6 and 5.8. In absolute numbers: `r1m` takes 0.39 s now, and 1.02 s with the prototype at limit 16.

The large programs are generated and are made of very many small functions, so they are hard on an inliner. The code they run is not measured.

### Why the prototype is slow, and what a real one should do

At limit 8 it adds 380 million instructions to the 378 million that `r100` takes in a plain build [M]. By leaving parts out:

- Inlining itself, with keeping bodies and compiling them late: about 220 million.
- Splitting structs: about 100 million.
- Known tests: about 40 million.
- 5 and 7: about 20 million.

That is about 3,000 instructions for each instruction of IR that goes in. The whole rest of the compiler needs about 2,000 for each one. There is room, for these reasons:

1. **It copies too much.** It takes in callees as they were first written, and cleans up after that. On `r100` at limit 16, 120,000 IR instructions become 394,000 and then 180,000. A callee that has been through the pass itself is much shorter.
2. **It makes about ten passes with the same small steps.** Most of it can happen while the body is copied: known values, folding, addresses.
3. **It delays functions.** Any function that calls a small one is kept, put on a list and picked up again. With two rounds this is not needed: first all functions with few tokens, then the others, which find those ready and go straight on.
4. **It runs where there is nothing to gain.** 1,092 of the 3,586 functions that it worked on at limit 8 took in nothing.

My estimate of 25% to 60% [G] assumes three or four passes at 100 to 200 instructions each for an IR instruction, over 1.5 times the code. That is 450 to 1,200 on top of 2,000. It does not count what shorter code saves in code generation. Nobody has built it yet. Build 1 and 2 without the rest, with 50% as the limit to give up at, before the others.

**Two rounds keep the output the same for any number of threads.** Which functions go first depends only on their length in tokens. Bodies of the first round may take in others of the first round only from what was first written, not from finished results, or by layers without cycles. A WebAssembly compiler does it by layers [P]. The prototype gives the same bytes with 1, 2 and 8 threads [M].

## Always on, or a flag?

What became of it, by flags (docs/SPEC.md 8.5). ns per element on simbox, 1 M elements, programs without `-O`; compile times in ms at `-j1`, least of 9 to 41 runs [M, December 2026, 4ed2bb5c]. n100l with the real std at `-j8`: 86 without the rule, 96 with it:

| | Flag | iter_mut | filter, count | map, sum | zip, rev | push | sort | HashMap, s | hello, real std | HashMap, real std | n100l, own core | n100l, real std |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Real std, only its image optimised | `-C opt=-lib` | 7.29 | 11.8 | 11.6 | 36.2 | 13.5 | 451 | 0.86 | 4.3 | 5.9 | 194 | 247 |
| The same for all bodies of the library | `-C opt=+lib`, by default with the real std | 1.76 | 1.67 | 1.67 | 2.50 | 1.48 | 243 | 0.61 | 4.4 | 8.0 | | 337 |
| And for the program | `-O` | 1.55 | 0.42 | 0.32 | 0.83 | 1.47 | 75 | 0.56 | | | | |
| rustc | | 2.81 | 5.22 | 4.07 | 9.06 | 7.13 | 299 | 0.63 | | | | |
| rustc | `-O` | 0.15 | 0.15 | 0.07 | 0.13 | 0.43 | 8.8 | 0.07 | | | | |

What was recommended before it was built:

- **Always on:** 3, 4 and 6, and later 9 and 10. They cost next to nothing, and 6 makes less code.
- **A flag like `-O`:** 1, 2, 5, 7 at a limit around 16, and 8. Use it for release builds and for games.
- **Later, perhaps always on:** 1 and 2 with a limit near 8, if the careful design gets below about 20%. It would halve the size of programs with many small functions.

An optimised build would still be fast. All 15 programs together take 49 ms now, against 1,215 ms with rustc at `opt-level=2` [M]. These programs are tiny, so most of rustc's time is starting and linking, and the ratio says little about large ones.

## The measurements

### Our programs against rustc

Time relative to rustc 1.100 at `opt-level=2`, one codegen unit, `panic=abort`. The first six columns are cycles on x86-64 (Zen 4), one core, medians of 3 rounds; the spread (largest minus smallest, over the median) was 0.4% at the median and 13% at worst. arm64 is user time on an M1 Pro that was busy, median of 3: rough. wasm is wasmtime. All [M].

| Program | Now | Prototype, limit 16 | Limit 40 | rustc, checks on | rustc `opt-level=0` | rustc `opt-level=3` | arm64 now | arm64, limit 40 | wasm now |
|---|---|---|---|---|---|---|---|---|---|
| `grid`: game of life, shortest paths | 5.02 | 3.48 | 3.57 | 2.12 | 9.36 | 1.04 | 5.13 | 3.78 | 6.99 |
| `hash`: generic hash table | 2.44 | 2.05 | 1.44 | 1.00 | 3.07 | 1.04 | 3.02 | 1.32 | 2.71 |
| `iter`: chains of iterators | 22.92 | 4.00 | 4.37 | 1.66 | 20.53 | 1.00 | 21.16 | 4.64 | 21.41 |
| `list`: trees and linked lists | 1.06 | 0.94 | 0.92 | 1.01 | 1.35 | 1.00 | 1.34 | 1.13 | 1.27 |
| `matmul`: matrices | 4.33 | 1.51 | 1.51 | 1.04 | 12.50 | 0.99 | 2.38 | 1.25 | 4.93 |
| `modular`: numbers modulo a prime, generic | 7.44 | 2.48 | 1.39 | 1.00 | 3.29 | 0.94 | 5.99 | 1.61 | 6.13 |
| `nbody`: five bodies, by hand | 2.25 | 1.01 | 1.01 | 1.00 | 4.63 | 0.62 | 1.32 | 0.98 | 1.66 |
| `parse`: tokens and expressions | 3.96 | 2.97 | 2.11 | 0.96 | 7.12 | 0.88 | 3.47 | 1.82 | 4.82 |
| `particles`: a step of a game | 5.95 | 1.11 | 1.10 | 0.98 | 2.53 | 1.01 | 4.89 | 1.29 | 4.96 |
| `recurse`: calls | 2.43 | 2.01 | 1.94 | 1.88 | 2.57 | 1.00 | 1.34 | 0.85 | 2.02 |
| `sha`: SHA-256 | 4.86 | 3.58 | 3.60 | 1.00 | 7.85 | 0.99 | 2.40 | 1.97 | 3.57 |
| `sieve`: integer loops | 1.89 | 1.72 | 1.90 | 1.67 | 3.65 | 1.00 | 1.40 | 1.40 | 1.49 |
| `sort`: generic sorting | 1.47 | 1.16 | 1.14 | 1.02 | 3.12 | 1.00 | 1.36 | 1.10 | 1.61 |
| `trace`: ray tracer | 8.47 | 1.41 | 1.39 | 1.00 | 5.59 | 1.00 | 7.42 | 1.31 | 11.08 |
| `vm`: interpreter | 2.10 | 1.34 | 1.32 | 1.16 | 3.29 | 0.97 | 2.28 | 1.37 | 1.54 |
| **Geometric mean** | 3.67 | 1.84 | 1.70 | 1.19 | 4.69 | 0.96 | 3.00 | 1.52 | 3.55 |

- We are a little faster than rustc without optimisation (4.69), and slower than it on code full of small operators (`particles`, `modular`, `trace`, `iter`).
- At `opt-level=3`, neither 16 codegen units nor link-time optimisation change rustc's mean by more than 1%. `-C target-cpu=native` at `opt-level=2` gives 5%, most of it in `iter`.

### Three programs the prototype had not seen

Written after the prototype was finished, and measured with a separate script: cycles on x86-64, median of 3, relative to rustc at `opt-level=2` [M]. The same script gave 3.67, 1.84 and 1.70 for the 15 programs above.

| Program | Now | Prototype, limit 16 | Limit 40 | rustc, checks on |
|---|---|---|---|---|
| `maze`: shortest paths with a queue | 4.75 | 2.04 | 1.59 | 1.16 |
| `mandel`: complex numbers with operators | 7.59 | 3.82 | 1.12 | 1.01 |
| `text`: words of a text into a table | 1.88 | 1.65 | 1.56 | 1.05 |
| **Geometric mean** | 4.08 | 2.34 | 1.40 | 1.07 |

The limit matters more here than on the 15, above all for `mandel`. I did not look into why.

### What LLVM's passes are worth

This tells what to expect on the same programs without writing the pass. Overflow checks are on, optimisations before LLVM off. First with passes added one after another; instruction selection and register allocation are those of LLVM in all rows. One round of cycles [M].

<!-- figure: ladder -->

| Passes | Against all of `opt-level=2` |
|---|---|
| None | 3.21 |
| Splitting structs | 2.96 |
| Inlining | 1.92 |
| Inlining, splitting, simple duplicates | 1.18 |
| and known tests | 1.17 |
| and simplifying instructions | 1.08 |
| and duplicates across blocks | 1.07 |
| and moving work out of loops | 1.06 |

Three simple passes close more than 90% of the gap. Without one kind of pass, and with all others:

| Left out | Slower by |
|---|---|
| Inlining | 113% |
| Simplifying instructions | 8% (SHA-256 83%) |
| Splitting structs | 4% (other passes do part of it) |
| Known tests | 2% |
| Vectorisation | 2% |
| Duplicates | 2% |
| Moving work out of loops | 1% (matrices 18%) |
| Unrolling, induction variables | 0% |

### Why our code is slow

From the hot instructions of each program:

- **Calls of tiny functions.** `at(x, y)`, `push`, `+` of a vector: 10 to 25 instructions around 2 to 5 that do the work. Floats go in and out through integer registers. Results that are structs go through memory.
- **Structs live in memory.** An iterator is a struct, and each step writes it and reads it back. An `Option` is written, then its tag is read.
- **Bounds and overflow checks are not the main problem.** They are a compare or a flag and a jump that is never taken. For rustc overflow checks cost 19%, for us after the prototype 5%.
- **Loops are fine.** Simple loops over numbers with locals in registers are at 1.1 to 1.9 already.

### What is left after the prototype

With the same passes, inlining and splitting, LLVM is at 1.18 and we were at 1.62. So the backend is worth up to 1.4x [D]; 3, 4, 5 and 7 took 1.13x of that. In the hot code I still see:

- Arrays built and copied (`sha`, `grid`). Both by hand: with eight variables instead of an array, SHA-256 goes from 3.6 to 1.4; with the table of neighbours in a `static`, `grid` goes from 1.65 to 1.13 (rustc with checks is 1) [M].
- Tags that are set, joined and tested again (`parse`, `iter`).
- Locals in the frame in functions with many calls, and loads where a memory operand would do (`iter`).
- Copies before and after each three-operand float operation.

## What others report

- gcc describes `-O1` as optimisations that do not take "a great deal of compilation time". It includes splitting aggregates, duplicates, dead code and inlining of functions called once. Inlining small functions starts at `-O2`. [Options of gcc](https://gcc.gnu.org/onlinedocs/gcc/Optimize-Options.html) [P]
- Go inlined functions that call others: 9% faster, programs 15% larger in the first trial. [Proposal](https://go.googlesource.com/proposal/+/master/design/19348-midstack-inlining.md) [P]
- Go passes arguments in registers since 1.17: about 5% faster, 2% smaller. [Release notes](https://go.dev/doc/go1.17) Tables for large switches in 1.19: around 20% for the switch. [Release notes](https://go.dev/doc/go1.19) [P]
- rustc turned on its own inliner before LLVM in 1.65. The release notes speak of compile times 3% to 10% better for real crates, because LLVM gets less to do; one benchmark took 17% more. [Pull request](https://github.com/rust-lang/rust/pull/91743) [P]
- Wasmtime's inliner: 3.7x on a benchmark made for it, 1.26x fewer instructions on a real parser. It works in parallel by layers and stays deterministic. [Article](https://fitzgen.com/2025/11/19/inliner.html) [P]
- Cranelift compiles about ten times as fast as LLVM and its code was about twice as slow on some benchmarks, by a paper of 2020. [Article](https://lwn.net/Articles/964735/) [P]
- TPDE, a backend in one pass like ours, on optimised IR: about 80 times faster than LLVM `-O1`, code 1.5 to 1.8 times slower. The numbers are from our notes in backend.md and not checked against the paper again. [Paper](https://arxiv.org/abs/2505.22610) [P]

The last one fits what we see: optimised IR and a simple backend end up around 1.5x.

## Method and limits

- The programs are in `bench/runtime` (the three later ones in `unseen`): 15, from 33 to 93 lines, written for this. `run.py` runs them interleaved on one core and counts cycles. `ablation.sh` does LLVM's passes, `compile.py` the compile times. Every variant prints the same checksums.
- The prototype is on the branch `runtime-perf-proto` (`core/src/inline.rs`, about 800 lines). It is evidence, not code to merge. All 413 programs of the differential tests give the expected output with it on x86-64, at limits 16 and 40.
- **What the prototype leaves out:** functions with values to drop, `extern "C"`, compare-and-exchange, and wasm. So `Box` and `Vec` code would gain less than these programs show. The effect of each of 3, 4, 5 and 7 was measured by leaving it out of the full prototype, one build before the last bug fixes. That it holds without 1 and 2 is not shown.
- **Small programs flatter an optimiser.** One hot loop fits what a small pass can do. Expect less in large programs, where time goes to memory and to code that no pass improves. I did not measure a real application.
- **The prototype was tuned on these same 15 programs.** I read their hot code to decide what to add. The three programs below are a check of that, but a small one, and small programs too.
- The ladder of LLVM's passes is one round, without a spread.
- Where code lies changes the time. `sieve` runs the same instructions in every variant and still differs by up to 20%. Differences below 3% in one program say nothing.
- Earlier work on inlining in this project (docs/design/core.md, EXPERIMENTS 34) found 14% more compile time for core, closures and derived functions only, and 2% to 4% faster runs of the large generated programs. Those programs do little that inlining helps.
- **Not established:** compile time of a careful design; gain on programs with `Vec`, `Box` and `String`; gain of the prototype on wasm; compile time of large programs against rustc in this setup.

### Two errors in register allocation

The prototype ran into two errors in the code generation of that time. Both turned out to be reachable in ordinary programs without the inliner, and are fixed since:

- `Cg::take` (`core/src/cg.rs`) gives up the register of a temporary that is a register plus an offset, and adds the offset into the register. If the load being made had already asked for register and offset, the offset was added twice. On x86-64, reading a 16-byte value from a local array by index could give a wrong result.
- `Cg::unlazy` takes a new register for an address when the local below it changes. It could pick the register of an operand that was released but not yet read by the instruction being made. Assigning to a reference between two arguments of a call could crash.

A third one could not be reached: rotation by a constant on arm64 did not reduce the amount to the width, but the only code that makes this instruction does.
