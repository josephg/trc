# How the real library comes with the compiler

Decided by the user on 2026-12-24: way A, with a pause at the first use, a cache for each user, and no comments in the packed text. [M] measured, [I] inferred.

Wanted: one binary that makes programs for all platforms, works without rustc or rust-src, stays fast, and has the licences with it.

## Before

`--std real` needed rust-src of Rust 1.100.1 on the machine (78 MB). At the first use for a target the compiler read it, put `std.patch` over it and
wrote one file of images, `derust-std-ID-TARGET[-O]/libstd`, beside itself or in the directory for temporary files. Later compiles map that file.

| [M], ce652ab4 or a day older | arm64 macOS | x86-64 Linux | x86-64 FreeBSD | wasm32-wasip1 | wasm32-unknown |
|---|---|---|---|---|---|
| images on disk, MB (sparse) | 164 | 166 | 163 | 124 | 121 |
| the same with `zstd -3` | 17.4 | 18.1 | 17.5 | 13.8 | 13.4 |
| the same with `zstd -19` | 12.8 | 12.9 | 12.6 | 9.9 | 9.6 |

A second set of about the same size is for `-O` (no checks for overflow). Making one takes 2.2 s for Linux and 1.6 s for WASI on simbox, and 1.4 to 2.9 s on the
busy laptop; nearly all of it on one thread. A later hello world takes 7 ms there as a process.

The text that the five targets need, by the first count (too few, see below):

| [M] | MB | zlib | xz | zstd -19 | lz4 -9 |
|---|---|---|---|---|---|
| as it is | 21.1 | 2.95 | 2.00 | 2.09 | 3.49 |
| lines that are only a comment made empty | 13.1 | 1.37 | 0.96 | 1.02 | 1.68 |

Unpacking the last row takes 7 ms with zlib's own code and 55 ms with that of xz. Line numbers stay the same, so a panic in the library names the same place as with rustc.

## The ways

| | A: text in the binary, images at first use | B: images in the binary | C: a folder beside it |
|---|---|---|---|
| binary (9.4 MB now) | 10.8 MB | about 125 MB: five targets, each with and without `-O` | 9.4 MB |
| to download | about 5 MB [I] | about 120 MB | as A or B, in an archive |
| on disk after use | 160 MB for each target and mode that is used | the same: images are mapped, so they must lie there unpacked | text 13 MB and the same images, or 1.6 GB of images |
| first compile for a target | 2.2 s | 0.1 to 0.2 s | 2.2 s, or nothing |
| later compiles | as now | as now | as now |
| cross compiling | every target from every host | same | same, if the folder has it |
| is it one file | yes | yes | no |
| newer library | new text and new patch in our sources | the same, and 10 images made and packed for each release | the same |
| a build of the compiler | needs only the packed file | has to run itself for all targets before it is complete | A or B |

- B unpacked in the binary, so that it could be mapped from there, would be 1.6 GB.
- An image belongs to one build of the compiler (`ID`). With B every build of ours, also those for tests, would have to make all ten.
- B with only the host's target would be 35 MB and still need A's text for the others: two ways in place of one.
- Zig is between A and C: sources of its library and of libc lie in a folder beside the binary (171 MB), and what a target needs is compiled at the first use
  into a cache (docs/research/zig-targets.md).
- The checks that need no code (`--check`) use the same images.

## What is built: A

1. `tools/stdpack.py COMPILER RUST_SRC` writes `core/src/lib/std.z`, and core/src/stdpack.rs reads it: one stream (deflate) for each crate, so that whoever compiles a crate
   unpacks only that. The file is committed, so a build needs neither rust-src nor a download. `std.patch` stays apart, as it differs by target; lines that it changes are kept.
   Lines that are only `#[doc = ".."]` go like comments.
2. It has 1.89 MB [M], not 1.37 as first thought: 1,178 files in place of 876. The first count looked for paths in the finished images and missed those of core::arch that
   stand behind each other without a gap, above all the tables for AVX-512, SVE and Neon (9 of the 18.6 MB), and it left out `test`, `proc_macro` and what they need.
   Now the compiler itself says which files it read (`STD_FILES`). The binary went from 9.4 to 11.5 MB.
3. The unpacked text is in memory only, under the name `/rustc/COMMIT/library`, which is also what panics show. Programs have the same bytes as with `--rust-src` [M: five targets, with and without `-O`].
   As comments are gone, the images are smaller too: 100 to 140 MB each.
4. Images go to `$DERUST_CACHE`; else, for a compiler that cargo built, to its `target/release`, also if it was copied elsewhere, as long as that is there (core/build.rs; not with `DERUST_SHIP` set, as in tools/pgo.sh); else to the cache of the user: `~/Library/Caches/derust`
   on macOS, `$XDG_CACHE_HOME/derust` or `~/.cache/derust` elsewhere; else, with a line that says so, to the directory for temporary files. When images are made, those of other builds go after a day without
   use, and all but the 8 directories used last, though none of the last ten minutes, if there is nothing in their directory that we have not made. Several compilers at once: one makes them, the others wait. tests/std_images.py tests all this.
5. `derust --make-std [TARGET..]` makes them ahead, with and without `-O`, and those of `test` and `proc_macro`: for containers, CI and installers.
6. `--rust-src DIR` stays, for work on the patch and other versions.
7. The code in the images is made on all cores, up to 8 (`pre::make`, `Gen::absorb`): each worker has its own, and all goes behind that of the first. The image of std takes in the
   others itself (`image::bundle`), and bodies are not checked a second time but with `PRE=1`. 0.9 s in place of 1.4 on an M-series Mac [M]. Reading core, signatures and
   writing 140 MB are left, on one core: so the tables are small and in order.
8. Images that were made twice differ in their numbers, not in what programs get from them [M: 285 programs, three sets of images and none]. Libraries know which images they stand on:
   after the cache is emptied they must be compiled again, and the compiler says so. With one thread for all crates it takes 2.4 s in place of 1.2 to 1.6 (x86-64, under load) [M],
   and even then two images differed: not done.
9. An image that cannot be opened is made again (`realstd::mended`), and a new one is opened at once, to be sure. Damage in the content of a file whose time is still that in its head is not noticed.

## How large programs are

`tools/sizes.py COMPILER FILE..` lists what is in a program, by module and by fn, and what keeps each part. The linker goes by single fns, so nothing is in a program that nothing leads to,
but much leads to std's printing of panics. Hello world for x86-64 Linux [M]: 294 KB, of it 232 KB code; rustc's own, stripped, 337 KB; with the library that derust once had 38 KB.

| what keeps it | KB of code |
|---|---|
| printing a backtrace (`RUST_BACKTRACE=1`), of it 74 for making names readable (rustc-demangle) | 90 |
| `lang_start`: 20 of it for the message when the stack overflows, with a `BTreeMap` of threads | 28 |
| the unwinder's start and what a panic prints | 34 |
| `println!` | 9 |

- `-O` changes nothing (4 KB), as the library is always optimised. `-C panic=abort` takes 25 KB away, `-C panic=immediate-abort` 49.
- Time: the link phase of hello world is 0.70 of 2.5 ms (simbox, `-j1`). Without rustc-demangle, 88 KB, it is 0.64: most is the walk over 400 fns and the pages of the image, not copying.
- wasm: what the linker calls for panics (`wasmlink::HELP`) is in a module only if code leads to it. A wasm32-unknown-unknown module with one `add` was 37 KB and is 180 bytes with `-O`, 62 with rustc.
  With `-C panic=immediate-abort` a panic is a trap and nothing else. With a check for overflow it is 33 KB, as a panic then calls std's handler; rustc has 15.5.
  For WASI it was 94 KB and is 1.8. Hello world, with `-O`: 43 KB, for WASI 73; rustc's have 36 and 69. What keeps it small: targets.md.

Tests never use the cache of the user: tools/turn.sh (`quiet` and `busy` on the Linux machines), check.sh, quick.py, batch.py, the fuzzers, those that time (bench.py, cratebench.py, layouts.py, bench/runtime/run.py) and freebsd_host.sh set `DERUST_CACHE`. A compiler in cargo's own directory needs none, nor does a copy of it; one with a profile that is run by hand does.

What takes the room, on an arm64 Mac: `libstd` is 304 MB long and 221 MB on disk, the rest are holes. MB on disk [M]: IR of the bodies 65, tokens 40, text 27, where tokens came from 26, tables of lines for backtraces and debuggers 22,
code 7, names 6, fns 4, all other tables 24. No part of it is empty; IR has 40 % words that are zero, tokens and their places compress to a tenth, but the file is mapped as it is.

## A newer library

The library belongs to the version of the compiler, as with rustc: `std.patch` names the version, the commit and a sum. `tools/newrust.py VERSION` goes to a new one:
it moves each piece of the patch to where its lines are in the new text and shows those that do not fit, makes the tables of features and lang items, packs the text, and writes docs/rust/VERSION.md, the
news of that version as a list to tick off. `--ui` runs the tests of both versions and names those that differ. It stops where a person has to do something, and says what. From nothing, `tools/realstd.sh` for each target
finds what stops us and `tools/stdpatch.py` writes the patch. The fewer entries the patch has the less work this is. Two versions in one binary would cost 1.4 MB more, but no one has asked for that.

What is in the patch, and what would take it out:

| What | How it is made | What it needs |
|---|---|---|
| f16 and f128 in `core_arch` and `core::simd` (most lines, 40 files) | the two f16 rules of tools/realcore.py, and what does not compile without them | f16 as a type with its operations and vectors; nothing else |
| `AsyncFn*`: async_function.rs is replaced; the impls for `Box` and `SyncView` are blank | the two `AsyncFn` rules | the compiler implements the three traits for closures, fns and fn pointers, with `CallRefFuture`, `CallOnceFuture` and `Output`, and calls through `async_call*` |
| `BoxDrop`, at the end of boxed.rs | appended by realcore.py | drop glue of a box: what is in it, `Drop::drop`, the allocator, made in the compiler as that of other types |
| `__rg_oom` in std/src/alloc.rs | by hand | the compiler makes it, as rustc does |
| `pub` before `use` in proc_macro/src/quote.rs | by hand | not looked into |

tools/stdpatch.py keeps what is by hand. Text that is only appended hardly ever hinders a newer version.

## Licences

All crates in it may be taken under MIT or Apache-2.0 by their manifests, but for two: libm is MIT, with parts from musl that have their own notices, and compiler_builtins is "MIT AND
Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0)". [M: `license` in each Cargo.toml.] So:

- Blanking comments takes the notices out of the files; the packed file therefore has to have, whole, the LICENSE files of the library and of each vendored crate, libm's
  LICENSE.txt, and every notice at the head of a file that says something of its own. Packed this is 11 KB [M].
- `derust --licenses` prints them, and says that the text was changed: comments made empty, and what `std.patch` lists.
- Programs contain compiled parts of the library, as with rustc. What its users have to pass on is the same.
- This is my reading, not a lawyer's.
