# What a check of each table read costs

27 December 2026, 19:55 to 19:57 on leaf (Ryzen 9 7950X), alone on the machine (load 1.5 at the end). Plain release builds with target-cpu=native, no PGO, as leaf has no llvm-profdata for rustc 1.101. Compiler of 52215ecf0 with one change each, every one linked in 8 orders of its fns. 32 runs of each compiler for each program and thread count, taking turns in random order. One thread: pinned, user mode. Eight threads: wall time on 8 cores.

| | What is checked |
|---|---|
| A | nothing, as today |
| B | every read through `VArr` against the length, which lies in front of the rows |
| C | the same without `tys` and `tylist`, which make 45 to 55 % of the reads |
| D | every read against the capacity, which lies beside the pointer |

Not checked in any of them, as they do not go through `VArr`: tokens and names of symbols. By the threading agent's count these are 55 to 80 % of all table reads.

## All five programs together (geometric mean, 95 % interval over the layouts)

| | B | C | D | A against A |
|---|---|---|---|---|
| **Cycles, one thread** | **+1.8 %** (1.5 to 2.1) | **+1.1 %** (0.7 to 1.4) | **+1.3 %** (1.0 to 1.6) | 0.0 (-0.7 to 0.7) |
| **Wall time, 8 threads** | **+1.3 %** (0.8 to 1.8) | **+0.7 %** (0.3 to 1.1) | **+1.0 %** (0.3 to 1.8) | -0.4 (-1.1 to 0.3) |
| Instructions | +2.7 % | +1.4 % | +2.2 % | 0.0 |
| Branches | +3.4 % | +1.8 % | +3.3 % | 0.0 |
| Mispredicted branches | -0.1 % (-0.3 to 0.2) | +0.4 % (0.1 to 0.6) | -0.2 % (-0.5 to 0.0) | 0.3 (-0.1 to 0.8) |
| L1 data misses | +4.9 % (4.2 to 5.6) | +3.2 % (2.5 to 3.8) | -0.3 % (-0.9 to 0.3) | 0.3 (-1.3 to 2.0) |

## Cycles by program, one thread

| | A, millions | B | C | D |
|---|---|---|---|---|
| r100 | 458 | +1.9 % (1.1 to 2.7) | +1.1 % (0.4 to 1.8) | +1.6 % (0.9 to 2.2) |
| k100 | 347 | +1.9 % (1.3 to 2.5) | +1.3 % (0.7 to 2.0) | +1.9 % (1.3 to 2.5) |
| serde_core | 508 | +1.9 % (1.1 to 2.8) | +1.1 % (0.3 to 2.0) | +1.1 % (0.2 to 1.9) |
| syn | 423 | +2.0 % (1.4 to 2.6) | +0.9 % (0.1 to 1.6) | +1.3 % (0.7 to 1.9) |
| just | 811 | +1.2 % (1.0 to 1.5) | +0.8 % (0.5 to 1.1) | +0.7 % (0.5 to 0.9) |

## Reading it

- **The branch predictor does what the user expects**: the added branches are not mispredicted.
- The check still costs something: more instructions, and in B and C one more cache line, as the length lies elsewhere than the pointer. D has no more L1 misses. That this is why, is my reading; what is measured is the misses.
- Cycles grow by about two thirds of what instructions do.
- B and D differ in cycles by about half a per cent, which the intervals just separate for the mean, not for each program.

## Not measured

- **E: the item tables against the capacity, `tys` and `tylist` unchecked.** By the numbers above it should be below C and D. For the bugs that we had it is as good as the length: those numbers had a flag in the upper bits, or all bits set, and were far behind the capacity. A row between length and capacity reads as zeros, which is wrong but no foreign memory.
- A project in the engine, and builds with PGO.

