# What comes next, and what the standard library needs

2026-12-22. Labels: **[M]** measured here; **[S]** sourced, link in section 7; **[I]** inference. Times are from *plain* builds of 46d338f on the M1
while other work kept the load at 40-75, minimum of 10-40 runs; PGO builds are faster, so use them for proportions only. Tools: section 6.

## 0. Conclusions
1. **The standard library is the next feature.** All missing syntax and type features together, without std and crates, raise the share of fns that could compile from
   20.5% to 23%. std alone raises it to 49%, std and the other features to 69%, and the rest is names from other crates and `cfg` [M].
2. **A small program needs little of std:** hello world 801 fns (6,400 lines) of about 24,000, a program with `HashMap`, `Vec`, `String`, sorting and formatting 1,236 (10,000 lines),
   if a panic aborts without a message. With std as shipped it is 2,565 fns, 40% of them only to print backtraces with names [M].
3. **Reading std's source for each compilation is out:** lexing the 1.5 M tokens needed on macOS takes 17 ms on one thread, half of what `r100` takes in all [M]. With items and signatures about
   37 ms, with all bodies about 85 ms [I]. It has to be a blob that is mapped, with bodies compiled only when used.
4. **Compile the real `core` in the end; do not write an own std beyond a stepping stone.** 100 names of std cover 69% of the fns that use std, 400 cover 91%, but a crate uses 168 different ones (median) [M].
5. Order: crates, files and laziness; lang items and small syntax with a small own `core`; inlining of tiny fns; `dyn` and allocation; formatting; the real std.

## 1. What blocks real code
Corpus and rules of SPEC 13.1, by syntax: 36 crates, 2,701 files, 51,609 fns, 789 k code lines [M]. A fn is *free* if its own text, with the header of its impl, needs nothing derust
lacks. What it calls does not count. What derust lacks was found with 111 one-feature programs, not taken from the documentation.

Free today: 20.5% of fns, 8.6% of the lines in fns, 2.3% of files, no crate. **This is an upper bound**: of 60 free fns read by hand about 9 were not free (overloaded operators, `Index`, a
`push` that is `Vec`'s in a crate that has its own `push`), so nearer 17%. A crate needs 30 of the 47 features on average, the least demanding one (ropey) 19.

| Feature | per kLOC | % of fns | % of files | % of crates | only blocker, % of fns |
|---|---|---|---|---|---|
| std: Option, Result, cmp, mem, slice, str, .. | 172 | 59.6 | 85 | 100 | 16.4 |
| names from other crates | 64 | 24.6 | 61 | 100 | 4.0 |
| std: Vec, String, Box, Rc | 26 | 15.1 | 55 | 100 | 1.6 |
| `?` | 28.6 | 13.4 | 42 | 97 | 0 |
| std: iterators | 15.8 | 10.6 | 43 | 100 | 0.5 |
| `cfg` | 13.0 | 9.2 | 41 | 100 | 1.5 |
| std: formatting, `Error`, logging | 26.5 | 6.9 | 57 | 100 | 1.9 |
| std: io, fs, net, time, path / sync, threads | 7.4 / 8.8 | 5.0 / 4.7 | 21 / 18 | 81 / 72 | 0.6 / 0.5 |
| `for` over values | 4.3 | 4.6 | 29 | 100 | 0 |
| `dyn` | 3.5 | 3.9 | 18 | 86 | 0.2 |
| async | 7.4 | 2.8 | 13 | 36 | 0.2 |
| Send, Sync, .. as names | 2.8 | 2.5 | 15 | 86 | 0.1 |
| items and `use` in fns | 2.3 | 2.5 | 23 | 100 | 0.2 |
| `impl Trait`: argument / elsewhere | 1.3 / 0.5 | 1.7 / 0.7 | 11 / 6 | 86 / 89 | 0.2 / 0 |
| impls of operator traits, Deref, Index, PartialEq | 1.1 | 1.6 | 8 | 89 | 0 |
| `let .. else` / ranges as values | 1.2 / 1.2 | 1.4 / 1.3 | 11 / 13 | 75 / 94 | 0 / 0 |
| floats / i128 | 2.0 / 0.7 | 1.3 / 0.8 | 7 / 5 | 69 / 67 | 0.3 / 0 |
| `?Sized` / `const fn` | 0.8 / 0.8 | 1.2 / 1.2 | 5 / 5 | 67 / 75 | 0.1 / 0.6 |
| std: hash, B-tree collections | 1.6 | 1.0 | 10 | 89 | 0.1 |
| other built-in attributes | 1.0 | 1.0 | 12 | 100 | 0.1 |
| derives and attributes from crates (proc macros) | 3.0 | 0.5 | 9 | 47 | 0 |
| derive of Debug, PartialEq, Hash, Default, .. | 13.1 | - | 47 | 97 | - |
| `mod x;` | 3.1 | - | 15 | 100 | - |
| each under 0.5% of fns: const generics (64% of crates), patterns (slice, string, half-open; 86%), hand-written Clone (75%), generic aliases (75%), Cell (64%), raw strings (47%), include! and the like (47%), let chains (31%), extern statics (11%), GATs (6%), unions (3%); `asm!` none | | | | | |

**Greedy order** by fns freed, cumulative % of fns [M]: core 37, crates 46, `?` 50, Vec/String/Box 56, cfg 61, formatting 66, iterators 69, io/os 72, `for` 74, sync 76, `dyn` 79, items in fns 81, Send/Sync 83, async 85, `impl Trait`
argument 86, operator impls 88, floats 89, `const fn` 90, ranges 91, `let else` 92, `?Sized` 93, then 0.3-0.8 each. No feature frees a crate before nearly all are there: features matter in bundles.
Two application crates (samply, wasm-tools; 26 k lines) give the same picture: more io (19% of fns) and collections (7%), hardly any async.

| Bundles alone or in order | % of fns free |
|---|---|
| language features only | 23.0 |
| crates, files, `cfg` only | 26.6 |
| std only | 48.6 |
| std + language / std + crates | 69.3 / 65.8 |

**Not visible by syntax:** what macros of the crate expand to, overloaded operators, `Deref` in method calls, editions. In the corpus `union`, specialisation and trait upcasting are absent or not detectable.
**Small gaps found on the way** in derust: `T<T>=` and `V<_>=` without a space (`>=` is not split), generic type aliases (SPEC 11.1 has them), `(.., x)`, attributes on match arms and parameters, `a == b` on `&str` and `()`.

## 2. What std is made of
`rust-src` of 1.100.1 is installed. "Read on macOS" are the files rustc really opens (dep-info) [M]. My token count agrees with derust's own lexer to 4 tokens.

| Read on macOS | lines | code lines | tokens | fns |
|---|---|---|---|---|
| core without SIMD | 182 k | 78 k | 0.66 M | 5,847 |
| core::arch, portable SIMD | 181 k | 179 k | 1.45 M | 11,400 |
| alloc / std | 61 k / 88 k | 28 k / 39 k | 0.24 M / 0.31 M | 2,693 / 3,608 |
| hashbrown, compiler_builtins, libc, memchr | 68 k | 42 k | 0.32 M | 3,008 |
| for backtraces only: gimli, object, .. | 90 k | 64 k | 0.47 M | 4,154 |

After macro expansion core without SIMD, alloc, std and hashbrown have 2.2 M tokens (a quarter are attributes, 1.1 M in fns), 24,300 fns and 14,000 impls [M].

**Beyond stable Rust** (occurrences by pattern, whole source trees except SIMD) [M]:

| | core | alloc | std | mostly in | How hard for derust [I] |
|---|---|---|---|---|---|
| lang items (196 different) | 193 | 3 | 5 | ops, marker, panicking | table by name; about 60 matter at first (`Option`, operators, iterator, `Fn`, panics) |
| intrinsics (305 declared) | 452 uses | 18 | 47 | num, sync, mem | the bodies used by the test programs below name 55; many others have a fallback body in Rust |
| `const impl`/`const trait`, `[const]` bounds | 1,142 | 35 | 14 | ops, num, cmp, iter | read and ignore: rustc has checked it. Ten times as many as in 1.92 (56 const impls) |
| `const fn` | 2,095 | 100 | 190 | num, ptr, slice | needs a real interpreter over IR, on demand |
| specialisation (`default fn`) | 94 | 40 | 3 | iter, slice, vec | the most specific impl when an instance is made; selection there is already on concrete types |
| unsized coercion, pointer metadata | 95 | 47 | 2 | cell, rc, boxed | with `dyn` |
| `dyn` | 114 | 54 | 72 | fmt, boxed, panicking | vtables; formatting needs it |
| `macro` items / `${..}` | 76 / 52 | 1 | 20 | macros, tuple | small, next to `macro_rules!` |
| auto, negative, marker traits | 47 | 14 | 27 | marker, sync | few rules; `Send` can be believed at first |
| const generics | 798 | 81 | (platform code) | array, slice, iter | real type work, needed by users too |
| extern "rust-call", `#[may_dangle]`, try blocks | 28, 1, 50 | 6, 14, 10 | 0, 1, 6 | ops, collections, iter | small |
| niches (pattern types, valid ranges) | 11 | 0 | 0 | num, ptr | layout of enums; `Option<&T>` is needed for C and for `size_of` |
| `union` / `asm!` / f16, f128 | 4 / 2 / 779 | 1 / 1 / 0 | 18 / 28 / 193 | mem / num / num | `MaybeUninit` is a union and used everywhere; asm and f16 can wait |
| `#[stable]` and the like | 7,807 | 2,148 | 4,423 | | dropped when the blob is made |

core turns on 60 language features, alloc 25, std 45.

## 3. How much of std does a program use?
std built from the installed source without optimisation, so that nothing is inlined, programs linked with dead code removed, fns taken from the debug info (`bodies.py`) [M].
*Instances* are fns in the binary; *fns* are different ones in the source.

| | fn `main() {}` | hello world | iterator + Vec + String + `println!` | HashMap, Vec, String, sort, `{:>8}`, `{:?}` |
|---|---|---|---|---|
| panic aborts silently: instances | 1,300 | 1,525 | 1,651 | 2,372 |
| fns / lines / tokens | 708 / 5.7 k / 43 k | 801 / 6.4 k / 49 k | 847 / 6.7 k / 51 k | 1,236 / 10.0 k / 77 k |
| panic message, no backtrace symbols: instances | 3,233 | 3,312 | 3,410 | 3,951 |
| fns / tokens | 1,510 / 98 k | 1,539 / 100 k | 1,568 / 102 k | 1,847 / 121 k |
| std as shipped: instances | 8,317 | 8,395 | 8,473 | 8,953 |
| fns / tokens | 2,537 / 179 k | 2,565 / 181 k | 2,574 / 181 k | 2,750 / 191 k |

- So 3-5% of the fns (of 24,300). An empty `main` already needs 700: std's start-up code, threads, stdout's lock. An own entry point avoids most of it.
- The instances come to 1.9 per fn. Nearly all of those of hello world depend on nothing in the program, so their code can be made in advance [I].
- Of the 1,236 fns of the last program 101 call intrinsics, 203 macros, 95 have closures, 51 `?`, 36 `MaybeUninit`, 30 atomics, 31 `const {}` blocks, 15 `dyn`, 1 i128, none floats or asm.
- At 43 ns per token in fns and 1.9 us per extra instance (both plain; EXPERIMENTS 14) the silent versions of hello world and the last program cost about 3.5 and 5.5 ms on one thread [I]. A one-line program takes 0.43 ms today [M].

## 4. Three routes
| | (a) real std from source each time | (b) real std as a mapped blob | (c) own small std |
|---|---|---|---|
| Fixed cost, one thread | lexing 17.2 ms [M] (5.4 on 8 threads); + items and signatures ~20 ms [I]; + all bodies ~48 ms [I]. Backtrace crates and SIMD double the lexing [M] | 8 MB mapped and every page touched 0.29 ms, every tenth 0.12-0.15 ms [M] | 5-10 k lines: 1-2 ms from source, ~0.1 ms as a blob [I] |
| Cost per program | bodies used (section 3) | the same, less what is prebuilt | less: no start-up code, simpler formatting |
| Against 5% of `r100` (33 ms) | breaks it 20-50 times over; on 1 M lines still 9-20% | fits | fits |
| Language needed | all of section 2, at once | the same; checks can be left out, since rustc did them | about step 2 below |
| Real programs | yes | yes | few: see the names below; no crate that names `std::alloc`, `Pin`, `Formatter` helpers.. |
| Effort [I] | largest | (a) + a fixed-layout image of tokens, names and tables | a few thousand lines of Rust, thrown away later |

**Coverage of an own std** [M]: the corpus uses 1,409 different names of std. Fns that use std and get by with the N most frequent:

| N | 25 | 50 | 100 | 200 | 400 | 800 |
|---|---|---|---|---|---|---|
| % of fns | 45 | 57 | 69 | 81 | 91 | 98 |

No crate gets by with 800 of them. A crate uses 94 to 483, median 168. So (c) is good for tests, benchmarks and programs of our own, never for other people's crates.

**Is the real one feasible?** mrustc, mostly one author, compiles std 1.90 and all of rustc with it; its patch for 1.90 is 43 lines and touches only the compiler, not the library [S]. It has no borrow checker either [S] and
its repository dates from 2014 [S]. gccrs does not compile core yet; its report for August 2026 names type checking and then code generation as remaining, "weeks or months" [S]. So: possible without help from rustc, and the largest single
piece of work in this list. An older std is easier (1.92 has a tenth of the const impls, 24 lang items fewer) but crates that ask for newer std would fail; `rust-src` of 1.92 is installed too.

**What (b) means here** [I]. The blob is a second kind of source: tokens, names, items, signatures, impl index, kept IR and perhaps code of common instances. Rules from zig-incremental.md section 6 apply: no
absolute positions, no ids that depend on scheduling. In the present code that means: std's names get fixed low numbers and the name table starts as a copy of a mapped one;
tables (`VArr`) begin with std's entries, mapped copy-on-write; no heap pointers in shared tables (`objs` and kept IR have some now); token positions need a range per crate in the 2^28 space.
The blob depends on toolchain, target and `cfg`, is made once by derust itself, and is the same thing any dependency becomes. A stored blob of *tokens only* would still pay the ~20 ms for items.

## 5. Recommendation
Shares are upper bounds, cumulative, for bundles in this order [M]; risks and sizes are [I]. For size, traits, closures, Drop and macros are the known quantities (macros: 1,800 lines).

| Step | % fns / files / crates free | Why now | Risk for the design | Risk for speed |
|---|---|---|---|---|
| **1. Crates, files, `cfg`, lazy bodies.** `mod x;`, several crates in one process, `cfg` and the common attributes, dependency bodies compiled on first use, a mapped blob of a dependency | 27 / 8 / 0 | Everything else lives in crates. Dearest to add later: ids, positions, `crate` root, orphan rule, macro scope across crates | **High.** Tokens, names and tables stop belonging to one file; items of the user's crate stay checked, those of dependencies lazy; the item pass is serial today and becomes the bottleneck | Positions in ranges and a crate per module may cost ~1% everywhere. Opening files ~18 us each (frontend.md T8). Gate: r100, r1m within 1% |
| **2. Lang items, operator traits, small syntax, own `core`.** `?`, `for`, ranges, all std derives, patterns, `let else`, items in fns, `const fn`, `?Sized`, `use` of `core` paths; Option, Result, iterators, cmp, mem written by us and compiled as the first dependency | 67 / 16 / 0 | Largest gain of any step, and the test of step 1. Real benchmarks become possible: `real` can use `Option` and `?` | Medium. `a + b` on unknown types becomes an obligation, `*x` and `x.f()` go through `Deref`, `==` calls a trait: the type checker's hot paths get a third case. Constants need the interpreter for calls and loops | The main danger to programs that use nothing of it. Primitive operands must be decided first, as in `Fx::plainly`. ~1-2% expected |
| **3. Inline tiny fns when making instances** | - | Before std's style of code is everywhere, and before `r100` changes meaning | Medium-high. Code is emitted in one pass per fn; a callee must have kept IR first (order of compilation), and output must not depend on threads | Compile time could go either way. See the numbers below. Stop if it costs more than 3% on `real` with iterators |
| **4. `dyn`, unsized types, allocation.** Vtables, fat pointers of three kinds, coercions through Box and Rc; own Vec, String, Box, Rc, Cell; niches | 77 / 24 / 0 | Needed by formatting and by 86% of crates | Medium. Vtables keep instances alive, so the worklist needs "address taken"; `Box` is special in rustc (move out of `*b`), drop glue for unsized values | Small if off the hot path; more instances per program |
| **5. Formatting, floats, i128, const generics, `impl Trait`** | 88 / 52 / 0 | First real programs print. Floats and i128 are needed to *check* core, not only to use it | Floats: second register class, known since SPEC 12. Const generics: values as type arguments, equality of constant expressions. `impl Trait` in return position: the caller needs the callee's body, which breaks "bodies in any order" | `format_args!` makes much code per call; measure bytes per call |
| **6. The real core, alloc, std as a blob** in place of ours, on first use of a toolchain | 97 / 78 / 28 | Real crates. Our own std was the test bed for blob, lang items and laziness | High. Specialisation, 300 intrinsics, const traits to skip, thread locals; type inference must agree with rustc on 14,000 impls | More impls per trait makes selection slower: watch `From`, `PartialEq`. Prebuild instances that depend on std only |

**After that:** proc macros (53% of crates free with them, against 28%): they are programs to be run at compile time, so derust must compile `syn` fast or load a library made by rustc; then async, the last large feature (36% of crates).

**Why inlining is step 3** [M]. `(0..n).filter(..).map(..).fold(..)` against the loop, 10^8 rounds, iterator traits written in derust's subset:

| instructions per round (user seconds) | derust | rustc -O0 | rustc -O1 | rustc -O |
|---|---|---|---|---|
| chain | 60 (0.38) | 65 (0.52) | 10.5 (0.08) | 10.5 (0.08) |
| loop | 8.1 (0.07) | 58 (0.41), as its `for` calls std | 9.6 (0.06) | 4.0 (0.03) |

So derust is as good as a debug build on chains, but once `for` is an iterator, loops would lose the 7x they have now. A `for` over an integer range must keep its present code whatever std says.

**The alternative order** (own `core` in one file first, crates second) gives results sooner: 49% of fns after its first step. I rate it lower because std's names, macros and lazy bodies would be built twice.

## 6. Tools and how to repeat
- `experiments/measure/src/bin/next.rs`: features per fn, file and crate; `PLAN`, `LIST`, `PER`. Newest cached version of each crate of the corpus, no pre-releases; oxc_transformer 0.158.0 and sysinfo 0.39.6 were unpacked from the local `.crate` files.
- `experiments/measure/stdneeds.py`: section 2. `OUT=DIR` writes a form derust's lexer accepts; the lexing times come from a copy of `core` that stops after lexing.
- `experiments/measure/bodies.py`: section 3. std was built in a scratch directory with `RUSTC_BOOTSTRAP=1 cargo build --offline -Zbuild-std=std,panic_abort`, `library/vendor` as the source of crates, `cache.auto-clean-frequency = never`;
  second and third variant with `-Zbuild-std-features=`, the third with `-Cpanic=immediate-abort`. Nothing was installed.

**Not determined:** the real cost of collecting std's items (derust cannot read them; ~20 ms is r1m's cost per fn times 24,300, without expanding macros or the denser impls); what type inference over std's impls costs; how much time an inliner saves or costs in derust;
effort in days. How much code each fn of std makes was not measured. Names behind a crate's own re-exports of std count too low. All times need a quiet machine and PGO.

## 7. Sources
mrustc README, https://github.com/thepowersgang/mrustc, and `rustc-1.90.0-src.patch` there; repository date from GitHub's API · gccrs report for August 2026, https://gcc.gnu.org/pipermail/gcc/2026-September/248892.html ·
rust-src 1.100.1 and 1.92.0 as installed by rustup.
