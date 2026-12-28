# What the optimisation passes bring, and the distance to rustc -O2

24 Dec 2026, an 8-core AMD desktop (x86-64 Linux), compiler merge-next50 with `-Z layout-seed`, the 21 programs of `bench/runtime`, 8 layouts of each, user-mode cycles.
Made with `bench/runtime/passes.py` (`run`, `table`, `cost`) and `bench/runtime/run.py -k 8`.

## Passes

Programs: change of the cycles, mean of all programs with its 95 % interval, if the pass is switched off with `-C opt=-PASS`. The passes depend on each other, so the rows do not add up.
Compile time: the part of a `-O -j1` compile that is saved without the pass, cycles, r100 / r1m; one build of the compiler, so differences of about 1 % mean nothing.

| pass | programs without it | most | compile time saved without it |
|---|---|---|---|
| inline | +198.9 % (197.1 to 200.7) | vec_matrix, iter, trace, particles | 47.5 / 46.4 % |
| split | +98.9 % (97.6 to 100.2) | vec_matrix, iter, particles | 3.2 / 2.8 % |
| values | +24.9 % (24.1 to 25.7) | vec_matrix, iter, format | -3.7 / -2.9 % |
| drops | +9.5 % (8.8 to 10.1) | vec_matrix, vec_sort +43, vec_tree +36 | -0.4 / +0.1 % |
| jumps | +8.3 % (7.5 to 9.1) | vec_matrix +72, iter +63 | -1.0 / -0.2 % |
| cse | +3.8 % (3.2 to 4.5) | nbody +30, vm +23, sha +12, parse +12; format -5 | 1.5 / 1.6 % |
| modes | +1.7 % (1.1 to 2.3) | sha +28, vec_matrix +8 | -1.5 / -0.6 % |
| loops | +1.4 % (0.7 to 2.1) | vec_matrix +18, matmul +14; trace -4 | 0.2 / 0.5 % |
| div | +1.3 % (0.6 to 1.9) | modular +19, iter +15 | -0.2 / +0.1 % |
| floats | +1.3 % (0.6 to 1.9) | trace +18, vec_matrix +11 | -0.4 / +0.4 % |
| arrays | +0.5 % (-0.1 to 1.1), unresolved | grid +14 | -0.3 / +0.4 % |

`select` came later (branches that only choose become conditional moves), measured on 24 Dec 2026 on the ten programs of `bench/runtime` with the most to
choose, `--std real`, 8 layouts, cycles with it against without: sieve 0.71 (0.68 to 0.75), sort 0.88 (0.88 to 0.89), vec_sort 0.91 (0.91 to 0.92), modular 0.96
(0.96 to 0.97), grid 0.98 (0.97 to 0.99), hash 1.02 (1.00 to 1.03), particles 1.02 (1.01 to 1.03); recurse, format and parse unresolved. sieve's part
needs the multiplication by 3 as an addition (`lea`), which both sides had: before, the choice cost as much time as the wrong guesses did.
That was before a test of an `Ordering` became one comparison and what never happens went with its branch (`nowhere`). Without those two, `select` made
binary searches and sums over ranges of signed integers 1.5 to 3 times slower, as it chose where nothing had to be chosen. With them (one build of each,
so rough): vec_sort 1.67 times `rustc -O` instead of 2.26, all 21 programs 1.57 instead of 1.64.
Compile time with `-O`: 2.4 to 3.4 % more instructions for all of this, r100 and k100. It is on with `-O`.

All stay on: only `inline` has a large cost, and it brings the most.

## Against rustc -O2

Cycles, times those of `rustc -O2`; before and with the branch `faster2`. The geometric means of all programs are from the rounded ratios, without an interval.

| program | before | with faster2 |
|---|---|---|
| format | 2.55 | 2.34 |
| grid | 3.06 | 3.06 |
| hash | 1.70 | 1.68 |
| iter | 3.27 | 3.00 |
| list | 0.98 | 0.98 |
| matmul | 1.20 | 1.18 |
| modular | 1.73 | 1.72 |
| nbody | 1.09 | 1.05 |
| parse | 1.75 | 1.74 |
| particles | 1.03 | 1.02 |
| print | 0.93 | 0.93 |
| recurse | 2.60 | 2.72 |
| sha | 1.41 | 1.40 |
| sieve | 1.60 | 1.65 |
| sort | 1.13 | 1.14 |
| trace | 1.50 | 1.51 |
| vec_map | 1.39 | 1.39 |
| vec_matrix | 1.99 | 1.92 |
| vec_sort | 2.37 | 2.28 |
| vec_tree | 1.52 | 1.51 |
| vm | 1.31 | 1.30 |
| **all** | 1.61 | 1.59 |

## What the passes keep and assume (notes, begun 28 December 2026, not finished)

Read so far: `split`, `merge`, `chain`, `one_place`, and of `values` the part up to `ver`. Not read: the rest of `values` (what is computed again, memory, loops), `expand`, `constants`, `selects`,
`unread`, `finish`. No fault was found in what was read; that is no proof.

**The checker of instructions.** `core/src/verify.rs` runs in builds with debug assertions and with `VERIFY=1`: behind the reader of bodies, behind drops and coroutines, when a body is finished, between
the walks of the optimiser, on its result, and on what a generator gets. An error names the step. `Rule` lists what must hold, and is what whoever writes instructions keeps to; `Habit` lists what today's reader
does otherwise. `VERIFY=survey` tells of each broken rule and goes on, and the name of a rule there also prints the bodies. What it does not see:
- between the walks: ranges of locals, counts, loops, and what is dead by then. They are only right again behind `finish`;
- types of operands: only that a float and an integer do not meet in a `SET`, not that `ADD` of 64 bits gets a value of 32, or a `STORE` a float for an integer;
- whether both halves of a pair are written;
- what a pass knows of memory: a value that is taken for one read earlier leaves nothing to check.

**split.** A local in memory becomes one local per part if its address goes nowhere and each access fits a part. Two parts that overlap, more than 16, or a copy that cuts one in two: the local stays
whole. `leaves` says which parts a type has; it assumes that bytes outside of them mean nothing, and refuses unions with gaps and enums whose variants overlap with different sizes. The first
type seen at a place is that of the part; `conv` has to turn the others into it.

**merge** (only bodies with vectors). Local `d`, written once by a copy of `f`, becomes `f`, if `f` is written once, before it in the same block, and `d` is not read before that. Assumes that all
accesses other than by name count as `leak`, and that what a panic drops is in `nodes`. The larger alignment of the two is kept. If a constant takes the place of a local, nothing compares the
alignments: that is right only as long as the generator loads vectors unaligned (`vmem`: `vmovups`).

**chain.** `f` becomes `d` if it lives in one block, from its first naming to a copy of all of it to `d`, and `d` is not named in between. If the address of `d` goes somewhere, nothing in between
may get at memory by an address, call or panic (`wild`).

**one_place.** The same across blocks: `f` is named for the last time where `d` is named first. Both have to be made anew in each round of the loop around them (`depth`), which assumes that nothing
but a loop jumps back. To the place of the result only if the fn ends right behind the copy; with several such copies `clash` looks at all ways.

**values**, first part. What is known of a local (`kn`) goes back by `log` where a label is reached by a single jump, and is forgotten at a label with several if it changed since the first of them. That
relies on every change going through `note`. How loops are treated, at whose start later changes count too, was not read.
