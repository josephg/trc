# Upstream tests

What the tests of other Rust compilers say about derust, and what to do next. Runner: `tools/upstream.py` (`--help` explains the statuses), on leaf `tools/upstream_leaf.sh`.
Everything here was measured on 2026-12-23 with derust 056d5a0 on leaf, target x86_64-unknown-linux-gnu, and tests of rustc 1.103 (df51ae0817a). 23,469 tests of `tests/ui` take 14 s with 16 processes.

    tools/upstream_leaf.sh HEAD --shim              # all of tests/ui, compared with tests/upstream/ui.txt
    tools/upstream_leaf.sh HEAD --shim --update     # new baseline
    tools/upstream_leaf.sh HEAD --next --show none  # which features unlock most
    tools/upstream.py --cc core/target/release/derust --show wrong macros/    # on the Mac, 4 processes; run tools/memguard.py beside it
    tools/upstream.py --cc .. --bugs                # the 118 small programs of tests/upstream/bugs.txt

## Numbers
| Status | all | must compile | must be rejected | |
|---|---|---|---|---|
| pass | 4,140 | 1,356 | 2,784 | |
| shim | 500 | 500 | | passes with a stand-in for the library, see below |
| gap | 11,812 | 5,602 | 6,210 | derust rejects it, something is missing |
| reject | 189 | 189 | | rejected, and no missing feature is seen in it: small gaps and wrong rejections |
| weak | 958 | | 958 | rejected in the right line, but because of something derust cannot do. Not counted as passed |
| wrong-run | 5 | 5 | | two bugs, no unwinding, no niches in enums, `cfg(target_feature)` |
| wrong-crash | 12 | 3 | 9 | |
| wrong-accept | 391 | | 391 | |
| late-check | 75 | | 75 | accepted by decision, SPEC 10: unsafe, exhaustiveness, names of lifetimes, .. |
| late-borrowck / lint / gate | 319 / 192 / 17 | | 528 | only the borrow checker, a lint or a feature gate of rustc rejects it |
| skip | 4,859 | 2,131 | 2,728 | nightly features that the real std does not use, other targets, LLVM, rustc's command line |

Relevant: 18,610. Pass: 4,140 (22.2%), with the shim 4,640 (24.9%).

**Read the 2,784 passes of the right column with care.** One error in an expected line is enough, and derust stops at its first error. Those tests can turn from pass to wrong-accept when a feature arrives.
The number to follow is "must compile": 1,356 of 7,655 (17.7%).

**The ceiling.** rustc 1.100 itself, dressed up as derust (`--edition 2021`, no aux crates), passes 90.4% of the 3,036 relevant tests in `macros`, `traits`, `pattern` and `consts`: 2,744 pass, 204 gap, 25 reject, 44 weak, 15 wrong-accept, 4 late,
no wrong-run and no wrong-crash. The rest, as far as looked at: other crates, other editions, `-Znext-solver`, const evaluation and things newer than 1.100.

## Bugs
In `tests/upstream/bugs.txt`, all checked against rustc 1.100: 7 wrong programs, 12 crashes of the compiler, 47 valid programs that are rejected, 34 invalid ones that are accepted, and 18 that are accepted by decision. The important ones:

- **Associated const with a fn pointer, read in a generic body**: SIGSEGV. `trait T { const F: fn(u32) -> u32; } .. fn f<X: T>() -> u32 { (X::F)(2) }`
- **Discriminant that names a later variant** or an enum further down reads 0: `enum B { X = B::Y as isize * 2, Y = 9 }`. A cycle is accepted.
- **An `extern` fn that nothing calls** is still imported; if it does not exist, the program does not start.
- **An arm that ends in a block**, without a comma, followed by a pattern that starts with `&`, `(` or `-`: read as a binary operator or a call. `&1 => if a {} else {} &2 => ..`
- **Crashes**: generic fns in `extern`; `F: Fn<(i32,)>` and `T: FnOnce<()>` in angle brackets; `static S: str`; cycles between impls, in associated types and in supertraits (stack overflow); `c = C::A(c)`; a const that depends on itself through a trait's default; an unfinished `impl` before a `macro_rules!`.
- Fixed while this was written: the symbol table was full after 80 names that share their first bytes (`field0` .. `field89`).

On Linux a crash of derust also takes minutes: the kernel's core dump goes through the hundreds of GB that are reserved. `madvise(MADV_DONTDUMP)` on the reservations would cure it [inferred, not tried]; the runner sets `coredump_filter` to 0.

## What to do next
The runner looks for features in the tokens of a test (`tools/upstream_features.py`), and asks the compiler which it has with a small program for each. 1,310 of the 7,655 tests that must compile need nothing that is seen as missing.
Order: greedy, weighted towards tests that need few other things. "Alone": only this is missing.

If the whole real library were there (2,483 tests ready at the start):

| | Feature | + tests | total | alone |
|---|---|---|---|---|
| 1 | other crates (`aux-build`) | 305 | 2,788 | 305 |
| 2 | `dyn` | 284 | 3,072 | 280 |
| 3 | `impl Trait` | 248 | 3,320 | 234 |
| 4 | `async`, `await` | 194 | 3,514 | 90 |
| 5 | crate attributes (`feature`, `crate_type`, `recursion_limit`) | 109 | 3,623 | 84 |
| 6 | crates without `main` | 143 | 3,766 | 50 |
| 7 | `?Sized` | 136 | 3,902 | 45 |
| 8 | `type_alias_impl_trait` (nightly, but std uses it) | 137 | 4,039 | 0 |
| 9 | attributes that are hints (`inline`, `must_use`, `cold`, `track_caller`) | 113 | 4,152 | 88 |
| 10 | `==` on tuples, arrays, slices, `()` | 113 | 4,265 | 91 |
| 11 | generic associated types | 115 | 4,380 | 68 |
| 12 | floats | 107 | 4,487 | 75 |
| 13 | `for` over iterators | 96 | 4,583 | 70 |
| 14 | `::x` paths, `use {..}` | 100 | 4,683 | 29 |
| 15 | const generics | 93 | 4,776 | 65 |
| 16 | `==` on strings | 95 | 4,871 | 49 |
| 17 | attributes on expressions, parameters, fields of literals | 89 | 4,960 | 57 |
| 18-22 | items in fns (all but constants), `PartialEq` by hand, slice patterns | 463 | 5,423 | |
| 23-30 | `const fn`, constants in fns, unwinding, `Deref`, `no_mangle` .., proc macros, string patterns, array lengths | 585 | 6,008 | |

Without the library, for tests that run (3,650, 617 ready): other crates +143, `println!` +127, `Box` +68, `dyn` +87, `Option` +48, `==` on tuples and arrays +44, `std::mem` +38, floats +41, `String` +41, `Send`/`Sync`/`Sized` +34, attributes on expressions +33.

What follows for the order of work:
1. **An afternoon each, and in the way of many**: harmless attributes, `extern crate std`/`core`, crates without `main`, items in fns, attributes on expressions, `::` paths, `==` on tuples, arrays and `()`. "unsupported attribute" is still the first error of more tests than any other message.
2. **`dyn` and `impl Trait`** are the two largest gaps of the language. Step 5 has `dyn`, step 6 has `impl Trait`: worth pulling the second forward.
3. **Other crates** are needed by 532 tests, for 305 only that.
4. `async` is worth more than its place in step 8 suggests, as far as type checking goes; most of these tests are never run.
5. The prototype on `core-design` (552325e, `--inline --core`) passes 1,712 tests that must compile, against 1,326 of main d3f84ad.

## The shim
`--shim` tries tests that failed once more with `tools/upstream_shim.rs` in front: `println!` that evaluates its arguments and prints nothing, `Option`, `Result`, parts of `std::mem`, `marker`, `default`, `convert`. It also blanks harmless attributes and derives but `Clone` and `Copy`.
It makes 500 tests pass and found 3 crashes and one wrong result behind the first error (`size_of::<Option<E>>() == size_of::<E>()`: derust has no niches in enums; SPEC 5 leaves layout open). So it pays today. With the prototype of `core` it still adds 380. **Delete it when the real core is in.**
Tests that check their output are not tried with it.

## Other suites
| Suite | Tests | Relevant | Pass (with shim) | Licence | Worth it |
|---|---|---|---|---|---|
| `tests/ui` | 23,469 | 18,610 | 4,640 | MIT/Apache-2.0 | yes, the main one |
| `tests/crashes` | 134 | 134 | 134 do not crash derust | same | yes, 0 s |
| Miri `tests/pass` | 501 | 437 | 34 | same | yes, once std is there: checks much at run time |
| cranelift `example` | 16 | 10 | 1 | same | `mini_core.rs` + `mini_core_hello_world.rs`, `std_example.rs`: good milestones; two crates |
| gcc `tests/run` | 61 | 28 | 3 | same | yes; small tests of code generation, most want `no_core` |
| gccrs `gcc/testsuite/rust` | 2,030 | 1,961 | 315 | **GPLv3** | yes: small, most without std. `no_core` with lang items of their own, `printf` with `...`, `fn main() -> i32` |
| Reference, examples | 740 | 740 | 92 | MIT/Apache-2.0 | yes, best map of the language: one example per rule. rustc gets 555 here, 156 more are weak because no line is given |
| `library/coretests`, `alloctests`, std | 3,519 `#[test]` | | | same | the most valuable at step 7, when derust compiles core. Needs `--test`, several files, all of core. No way to run single tests before that |
| mrustc | | | | MIT | no: runs an old copy of rustc's `tests/ui` [from memory, not checked] |

Run: `--suite crashes,miri,cranelift,gcc`; gccrs and the Reference from a checkout outside the repository, `--suite DIR` (`gcc/testsuite/rust`, `reference/src`). On leaf they are in `target/upstream/ext`:

    git clone --depth 1 --filter=blob:none --sparse https://github.com/Rust-GCC/gccrs.git && git -C gccrs sparse-checkout set gcc/testsuite/rust
    git clone --depth 1 https://github.com/rust-lang/reference.git

**Never copy a test of gccrs into this repository.** The baselines hold only names. rustc's tests also stay where they are; `bugs.txt` has programs of our own and a few that were cut down from tests of rustc.

## Fuzzing from upstream
`--mutate SEED [--shim] [--keep DIR]` removes, doubles, swaps or replaces a few tokens of each test, and only asks for "a program or an error". Nine seeds, about 189,000 programs, 6 to 20 s each: the crashes in `bugs.txt` and no hang. With `--shim` it gets past the first attribute and finds
most of them. Repeat after every feature. Not done: `-j` above 1, other targets, running the mutants that compile and comparing with rustc.

## What the runner cannot judge
- Wording, column and number of errors; warnings and lints; `.stderr`, `.fixed`.
- Whether an error is in the right line for the right reason: `weak` catches only syntax errors of ours where rustc has an error with a code, and messages that say "unsupported".
- Tests with a flag derust lacks (`-Cpanic`, `-Cdebug-assertions`, `--test`) are `gap`. Editions: all run as 2021; tests of 2015 that are not valid in 2021 stay `gap` or `reject`.
- What a panic prints. Exit codes are checked, `error-pattern` is not. Programs that use the network or files, or start others, are compiled and not run.
- The detector of features is made of patterns. `--next` prints where it sees something missing in tests that pass; `reject` holds the opposite case.
- wasm and macOS: `--target` only compiles. The baseline is for Linux.
