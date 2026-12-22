# Zig's incremental compiler, against building from scratch

2026-12-22. Question: is it faster than `core`, does it reach millisecond rebuilds, does the from-scratch build stay decent, what does it cost?

Labels: **[M]** measured here on `leaf`; **[S]** read in source, `reference/zig/src` at 93ba569 (codeberg HEAD that day); **[P]** published, URL in section 8;
**[I]** inference. Scripts and how to rerun: `experiments/zig_incremental/`.

## 0. Conclusions

1. **Millisecond rebuilds are real, on x86-64 Linux, inside one long-lived process.** One changed function costs 12 ms in a 30k-line program, 79 ms at 583k
   lines, and 240 ms in Zig's own compiler, whose full build takes 16 s [M]. These are compiler times; add file watching and installation (section 3).
2. **For the same program our from-scratch build is usually faster than their rebuild.** 583k lines: `core` 27.5 ms on 8 threads and 110 ms on one (PGO build),
   Zig's one-function rebuild 79 ms [M]. On 8 threads there is no crossing point in the range measured; on one thread we fall behind above roughly 100k lines [I].
   This holds for a small language without library, debug info, traits or borrow checking. It is not evidence that full Rust will stay this cheap.
3. **Zig's from-scratch build is not fast by our standard:** 583k lines take 3.0 s on all cores and 8.3 s on one (self-hosted backend, new linker),
   76x `core` per line on one core [M]. Incremental rebuilds are what makes it feel fast. LLVM takes 19 s in Debug mode.
4. **Their rebuild is not constant time.** A no-change update grows from 4 ms (3k lines) to 48 ms (583k) because several steps walk the whole program [M, S].
5. **Incremental mode adds 1% to their cold build at 584k lines and 5-8% at 30k, but the absolute cost is what matters to us:** 0.05-0.12 s of CPU, as much as our whole
   single-threaded build [M, 3 runs each]. So: keep edges cheap to derive, and do not record them by default [I].
6. **Nothing survives a process exit** except parsed files. The compiler writes its state but contains no code to read it back [S], and a new process rebuilds everything [M].
7. Recommendation: do not build an incremental engine now. Keep the properties in section 6, all nearly free, and revisit when a real workload passes ~100 ms on 8 threads.

## 1. How it works

**Files.** Each file is parsed and lowered to untyped ZIR, a pure function of its bytes, cached on disk per file. An unchanged size, mtime and inode skips the
file (`Zcu/PerThread.zig:469`) [S]. A changed file is redone whole, so file size matters (section 3).

**Matching old to new.** Long-lived data refers to ZIR through a `TrackedInst`, a stable index (`InternPool.zig:124`). `mapOldZirToNew` (`Zcu.zig:3620`) pairs named
declarations by name, and anonymous types and other instructions by order. A struct whose field count changed is not matched and becomes a new type. `updateZirRefs`
(`PerThread.zig:809`) then rewrites the indices, compares source hashes, and looks for names added to or removed from namespaces [S].

**Units of analysis** (`InternPool.zig:422`): `comptime` block, value of a declaration, type of a declaration, type layout, struct defaults, body of a function, and
memoised built-in state. **Dependency kinds** (`:44-89`): source hash, declaration value, declaration type, inferred error set, type layout, struct defaults, source file,
embedded file, all names of a namespace, one name in a namespace (including its absence), and memoised state [S].

**Invalidation.** A changed hash marks its dependents *outdated*, and everything reachable from them *potentially outdated* with a counter (`Zcu.zig:3377`, `:3502`).
Units whose counter is 0 are analysed first. If a unit's result is unchanged, its dependents are released without work (`:3441`) [S]. A body is a leaf except for its
inferred error set. Early versions re-analysed far too much; making the graph acyclic (March 2026, a 30,000-line change) fixed most of it [P3].

**Generics, comptime, inline.** Every generic instance is its own function unit, analysed from ZIR again. An inline or comptime call is analysed inside its caller, which
then depends on the callee's whole source (`Sema.zig:7229`). Memoisation of comptime calls is *switched off* in incremental mode (`Sema.zig:7234`), and the team
calls it "sometimes very important for compilation speed" [S, P7].

**Code and linking.** Typed IR (AIR) and machine IR (MIR) are per function and thrown away; nothing is cached between them and the binary [P1]. The output file is
memory-mapped as a tree of nodes with 25% spare room (`link/MappedFile.zig:36`, `:770`). A function that fits is overwritten; otherwise nodes move, and relocations to what
moved are applied again [S]. Whole-file scans are avoided, but the linker is one thread [P1].

**Debug info.** Declaration line numbers sit in fixed 4-byte slots, so shifted lines are patched without analysis (`link/Dwarf2.zig:4788`) [S].

**Errors** are stored per unit and shown only if the unit is still reachable. That needs a walk of the full reference graph on each update
(`Zcu.zig:4468`); the author's own trace gives it about 30 of 37 ms [S, P1]. A parse error stops the update before anything is invalidated (`PerThread.zig:132`) [S].

**State.** All of it is in memory. `saveState` (`Compilation.zig:3533`) writes a `.zcs` file, with "TODO" for errors, namespaces and declarations. No code reads it, and the
ELF linker always creates its output afresh (`link/Elf2.zig:5935`) [S]. Dead entries are never collected: garbage collection is "currently vaporware" (`InternPool.zig:974`) [S].

**Threads.** Parsing is parallel per file, semantic analysis is one thread, code generation is parallel per function, linking is one thread [S, P1].

## 2. Status

| | State | Source |
|---|---|---|
| x86-64 Linux, own backend, new ELF linker | works for "most projects" since 0.17.0 (October 2026); opt-in | P2 |
| LLVM backend | works, but LLVM's own time remains; helps for error messages | P4 |
| Windows | tracking issue open; COFF linker improved in 0.17 | P2, P8 |
| macOS | open; the new Mach-O linker does not sign, so its output does not run without `codesign` | P9, P10 |
| arm64 backend | unfinished; crashes on the behaviour tests | P11 |
| Use without `--watch`, state on disk | planned | P1, P2 |
| Known problems | miscompilations "probably" remain; no fuzzing yet; open: null `environ` with libc, stale export size, stale program in `/tmp` | P1, P12-P15 |

Published timings: 50-70 ms for the Fizzy editor (5 s cold) [P1]; 228-288 ms for the Zig compiler with LLVM libraries (36 s cold) [P5]. Our 240 ms agrees.

## 3. Measurements

Ryzen 9 7950X, Linux 6.8, output on ZFS. Zig 0.18.0-dev.1936+475c4cee8 (official build, checksum verified) unless noted. Generated programs: the statement mix of
`go_compare`, every function called. "Files" is the number of function files; `core` always gets one. `core` is b2e0b12, cross-compiling to arm64 Mach-O.
Zig had all 32 hardware threads unless noted, `core` was pinned. Zig's standard library was already parsed.

**From scratch**, minimum ms (runs) [M]:

| | 2.9k lines, 1 file | 30k, 9 files | 584k, 180 files |
|---|---|---|---|
| Zig own backend, default (old linker) | 535 (7) | 720 (7) | 4,594 (3) |
| Zig own backend, new linker, not incremental | - | 335 (3) | 2,951 (3) |
| **Zig own backend, `-fincremental`** | 237 (7) | 367 (7) | **2,981** (3) |
| same, one core | 570 (7) | 921 (7); 874 without `-fincremental` (3) | 8,443 (3); 8,327 without |
| Zig, no debug info, all cores | 149 (7) | 230 (7) | 2,039 (3) |
| Zig, checking only, one core | 173 (7) | 233 (7) | 1,508 (3) |
| Zig LLVM Debug | 1,598 (3) | 2,383 (3) | 19,193 (1) |
| Zig LLVM ReleaseFast | 8,270 (3) | 9,262 (3) | 32,481 (1) |
| **`core` PGO, 1 thread** | 1.9 (7) | 7.6 (7) | **110** (3) |
| `core` plain, 1 thread | 2.3 (7) | 9.8 (7) | 148 (3) |
| **`core` PGO, 8 threads** | 2.0 (7) | 3.8 (7) | **27.5** (3) |

Medians were within 6% of the minimum, except the 584k default build (6,559). At 584k lines on one core that is 0.07 M lines/s for Zig (own backend) and 5.3 M for `core`.
Not like for like: Zig also emits debug info, a panic handler and parts of its library (a small program costs 150-240 ms), and supports a far larger language.

**Incremental update inside the compiler process**, own backend, minimum / median ms [M]:

| Edit | 2.9k, 1 file (n=5) | 30k, 9 files (15) | 584k, 180 files (7) | 582k, one file (5) |
|---|---|---|---|---|
| none | 4.1 / 4.1 | 5.0 / 5.1 | 48 / 48 | 47 / 50 |
| comment that shifts lines | 6.7 / 7.0 | 8.1 / 8.6 | 52 / 53 | 709 / 713 |
| **one function body** | 9.5 / 11.8 | 11.4 / 11.9 | **78 / 80** | **711** / 723 |
| new function, called once | 9.6 / 11.6 | 11.5 / 11.9 | 83 / 87 | 729 / 735 |
| signature, 1 caller | 11 / 13 | 14 / 15 | 82 / 83 | 722 / 730 |
| signature, 5% of functions call it | 10 / 12 | 14 / 14 | 173 / 177 | 831 / 832 |
| field added to a type 10% of functions use | 14 / 14 | 46 / 49 | 780 / 794 | 1,428 / 1,439 |

- **First update after the first build is slow every time:** 72, 94 and about 1,300 ms, and 3 s for the Zig compiler. Cause not found. It is left out of the medians, not of the ranges.
- With one 582k-line file every edit pays for parsing the whole file, ~0.65 s; with one 30k-line file a body edit takes 39 ms instead of 11. Zig's grain is the file for syntax and the declaration for everything after it.
- One core instead of all, 30k lines: body 13 / 16, type 129 / 132. Release 0.17.1, all cores: 9.9 / 12.6 and 45 / 47, the same speed as master (n=5).
- LLVM (30k lines, n=3): body edit 1,863 ms against 2,396 clean, so no real gain.

**Edit to running program** with `zig build --watch -fincremental` [M, n=7]: 30k lines, body edit: 89 ms min / 91 median, of which 50 is the default wait after a file event;
39 / 42 with `--debounce 1`. 584k lines (n=5): 450 / 463, of which the compile step is ~86. **Zig's own compiler** (550k lines in `src/`): body 884 / 906 ms, comment at the top of the 36k-line `Sema.zig` 929 / 938, field added
to `Zcu` 4,396 / 4,579. The compile step itself reports ~240 ms, ~280 ms and 3-5 s. The rest is the wait, copying the output to its install path, and starting it; I did not separate them.

**New process each time**, `zig build`, 30k lines, n=5, min [M]: unchanged source 14 ms by default (whole-build cache) but **430 ms with `-fincremental`**; one edit 749 and
439 ms. So incremental mode gives nothing across restarts, and loses the no-change shortcut.

**Memory and size** [M]: 584k lines: peak 0.56 GB for the first build, up to 1.2 GB during later edits (1.7 GB with one file), resident ~0.5 GB between edits; `core` peaks at 81 MB.
30k lines: 145 -> 364 MB. The binary is sparse: apparent size 721 MB against 236 MB clean, ~36 MB on disk; 1.7 GB apparent for the Zig compiler.
It did not grow over the edits tried (up to 105 at 30k lines).

**Correctness** [M]: program output matched a clean build in every check: 241 of 241 (232 own backend, 9 LLVM), including 50 random edits, some of which grow a function until it must move. No crash or miscompilation met.
The checks cover integer code only: no generics, comptime, libc or concurrency. Clean output of `core` (run on the Mac) and Zig agreed on all five generated programs.

## 4. Tradeoffs

| Gain | Price |
|---|---|
| Rebuild cost tied mostly to the edit | a permanent process holding 6-30x the memory of our compiler |
| Only affected units are redone | every read of a fact must register an edge; a missed edge is a silent miscompilation [I] |
| Binary patched in place | own linker per format, spare room, sparse files, output that depends on history; not usable for release builds |
| Cold build pays only 1-8% | comptime memoisation off; semantic analysis is single-threaded, in either mode |
| Unoptimised code only | anything that inlines across functions breaks the unit; LLVM gains nothing |

## 5. Where we win and lose

| Our cold build against their rebuild | 8 threads (PGO) | 1 thread (PGO) |
|---|---|---|
| body, new function | win at every size measured (27.5 against 78 ms at 584k) | win at 30k (7.6 against 11.4), lose at 584k (110 against 78); crossing near 100k [I] |
| widely used type or signature | win, 6-28x at 584k | win, 1.6-7x |
| Unchanged source | win at 584k (27.5 against 48); a hash check of the inputs would make it trivial | lose at 584k |

- Slopes between 30k and 584k lines: Zig body edit 0.12 ms per 1,000 lines, `core` 0.043 on 8 threads and 0.19 on one [I from M]. Their rebuild is a linear pass too, over a graph instead of source.
- **The risk is our constant, not their algorithm.** If full Rust (std, dependencies, instances, borrow checking) makes `core` 5x slower per line, an 8-thread cold build of 584k lines is ~140 ms and loses.
- **macOS.** A new executable costs ~240 ms on first run (`backend.md` section 6), more than either compiler takes. Overwriting the already-run file in place costs 1.7 ms. That one
  choice is worth more to edit-run latency on a Mac than incremental compilation. It fails if the old program is still running. Zig installs by copying, so it would pay the 240 ms [I].

## 6. What fits Rust, and what to keep open

| Zig design choice | For Rust |
|---|---|
| Function body as a leaf unit | **fits better than in Zig:** signatures are explicit. Exceptions: `impl Trait` hidden types and leaked auto traits behave like Zig's inferred error sets |
| Separate edges for type, value, layout, names | fits. Add "impls that could match (trait, head type)", including *none found*, like Zig's one-name edge |
| Release dependents when the result is equal | fits; the most valuable idea here |
| Borrow checking | fits: depends on the body and signatures only |
| Instances re-analysed from ZIR | no: check the generic once, re-instantiate from our IR, keyed by body hash, arguments and chosen impls |
| Inline/comptime depends on callee source | same for `const fn` evaluated in types |
| Per-file ZIR | no: macros and imports cross files. Use a hash per item over tokens |
| No crate boundary | good: one process over all crates, dependencies' unused bodies skipped |
| Patching the binary | later; our link and write is ~10 ms for 11 MB (`architecture.md`), so relinking from cached blobs is enough at first |

**Properties `core` must have** (extends `architecture.md` section 9), with my cost estimate for cold builds [I]:
1. No absolute positions or schedule-dependent ids in anything that could be kept: names by hash or per-item list. Under 1%, but dear to retrofit.
2. Function code relocatable, with references through per-body tables (`gcalls` does this for calls). Free: the tables *are* most of the edges.
3. Few accessors for signature, layout, constant and impl lookups, compiled with recording off by default. Free when off; budget 5% when on.
4. Line numbers relative to the item. Free.
5. Output must not depend on order of analysis. Already true and tested.

**Path to millisecond rebuilds, cheapest first** [I]: (a) unchanged inputs: compare a hash and stop; (b) stay resident with parsed dependencies, so only the user's crates are
compiled; (c) reuse machine code per function by content hash plus signature hashes, then relink; (d) edges and in-place patching. (a)-(c) need no invalidation graph, and (c) is bounded by
hashing and linking the whole program, tens of ms at 1M lines. Only (d) goes below that, and Zig shows it still needs care to avoid whole-program walks.

## 7. Not verified

- Cause of the slow first update; share of ZFS in the timings (no other file system tried); share of copying in the installed-binary latency.
- The overhead of incremental mode (tracking, no comptime memoisation, writing the state file; not separated) rests on 3 runs per variant. `core` figures at 584k also have 3 runs.
- The `core` program is one file; reading 180 files would add to its time. Zig's own compiler was checked only by running `zig version`.
- Dropped to free the benchmark machine: restart test and random edits at 584k lines, real-project tests other than Zig's compiler, its adding-a-function and signature edits.
- Windows, macOS and arm64 status is from issues and release notes, not tried.

## 8. Sources

P1 M. Lugg (Zig core team), 2026-07-28, https://mlugg.co.uk/posts/incremental-compilation-internals/ ·
P2 0.17.0 release notes, https://ziglang.org/download/0.17.0/release-notes.html ·
P3 devlog 2026-03-10, P4 devlog 2026-04-08, P5 devlog 2026-05-30, https://ziglang.org/devlog/2026/ ·
P6 0.16.0 release notes (cold 14 s, rebuild 65 ms for the compiler, no debug info), https://ziglang.org/download/0.16.0/release-notes.html ·
Issues at https://codeberg.org/ziglang/zig/issues/N, read 2026-12-22: P7 37869 memoisation, P8 37871 Windows, P9 37868 macOS, P10 37292 signing, P11 36609 arm64,
P12 37870 fuzzing, P13 37844 `environ`, P14 37856 export size, P15 35365 `/tmp`.
