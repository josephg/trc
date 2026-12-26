# Cargo, the linker and rebuilds

2026-12-26. Roadmap part 4: where does the time of an edit go, what can be saved, and what do real projects ask of a linker?
**[M]** measured, **[E]** estimated, **[K]** known from before, not looked up. All times in ms.

## The answer
1. **We are faster than rustc after nearly every edit, but not yet "much better".** `cargo build` takes 0.5 to 0.7 of rustc's time in three of the four programs, and 0.15 in the one with much code of its own. `cargo check` of `mix` and `dt` is close to rustc's, and `cargo test` of `dt` after a comment is slower [M].
2. **Most of the time has nothing to do with the edit.** In `dt` 130 ms of 197 were, at the first measurement, cargo, opening libraries and running macros, before any code is made. An engine that tracks dependencies between fns would save the smaller part.
3. **The largest saving is the order in which we join libraries.** Done: 130 to 200 ms less of 420 to 600 after an edit in a library of a workspace [M].
4. **No daemon, no dependency graph between fns.** Mapped files and a few keys by content get nearly all of it, and a clean build stays the same bytes.
5. **The linker is enough for programs.** Missing: `cdylib` and `staticlib`. Bad: link arguments are ignored without a word.

## Where the time goes
simbox, 16 threads, rustc 1.101.0 with incremental, debug, medians of 5 to 9 [M]. derust ab9ba8d5 (`grep` and `self` a8f349a3) with PGO and the borrow checker, that is with steps 0, 2 and 3 of the order below; rustc's numbers are from the first measurement on the same day.
- `grep`: 38 lines, 6 crates. `mix`: 200 lines, 54 crates (tokio, hyper, clap, serde, regex).
- `dt`: diamond-types, a workspace of 40,000 lines, 72 crates: `rle` below `diamond_types` below the program `dt`.
- `self`: derust, 63,000 lines in one crate, none of others.

Whole time, derust / rustc:

| Edit | build | check | test --no-run |
|---|---|---|---|
| none: grep, mix, dt, self | 13, 31, 35, 12 for both | same | same |
| grep, comment | 74 / 111 | 23 / 33 | 51 / 67 |
| grep, body | 74 / 122 | 23 / 36 | 51 / 71 |
| grep, field added | 73 / 139 | 23 / 46 | 50 / 81 |
| mix, comment | 206 / 287 | 93 / 95 | 135 / 154 |
| mix, body | 209 / 306 | 94 / 100 | 133 / 160 |
| mix, field added | 208 / 474 | 93 / 127 | 135 / 188 |
| dt, comment in the program | 164 / 245 | 102 / 107 | **170 / 151** |
| dt, body in the program | 166 / 333 | 102 / 137 | 175 / 183 |
| dt, body in `diamond_types` | 361 / 673 | 278 / 383 | 364 / 577 |
| dt, new method in `diamond_types` | 352 / 747 | 280 / 456 | 367 / 647 |
| dt, body in `rle` | 391 / 737 | 325 / 423 | 399 / 626 |
| self, body | 378 / 2449 | 197 / 1307 | 385 / 1546 |

Bold: rustc is faster. What was edited hardly matters to us, as we compile the crate again.

**Parts**, body edit in the program, `cargo build` [M; macros: the phase that contains them]. This is the first measurement, eb571d3c, before the mends and the borrow checker:

| | grep | mix | dt | self |
|---|---|---|---|---|
| cargo before our call | 14 | 30 | 34 | 40, with a build script |
| start, opening libraries, exit | 6 | 39 | 47 | 18 |
| macros of others, collecting | 0 | 30 | 41 | 5 |
| reading, signatures | 1 | 5 | 7 | 57 |
| bodies and code, mostly generic code of others | 36 | 82 | 46 | 152 |
| linking (on the Mac with signing) | 7 | 23 | 10 | 48 |
| writing | 4 | 10 | 5 | 18 |
| cargo after it | 4 | 8 | 8 | 8 |

- **Cargo's own time**: 3 ms are rustup's proxy, 4 ms the certificates of the system, which cargo reads at each start even with `--offline`; most of the rest is reading 50 to 70 `Cargo.toml` and resolving. It opens 430 files for `mix`, and looks at 1200.
- **The Mac** signs quickly: linking and signing an empty program takes 2.3 ms, and a new program starts in 3.3 ms, the second time in 3.0. The 240 ms of zig-incremental.md for a first start are not there on this Mac now.

## Found on the way
| | What | Gain | State |
|---|---|---|---|
| Table of open files | Linux waits for all processors when a process with threads opens its 65th file. We keep one open per library | `dt`: build 166 to 128, check 102 to 72 [M] | branch `fdtable` |
| Crash | A signature that is read twice took a mark for a number of a module. `ring` did not compile in 25 of 25 first builds | | the same branch, with a test |
| Time of `.rmeta` | `cargo check` sets it back, so that we took each library for damaged and hashed all of it | `dt` check 72 to 62, `grep` 9.9 to 7.9 [M] | branch `quick-open` |
| hyper | main 1b5a410f rejects a valid server: the borrow checker | | reported |

Cargo 1.101 gives each crate a folder of its own (`target/debug/build/NAME/HASH/out`). What design/crates.md and cached-code.md say of `target/debug/deps` is out of date: joined images now lie in the folder of some dependency, and go when that one is cleaned.

## What could be saved
### 1. Join libraries so that an edit stays on top
A program stands on one row of images. If its dependencies are not in one row yet, `stand` takes the longest row and compiles the rest again on top. After an edit in `diamond_types` its row is the longest, and the edit is at the bottom: up to 50 crates that nobody touched are compiled again, up to their signatures. That is 220 of the 370 ms of the call for `dt`, and 125 of 210 for `diamond_types` after an edit in `rle`.

Compiler without PGO, so "now" is a little slower than above:

| `cargo build` of dt, whole [M] | now | a: unchanged crates below | b: one image of all crates of others, the workspace stands on it |
|---|---|---|---|
| body in the program | 206 | 197 | 207 |
| body in `diamond_types` | 527 | 377 | 344 |
| body in `rle` | 658 | 454 | 369 |

- **a is built** (`lower` in drive.rs). `--cap-lints` in cargo's call tells crates of others from those of the workspace. It is done only if the text of the workspace's crates, and of what needs them, is shorter than that of the crates joined otherwise.

What was built, whole time of `dt` [M]. simbox, debug, medians of 9, both without PGO and with the borrow checker on; before is main 2993ffff, after is b109ecc4:

| Edit | build before | after | check before | after |
|---|---|---|---|---|
| none | 35 | 36 | 35 | 35 |
| comment in the program | 172 | 173 | 104 | 104 |
| body in the program | 173 | 172 | 105 | 104 |
| comment in `diamond_types` | 497 | 362 | 432 | 290 |
| body in `diamond_types` | 497 | 364 | 421 | 292 |
| new method in `diamond_types` | 491 | 359 | 430 | 283 |
| comment in `rle` | 596 | 395 | 531 | 333 |
| body in `rle` | 592 | 403 | 530 | 330 |
| clean build, median of 3 | 1406 | 1507 | | |

The clean build paid about 100 ms there, as the workspace's crates were joined once more. Now the first build joins in the old order, and the first edit after it pays once. Edit of a body in `diamond_types`, `cargo build` [M]:

| | clean | edit 1 | edit 2 | edit 3 |
|---|---|---|---|---|
| before 1a | 1380 | 493 | 494 | 486 |
| 1a at first | 1470 | 346 | 363 | 354 |
| 1a now | 1385 | 677 | 361 | 359 |

- **b** is "images for dependencies as for std". It needs to know all crates of the lock file: from the calls of the build before. The first build joins as now.
- **Risk of b**: a crate would see impls of crates that it does not depend on, which can make a type ambiguous (`superfluous` in drive.rs is about that already). Impls of crates that are not below it have to be hidden. Without that, no b.

### 2. No code for fns that nobody calls
Done (`uncalled.rs`). Such fns are checked, and their constants are evaluated, as in rustc; `tests/uncalled.py --rustc` compares the verdicts. If the linker meets one after all, it is made then. Fns of trait impls always get code.

Whole time and size of the program, before / after [M]; compiler without PGO, medians. `synt` uses syn, `cli` clap, `json` serde:

| | test --no-run, ms | test, KB | build, ms | build, KB |
|---|---|---|---|---|
| grep | 93 / 53 | 8839 / 4325 | 78 / 79 | 6663, same |
| mix | 233 / 139 | 16547 / 5888 | 221 / 222 | 14755, same |
| dt | 180 / 162 to 174 | 11096 / 7867 | 168 / 170 | 9503, same |
| self | 410 / 415 | 37375, same | 397 / 403 | 35830, same |
| synt | 82 / 66 | 6622 / 5157 | 63 / 63 | 4435, same |
| cli | 94 / 82 to 85 | 7461 / 5687 | 78 / 77 | 5387, same |
| json | 99 / 81 | 5728 / 4338 | 80 / 82 | 3593, same |

Ordinary builds gain nothing: these programs have next to no such fns. Libraries by themselves (tokio, syn) are only checked, so nothing changes for them.

### 3. Kept code of dependencies
As in cached-code.md: 13 to 87 ms of the last call in six programs [M there]. Unchanged advice: build it for debug, key by content, no code of the program itself. It stands on the image of 1b, so 1 comes first.

### 4. Kept answers of macros
The same input to the same macro gives the same answer, kept under a hash of both: up to 30 ms in `mix`, 40 in `dt` [E]. An attribute like `#[tokio::main]` has the edited body in its input and runs again. *Risk*: a macro may read files, the environment or the time. rustc and cargo run macros in each compile [K]. See the decisions.

### 5. Without cargo when only sources changed
**Our own reading of `Cargo.toml` and the lock file: no.** Features, targets, patches and build scripts are cargo's rules, and they change every six weeks.
**Record and repeat: yes.** Cargo calls us for each crate, so we can note words, environment and folder of each call for nothing. `derust build` would look whether any manifest, lock file, configuration, variable or input of a build script has changed. If so, or if in doubt, it runs cargo. Else it compiles the changed crates and those above them itself, in one process.
- Looking at all 1642 files of `dt` takes 2.5 ms [M, from Python]. Nothing to do: 35 to about 4. An edit: 35 to 45 less for cargo, and 10 to 20 less per further crate for start, writing and opening [E].
- `cargo build` itself stays as it is, for all who do not use it. `RUSTC_WORKSPACE_WRAPPER` does not help: still one process per crate. The unit graph is unstable.

### 6. Early cutoff between crates
A body changed in `rle`, so `diamond_types` needs nothing; only the program does. Cargo decides by times before it starts, and calls us anyway. We could answer at once if the *interface* of what is below is the same: signatures, types, impls, macros, bodies of `const fn`, and what `impl Trait` and async fns hide.
- Gain: the crate's whole call, 85 to 135 in `dt` [M], more with each crate in between.
- It needs images whose numbers do not move when a body below grows: room between crates. *Risk*: a thing forgotten in the key is silent wrong code. So only with a fuzzer that edits at random and compares with a clean build.
- A comment is the same case, but moves lines, and those are in debug information and panics.

### 7. Little to gain
| | Gain | Why not, or not now |
|---|---|---|
| Code of the program's own fns by hash | bound of 15 % for derust, less for others [M in cached-code.md] | finding out what is valid costs most of what it saves |
| Writing only changed parts in place | writing 9 MB: 4.8 as a new file, 0.9 over the old one, 0.005 for 40 KB [M] | the program may be running, and cargo hard-links it. The bytes must be those of a clean build, so nothing may leave gaps. Linking first needs parts that stay |
| A daemon | start and opening, about 15 after the mends above; keeping cargo's knowledge is step 5 [E] | memory, stale state, a second way to be wrong |

## The linker
Works [M]: programs with `ring`, `zstd-sys`, `libsqlite3-sys` (bundled), `blake3` and `psm` built by `cc`, with assembler, on Linux and the Mac, same output. Static and dynamic libraries by `-l` and `#[link]`, frameworks.

| Need | Who | Today |
|---|---|---|
| Static C libraries | `cc` in 5 of the 278 trees, and in 27 of 1610 crates (each version counted) in the registry here; `cmake` in 4 | works |
| System libraries, frameworks | `#[link]` in 65, frameworks in 8 | works; `raw-dylib` waits for Windows |
| `cargo:rustc-link-arg` | 3 of 1610: two for MSVC, and wasm-bindgen's `--export` | done, see below. Still ignored: `-C rpath`, `relocation-model`, `+crt-static`, `instrument-coverage` |
| `-fuse-ld=mold`, `linker = "clang"` | usual in configurations of users [K] | ignored, rightly |
| LTO | profiles of many programs [K] | ignored; harmless, as we always see all code |
| `cdylib` | none in our lists, as they are libraries; Python and Node modules, plugins, Android [K] | only wasm; others are an error |
| `staticlib` | Rust in C, C++, Swift programs; iOS [K] | error; needs object files |
| `--emit=obj`, own linker scripts | kernels, embedded [K] | error, or ignored |

Recommendation: keep writing finished programs. Then in this order:
1. **Arguments**: done (`core/src/linkargs.rs`). Carried out: `-l`, `-L`, `-F`, `-framework`, `-rpath`, an archive by its file, `-Bstatic`, stack size (the Mac and wasm; Linux takes that of the shell for `main`), `--export`. Lists of those that change nothing. All else is an error where a program is linked, with the constant `UNKNOWN_IS_ERROR` as the switch to a warning: `-static`, `-u`, `-T`, `--defsym`, `-nostartfiles`, `-sectcreate`, object files. `-rdynamic` and `--export-dynamic` are a warning in any case: `pkg-config` passes them on, and few programs need them.
2. **`cdylib`** (medium): our writers with exported names and without an entry. ELF is position independent already; thread-locals need the general form.
3. **`staticlib`** with object files (medium to large): relocations and unwind tables have to be written instead of being resolved. It also gives `-C linker` and `--emit=obj`. With iOS or Android at the latest.

## What others do
- **Zig**: rebuilds in one process that stays; state is lost with it (zig-incremental.md).
- **Go**: whole packages under a hash of their inputs [K]. One image for all crates of others and kept code are that idea.
- **rustc**: keeps results of queries and object files per crate. ["Relink, don't rebuild"](https://goals.rust-lang.org/2026/roadmap-fast-builds.html), is early cutoff: planned for nightly in 2026, with limits; I found no sign that it has landed. Cargo can compare [checksums instead of times](https://doc.rust-lang.org/nightly/nightly-rustc/src/cargo/core/compiler/fingerprint/mod.rs.html), only on nightly.
- **wild**: incremental linking is planned and [not implemented](https://raw.githubusercontent.com/wild-linker/wild/main/README.md) by its README. mold links from scratch, fast [K]. They link many object files; we have none.

## Order
Gains of `cargo build` after an edit in a body. They do not simply add up.

| | Step | Gain | Work | Risk |
|---|---|---|---|---|
| 0 | Mends found on the way | 38 dt, check 40 | done | small |
| 1 | Link arguments: carried out, known as harmless, or an error | correctness | small | an argument that we do not know rejects a valid build: list from real configurations |
| 2 | 1a: unchanged crates below | 133 to 201 after an edit in a library [M] | done | the first edit after a clean build pays 180 once |
| 3 | No code for fns that nobody calls | 5 to 94 in `cargo test`, `self` none; `build` none [M] | done | errors in such fns must still be found |
| 4 | 1b: the workspace on one image | 33 to 85 more | medium | impls that must stay hidden |
| 5 | Kept code of dependencies | 13 to 87 | medium, prototype exists | its key; see cached-code.md |
| 6 | `derust build`: record and repeat | 35 to 60; nothing to do 35 to 4 [E] | medium | anything cargo would have noticed |
| 7 | Kept answers of macros | up to 40 [E] | small | macros that are not pure |
| 8 | Early cutoff | 85 and more per crate in between | large | wrong code |
| | `cdylib`, then `staticlib` | features | medium, large | |

With 0 and 2 to 7: `mix` to about 80, `dt` after an edit in `diamond_types` to about 190 [E, before the borrow checker]. Measure again before 8.

**Tests for each step**: `tests/rebuild.py` edits at random, builds, builds clean, compares programs and messages. Times may only decide that something *is* compiled again; to reuse something takes a hash of its content.

## Decisions for Seph
1. **`derust build` beside cargo (6)?** It is the only way to get below cargo's own 35 ms, and a second command that people have to know. I would do it, after 2 to 5.
2. **Kept answers of macros (7)?** Off by default and a switch, on by default for derives of a list of known crates, or on for all. I would take the list.
3. **Unknown link arguments: error or warning?** I would take the error: a warning of a dependency is not seen under cargo.
4. **`cdylib` now, or with the new targets?** It is what keeps Python modules and plugins from using derust at all.

## Not measured
- With `-O`.
- Real workspaces of 20 and more crates; `dt` has three of its own.
- Rebuilds on the Mac; only the start of programs and signing.
- 1b in `cargo check`: the prototype's image was that of `build`, so its times mean nothing.
