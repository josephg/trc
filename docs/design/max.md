# `max`: a design for an optimising pipeline

**A draft to argue with, 27 December 2026.** No code of it exists. It answers three questions: which optimisations we want, what software can hold all of them, and how `quick` stays as fast as it is.
[M] measured here, [P] from a paper, [G] a guess. Numbers without another source are from the report on an optimising mode (docs/research/o3.md, branch `o3`) and docs/design/inline.md.
**Two machines:** *simbox* is a Ryzen 7 5800X (Zen 3), *leaf* a Ryzen 9 7950X (Zen 4). All of the report was measured on simbox. Ratios on one do not hold for the other, so each table says where it is from.

## In short
- **A second pipeline, only for `max`**, that begins where `quick` hands a finished body to the code generator. `quick` keeps its code and its form of a body.
- **Its own crate, `opt/`**, that knows nothing of `G`, types or tokens. The compiler turns a body into its form at one place.
- **Values are set once, in a graph of blocks.** What only computes floats in one table where equal things are the same thing; what has an effect stays in its block, in order.
- **Six stages in a fixed order**, each with a form that the next one may rely on. No rounds until nothing changes.
- **Fns that it cannot do yet go through `quick`**, so it is right from the first day and grows by coverage.
- **`quick` has a budget**: 0.3 % more instructions for all of this work together, checked at each landing.
- **First a thin slice**, with a number that ends the plan if it is not reached.

## 1. Why not go on as we are
`quick` does nearly everything in one walk: `core/src/inline.rs` has 8,100 lines, and its state 98 fields. That is its strength: one visit per instruction, two for writing. It is also why it cannot carry more:

| It is so | So this is hard |
|---|---|
| A list of instructions with jumps, no graph | Each pass finds out by itself what holds at a label; nothing moves out of a loop that is not innermost |
| Locals are set again and again | "The same value" is a question of versions, and ends at most joins |
| What is known lives in the walk and is undone by a log | A pass that wants to look twice, or backwards, needs a walk of its own |
| Code is made from one instruction at a time | Loads into operations, `vpalignr`, shifts by constants: a special case each |
| A local has one register or none, for its whole life | Larger bodies get slower, so the inliner has to stay timid |

**What we tried tells the same.** regalloc2 behind the old form gave 4 % fewer instructions, where 15 % was the bar [M]. Vectors in registers, SSE in the form of AVX, wider copies: each was a patch at a place of its own, and ripgrep's `-ci` is still 6 times as slow as rustc's [M, leaf].

**What is not wrong with `quick`.** On two small scalar loops, written for this document, it is as fast as LLVM. Per element, rustc `-O3` and derust, both for v3 [M, leaf]:

| | Instructions | Cycles |
|---|---|---|
| A struct with an array of 2 and a counter, changed by a method | 4.4 and 13.1 | 3.96 and 4.01 |
| `out[i] ^= a[at[i]]` with checks | 10.6 and 16.2 | 3.30 and **2.55** |

On the 40 programs of the report it takes 1.51 times LLVM's cycles [simbox], so these two are the good end. But a wide processor hides much: fewer instructions are not the aim, and `max` has to be measured in cycles. What it is for: values that `quick` leaves in memory, loops around loops, large bodies, and vectors.

## 2. The optimisations, and what each asks of the design
"LLVM" is how much slower our 40 programs get if LLVM leaves it out [M, simbox]. "`quick`": has it, has some of it, or does not.

| Optimisation | `quick` | LLVM | Needs | Makes possible |
|---|---|---|---|---|
| **A. Bodies** | | | | |
| 1 Small fns taken in | has it | 1.66 for all | finished callees | nearly everything |
| 2 Larger ones, `inline(always)`, closures, once-called | some | | cost *after* simplifying; an allocator that bears it | 4, 8, 12 |
| 3 Drops and unwinding written out | some | | blocks for the way of a panic | 4 |
| 3a A fn that ends by calling itself becomes a loop; what a fn does not do (write, read, panic), told to its callers | no | `recurse` 1.35, `grid` 1.12 in instructions | callees first | 6, 9 |
| **B. Memory** | | | | |
| 4 Structs and arrays into values | some | 1.07, `grid` 3.0 | all uses of an address; values set once | 6 to 14 |
| 5 Copies that need not be | some | with 4 | lifetimes of places in the frame | 4 |
| 6 Loads that are known; stores nobody reads | in a block | 1.03 | order of effects, what may be the same place | 7, 9 |
| 7 What `&` and `&mut` promise | no | 1.00 | facts from the front end, kept through 1 | 6, 9, 14 |
| **C. Values** | | | | |
| 8 Folding, algebra, equal values once | some | 1.08, 1.03 | one table of values; rules as data | all |
| 9 Out of loops | innermost only | 1.02 | loops, what may be done early | 14 |
| 10 Ranges, checks proved or moved ahead | some | not measured | facts by block; "trap" as an exit | 12, 14 |
| **D. Shape** | | | | |
| 11 Jumps through known tests; choices without a branch | some | 1.05, 1.05 | a graph that can be edited | 8 |
| 12 Test at the end, unrolling small counts entirely | some | 1.04, 1.07 | loops as things; copying blocks | 4, 14 |
| **E. Vectors** | | | | |
| 13 Vector values are values | some | no pass there | types of 16 and 32 bytes like any other | 8, 9, 15 |
| 14 Loops, then straight code | no | 1.05, `matmul` 1.8 | 6, 7, 9, 10, 12; a cost per processor | |
| **F. Machine** | | | | |
| 15 Instructions by patterns: memory operands, index and scale, constants, `vpalignr` | some | 1.08 | trees of values, uses counted | 16 |
| 16 Registers: lives split, moves gone, constants made again; saved only on the ways that need them | no | 1.04 over its simple one | instructions with constraints, blocks | 2 |
| 17 Order of blocks, cold code apart | no | 1.03 | how likely a way is | |
| 18 What stalls: reads across writes (LLVM has a pass for it, `x86-avoid-sfb`), SSE beside AVX | some | not measured | finished code, docs/research/cpu-costs.md | |

**Left out on purpose** (LLVM loses nothing without them here): a scheduler, constant propagation as a pass of its own, loop unswitching, strength reduction [M]; full equality saturation [P].

**Is the list right?** LLVM can say: `-O3` with every pass switched off that no row stands for, 45 of them. 23 programs of bench/runtime, 3 seeds, alone on **leaf**, all for plain x86-64, 27 Dec 2026 [M]:

| LLVM with | Cycles | Instructions |
|---|---|---|
| all of `-O3` | 1.00 | 1.00 |
| **only our list** | **1.05** (1.03 to 1.06) | 1.06 |
| our list without vectors (rows 13 and 14) | 1.08 (1.07 to 1.10) | 1.11 |
| only what step 1 has: rows 1, 4, 6, 8, 9, 15, 16 | 1.22 (1.20 to 1.24) | 1.32 |
| derust `quick`, today | 1.52 (1.48 to 1.55) | 1.86 |

- **The list was nearly complete.** Most of the 5 % is one program, `recurse`; the other 22 lose 1.9 %. Given back one at a time, three passes explain the worst (instructions, LLVM, leaf):
  `tailcallelim` brings `recurse` from 1.38 to 1.02, `function-attrs` brings `grid` from 1.14 to 1.02, `shrink-wrap` brings `recurse` to 1.13 and `list` from 1.17 to 1.09. They are rows 3a and 16 now. With all three the list needs 1.031 times the instructions of all of `-O3`, and not 1.055 (24 programs, leaf); the worst is `mandel`, 1.17, which takes no longer for it (1.00 in cycles).
- Step 1 alone could take **a fifth** of the cycles of `quick` away, if it were as good as LLVM's. The bar of 10 % asks for half of that.
- Vectors are worth 3 % here, what step 4 adds (loops, jumps, order of blocks) about 13 %. So loops come before vectors.
- **All 40 programs say the same,** on **simbox**, 2 seeds: our list 1.04 (0.97 to 1.11), without vectors 1.08, step 1 1.25, `quick` 1.51. The 16 of others alone: about 1.05, 1.11, 1.30 and 1.48. (The list there is the one before rows 3a and 16 were completed.)
- **Two programs want more.** `fannkuch` takes 1.78 times as long with our list (`indvars` is part of it, measured before), `matmul-plb` 1.78 without vectors. Real applications are still to come.

**What the table says about the design**
1. Rows 4, 6, 8, 9, 10 all ask "is this the same value, and does it hold here?". One form should answer that once: values set once, and blocks that know which lies before which.
2. Inlining and splitting feed each other: a callee gets short *because* its structs vanish. So a callee has to be simplified before anyone asks how long it is.
3. Row 16 comes last and decides how far row 2 may go.
4. Rust gives us what C does not: who may alias, which references are valid, which variant is there. It has to be written down before inlining, or it is lost.
5. A panic is an exit with a place and things to drop. If each check were a call in the middle, nothing would move. It has to be an edge to a cold block.

## 3. Three designs
**A. Go on in the walk.** Blocks and versions as tables beside the list.
**B. Turn the old form into one with values set once, for `max`, in place.** The same `Inst`, new rules, new passes, the same generator.
**C. A form and a crate of its own**, from the finished body to the bytes, sharing the front end, the linker, tables for unwinding and the image of the library.
**(D) Cranelift** in place of our generators, behind our inliner. An experiment is under way (branch `cranelift`, 27 December 2026) and may change this whole document: if its code is good enough, C needs only stages 1 to 5, or nothing, and more targets come with it.

The same three loops through each:

| | A | B | C |
|---|---|---|---|
| **1. ripgrep, several words.** LLVM: 31 instructions, nearly none with the stack. Ours: about 180, half with the stack [M]. The tables are a struct of arrays of `__m256i`, copied each round | The copy goes with a new special case; vectors in arrays stay in memory, as `split` works on parts of scalars, and `vecs.rs` on whole locals | 4 splits the arrays; the generator still wants vectors at addresses, so it has to be rewritten too: then it is C without the clean cut | 4 makes 8 values of the tables, 9 finds them unchanged in the loop, 15 makes `vpalignr`, 16 has 16 registers for 8 tables and 6 more |
| **2. `out[i] ^= a[at[i]]`.** The length of `out` is loaded each round, as the store might change it | A rule about `&mut Vec` in `cse`, for this shape | 7 says that the elements are not the header; 6 keeps the length | The same, and 10 moves the check ahead of the loop, 14 may then do 8 at a time |
| **3. A parser: a large body, a state in a struct, calls and panics** | The inliner mostly stops at 100 instructions (500 for `inline(always)`), since each more costs registers | 2 can go further; one register per life takes back what it brings | 2, 4 and 16 together: the case they are for |
| Risk to `quick` | **High**: the same code | **High**: both share `Inst`, its rules, and the generator | **Low**: one test per body |
| New code [G] | little each time, for ever | about 8,000 lines | 12,000 to 18,000 lines |
| Can be thrown away | no | hardly | yes |

**I recommend C.** Its price is a second generator. Its worth is that the hard parts have one form made for them, and that `quick` need not know of it.

## 4. The design
```
 front end, checks, instances          (as now, for all levels)
        |
   finished body `Ir`, types known
        |------------- quick ------>  cg.rs  ----------------------+
        |                                                          |
        +--- max --> [adapter in core/]                            |
                       |                                           |
  crate opt/   1 build      blocks, values set once, facts         |
               2 bodies     callees in, innermost first            |
               3 memory     structs and arrays into values         |
               4 values     one table: fold, equal once, algebra   |
               5 loops      rotate, unroll, checks ahead, vectors  |
                            then 3 and 4 once more                 |
               6 machine    select, registers, blocks in order     |
                       |                                           |
                       v                                           v
                 bytes, relocations, rows for lines and unwinding: linker
```

**The form.** `Func` owns everything: `Vec`s of blocks, instructions and values with typed numbers as keys (`Block`, `Value`, `Slot`, `Trap`), which `cranelift-entity` does well and we can write in 100 lines.
- *Types* are the machine's: `i8` to `i128`, `f32`, `f64`, `v128`, `v256`, `ptr`. A Rust type becomes size, alignment and facts, in the adapter.
- *Blocks have parameters* in place of phis. The end of a block is a jump, a branch, a switch, a return, a call that may unwind (two ways on), or a trap.
- *Values that only compute* belong to no block. Making one looks it up first, so folding, algebra and "equal once" are one thing, done as code is built, also by later stages.
- *Effects* (load, store, call, trap, drop) stay in a block, in order. This is Cranelift's split, which gave 2 % over separate passes there [P].
- *Where a value is computed* is decided once, at the end of 4 and of 5: as far out of loops as its operands allow, constants near their use. That is row 9 without a pass.
- *Facts* sit at values and slots: not null, a range, valid for n bytes, "nobody else writes here while this fn runs". They come from the adapter, and inlining turns a parameter's fact into one of its value.
- *A check* is a branch to a cold block that ends in a `Trap` with its place. Order and places of panics stay as SPEC.md has them.

**Where the two meet** (the user's idea, a trait that the compiler is made for twice):
```
trait Pipeline {
    fn compile(&mut self, body: &Ir, out: &mut Output);
}
```
`Quick` and `Max` have it; `Output` takes bytes, relocations and rows for lines and unwinding from both. `cg.rs` has such a trait for processors already, so nothing is asked while a body is made. It takes whole bodies, and no stream of commands to one back end: making the code twice takes away the price of calls, but not that of a shape that suits only one of them. `quick` picks registers while it writes instructions; `max` has to see all of the fn first.

**What a stage promises.** Each has a type of its own for its result, so that a stage cannot be called too early: `Built`, `Whole` (callees in), `Values` (no slot that could be a value), `Placed`, `Machine`, `Code`. Blocks, dominators and loops are found by a fn that borrows the body: who changes the graph cannot keep them. So nobody has to remember to throw them away.

**Optimisations are plain fns** `fn(&mut Func, &Target)`, in the order of one list that one can read. Rules of algebra and patterns for instructions are tables of data, checked by themselves. No pass manager, no traits with a hundred methods, no plugins.

**The inliner** asks for a callee after stage 4, not before, and counts what is left of it. Such bodies are kept for the program, for `max` only. The image of the library stays as it is: `max` begins with bodies as `quick` finished them, and makes hot generic ones itself.

**What it cannot do goes to `quick`**, fn by fn, before anything is changed: at first drops with unwinding, `async`, C variadics, `asm!`. A count of these, by cause, is part of the output for us.

## 5. `quick` stays quick
This is a condition, not a hope.

| Danger | What keeps it away |
|---|---|
| Tests of the level in hot loops | **One** test per body, in `instances.rs`. Nothing below it knows of `max` |
| Forms that serve two masters | `Inst`, `Ir`, `Local` get no field and no instruction for `max`. The adapter reads what is there |
| Generic code and traits in the generator | `cg.rs` stays as it is. The new generator has its own encoder; `quick` may take it over later only if it gets faster by that |
| A larger program starts more slowly | The crate is code that is not touched, so not loaded; `empty` measures it |
| Facts for `max` that the front end collects | Collected by the adapter when asked, from types. If one has to be noted earlier, it costs a bit that is there already, or is left out |
| Slow creep, 0.2 % at a time | The budget is for all of it **together**, against a fixed commit from before |

- **The budget:** compiling the programs of docs/CREEP.md (`empty`, `r100`, `n100`, `serde_core`, `syn`) with no option and with `quick` may take 0.3 % more instructions than at the commit before the first landing. Counts repeat to a few millionths, so that is easy to see. A step of `quick.py` fails above it.
- **It may even get faster.** Passes that cost `quick` more than they give, as `fills` or parts of `loops`, can move to `max`. Per compile, `quick` takes 22 to 42 % more instructions than no option on three programs [M]. That is another project, with numbers of its own.
- **For `max`:** at most a third of the time of rustc `-O3`. Today: 9 ms against 109 for our small programs [M].

## 6. How we know that it is right
1. **A check of the form after each stage** in tests and fuzzers: set once, defined before used, types, order of effects.
2. **An interpreter for `Func`**, 500 lines [G]. A test runs a body before and after each stage with the same input: the stage that breaks something is named at once. This finds what comparing programs cannot tell apart.
3. **The fuzzers that exist**, against rustc, with `max` and with each optimisation left out, as `regfuzz --passes` does it.
4. **A counter** that stops after n changes (`-C opt=max-steps=N`), to halve the way to the wrong one.
5. **The allocator's own checker**, if it is regalloc2.
6. **The table of encodings against a disassembler**, as `vex_forms` does it now.
7. **Stalls** (row 18): the estimator of cycles that is being written looks through finished code.

## 7. Steps, each with a number that can stop us
| | What | It goes on if |
|---|---|---|
| 0 | Budget step for `quick`; the measuring set: 40 programs, ripgrep's four searches, a few applications, in cycles | it repeats to 1 % |
| 1 | **Thin slice**, x86-64: build, 3, 4, simple selection, regalloc2, for fns without drops, unwinding aside | the fns it covers take **10 % fewer cycles** than with `quick`, ripgrep's `-ci` loop has at most 60 instructions, and `quick` is within its budget |
| 2 | Calls that unwind, drops; coverage | 95 % of the instructions executed in the measuring set are in fns that `max` made |
| 3 | Inliner with the cost after simplifying; facts about references | 1.51 to 1.25 times LLVM, on simbox [G] |
| 4 | Loops: checks ahead, unrolling; patterns for instructions | to 1.10 [G] |
| 5 | Vectors; arm64 | to 1.0 [G] |

Step 1 is the one that matters. The last bar like it was missed (4 % and not 15), and that saved us from building the rest on it. If this one is missed, C is wrong or not worth it, and the crate goes.

## 8. What speaks against it
- **Two paths can disagree.** Every fault now has two places. The interpreter and the fuzzers are the answer, and they cost work before the first gain.
- **It is large:** 12,000 to 18,000 lines [G], to be written and kept right. So it has to stay a small set of general things, and no collection of special cases like LLVM's.
- **Cycles may not follow.** The two small loops above show it: two to three times the instructions, and the same time or less.
- **`quick`'s output is not an ideal beginning**: choices have become `WHEN`, small loops are turned already. Perhaps the adapter should take bodies from before `finish`. Step 1 will tell.
- **Bodies are kept twice** where both levels need them: memory, for `max` only.

## 9. Open questions
1. **regalloc2** (Apache 2 with LLVM's exception): to begin with, behind an interface of our own, until a measurement says that it holds us back. Like LLVM's it takes the hardest values first and splits lives; LLVM's also splits across larger regions, GCC colours a graph.
   No comparison with either was found. Its author measured 10 to 20 % against Cranelift's old allocator on programs short of registers [P]. LLVM's best against LLVM's simple one is 4 % on the mean, `nbody` 1.8 times [M].
2. **Which programs count?** The 40 are small. Which real ones should `max` be judged by, besides ripgrep?
3. **Debugging with `max`:** lines are kept. Are variables wanted, or is "optimised out" fine?

Decided by the user, 27 December 2026: `max` may take up to a third of the time of rustc `-O3`.
