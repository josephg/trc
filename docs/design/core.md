# Our core, and the language around it

Operators on library types, `for` over iterators, `?`, ranges as values, derives, methods on builtin types, prelude. Step 3 of the order of work, and what step 4 (inlining) must be.
Numbers: EXPERIMENTS 34. [M] measured, [I] estimated. Prototypes: branch `core-design`; what of it can be merged is at the end.

## The problem
Rust's operators, loops and `?` are calls of library fns. Our library must be written so that the real source of core can take its place later without a change in the compiler. But most operators in real code
work on integers, and programs that use nothing of this should not pay.

## Decisions
| | Decision | Evidence |
|---|---|---|
| Lang items | `#[lang = ".."]` on the items of core, with rustc's names; the compiler knows no path and no name of a library | [M] 45 names suffice for all of the above |
| Builtin operators | one comparison of the left type decides; if it is builtin, today's code runs. Traits are asked only where there was an error before | [M] 74.9% of comparisons, 97.3% of arithmetic, 99% of `-` and `!` are builtin; same bytes as before for 385-387 programs on each of 3 targets |
| Range loops, `a[i..j]` | stay syntactic fast paths; a range is a struct only where it is a value | [M] 9.6 instructions per round against 25.6 for a slice iterator; 17% of `for` loops |
| Derives | straight to IR, on demand | [M] 2-17 times cheaper than text if not called, 1.3-2 times if called |
| Bodies of core and of derives | read when something refers to them, as those of an image will be | [M] the median crate uses 168 names of std |
| Inference | one pass stays. Two changes were needed | [M] 81 of 89 patterns; the other 8 lack a feature, none lacks inference |
| Inlining | on IR, per instance, of kept bodies: fns of core, derived fns, closures, `#[inline]`. **Not** all small fns | [M] below; all small fns costs 4 times the compile time |
| Where core lives | text inside the compiler until images are merged, then an image | [M] text costs 1.0-1.1 ms per program that uses it |

## 1. Lang items and lowering
`collect.rs` turns the attribute into an index, `G::lang` holds fn, trait or type per index. Lowering is in `core/src/ops.rs`:

| Construct | Lowering |
|---|---|
| `a + b`, `-a`, `!a`, `a += b` | builtin if the left type is (and the right one); else `call_tr(lang, Self, Rhs)`, an ordinary call of a trait fn: same selection, same monomorphisation |
| `a == b`, `a < b` | builtin; enums without fields that derive the trait: tags compared; else `eq`, `ne`, `lt`, .. on references |
| `*a`, `a.f`, `a.m()` | builtin pointers; else `Deref::deref`, once per step of autoderef |
| `a[i]` | arrays and slices with `usize` or a syntactic range; else `Index::index` |
| the same, to be changed | the call has been emitted for `&`; when the place turns out to be needed mutably, it is patched to `deref_mut`/`index_mut` (`Fx::mutably`). One pass has no other way: `v[i].x.push(1)` shows it at the end |
| `for p in e` | integer range as today; else `into_iter`, loop over `next`, test of the tag, pattern on the payload in place |
| `e?` | `match` on the tag of `Option`/`Result`; payload used in place; the error by `From::from`, nothing at all if the types are equal |
| `a..b` as a value | lang struct |

How often, per 1000 fns, from MIR of 23 crates, 32,633 fns [M]:

| | | taken by the fast path |
|---|---|---|
| `?` | 398 | 97.1% on `Result`; error types equal in 97.6% |
| comparisons | 352 | 74.9%; `str`, `String` 11.5% |
| arithmetic | 246 | 97.3% |
| `*` through a trait | 121 | - |
| indexing | 115 | 38.7%; `Vec[usize]` 20.4%, slice by a range 16.0% |
| `for` | 45 | integer `Range` 15.6%, inclusive 1.7% |
| `-`, `!` | 24 | 99% |

**`?` differs from rustc**: it goes through `Try::branch` and `FromResidual`, the two most frequent calls in MIR (37% of all calls of core and alloc). Lowering them directly gives the same behaviour for `Option` and `Result`,
2.9% of uses are other types (`ControlFlow`, `Poll`, own ones: unstable to implement). These need the traits as the slow path once the real core is there. The same for `for`.

**Rejected.** *Every operator through selection, then intrinsics inside core's impls* (as the trait system has it): 0.75 to 0.99 of all operators would be a call that must be inlined again. rustc does select the trait, but
fixes the types of builtin operands at once (`enforce_builtin_binop_types`) and turns the call back into the operation afterwards (`fix_scalar_builtin_expr`).
*Finding items by path*: moves with the source of core. *`Vec[usize]` as a further fast path*: the inliner does it.

## 2. Inlining
Instructions per element [M], arm64:

| | derust | + inliner | rustc -O | rustc -O0 |
|---|---|---|---|---|
| `while` | 11.6 | 11.5 | 6.8 | 29.8 |
| `for` over a range | 9.6 | 9.5 | 6.8 | 84.8 |
| slice iterator | 25.6 | 9.5 | 6.8 | 41.9 |
| `enumerate` | 58.7 | 13.5 | 7.8 | 80.9 |
| `zip` | 80.6 | 16.5 | 7.8 | 67.1 |
| `map`, `filter`, `fold` | 91.7 | 14.0 | 7.8 | 115 |
| `?` in a small fn | 75.6 | 24.5 | 10.8 | 159.9 |
| getters | 32.6 | 13.5 | 6.8 | 55.8 |
| derived comparison | 94.5 | 35.3 | 18.8 | 122.8 |

So with it an iterator loop costs what the `while` loop costs. Already without it the code is faster than rustc's debug build in 8 of 9; only `zip` is slower.

**What is needed.** Splicing alone gives little: the iterator and the `Option` stay in memory. What makes the difference is *scalar replacement* of aggregates whose address does not escape, and *jump threading* (`next` makes `Some`, the loop tests for it).
The prototype (`core/src/inline.rs`): transcribe the instance with callees spliced in, split aggregates, forward values, remove dead code, thread jumps, recompute what codegen wants (uses, hints, live ranges, loops).

**When, and of what.** At instantiation: types are final there, callees resolved. Callees are kept bodies as generic ones are today. What is taken in decides the cost [M], instructions of the compiler at `-j 1`, r100:

| | r100 | k100 | m1 |
|---|---|---|---|
| no inliner, with core | 341M | 285M | 2.57G |
| core, derived fns, closures (up to 100 instructions) | 390M (+14%) | 286M (0) | 2.57G (0) |
| and all others up to 8 instructions | 652M | - | - |
| and all others up to 40 | 1469M | 734M | 14.8G |

The last row makes the benchmark programs only 2-4% faster (text of r100: -38%). So: **inline what is written to be inlined**. Without core, derives or closures nothing is
kept and nothing is paid. What the +14% in r100 are was not looked at; the prototype runs up to twelve passes at 13-34 ns per instruction each. Forwarding and folding while transcribing needs about three passes: 3 times cheaper [I].

**Limits.** Not taken in: fns with values to drop, `extern "C"`, recursion. The first matters: with `Vec` and `Box` most callers have drops. Must be solved for step 4 to be of use to real code.

**wasm** cannot jump into a loop, and threading makes such jumps (over the first test of a loop). They are refused there. The generator also had to learn loops that overlap, and constants in calls need a type. All tests pass on wasm with the inliner.

**Rejected.** *Inlining on tokens* (parse the callee again in the caller's scope): no types of the callee, wrong hygiene, costs a check per call. *In codegen*, when registers are assigned: too late for aggregates. *Only builtin knowledge of iterators*: not what the real core has.

## 3. Derives
A `derive` becomes an impl and one fn entry with no text; the body is made as IR when first called. Instructions of the compiler per impl of 4 fields [M]:

| | IR, unused | text, unused | IR, used | text, used |
|---|---|---|---|---|
| `PartialEq` | 3,930 | 27,334 | 25,461 | 33,933 |
| `Eq` | 1,840 | 3,578 | - | - |
| `PartialOrd` | 4,100 | 68,102 | 41,464 | 79,118 |
| `Ord` | 3,115 | 53,876 | 31,895 | 63,121 |
| `Hash` | 4,071 | 32,416 | 23,907 | 43,465 |
| `Default` | 4,354 | 21,043 | 18,786 | 26,242 |

At about 18 derives per 1000 lines, as in real code: about 2% of r100 against 20% [I]. 22% of all fns in real crates are derived [M]. Text wins nothing: the generic path for bounds, selection and drops is the same. Bounds are rustc's
(`T: Trait` per parameter; projections of parameters in fields are still missing). Proc macros will be text, of course.

`Debug` waits for formatting. It is the most frequent (5.2 per 1000 lines) and is made the same way: calls of `debug_struct_field2_finish` and the like, as rustc does.

## 4. Our core
`core/src/lib/core.rs`, 362 lines, 38 KB, 1,140 fns after macros. By calls in real crates (23 crates, 45,174 calls of 1,365 names of core and alloc outside of impls that are mostly derived) [M]:

| Share | What |
|---|---|
| 37% | `?`: `branch`, `from_residual` |
| 18% | `deref`, `eq`, `index`, `next`, `into_iter`, `clone` |
| to 70% | `fmt` arguments, `Vec::{push, new, len}`, `deref_mut`, `index_mut`, `from`, `into`, `Option::{map, unwrap}`, `Result::unwrap`, `len` of slices, `Iterator::map` |
| to 80% | calls of closures, `default`, `is_some`, `Result::{map, map_err}`, `Box::new`, `chain`, `try_from`, `ne`, `unwrap_or`, `as_ref`, `size_of`, `size_hint`, `is_none`, `ptr::add`, `collect`, `enumerate`, `str::len` |
| to 87% | 45 more: `to_string`, `ExactSizeIterator::len`, `vec!`, `map_or`, `pop`, `expect`, `as_bytes`, `ok_or`, `rev`, `extend`, `replace`, `ok`, `min`, `copied`, `all`, `checked_add`, `zip`, `and_then`, .. |

**Has now**: operators, comparison, `Clone`/`Default`/`Hash`/`From`/`Into`, `Option` and `Result`, `Iterator` with 29 methods and `collect` into `Option`/`Result`, ranges, slice iterators, integer methods, `bool::then`. **Next**, in this order: rest of the
slice, integer and `mem`/`ptr` methods; then alloc (`Box`, `Vec`, `String`, `Rc`), which is step 5 and needs unsized types; then `fmt`.

**Subset**: what derust compiles, no features of its own, so that rustc can check it. Written after the real source (same signatures and bounds, simpler bodies).

**Intrinsics.** Core calls `core::intrinsics` by rustc's names; the compiler wires none of the methods. Needed first: `size_of align_of needs_drop`, `add_with_overflow` and `sub_`, `mul_`; `wrapping_*`, `saturating_*`, `unchecked_*`, `exact_div`, `ctpop ctlz cttz bswap
bitreverse rotate_left rotate_right three_way_compare`, `copy copy_nonoverlapping write_bytes read_via_copy write_via_move compare_bytes`, `offset arith_offset ptr_offset_from ptr_offset_from_unsigned`, `transmute discriminant_value`,
`unreachable assume likely unlikely cold_path type_id`.

**Where it lives.** Text costs 10M instructions and 1.0-1.1 ms per program (18.3M to 28.3M for an empty one): lexing, collecting, signatures. Bearable for the steps below, and only loaded if a name of its prelude or a lang construct occurs. An image costs 0.2-0.45 ms with *all* of std
(design/crates.md), so the change to images comes before alloc grows the text, i.e. after step 6 below. With the newer main, core is a crate loaded by `load.rs`, not text behind the file.

**`wasmrt.rs`** is not part of it. It is what libc is elsewhere (`malloc`, `memcpy`, `write`): C names, one target. Later it is a crate of its own beside core, like `compiler_builtins`, through the same mechanism: bodies on demand, in the image of the wasm target. Core must not refer to
it, since on the other targets the same names come from the system.

## 5. Selection and inference
**The memoised selection holds.** Chains of adapters are ordinary types with closures as arguments; projections (`<Map<I, F> as Iterator>::Item`) are memoised like impls. The chains in `pat.py` and `tests/core/02_iter.rs` need nothing new.

What real code uses, per 1000 lines (241,703 lines of 23 crates) [M], and whether one pass does it:

| Pattern | | |
|---|---|---|
| `?` | 32.5 | yes, after change 1 |
| closures without types of parameters | 8.9 | yes (from bounds, checked after the other arguments) |
| `.map(\|x\| ..)`, `.and_then`, `.map_err`, .. | 5.5 | yes |
| literals whose type comes later | 2.6 | yes: fallback to `i32` at the end, trait bounds with one candidate decide before |
| `as_ref()`, `borrow()` | 2.4 | yes |
| `.into()` | 1.74 | yes; `.into().m()` (0.03) is an error in rustc as well |
| `Vec::new()`, `None`, `let x;` | 1.03 | yes: inference variables |
| `T::from`, `Default::default()` | 1.40 | yes |
| `collect()` | 0.70 | yes: turbofish 54%, `let` with a type 17%, rest from return type or argument |
| `Ok(..?)`, `?.m()` | 1.15 | yes |
| `sum`, `product`, `parse`, `fold` | 0.29 | yes |

**Methods on types that are not known yet** are an error in rustc too (E0282), so calls need not be deferred. This was the feared case; it does not exist. What must wait are *obligations*, and they do since `traits`.

Changes that were needed:
1. *Conversion of errors in `?` waits.* In a closure the error type of the result may be open. Taking it as equal rejected valid programs. Now `From<E1>` for `E2` is a pending obligation; what is emitted is a generic call, resolved when types are final.
2. *The value of `?` falls back like that of a diverging expression*: `x()?;` with an open type is `()`, or `!` from 1.100 on.

The 8 patterns that fail need features: `impl Trait` as argument (3) and result (1), arrays by value (const generics), `const fn`, items in fns, generic type aliases.

**The largest hole is not inference but `?Sized`.** The IR of generic bodies takes `&T` for a thin pointer. The real core has 529 lines with `?Sized`; `str == str`, `Borrow<str>`, `AsRef<[T]>`, `Box<dyn ..>`, `Hash for str` need it. Proposal: a reference to a parameter that is `?Sized` is treated
like a value of parameter type, i.e. kept in memory with a size known at instantiation, and a place may be based on such a pointer *in memory*. Only bodies with `?Sized` parameters pay. **Not prototyped.** It is the first thing to try in step 5.

## 6. Order
Each step ends with `check.sh` on three targets, `core.sh`, new reject tests, fuzzing, and leaf timing. Front end as it is now, all steps together, without use of core: r100 +1.6%, k100 +1.0%, r1m +1.9%, m1 +1.9% (PGO, leaf, `-j 1`) [M].

| | Step | Check | Cost for programs without it |
|---|---|---|---|
| 1 | Lang items, core as a crate through the loader, prelude, lazy bodies, inherent impls on builtin types | `tests/core`, same bytes for all tests | [I] half of the above: names are looked up in one more place |
| 2 | Operators, autoderef, `Index`, ranges as values | `pat.py`, reject tests of E0369, E0277, E0600, E0608 | one comparison per operator |
| 3 | `for`, `?`, **with drops** (iterator, payload, early exit) | `dropfuzz` with both constructs | 0 |
| 4 | Derives as IR; `#[default]`; bounds with projections | derived against text of rustc's expansion, `minigen` | 0 |
| 5 | Items and `use` in fns, `const fn` (`ceval` over kept bodies, limit on steps), generic aliases, `impl Trait` in arguments (a hidden parameter), then in results | `pat.py` 89 of 89, upstream `tests/ui` | [I] below 0.5%; fns with items inside need a look ahead in `collect` |
| 6 | Inliner rewritten: three passes, `#[inline]`, callers and callees with drops, wasm from the start | all tests with and without it give the same output, `runs.py` | 0 if nothing is to be inlined |
| 7 | Core as an image | `split.sh` | wins about 1 ms where core is used |
| 8 | `?Sized`, then `Box`, `Vec`, `String` | | bodies with `?Sized` only |

Steps 3 and 5 are independent of each other. 6 may come earlier if benchmarks with core are wanted.

**A benchmark: `r100i`, `r1mi`.** `minigen --profile real --core`, all rates per 1000 lines as counted, everything else as in r100:
`?` 28.6 instead of `match` and `return` (2.4% of them with a real `From`); 13.9 calls on iterators, of them `map` 4, `enumerate`/`zip`/`rev`/.. 3, `collect` 0.7, `sum`/`fold` 0.3; closures 9.2; of `for` loops 17% over integer ranges, the rest over slices, adapters and parameters;
derives 14 (`Clone` 4.2, `PartialEq` 2.2, `Eq` 1.9, `Copy` 1.8, `Hash` 1.1, `PartialOrd` 0.9, `Ord` 0.9, `Default` 0.8, without `Debug` until `fmt`); operator impls 1.0; comparisons 25% not builtin;
indexing through `Index` 61%. Until `Vec` exists, a local `Buf<T>` with `Deref` and `Index` stands for it. `Option` and `Result` of core instead of local copies. r100 stays, to see what programs without core pay.

## Risks
- `?Sized` (above): changes the generic IR; everything after step 7 depends on it.
- Drops in inlined fns. Without them the inliner does nothing for code with `Vec`.
- With core on, m1 costs +3.8% instructions, more than loading core explains (10M of 95M is loading). Not explained. To be found in step 1.
- Real core needs much more than this (lines that use it, of 76,834): const traits 632, const generics 246, specialization 95, `const fn` 2,078, `f16`/`f128` 688, 262 intrinsics, 215 lang items, 88 feature gates.
- Order of evaluation of `a op= b` for library types: the prototype evaluates `b` first, as for builtin types; rustc evaluates the place first.

## State of the prototypes
| | | |
|---|---|---|
| `Name { .. }` with a variant of that name from a glob (`Fx::path`, test `run/28`) | **mergeable now** | a bug of main: valid code was rejected |
| `ops.rs`, `core.rs`, lang items, derives, prelude; changes in `fx`, `glob`, `collect` | **basis for steps 1-4, not mergeable as it is** | behind `--core`; made before main had several files and privacy; no drops in `for` and `?`; `assert!` and the like are missing with `--core` |
| `inline.rs`, `--inline` (branch `core-design`) | **not mergeable** | right on all tests and 341 fuzzed programs, but slow and without drops. Its passes and the list of traps (EXPERIMENTS 34) are the input for step 6 |
| `wasm.rs`: loops that overlap | mergeable with the inliner | nothing else makes such loops; output for other programs unchanged |
| `experiments/measure/{mirpaths,mircount,corenames,infer,derivecost}.py`, `experiments/infer/pat.py`, on `core-design` `experiments/inline/runs.py` | tools | |
