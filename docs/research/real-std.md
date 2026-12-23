# The real core, alloc and std instead of ours

2026-12-23, branch `realstd`. Decided by the user: programs are to compile against the library of Rust itself, not against parts of it that we adapted or
ported. This says what is there, what is missing, in which order to go, and how to tell that a switch loses nothing. How the library can cost programs little is
in docs/design/precompiled.md. [M] measured here, [S] read in the source, [G] a guess.

**Short answer.** Core compiles to the end with 197 of its items blanked, 187 of them for `f16` and `f128`, but some 20 rules that rewrite its text are still needed. Alloc
compiles on it but for 13 items. What std stands on (cfg_if, libc, hashbrown, rustc-demangle, unwind, std_detect) compiles, hashbrown
with one line changed (its generic group, for lack of `core::arch`); std itself is read, and compiles to the end with 1,187 items
blanked: 52 causes, nearly all of the rest only used one of those.
Nothing found so far speaks against the aim. The work is in the compiler: some 30 gaps, each small but for three (`f16`/`f128`, `core::arch`, the start and
panic path of std).

## Which source
**rust-src of the installed release, 1.100.1**, `$(rustc --print sysroot)/lib/rustlib/src/rust/library`, not ~/3rdparty/rust.
- It is the library of the rustc that all our tests compare with. The checkout is 1.103.0-dev: 151 files of core differ [M], so texts of errors, places of panics
  and new methods would differ from what the oracle says, without a fault of ours.
- It is complete: `vendor/` (libc, hashbrown, rustc-demangle, addr2line, gimli, object, miniz_oxide, ..), `backtrace`, `stdarch`. In the checkout the last two are
  submodules and empty.
- Everyone can get it: `rustup component add rust-src`. 78 MB on disk.
- Against it: it changes with each update of rustc. So the version must be checked, and ui tests, which are those of the checkout, may ask for something newer.

What we ship: images made from it, or its text. Either way the notices go along: LICENSE-MIT, LICENSE-APACHE and COPYRIGHT of the library, and those of each
vendored crate (most MIT/Apache-2.0; each must be looked at once before the first release).

## What has come of it
`--std real` compiles programs against the unchanged rust-src on arm64 macOS, x86-64 Linux, wasm32-wasip1 and wasm32-unknown-unknown; docs/HANDOVER.md says how. The study below is from before that and is
kept for its reasons. The images are made by the compiler, one on the other, the last with machine code, optimised. What is still replaced in the text is core/src/lib/std.patch: extern types, `AsyncFn*`,
`drop` of `Box`, the f16 and f128 modules, `include!` of docs, and lines of preludes. On WASI the crate libc finds a libc of ours (core/src/wasi/libc.rs), on wasm32-unknown-unknown std needs none.
What is missing before it can be the default: the count of crates and trees with nothing lost, `drop` in constants with the borrow checker's work, a patch for FreeBSD, backtraces with names.

## Where it stood
Whole library, without comments and blank lines: core 291 files, 75,246 lines, 6,537 fns; alloc 87, 27,861, 2,787; std 589 files with those of all systems,
78,376 lines, of which one target reads 191 (wasip1) to 224 (linux) files and 31,000 to 39,000 lines [M, the last for the checkout].

`tools/realcore.py CC --crate core|alloc|std --out DIR` copies it, rewrites (a table, each counted), blanks what fails and says why. `--without RULE` leaves a
rewrite out. The compiler has `--library` for these crates.

**Images** [M, Mac, before what the design of precompiled code saves]: ours 10.7 MB. Real core 35.8, alloc 8.3 (with what it blanks), cfg_if 0.6, libc 4.6,
hashbrown 3.6, rustc-demangle 0.5, unwind 1.3, std_detect 2.4 MB; std 15.7 with the blanks. Without `core::arch`, which adds 13,400 fns on arm64 and some 8 MB.

### Core: rewrites, and what each is worth
Blanked fns if only that rule is left out (199 with all rules) [M]. "Who": P the author of panics and formatting (aafb..), L this branch.

| Rewrite | uses | fns lost | Who | What to do in the compiler |
|---|---|---|---|---|
| `format_args!` has no value | 3 | 1,035 | P | as core defines it, with `Arguments` |
| `const_eval_select!` takes the arm for constants | 1 | 802 | P | the intrinsic: run-time arm in code, the other in constants |
| pattern types: none | 3+1+7 | 781 | L | a type `T is A..=B` that is `T` with a niche; `NonZero`, `NonNull`, `Alignment`, `niche_types` |
| intrinsics get a body | 238 | 721 | P | 60 to 100 that matter; the rest fails only when called |
| `target_arch` hidden in three files | 38 | 720 | L | `core::arch` with SIMD types; until then the rule stays, or the file is read as if the feature were off |
| `PointeeSized`, `MetaSized` in bounds | 252 | 667 | L | like `?Sized`: the two traits hold for all types |
| traits known by our names (`Debug`, `Eq`, ..) | 7 | 651 | L | known by path; the real `lang = "eq"` is `PartialEq` |
| attributes that we refuse | 32 | 558 | L | read over: most say nothing that matters to us; `marker` does |
| `core::arch`, `core::simd` | 5 | 500 | L | `repr(simd)`, `simd_*`, ABIs of processors |
| extern types | 2 | 439 | L | a type without size and metadata |
| `lang = "eq"` | 1 | 417 | L | with the names above |
| lang items that we do not know | 121 | 411 | L, P | accept all; use those of panics |
| `f16`, `f128` as modules | 2 | 364 | L | see below |
| editions of `panic!` | 4 | 227 | P | |
| crate attributes | 134 | stops | L | `no_core`, `stable`, features unknown to us |
| `include!` of documentation, `use` of built-in macros | 5 | 200 | L | nothing is lost |
| async fns, `cfg_attr`, trait aliases, ABIs, `PointeeSized` traits | | 0 | done | were rewritten without need; removed |

**`f16`, `f128`**: 187 of the 197 blanked items. A program that names neither needs only that the types exist, with size, literals and `Copy`: bodies are compiled on
demand, so arithmetic may be an error where code is made. That reads core as it stands. Later: `f16` through `f32`, `f128` by routines (compiler-builtins has them).

**The other 10**: const parameters that are a struct (`Assume`: 3, one more in alloc), `macro mir`, `forget_unsized` (an unsized argument), `CoerceUnsized` between pattern types,
SIMD (3).

**Two bugs** found with core as a test: at `-j 1` it stops ("associated function called as a method", num/mod.rs:590), at `-j 2` and `-j 8` it compiles: a signature is asked for before
it is read. And 188 instances do not compile when all fns without parameters are asked for (author of precompiled.md, with a prototype).

### Alloc: 13 items
| Items | What | Needs |
|---|---|---|
| 2 string.rs `spec_extend_into`; 4 boxed.rs `call_once`, `async_call_once` | `self` or an argument without a size, by value | unsized arguments passed by address |
| 2 boxed.rs | `AsyncFnMut`, `AsyncFn` for `Box` | follows from `async_call_once` |
| 3 boxed/thin.rs `new_unsize`, `new_unsize_zst` | metadata of a type taken from a coercion | `Unsize` between parameters |
| 2 vec/mod.rs `TransmuteFrom` | const parameter of type `Assume` | in core |

Its own tests (library/alloctests) have not been run on it. The author of our collections (af61..) has these and those tests.

### What only the library may do
`--library` lets a crate do the following. rustc has no such mode: it has a feature or an attribute for nearly each, or needs none. So most of the list is a rule that we lack; each
must be tried on its own, which has not been done yet:

| Relaxed | rustc | So |
|---|---|---|
| `#[lang]` outside core | feature `lang_items` | right as it is, for library crates |
| inherent impls on types of another crate (`impl<T> [T]`, `impl str`) | `rustc_coherence_is_core`, `rustc_allow_incoherent_impl` | read the attributes |
| orphan rule | none needed: `Box`, `Vec` are alloc's own | not needed once alloc is a crate of its own? to try |
| overlapping impls not reported | `min_specialization`, `rustc_reservation_impl`, negative reasoning | a rule of ours that is too strict; the most dangerous one, since a wrong impl would be taken silently |
| `unsafe impl` of safe traits (`Drop` with `may_dangle`) | feature `dropck_eyepatch` | by the feature |
| destructors in constants | `const Drop`, `[const] Destruct` | rules of const traits |
| specializations that change nothing | allowed under `rustc_attrs` | by the attribute |
| features not declared | crates declare them | remove; find what is not declared |
| an image on another core than ours | | needed until ours is gone |

A user's crate never gets any of it: the flag is not passed by cargo, and what an attribute allows is an error without its feature, as in rustc.

### Std
macOS arm64, without backtraces, on the real core and alloc above [M]. Of 350 rewrites 311 are of attributes. Blanked: 1,187 of its items (1,293 fns), but **only 52 have an error of their own**, 8 of them a refused attribute; the rest
only names one of these. Three pull down 900: `io::Error::from_raw_os_error`, `thread_local!`, and what is in the attributes.

| Items lost | Cause | What it is |
|---|---|---|
| 632 | "cannot find value for field shorthand", io/error.rs | `S { name }` where `name` is a fn and not a local. An ordinary bug |
| 238 | `thread_local!`: "no rules expected these arguments" | a `$x:block` handed on as `$y:expr` after `const`. To look at. And `#[thread_local]` itself: 4 files |
| 85 | names made by a `macro`; `exp`, `log`, .. | hygiene of items; the second because the rewrite for `f16` took too much |
| 50+42+4 | `panic_handler`, `ffi_const`, `linkage`, `alloc_error_handler`, `rustc_std_internal_symbol` | the attributes. The first, `alloc_error_handler` and the symbols are part of the panic path |
| 51+3 | `type X = impl Trait` with `define_opaque` | two aliases |
| 18 | "`Error: Copy` is not satisfied" in `panic!("{e}")` | to look at; not seen in programs |
| 3 | "expected expression" | `pin!`, which is `super let` |
| 7+2 | `use hostname::hostname`, `functions::{panicking}` | a module and a fn of one name: privacy is asked of the wrong one |
| 10 | `Stdout` has no `write_all`, .. | follow from the first |

None of these is a matter of design except the panic path. The number will go up again as each is fixed and what is behind it is seen.


What std asks of the compiler besides (uses/files on linux) [S]: `#[thread_local]` 11/4, `linkage` 4/3, `asm!` 1/1, `catch_unwind` 26/6, `extern "C"` fns with a body 16/9, `static mut` 6/4, items made by a hygienic `macro` 11/9
(two `static DLSYM` in one block are two), `type X = impl Trait` (`define_opaque`), its own prelude (`#[prelude_import]`; done), `panic_handler`, `alloc_error_handler`,
`rustc_std_internal_symbol`. libc is called 1,271 times in 45 files, as extern fns that we have. wasip1 needs less: no `asm!`, no unwinder, no `linkage`.

**It is one knot**: any part (io, fs, HashMap, ..) refers by paths to 170 of 224 files; without panic, os, process and net it is still 120. So it is taken whole, and nobody pays for what is not
compiled: bodies are compiled on demand.

**What does cost** is what every program reaches. With rustc an empty `main` holds 609 fns of std, 369 without the backtrace crates; `println!` 385, `HashMap` 391, files 392, a thread and a `Mutex` 439 [M]. That is
`lang_start`, the panic path and stdout. With code in the image these are linked and not compiled. Without: about 1.7 ms at -j1 and 0.7 ms at -j8 per program [G, from 5.7 and 2.5 ms for 1,308 fns].
- Backtraces: build std without its feature `backtrace` first. Then `RUST_BACKTRACE=1` prints none, as now, and four vendored crates are not needed.
- No unwinding: `panic = abort` is what we do. `catch_unwind` needs an answer (runs the closure; a panic ends the program), and tests that catch panics stay out, as now.

### io, as a portion that can come earlier
`io` is no longer in std but for its edges. **`Read`, `Write`, `BufRead`, `Cursor`, `Error`, `ErrorKind`, `copy`, `Lines`, `BufReader`, `BufWriter` are in core/src/io and alloc/src/io** (2,464 and 2,983 lines [S, checkout]) and need no system.
- `println!`, `print!`, `eprintln!`: `Stdout` with its `LineWriter` and lock (std/src/io/stdio.rs), a `ReentrantLock`, `OnceLock`, and `write(2)` below. Ours writes through a routine of its own; to keep it until std is switched on is right.
- `Write` for files and stdout: only `write`, `flush`, and `Error::from_raw_os_error`.
- `Read`, `BufRead` for stdin: `read(2)` and the same lock; `lines()` and `read_line` come from alloc.
- `io::Error`: the text of an OS error comes through `OsFunctions`, which std registers; without std it says only the number.
So with real core and alloc switched on, a thin crate with `stdin`, `stdout`, `stderr` and `File` over read, write, open and close gives programs io. It is thrown away when std comes, so it is worth it only if std takes more than a week.

## Cost for programs
[M] by the author of precompiled.md, Mac, `-j1`, empty `main`: with real core instead of ours 0.24 ms more, none of it work on its contents: more mappings (56 against 19) and a list of files. Three images would cost three times that; written as one file in
three parts, about as now. With code in the image hello world falls from 3.2 to 1.1 ms with ours; real core without `core::arch` is 17,987 instances, 1.42 MB of code, made once in 0.23 s. So the size of the library is no obstacle.
**Not measured**: an empty and a small program on real core, alloc *and* std, and how much the general source costs (more generic layers per call than ours). Tonight on simbox, against main, with and without `-O`; also what our programs run at,
as `println!`, sort and hashing change with the library.

## Order, and when to switch
Each step has its option first (`--image`), is measured, and becomes the default only if nothing is lost. "Nothing lost" is decided by a list, not by a feeling:
all of tests/ on every target and in every mode; tests/ui, by name, no test that passed fails; the 255 crates and 278 trees; tests/run at run time against rustc; `coretests`, `alloctests`; compile time of the benchmarks and of
an empty program.

1. **Core.** Rewrites go one by one, the most lost first. At the same time what the compiler knows of our core by name goes: of 160 names 85 are not upstream's lang items: 42 intrinsics, 22 traits and types that upstream finds by path (`Debug` .. `UpperHex`, `Result`), and 21 fns and types of ours (memory, places of panics).
   Before the switch our core splits: what is core's comes from the real one, and the rest (printing, exit, process, the parts of alloc and std) becomes a **crate `std` of our own on top**, small and temporary.
   Without that split no program can run on the real core: `println!` asks for our `stdio`.
2. **Alloc**, in the image above it. takealloc.py, vec.rs, coll.rs, boxed.rs, alloc.rs go.
3. **Std**, per target: macOS arm64 first, then linux, wasip1, FreeBSD (its files are there). Our own crate `std` goes.

**A shorter way, proposed**: std is nearer than expected (52 causes), and it has the real `println!`, start and exit. So make the three work together as an option on macOS first, `--image libstd`, and skip our own thin `std`.
Then programs and tests can run on the real library as soon as the start and `println!` do, and each switch of a default is decided by the list above. If the panic path or `thread_local!` takes longer than thought, the thin crate is still there to be made. The order of
the *defaults* stays core, alloc, std if they are ready one by one; probably they are ready together.

How programs, tests and tests/ui behave on each: **not known yet**. No program that prints has run on the real core, for the reason under 1. That is the next thing to find out, before more rewrites are removed: with it the rules can be judged by programs that run, not only by what compiles.
