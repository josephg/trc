# Handover (2026-12-22)

## Who does what after the study of the real core (2026-12-23; docs/research/real-core.md has the reasons)
- numbers: floats, 128 bits, lexer -> intrinsics of groups 1 to 3 -> atomics. All done, C string literals too; next: `str`, slices, `char` and `ascii` from the real files.
- surface: done are const generics, `impl Trait` (arguments, results, traits), GATs, labelled blocks, let chains, `offset_of!`, `#[default]`, `union`, checks of bounds in items (SPEC, well-formed items), calls of variadic extern fns, also by pointer, `try {}`, specialization (not `default impl`), undefined behaviour in constants (E0080), `where` at associated types, expected types of arguments. Left: bounds on lifetimes (E0276 for `'a: 'b`, E0195, required bounds of GATs), reading a part of a pointer in constants.
- core-2: auto traits (Send, Sync ..), builtin traits as lang items, `?Sized` and `dyn`, `Box`, formatting and `println!`, pin/task/future are done -> Vec/String; the missing methods of `Iterator`.
- crates: performance round, macros 2.0, builtin macros as items, `${count()}` and "read over" list are done -> real files of core one by one in place of ours.
- bugs: E0133 -> niches, field order, packed -> accepted but invalid.

## Our own library is dropped (decided by the user 2026-12-24)

Of core/src/lib, our own core, alloc and collections are frozen: no features, no new tests that need them, no runs of rustc's tests with them.
1. (Done.) The real library works on every target and comes with the one binary (docs/design/shipping-std.md, way A, agreed by the user on 2026-12-24: packed text in the binary without comments, images made at the first use
   into the user's cache).
2. (Done.) Tests, fuzzers, PGO training and CREEP.md use it. Only the steps `own-..` of quick.py and of check.py look after ours.
3. It is the default; `--std own` stays for a while. The list for that is below.
4. Our own library is deleted: in core/src/lib core.rs, alloc.rs, boxed.rs, coll.rs, libm.rs, real.rs, test.rs, unwind.rs and vec.rs, and what stands on them (`core_image`, `__program_begin`); the steps with `--std own`; what is said of our own core in SPEC 4.3, 7.1, 7.2 and 7.3.

What the switch of the default changes for a program, 24 Dec 2026, and what is open:
- Compiling: 1.5 ms more for every program, and 2 to 3 % (open: the 1.5 ms, on the way to hello world). The first program for a target waits one or two seconds for the images, 140 MB in the cache.
- Running without `-O`: even on average (0.98 of the instructions); open: sort (3.45), print (1.71), grid (1.24); with `-O` print (1.72) and grid (1.40).
- Size: hello world has 264 KB on arm64 macOS, 302 KB on x86-64 Linux and 135 KB on WASI, where it had 50, 38 and 37 KB. rustc's has 472 KB on macOS, 343 KB without symbols and 286 KB
  with `-C opt-level=z -C lto=fat -C panic=abort`. It is what std starts with and its hook for panics (backtraces with the demangler of names, some 420 fns), so it is there once. No option of ours takes it out: `-C panic=immediate-abort` saves 50 KB.
- Open: programs that use much of the library compile slower than with ours: n100 +65 % instructions, n100l +77 %, where +15 to 20 % was wanted. Why, and what would help: docs/design/precompiled.md.
- Open: a module for wasm32-unknown-unknown with one `extern "C" fn add` has 38 KB (448 bytes with our own library, 62 with rustc). The part of wasmrt.rs that turns a failed check into a panic of the library is
  ordinary fns of the program, which always go into it, and they need std's panics. They ought to come in only when a check refers to them, as `rt_report` does elsewhere (`g.report` in link.rs).
- Libraries that were compiled with the other library do not go together with a program: compile them again.

## Landing work in batches

Branches are gathered in `merge-nextN`, each batch in a worktree of its own under target/batch, checked once and landed as one.

- `tools/batch.py new`, then `add COMMIT "TEXT"` for each branch. On conflicts: `tools/mergelists.py FILE...` settles those in long lines
  that are lists, the rest by hand, then `add --continue "TEXT"`.
- `tools/quick.py COMMIT` (3 minutes) before a branch is handed over; `tools/batch.py check` (8 minutes) for the batch; `land` takes only the
  commit that passed. Tests run on the machine in `DERUST_HOST`; any that has the mirror will do.
- After landing: `tools/fuzzloop.sh main`, `tools/batch.py new` and `baselines`, tools/freebsd.sh, `tools/creep.sh --note "batch N: .." NEW OLD`.
- `tools/fuzzsort.py --all` says which finds of the endless fuzzer still fail.
- Speed: under 1 % only instructions count, and it is "fewer instructions", not "faster"; from 1 to 5 % eight layouts a side
  (`-Z layout-seed`, tools/stats.py); compiled programs always over several layouts (bench/runtime/run.py).

## `--test` (2026-12-23)
docs/design/cargo-test.md has the design, core/src/lib/test.rs the part of the program, `Fx::tests` and `G::test_fns` what the compiler makes; tests/harness/run.sh compares with rustc's program.
The runner of the upstream tests now runs tests with `--test` and compares what tests print. How it judges has a number, `RULES` in tools/upstream.py, which goes into the options column
of the log and into the baselines (`rules3`): raise it with each change of the rules, or the chart shows progress that the compiler did not make.

## What the user asked for
- Explore the design space for a much faster Rust compiler, written from scratch in Rust: start with a small toy language,
  optimise it aggressively with tricks from systems engineering and existing fast compilers, then slowly fold in Rust's
  features. Goal: a fast, powerful core design and implementation that extends to Rust without losing much speed.
- Be creative and try lots of different design ideas while profiling and optimising.
- Sub-agents were requested for the language spec and for downloading and researching existing fast compilers (both done).
- Targets are eventually arm64 (this laptop) and x86_64. Later correction: focus on the performant core; no x86 emission
  for now (**withdrawn 2026-12-22**, see next point). Copying all of rustc's optimisations is not of interest yet.
- 2026-12-22: Linux/x86-64 and wasm are required targets (SPEC 0). `leaf` may be used again, for building, testing and benchmarks.
- PGO iterations should take under 20 s.
- 2026-12-23: **work on autonomously** (add features, review, test, fix, extend the benchmarks) until the user says otherwise.
  - Speed: may regress more than 5%. With the whole language in, up to 30%, even 50% if needed, against the baseline (b2e0b12: `k100`, `m1`), above all with
    borrow checking on. That is room for features, not a reason to stop measuring.
  - Where the spec is unclear, rustc 1.100.1 decides, in all things (the user, 2026-12-24): the installed rustc, its source and its tests. The checkout `~/3rdparty/rust` is read-only for us
    and stands at a 1.103 development version, so read the source with `git -C ~/3rdparty/rust show 1.100.1:PATH`; the tests come from `tools/rusttests.py` (tools/upstream_leaf.sh
    takes them by itself; `RUST_TESTS=TAG` for another version). What only a newer rustc accepts we do not accept.
  - Goal: pass more or less all relevant upstream tests: `tests/ui` and the library tests of rustc, tests of gccrs and other ports.
  - The borrow checker was to come late, as it changes nothing in what a program does. Since 24 Dec 2026 it is being built: moves, initialisation and mutability first, then lifetimes in types (docs/research/borrowck.md; strategy and measurements on branch borrowck-research, which the user sees before any of it is built), then rustc's NLL. It can be turned off. Porting, vendoring or using rustc's is fine. Leave it out of benchmarks for now.

## Order of work (approved 2026-12-22)
Goal: Rust's real standard library, preprocessed into a mapped blob with bodies compiled on demand (docs/research/next-features.md).
1. Targets: a target description that the front end uses for widths and layouts; then the x86-64 ELF and wasm backends. First, because `cfg`,
   layouts and the blob format all depend on the target, and the backend is at its smallest now.
2. Several files and crates, `cfg`, dependency bodies on demand, blob format. Designed together with 1, built alongside the backends.
3. A small core of our own: `?`, `for`, operator traits, derives, ranges, items in fns, `const fn`. 4. Inlining of tiny fns.
5. Vec/String/Rc (`dyn`, unsized types and Box are done). 6. (Done.) Formatting, floats, i128, const generics, `impl Trait`. 7. The real core/alloc/std.
8. The rest of the language by what upstream tests and real crates need: threads, atomics, unwinding, async, proc macros. 9. Borrow checker.
From 3 on, every feature is done when it works on all three targets. The share of upstream tests that pass is measured from now on.


## Order of work for the optimiser (decided by the user 2026-12-23; docs/research/runtime.md has the reasons and the numbers of the items)
Items 1 to 8 are to be supported, each with a flag of its own for on and off (one table; the spelling in SPEC), `-O` for the whole set, the limit of
inlining a number that one can set. Without `-O` at most +0.5% of compile time and the same output, but for items that cost nothing and are on by default.
`-C overflow-checks=on|off` (8) is separate. One hand-over each:
1. The flags; floats (3), division by constants (4), overflow checks (8).
2. Constant arrays to read-only data (part of 6).
3. Inlining (1) and splitting of structs (2) as one pass in a file of its own; its design is reviewed before the code.
4. The rest of 6, then 5 and 7.
5. The optimiser itself faster, by profile; PGO training with `-O`. Then items 9 to 12 again with new numbers.

Goal for the set: 1.4 to 1.5 times the time of rustc with checks, for +25% to +60% of compile time. Each hand-over: bench/runtime for each flag alone and
for all, compile time with and without `-O` at -j 1,8, code size, three back ends; `tools/regfuzz.py` and the other fuzzers and the tests with none, all,
each alone and all but one. Locals that live over a suspension of an `async` fn must not be split or inlined through.

## Where things stand
`core/` (crate `derust`, ~13,000 lines) compiles "Mini", a growing strict subset of Rust 2021, crate by crate (`cargo build` with `RUSTC=derust` works for path dependencies), to signed arm64 Mach-O executables with no external linker. Supported: Tier 0, and of
Tier 1 (SPEC 11) generics, traits with static dispatch, closures and fn values, `Drop`, `macro_rules!`, `let .. else`, destructuring assignment. Not yet: see "Known gaps" and "Order of work".

It runs on macOS/arm64 and on Linux/x86-64, and on both makes programs for arm64 macOS, x86-64 Linux (glibc 2.17 or later) and wasm32 (`--target`, default: the host), with the same bytes from both. Also for x86-64 FreeBSD (`x86_64-unknown-freebsd`, 12.0 or later, tested on 15.1), and it runs there too. Design: docs/design/targets.md.

Speed, PGO, source file to executable, minimum ms. leaf: fdc9bf8, quiet, pinned (EXPERIMENTS 29). M1: the same code, shared machine.

| | leaf `-j 1` | `-j 8` | `-j 16` | M1 `-j 1` | `-j 8` |
|---|---|---|---|---|---|
| `r100` (4.8 MB, traits at real rates) | 28.8 | 7.4 | 6.5 | 30.3 | 9.0 |
| `r1m` (50 MB, the same) | 326 | 67 | 57 | 358 | 83 |
| `k100` (no traits) | 22.3 | 5.3 | 4.6 | 24.4 | 6.4 |
| `m1` (1.57M lines, 55 MB, no traits) | 228 | 43 | 36 | 259 | 55 |
| `r100m` (closures, `Drop`, macros too) | 55 | 13.0 | 11.7 | 50 | 15.5 |

Against b2e0b12, before traits, all features together cost nothing on leaf (k100 and m1: -2% and -1% at `-j 1`, over 20% faster at `-j 8`); the limit is +5%. `baseline/` (conventional
AST compiler, one thread) took 851 ms for m1 on leaf with PGO.

Checks on that code: `tools/check.sh` passes, all 818 reject tests agree with rustc, and 1,248 files give the same output or error on both machines at `-j` 1 to 32.

## Files
- `docs/SPEC.md` language (Tier 1 in section 11), `docs/research/*.md` compiler research, `docs/EXPERIMENTS.md` numbered log of
  every experiment with numbers and verdicts. Read the last one first.
- `core/src/`: `lex.rs` SIMD lexer (NEON, AVX-512, SSE2) and lock-free symbols; `load.rs` files and chunks, positions of tokens; `collect.rs`, `imports.rs` items and `use`, per chunk (docs/design/collect.md); `glob.rs` types, names, `crowd.rs` long lists of trait items and impls; `fx.rs` fused parse + check + IR
  pass, with `wide.rs` `i128` and `u128`, `intrin.rs` intrinsics, `clo.rs` closures, `drops.rs` moves and drops, `assign.rs` destructuring assignment; `ir.rs` IR and `Body::instantiate`; `cg.rs` arm64 codegen; `macho.rs`, `sha.rs` linker and signature; `ceval.rs` constants; `par.rs` worker threads;
  `image.rs` libraries and their images, `opts.rs` command line, `lib/core.rs` our core, `lib/real.rs` parts of the real one, made by `tools/takecore.py` (docs/design/core.md); `heap.rs` allocator for short lists; `util.rs` reserved memory, and how it gets its pages on Linux; `mac.rs`, `fxmac.rs` macros; `main.rs` driver.
- `baseline/` control compiler (finished). `tools/gen` (minigen) and `tools/difftest` (see "In flight"). `experiments/` one-off measurements.
- `tests/run*`, `panic`, `spec_*` must behave as with rustc; `reject*`, `spec_*_err` must be rejected (`tests/reject.sh`); `tests/chunks.sh`: the place of the cuts between chunks does not matter.
- `tools/check.sh` (`tools/check.py`) build + all tests, several steps at once, with the seconds of each at the end; `--only NAME` takes some of them, `--list` shows them, `--leaf` runs it on both machines and compares the hashes, `--pgo` takes the PGO binary. New tests: raise the numbers in `COUNTS`; `tools/batch.py` does that by itself. `tests/quick.sh COMPILER files..` differential
  run against rustc.
- `tests/crates*`: programs of several crates in one file each (`//@ name.rs: dependencies`), `tests/crates.py DIR COMPILER`; `crates_err` must be rejected at the `//~`. `tests/damage.py` damages libraries, `tests/cargo.sh` builds a workspace with cargo, `tools/split.py` compiles every other test as
  library and program. `tools/cratebench.py COMPILER` times programs of several crates (EXPERIMENTS 36).
- `tools/embed.sh OUT`: a compiler with the images of our own core (`--std own`) for all targets inside. Others make them on first use as `derust-core-*.img` beside the binary; old ones can be deleted.
- `--reproducible`: a library whose bytes do not depend on `-j` (docs/design/crates.md). Programs never do.
- About 2% of the time at `-j 1` that core as an image costs small programs is real work, still to be won: names that are new are looked for in the image, methods whose name a trait of core also has take the slow way (`Fx::probe`) if a trait might come first (`Fx::at_once` settles most), macro paths are always on (EXPERIMENTS 36, 42).
- `Fx`: `E` is two words (`E::new(ty, v)`, `.ty()`, `.v()`, `.typed(ty)`, `.set_v()`). Do not write a struct in small parts and then copy it as a whole: the processor waits (EXPERIMENTS 38). Item keywords must stay among the first 16 (`lex::itemlike`).
- `tools/upstream.py`, on leaf `tools/upstream_leaf.sh COMMIT --shim`: tests of rustc and others, 15 s; baselines in `tests/upstream/`, `--bugs` for the known bugs. Results and what to do next: docs/research/upstream-tests.md.
- Every run of `tools/upstream.py` adds a line to `upstream-runs.tsv` (time, commit, counts; in the main checkout of the machine where it runs, not in git). `tools/upstream_log.py` brings these and the baselines in git's history together in docs/upstream-history.tsv, for a chart of tests passing over time: run it with each new baseline and commit the file.
- There are no threads yet. `std::sync::Once` (mod `once` in lib/core.rs) panics where it would have to wait, and `std::thread` has only `current`, `Thread` and `ThreadId` with the constant 1 of the main thread; both say in a comment what threads need of them.
- `tools/coreapi.py COMPILER DOCS` (DOCS: `core` of the component rust-docs) counts what of the public API of core we do not have. 2026-12-23: 87 of 3,528 stable items (3 unclear), of which 40 are `from_mut` and the like of atomics, 14 are of `any` and `error`, 10 float `algebraic_*`; `-v` names them. It does not see impls of traits; `-t` does for some types.
- `tools/realcore.py COMPILER --out NEWDIR` compiles the real core with what derust cannot read rewritten and what is in error blanked, and counts why (1 min). The list of what is missing, in order: docs/research/real-core.md.
- `tools/pgo.sh` profile-guided build (15-30 s): `target/pgo/core/derust-pgo`. `cargo build --release` stays the everyday build.
- `tests/target.sh COMPILER TARGET files..` the same for any target that runs here. `tests/run_c` is about C fns, `run_libc` needs a real libc (not wasm), `run_linux` glibc.
- The compiler itself on FreeBSD: `REMOTE=HOST tools/freebsd_host.sh` mirrors HEAD to `~/src/derust` there, builds, tests, compares outputs for all targets with those from here (8 min), sparing the machine; needs cargo there, nothing else of rustc's. Plain builds: no PGO there yet.
- FreeBSD: `REMOTE=HOST tools/freebsd.sh COMPILER` makes the programs of the tests here and runs them on HOST by ssh (15 s); `tests/remote.sh` says how it spares that machine. `check.sh` never does this, it only compares hashes. `run_freebsd` is for this target alone, with its output in the file. `tools/fbsd.py` makes `core/src/fbsd.txt`.
- `tools/abifuzz.py --cc COMPILER -n N` random C signatures, and Rust ones through transmuted fn pointers of types that must be passed alike, against gcc (Linux) or clang. `tools/glibc.py` makes `core/src/glibc.txt`.
- `difftest --fuzz N --numbers`: programs of floats, 128 bits, methods of numbers and atomics (`tools/gen/src/numbers.rs`). rustc fails on some itself (LLVM: "Unable to copy EFLAGS"): INVALID.
- `tools/operandfuzz.py`: operands whose type is known only later, 62 forms with 17 types.
- Numbers against rustc, random, all with `-n N -s SEED`: `tools/litfuzz.py` float literals, `tools/numfuzz.py` arithmetic and casts of all types (`-t TARGET`), `tools/lexfuzz.py` text for the lexer, `tools/checkfuzz.py` overflow checks in fns of the library, for each set of options about them. `tools/lockfuzz.py`: threads that meet in std's locks, channels, `park` and atomics, with and without panics, each program run many times. `tools/unicode.py` makes the tables of `unicode.rs`.
- `core/rt/routines.rs`: what the machines lack (128-bit `*`, `/`, `%`, shifts, conversions; `%` of floats), in the language itself. `tools/routines.sh COMPILER` compiles it into `core/src/routines.rs`. **After any change of codegen**: build, run it,
  build, run it, build; `tools/check.sh` fails if the file is not what the compiler makes.
- A test in `run_files`, `reject_files`, `spec_files*` is a directory with a `main.rs`; all test scripts take directories.
- `tools/cutfile.py FILE.rs OUTDIR` cuts a program at its modules into a tree of files of 1 to 100 KB. `tools/filefuzz.py` makes random trees out of tests (`--vis`, `--flat`), `tools/skipcheck.py` checks that what `cfg` leaves out is skipped right.
- `tools/cratefuzz.py --cc COMPILER -n N -s SEED [--target T]` splits programs of tests/ into two or three crates (items with all that they need, macros with `$crate`, `Deref` and closures at the border, a macro crate in some), each made with or without -O and at -j 1 or 8 as it comes. They must do what the one file does; rustc checks every split, and the last lines say how many it accepted (about 85 %).
- `tools/race.py COMPILER files..` compiles again and again with several threads and compares the outputs.
- `tools/bench.py -n N compA,compB files..` interleaved per-phase minimums. On Linux give `-c 0-7,16-23` for `-j 16`: above 8 threads it does not pin. `tools/prof.sh compiler file [threads] [lines]`.
- `tools/leaf.sh COMMIT,COMMIT files..` PGO builds of commits, timed on `leaf`; `--plain`, `--both`.
- **At each landing**: `tools/creep.sh BRANCH`, about a minute of timing, says what programs that use nothing new pay for it, against main and against fdc9bf8, the last commit before the features, and in which phase. After the merge `tools/creep.sh --note "WHAT LANDED"` adds the line to docs/CREEP.md, the account. A feature may cost those who use it; for others it should be one test on something the lexer or `collect` already knows (EXPERIMENTS 42).
- `target/bench/`: frozen inputs `r30.rs`, `r100.rs`, `r1m.rs` (traits at real rates), `r100c.rs`, `r100cd.rs`, `r100m.rs` (plus closures, `Drop`, macros), `n100.rs` (what came after: `dyn`, iterators, `?`, `fmt`), `n100l.rs` (the library too; EXPERIMENTS 43), `k10.rs`, `k100.rs`, `m1.rs` (no traits), unpacked from `bench/inputs/`; `traits/`, `closures/`, `drop/`, `macros/`, `generics/` stress tests; saved builds `d1`..`d7`; `src_before_generics/`.
- Debug aids in `core`: `--time`, `--reps N`, `--map` (what is in a program and what keeps it: tools/sizes.py), env `SUBT=1` (sub-phase times), `CHUNK=n` (bytes per chunk; tests/chunks.sh).
- Local git repository since 2026-12-22 (no remote; mirrored to `leaf:~/src/derust` for benchmarks, see EXPERIMENTS 15). `target/` and `reference/` are ignored; the frozen inputs are in git as `bench/inputs/*.xz`.

## Keeping the machine alive
On 2026-12-22 an endless loop in several copies of an unmerged build filled 88 GB of swap and the Mac had to be restarted. Since then:
- `tools/memguard.py -d SCRATCH` runs in the background whenever tests or fuzzers run on the Mac. It kills programs of this project above 3 GB, and orphans.
- A time limit must hold for the children too: `ulimit -t 20` in the shell that starts them survives the death of the script, a `timeout=` in Python does not.
- A program that hangs or grows is looked at in one copy, never in a stress loop. Stress tests of unmerged builds run on `leaf`, or on the Mac with at most 2 at a time.
- The compiler gives up when a single list passes 2 GB (`heap.rs`).

## Benchmarking
**Inputs.** Decide on performance with `r100` and `r1m`: traits and generics at the rates of real Rust (SPEC 13.4). `k100` and `m1` are the trait-free
control, also needed to compare with older results. The files in `target/bench/traits` are deliberately trait-heavy: a stress test, not a basis for decisions.
**Compare PGO with PGO.** Release builds are profile-guided, so that is what speed claims and before/after comparisons use, on `leaf`,
with `tools/leaf.sh OLD,NEW ..`. Plain builds are only for quick iteration; never compare a plain build with a PGO one.
- One comparison takes about half a minute: PGO builds take 15-17 s on leaf (22-30 s on the M1), several commits at once, then the timing.
- Compared commits must be trained on the same programs. `leaf.sh` uses the recipe of HEAD for all of them, leaves out for all what any of
  them rejects, and prints it. A program that crashes or hangs an old commit stops the build: `--skip run/16_many_symbols` before 731674e.
- The profile is always made afresh. An old one makes newer code look 1-1.5% slower after two commits and 3-6% after seven.
- Rebuilding a commit gives the same binary, but other training programs move results by up to 1% on m1 and k100 and 2% on generic files
  (EXPERIMENTS 19). Treat smaller differences between commits as nothing.
- To train on a new feature, add a line to `programs()` or a directory to `TESTS` in `tools/pgo.sh`. Never train on the benchmark files or
  with their seeds (1-3).
- On leaf, builds and other heavy work go under `target/build.lock` on cores 8-15 (`taskset -c 8-15,24-31`), timings under
  `target/bench.lock` on cores 0-7. Hold bench.lock per timing run, not for a whole batch.
- `tools/pgo.sh --release` adds link-time optimisation and checks the outputs: use it for what is handed out.

## How the design works (details in the code comments)
- Tokens are the AST: u32 each, open brackets hold the distance to their partner. Bodies are parsed, checked, lowered and
  code-generated per function in one go, in parallel batches.
- Generics: a generic body is checked once with `T` opaque and always in memory. `Body::instantiate` copies the IR and
  substitutes types; codegen adapts parameters (`PM_*`), `T`-typed call operands (`CALLG`, `GRET`) and returns (`RETG`).
  Instances come from a concurrent worklist (`instances` in `main.rs`) and are laid out in first-reference order.

## Findings worth keeping
- Repeating the front end costs ~2x repeating codegen, so shared IR should make an extra instance ~3x cheaper than
  recompiling from tokens. Predicted from a proxy, not yet measured on generic code.
- About a third of body time is first-pass cost (cold branches/caches); ~340 instructions per token at IPC ~2.4.
- Several threads that write fresh memory close to each other wait in the kernel; on Linux divide it among them first (`util::all_used`, EXPERIMENTS 29).
- Run every change to memory layout or threads on leaf too: x86-64 faults on misaligned vector moves, arm64 does not.
- One contended atomic next to hot read-only pointers made parallel signature resolution 3.5x slower.
- Serial phases left on r1m, ms: consts ~4.8, fields and discriminants ~2.7, lists of trait impls ~1.2. Items, imports and impl headers are parallel (EXPERIMENTS 28).

## Known gaps and bugs
- Several crates: what waits is listed in docs/design/crates.md, "As built". Not rejected: `non_exhaustive` for users of a crate, duplicate `no_mangle` statics.
- Each use of a method that is built in (`clone` of a primitive) as a fn pointer makes a new fn, so two such pointers differ.
- Attributes: SPEC 4.5, code in `attr.rs`. `#[cfg]` that removes the first element of a tuple, `no_main`, `link_section`: unsupported.
- Constants as generic arguments are types (`Tk::Val`), lengths of arrays numbers or types (`LEN`): never compare or compute with the `n` of `Array(e, n)` without `len_of`/`ln`/`flen`. `gt` of an item may have the bit `GC`.
- `dyn`: core/src/object.rs, steps 3 to 5 of docs/design/dyn.md. Missing: in generic bodies coercions by a bound `T: Unsize<U>` or `P: CoerceUnsized<Q>`. `tools/latefuzz.py COMPILER -d` compares random traits behind `dyn` with rustc. Not rejected yet, as it takes lifetimes: E0228 (lifetime of an object not clear), E0283 for bounds that differ only in lifetimes. Endless generic recursion ends at the depth of `recursion_limit` or, where it branches, by `G::exploding`; a program that sets a limit above 128 can still fill the memory.
- `Box`, `Vec`: our core holds what is in `alloc` too. core/src/lib/alloc.rs has `Layout`, `GlobalAlloc`, `Global` over `posix_memalign` and `free`, or the `#[global_allocator]` of the program; boxed.rs `Box<T, A>`; vec.rs `Vec`, `Cow`, `ToOwned`, `TryReserveError` and the methods of slices that need memory, written by `tools/takealloc.py RUST_CHECKOUT` from library/alloc: do not edit it. As nothing is inlined, it makes hot methods of `Vec` go to the fields themselves. `core::slice::sort` comes by takecore.plan. What the language knows of a box is in ops.rs (`unbox`), drops.rs (`CONTENT`) and docs/design/dyn.md, step 5. `tools/dropfuzz.py --box` compares with rustc when boxes and vectors are dropped. Not there: `Debug` for them, collecting in place, a niche in the capacity (`Option<Vec<T>>` is a word longer). Accepted, but not by rustc: calls of a `Box` around a closure that is `FnOnce` only by what it does, where the bound is not written (E0525); moves out of a box behind a reference (E0507, with the borrow checker).
- Who pays for drops: `Fx::dr` (this body tracks what needs drop, `bdr` the same without the exception for some constants) costs 3 to 4% of the instructions. `G::dr` says that some type has a `Drop`, always so with our core; `G::mayd` that bodies of this crate may have such values: it has a `Drop`, a crate it uses has `mayd`, or it names what leads to one in core. These names are marked in `patsym` when the image of core is made (`names_that_drop` in main.rs; `DERUST_DROPS=1` lists them then). Methods as `to_vec` and `join` only count when called (`Fx::leads`): then compilation begins again. Bodies of core, drop glue and shims always track (`drops_on`). A new way to get such a value without a name or a call must be marked there.
- `String`, `Rc`, `Arc`, `Any`: `tools/takealloc.py` also takes string.rs, str.rs, rc.rs and sync.rs of library/alloc (vec.rs and coll.rs in core/src/lib). `tree()` takes a whole module with its own `use`; `CH` are the changes by module, `LACK` the methods that our `Iterator` has not. A `TypeId` is the place of the type's name (`any` in core.rs). Not there: `Error` for them, `UnwindSafe`.
- Which names make a program track moves: `DERUST_DROPS=1 derust --crate-type lib --crate-name core` with the text of core lists them. A public type counts if it holds a value that needs drop, not if it only points to one; a free fn if it takes or gives one, a method only where it is called (`Func::gives`). Names that core keeps to itself (also `pub(super)`) are not marked: write private helpers of the library so, or every program with a variable `payload` pays.
- `tools/vecgen.py LINES SEED` writes programs in which vectors, boxes and texts are everywhere (`target/bench/v100.rs`: `100000 0`), to measure what tracking drops costs.
- The time of a library (`image::write`) is the one that the file system gave the file, not that of the clock: on Linux files are stamped some milliseconds late, and cargo would take a program linked right after for older than its library and make it again.
- Programs of tests/ui that are wrongly accepted since there is `String`, by what is missing:
  lifetimes in types and their bounds (with the borrow checker): associated-types/unconstrained-* (E0207), borrowck/alias-liveness/rpit-hide-lifetime-for-swap, higher-ranked/higher-ranked-lifetime-equality, impl-trait/in-trait/do-not-imply-from-trait-impl and rpitit-hidden-types-*, implied-bounds/*, lifetimes/elided-lifetime-mismatch-in-self-type and implicit-lifetime-in-assoc-type-projection, object-lifetime/*, traits/explicit-reference-cast-hrtb, traits/param-without-lifetime-constraint, typeck/issue-18937, associated-type-bounds/dedup-normalized-2, error-emitter/*, next-solver/assembly/*;
  lints that are errors or denied: lint/implicit_autorefs, let_underscore_drop_guard, static-mut-refs, suggestions;
  the bytes of a `TypeId` are pointers for the evaluator of rustc, for ours a number: consts/const_transmute_type_id2, 3, 5, 6, 7;
  bounds without parameters that do not hold (`where String: Copy`): impl-trait/in-trait/synthetic-hir-has-parent, checked-type-aliases/extern-crate-has-checked-type-aliases; bounds of a default associated type: specialization/issue-33017; bounds of a generic associated type: associated-types/normalization-ice-issue-149746;
  a type that contains itself through a closure: closures/closure-referencing-itself-issue-25954; `&{ .. }` where `&T` is expected must give a `T`, we also take what derefs to one: coercion/coerce-block-tail; `Pin<Box<T, A>>` becomes `Pin<Box<dyn .., A>>` without `A: StaticAllocator`: allocator/159445; `where <T>::Item: ..` is reserved: parser/where_with_bound;
  no fault: codegen/normalization-overflow/recursion-issue-118590 (the endless call is behind a `return`, so we never make it), query-system/query_depth (a limit of rustc), obligation-with-leaking-placeholders#next (only rustc's new solver rejects it).
- mir/mir_raw_fat_ptr of rustc's tests fails: it wants two equal promoted constants at one address, which rustc merges and we do not.
- `alloc` is a name only after `extern crate alloc` (`G::alloc`).
- E0382 is reported for a second move of a value, not for reads and borrows after one; that comes with the borrow checker. For `struct D(i32)` and `struct P { a: D, b: D }` with drops these are accepted, each after `let b = a`, `a.a` or `*a`: `&a`; `&a.a`; `&a` with `a.a` gone; `a.f()` through autoref; `a.0`; for a box `&*a`, `a.f()`, `a.0`, `&a`, `&*a` with `a.a` gone; `&a.b` after `drop(a)`. Right are `&a` after `*a = ..` has filled it again, and `a.b` with `a.a` gone.
  Drops in constants (E0493) that are possible but not certain need the same analysis, and which values can need one (`None` does not, `Some(x)` does): consts/control-flow/drop-fail, traits/const-traits/const-drop-fail-2. Where such a drop is really reached, it is an error now.
  Only bodies that track drops look for it at all (`Fx::dr`). Seven upstream tests with a type parameter `T` were rejected as they should be for a day, because the name `T` was marked by mistake as one that leads to a drop; look for them again with the borrow checker: associated-type-bounds/cant-see-copy-bound-from-child-rigid-2, borrowck/borrowck-unboxed-closures, closures/issue-67123, moves/issue-34721, moves/region-var-in-moved-ty-issue-133118, moves/use_of_moved_value_copy_suggestions, and for a cycle in a layout that nobody asks for, layout/uninitialized-gat-projection-cycle-issue-153205.
- `async`: core/src/coro.rs, docs/design/async.md, SPEC 11.7. All steps are done; not there: `AsyncFnOnce::CallOnceFuture` and the like by name. `tools/asyncfuzz.py --cc COMPILER -n N -s SEED -j J [--drops] [--closures] [--edition 2024]
  [--target wasm32-wasip1]` writes random programs, drops each future after every number of polls and compares with rustc. `--unwind`: with a panic in every place in turn.
  What a future holds at an `.await` must be all that is used after it: a pass that moves or merges locals must run before `states` or know of `YIELD`.
- `type_name` of the future of an `async` closure is "unsupported": rustc adds `{{call_once}}` if the closure was used up by the call, for us both are one type. `#[target_feature]` fns count as `Fn`. On wasm a struct of a fat pointer in the signature of a C fn is rejected. Through a fn pointer of another type, `()` is not passed like other types of size 0 (`()` takes no register, they take one). `&[1, 2][0]`, as a constant, points to a copy of the one element: what reads on from there (undefined, but works with rustc) finds something else. `|| t.0 < s` with a reference `s` has 24 bytes, in rustc 16.
- A struct whose fields are all of size 0 is passed as `()` in `fn(Z)`: a fn pointer of the one type transmuted to the other may still differ.
- In an array that a pattern took some elements out of, where several exits share the drop, rustc drops the rest first and then the taken element, we in order; plain fns too.
- Formatting: core/src/fmtc.rs, docs/design/core.md 4a, limits in SPEC 7.3; `tests/stdio.sh` compares order, buffering, exit, pipes and closed files with rustc. Panics, their places, `Location`: docs/design/panics.md. `panics/panic-in-ffi` and `panic-in-cleanup` need unwinding: docs/design/unwind.md: steps 1 to 4 are there on arm64 macOS and x86-64 Linux, where it is the default ( `tests/unwind.sh`, `tools/dropfuzz.py --unwind`).
- **Images of libraries differ with `-j`** (the image of core does not: one thread makes it, and `tests/first.sh` checks it). All tables are equally long, but three kinds of numbers depend on the threads, and other tables refer to them. The plan, in this order:
  1. *Places of tokens*: a file is cut into as many pieces as there are threads, with gaps between them. For libraries cut by size alone.
  2. *The file's own time in the head* (`Head::mtime`), with which opening skips the check sum. It makes two files with the same content differ even at `-j 1`. Move it out of the file, e.g. into the name of a side file or the cache directory; first measure what a check sum of 18 MB costs.
  3. *Symbols* (12,200 in r100n), numbered as threads meet them; in 1.2 million tokens and in all tables with names. Number them by first place in the source right after lexing and rewrite the tokens; those that macros add later need the same. Guess: 1 to 2 ms of one thread, divisible.
  4. *Types* (12,100), interned during signatures; in most tables, and the hash table is by number. Before writing, number them as a walk over the tables in source order meets them and rewrite all. Guess: 1 to 3 ms. Every field with a type must be known to it; a test that compares the images of `-j` 1, 2, 8
     of all crates in the tests finds what was forgotten.
  Programs pay nothing for any of it, and what they compile to is the same for every `-j` today.
- `impl Trait`: core/src/opaque.rs, EXPERIMENTS 37. Traits: docs/design/traits.md; closures and fn values: docs/design/closures.md; `Drop`: docs/design/drop.md; macros: docs/design/macros.md.
- `unsafe`: `Fx::uns` is set in unsafe blocks and fns, `Fx::risky` reports what needs it. A fn pointer type ends in as many `t::CABI` as `marks` says: `extern "C"`, `unsafe`, `...`, and 8 for each step in `ABIS`.
- `p as *mut _`: `Fx::cast_any` notes it and `settle_anys` decides at the end of the body; a pointee found to have no size makes the body be read again (`late_fat`).
- Impl headers that wait for constants are read after all other impls of traits are linked (`each`), as their const fns may need these.
- Accepted wrongly: a struct by value in a signature that ends in `T::A` or `T` without a size.
- `?Sized`: parameters, associated types and last fields of structs, for `str` and slices (steps 1 and 2 of docs/design/dyn.md; the second reading of a body is `Fx::wide`). 
- Any nesting ends in "nested too deeply", not in a stack overflow (`Fx::low`, `par::low`); selection and normalisation are bounded by `fuel`, `projd`, `waits` and `DEPTH`. New recursion over types, expressions or patterns must go through one of these.
- An item in a fn that names something outside it which a local variable of the fn hides: rustc says E0434, we take the outer item (`static X`/`fn f` outside, `let f` in the fn, `f` in an inner fn).
- Auto traits (`G::auto`): an impl for the type constructor decides, else what a value holds. `Send`/`Sync` messages do not say which part is at fault. Negative impls and `auto trait` need no feature gate here. A cycle through another trait is an error
  (`glob.rs Above`), one within a search holds, also where rustc's current solver says overflow because of regions (`Foo<'a>: Send` that asks for itself).
- A static is known by its object (`ceval::place`), so constants may refer to statics whose value is not known yet; it is evaluated when a constant reads it. `static A: () = A;` is accepted, though rustc rejects it.
- `where` clauses about types without parameters are not relied on (`where W<'a>: A` in a fn that nothing calls); `impl T for fn(&'static u8)` next to `impl T for for<'a> fn(&'a u8)` is a conflict.
- Types that only `!` was given to become `!`, as in rustc 1.100.1 in every edition. Older versions, and older notes here, say `()`.
- Accepted, though rustc rejects it: `-return 2`, `a[return 2]` and `&{ return 2 }` where a slice is expected; `fn f<'a>` called as `f::<'static>`;
  `t as fn(_, _) -> _`; an alias with `_` that nothing uses. Rejected, though rustc accepts it: `[T; _]`, `&&_` where the inner type is still
  open, `clone_from`, moving some elements out of an array that is a variable (`[a, _] = v`), and an unsafe builtin method as a fn value (`<*const u8>::add`).
- `tools/dropfuzz.py --cc COMPILER -n N -s SEED` writes random programs about moves and drops and compares with rustc. A tenth are rejected by rustc and skipped.
- Const traits (`const trait`, `const impl`; unstable): **bounds in a `const fn` are not checked for `[const]`**. `const fn f<T: A>(x: T) { x.a() }` is accepted, and so is `[const]` where it is not allowed;
  rustc rejects both. A constant that really calls a fn of an impl that is not `const` is rejected when it is evaluated. Closures do not run in constants. About 20 upstream tests in traits/const-traits.
- `impl(self) trait` and `final fn` are checked only for traits of the same crate; paths in `impl(in ..)` only if there is an impl.
- Macros: names of items that a `macro` writes itself are not hygienic (two calls clash, others can see them): docs/design/macros.md. Other differences from rustc are listed in SPEC 11.6. `tools/macrofuzz.py --cc COMPILER -n N -s SEED -j J` writes random programs with macros and compares with rustc.
- A pattern that a macro call expands to cannot be assigned to (`m!() = e`; `$e = e` works).
- Patterns: `pat.rs` reads them, `exh.rs` checks that nothing is missing; `tools/patfuzz.py --cc COMPILER -n N -s SEED -j J` compares both with rustc on random matches (also run).
- `tools/regfuzz.py --cc COMPILER -n N -s SEED -j J [-t TARGET,..]` presses the register allocator and addresses that wait, about 1,000 programs in 40 s on leaf for two targets; `--reduce SEED:FN` cuts one down; `--save` and `--expect` carry the answers of rustc to another machine.
- The library of programs (`--std real`, the default; arm64 macOS, x86-64 Linux and FreeBSD, wasm32-wasip1 and wasm32-unknown-unknown, from any host): the real core, alloc and std. The text of the library is in the compiler (`core/src/lib/std.z`; `--rust-src DIR` takes another place). It makes their images the first time, in one or two seconds, one file of 140 MB (`image::bundle`), in `derust-std-HASH-TARGET/` in a cache: docs/design/shipping-std.md. Set `DERUST_CACHE` in whatever runs tests. Another one, in `..-TARGET-O/`, is for programs without checks for overflow and `ub_checks()`. See `core/src/realstd.rs`. The patch says what stands in the place of text that we do not compile yet. After a change of the compiler that takes more of it, or for another version: `tools/realstd.sh COMPILER OUT --target T` for each target finds what still stops us, and `tools/stdpatch.py COMPILER RUST T=OUT..` writes the patch. Then `tools/stdpack.py COMPILER RUST` writes the text anew, also after a change of the patch alone. `tools/realtests.sh COMPILER` runs tests/realstd and tests/core with it and compares with rustc; `tests/realstd/wasm.sh COMPILER` does the same for wasm, `REMOTE=HOST tools/freebsd.sh COMPILER` for FreeBSD. There std and the crate libc name libraries such as `kvm`, of which a program needs only those that it imports from (`elf::BSD`), and libthr as soon as it has a key for a thread's data. With WASI, std calls a small libc of ours, `core/src/wasi/libc.rs`, which is compiled with each program; without, `println!` prints nothing and a panic traps, as with rustc. Blanked there: what has `f16` or `f128`, on x86-64 what of `core::arch` needs registers of 512 bits in `asm!`, AT&T syntax or AMX, `VaArgSafe`, and the static in `.init_array` that gives a cdylib its arguments.
- `f16` and `f128`: `core/src/soft.rs`. An `f16` is an integer of 16 bits for the back ends, an `f128` a value in memory; tests/realstd/f16_f128.rs prints the bits of everything, the same as rustc's program.
- `tools/ptrfuzz.py --cc COMPILER -n N -s SEED [-O]`: raw pointers, references, packed structs and enums from `transmute` of all alignments in small closures and fns: the checks of ubchk.rs stop no program that is right, and say what rustc says of a bad pointer. What `Fx` notes of an instruction or a local by its number belongs to one body: `Fx::other_body` has the list.
- `tools/layfuzz.py --cc COMPILER -n N -s SEED -j J` compares sizes, offsets and the use of random structs, enums and tuples with rustc, also of structs with an unsized last field. Known: seeds 36 (an enum of 128 bytes where rustc finds a niche and needs 96) and 46 (the order of fields in structs of alignment 128); only layouts that Rust does not promise, no wrong value.
- Enums with fields live in memory also when they would fit in a register (`Option<&T>`, `Option<u32>`): keeping them there is an optimisation to come.
- A constant whose final value points to a temporary that is gone (`Cell::new(42).as_ptr()`) is accepted: the evaluator does not know which temporaries live on (consts/std/cell).
- `tools/promfuzz.py COMPILER [--all]`: borrowed constants that must live on, every way to write the constant x every way to borrow it (`--all`: 40,000 valid forms, 11 s). Run it after merges that touch `iconst.rs`, `unary` or paths. Division by a constant and what has no type yet are decided in `prom_*`, before the operand is read.
- **At every merge, make the files taken from the real library again instead of merging them:** resolve `tools/takecore.plan`, `tools/takecore.py`, `tools/takealloc.py`, then `python3 tools/takecore.py ~/3rdparty/rust` writes `core/src/lib/real.rs`
  and `python3 tools/takealloc.py ~/3rdparty/rust` writes `vec.rs` and `coll.rs`. `core.rs`, `alloc.rs` and `boxed.rs` are written by hand and merged as usual.
- **`tools/fuzzall.sh --quick COMMIT`: before every merge.** Every fuzzer in every mode with new seeds for 2 minutes; without `--quick` 10 minutes. A third of the programs is compiled with `-O`, a tenth of the time goes to wasm; `--arm64` runs on the Mac instead.
  It says which modes are weak or did not run and keeps what it finds. Its exit code is 1 if there were differences. A new fuzzer or mode gets a line in MODES of `tools/fuzzall.py`.
- Order of drops, not as rustc: in a plain statement `f(a, g(&t)) && c`, if `g` panics or leaves, the operand `a` goes before the temporary `t` (`Drops::term` is set only where such an expression begins, and here only what follows makes it one).
- `tools/dropfuzz.py --half`: values that are left half made, moved or matched by a jump out of an expression. `tools/dropfuzz.py --let-else` adds `let .. else` to its programs.
- An arm with a guard whose pattern has alternatives inside of which several may match is compiled once per choice of alternatives, so its size is their product.
- Spec errors reported by the baseline agent: match arm bodies (3.5), `a[i]` order through a reassigned reference (8.1), guards on
  or-patterns (8.3), `char` ranges (3.4). `core` now follows rustc on the second and top-level third; the spec text is unchanged.
- `fma` is done in software on all targets. Read-modify-write atomics ignore the ordering (always sequentially consistent).
- Closures: two parts of one variable that have one type with a `drop` but no size, and share an address, are not told apart: if both are moved, all of the variable is captured (`twins` in clo.rs), so its other parts are dropped with the closure and not at the end of their scope.
- Numbers: `%` of floats in a closure whose type is only known later is rejected ("annotate it"). rustc takes some literals with unknown suffixes as arguments of macros; we do not.
  `stringify!` of a doc comment gives `#[doc = ".."]`. `r#foo` and `foo` are the same to the rules of a macro. EXPERIMENTS 35.
- **Tests that are wrongly accepted** (tests/ui, 638 at 95646fd3): a landing may add none without a reason given here. What the work on inference added since 99e6317b, that was a gap before, and why it stays:
  - lifetimes, for the borrow checker: async-await/in-trait/unconstrained-impl-region, feature-gate-lifetime-capture-rules-2024, generic-associated-types/issue-86787, impl-trait/in-trait/gat-outlives, static/static-lifetime, typeck/issue-116864, fn-traits-hrtb-coercion (a constructor with a lifetime of its struct is not `for<'a>`).
  - rustc's older solver rejects them, the next one accepts them, as we do; both are revisions of one test: defining-use-captured-non-universal-region, rpit/early_bound, rpit/non-defining-use-lifetimes, method/broken-deref-chain.
  - rustc is less able than we are, its own comments say so: nested-associated-type-bound-incompleteness, specialization-overlap-projection, dropck-only-error-ambiguity, dropck-only-error-async, const-eval/issue-65394 (precise drops).
  - our expected type goes further into an expression than rustc's, so more is coerced: coerce-block-tail-83783, fudge-inference/..-149881, expr-type-error-plus-sized-obligation (the second branch of an `if` knows the type of the first).
  - const traits, unstable, bounds are not checked for `[const]` (see above): drop-impl-nonconst-drop-field, consts/trait_alias, const-traits/ice-112822 (and `assert_eq!` is allowed in a `const fn`, where rustc says E0015).
  - constants that only dead code names (E0080): required-consts/collect-in-dead-vtable. An import that hides the name of a crate (E0659, E0432): cycle-import-in-std-1. A call behind `if true { return }` is not compiled, so its endless instances are not seen: recursion-issue-118590.
  - a `TypeId` is a place, not a hash, so changing its bytes in a constant is no error of its own: consts/const_transmute_type_id2, 3, 5, 6, 7 (they were gaps before `Any`).
- `type X = impl Trait` and `type Assoc = impl Trait` in impls (`#[define_opaque]`, core/src/opaque.rs): an `AType` with `al` per `impl` of an alias; the bodies that define it are read first (`own_body`), with variables in place of the type if they need it (`solve`), and `publish` what it is. A type made of one has bit 64 in `gp` as one with a closure has: its layout is not known while bodies are read, so offsets are `op::FIELD`. `G::aliased` is false without any: nothing of this costs a program without them. Values of these types are operands of late bodies, constants with them run as instances (`ceval::body`). Not done: lifetimes as arguments (E0792, E0700: about 35 tests accepted wrongly), `Self::f` where `Self` is made of one, extern fns with them in the signature.
- Two globs with different items of one name (E0659) are found where the name is used in a body or signature, but not when `use a::f;` names it through module `a`, nor for macros: there one of the two is taken.
- Diagnostics are minimal and there is no borrow checking.

## In flight
- **Do not rebuild the checks of unsafe preconditions for our own core.** About 50 cases of upstream's `precondition-checks` fail with it and all but one are right with `--std real`, whose code brings the checks along (the one is `read#null`, where rustc drops the read). Checked twins of these fns for our core exist on the branch `ub-twins` (48cffe3a): 278 lines of library and slower debug programs, not merged. rustc has no check for `ptr::read`, `ptr::write` and `write_bytes`.
- That panics unwind by default costs programs with much to drop about 7% of compile time (n100, n100l at `-j1`), others nothing to speak of. Open: calls that cannot panic need no entry (known for fns of the library, as a flag in the image; those of the crate are compiled at the same time), and `__unwind_info` for macOS is written by one thread (`Tables` in unwind.rs; ELF has `Eh`).
- Programs that use much of the new language (EXPERIMENTS 44): method lookup by name and the impls of one trait are done (`crowd.rs`). Still more than linear, by programs written for it: impls of one generic type with items of the same names (`typestate`, x3.9 per doubling, 118 ms at 1,000), glob imports into one module (x3 to 4 from 1,000 on, where it is 29 ms), early returns past many live drops (each drops them all; "function too large" at 800), `.await`s in one fn (x3 from 800 on, 26 ms), supertraits 200 deep, `derive` on a struct of 4,000 fields (x2.5).
  `Drop::drop` is in the list of its name twice, so an explicit `x.drop()` is refused with the wrong message.
- No sub-agents are running. minigen and difftest are finished (sub-agent's own report, not re-verified here):
  - `minigen --lines N --seed S [--profile normal|real|traits|closures|huge_fn|tiny_fns|types|wide_match|imports|one_module] -o F`,
    `--profile real [--instances F]` (traits at real rates; F scales the instances per generic),
    `minigen --fuzz [--panics] --seed S --lines 300 -o F`, `minigen --stats F`. With `--similar-names` most names are in long runs like `field0` to `field89`. `deep_expr` is not implemented.
  - `difftest --cc PATH files..` or `--fuzz N --seed S [--panics] [--batch K]`; larger K is much faster. It links minigen,
    so rebuild it after changing minigen.
  - Plain and panic fuzz programs were accepted by rustc (2,500 and 500). The 1M file was only type/borrow checked.
  - `--stats` does not know traits. Measure a mix with the two tools of `experiments/measure` (`measure`, `traits`) on a directory with `src/lib.rs`.
  - Profile `normal` misses the spec's 15% tolerance (13.3; `real` is closer, 13.4): ~36% more expression nodes per line than real Rust, too many
    literals and casts, too few method calls and matches. Lines/s is therefore probably somewhat pessimistic.
  - `target/workloads/gen_*.rs` were regenerated several times. Timings in the logs used the frozen `target/bench/*.rs`
    copies; `k10/k100/m1.rs` come from an earlier generator, so do not compare across the two sets.
  - It appended `target/` to `.gitignore`.
- `core` passes `difftest --fuzz` since bdf1af5 (seven root causes, see EXPERIMENTS 13). The earlier note here that all 33 failures were
  array-to-slice coercions was wrong. Keep some long programs (`--lines 600` or more) in fuzz runs: several bugs only showed there.
- PGO: approved by the owner on 2026-12-22 and what will ship; built by `tools/pgo.sh` (see Benchmarking). The earlier denied command is history.

## Ideas not yet tried
- Add `dyn` and `?` to profile `real` (closures, `Drop` and macros are options of it) when the compiler gets them; their real rates are in SPEC 13.4.
- Generic-heavy workload from minigen, to test the 3x prediction; then dedup of instances with equal layouts.
- Fields, discriminants and consts in parallel (~7 of 85 ms on r1m at 8T).
- Forward vs backward codegen; registers vs all-in-memory; in-process `MAP_JIT` run mode (avoids the ~240 ms first-run OS
  check on new executables); prebuilt std blob.

## Side effects outside the repo
- Cargo's automatic cache cleanup removed ~550 unpacked crates from `~/.cargo/registry/src` during a sub-agent's work. The
  `.crate` archives it checked are still there and cargo re-extracts on demand. The user has not been told yet.
