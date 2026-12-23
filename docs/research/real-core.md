# How far derust is from the real core and alloc

2026-12-23. Compiler: `crates-2` at the commit that adds this file (main 05a014e: images in rows, items in fns, `const fn`, `core::mem`; plus
`cfg_select!`). Library: rust checkout df51ae0817a (1.103.0). Core has 297 files, 77,083 lines of code without comments, 6,663 fns; alloc 98
files, 34,652 lines, 3,338 fns.

**Later the same day** (branch `fixes1`): with the tool's rewrites, which are fewer now, core compiles to the end, code generation included. 198 items are blanked: 153 for `f16` and `f128`, 34 calls of macros whose rules for these two were cut, 3 for SIMD, 2 for constant parameters that are structs
(`Assume`), and one each for `macro mir` (`transparent`), `async_drop_in_place`, `forget_unsized`, `ConstParamTy` of `Assume` and `CoerceUnsized` between pattern types. Built in or read as they stand, so no longer to be rewritten: `Pointee`, `Tuple`, `DiscriminantKind`, `Destruct`, `FnPtr`, `Unsize`; `wrapping_*`,
`unchecked_*`, `offset`, `arith_offset`, `read_via_copy`; `$crate::cfg!`; `?` on every `Try`; `const` closures; variants in `offset_of!`; C literals; `as _`; `Copy` and `Clone` for primitives; methods on raw pointers; impls of `Fn*` with `rust-call`. What programs on it do so far: docs/EXPERIMENTS.md, 37. The rest of this file is as it was measured first.

**Short answer.** The files are read, most macros of core expand, and with rewrites by a script derust gets to checking bodies. With every item in
error blanked one by one, 4,137 of 6,663 fns are left when that run ends (it does not reach code generation). 1,007 of the 2,779 blanked items
have an error of their own; the others only used one of those. Six things decide: const generics, `dyn`, floats and 128-bit integers, `?Sized`
with unsized fields, the traits that derust knows by name, and `impl Trait`.

## How this was measured
`tools/realcore.py target/x/derust --out NEWDIR` copies the library, applies rewrites to what derust cannot read (each is counted: times and
files), then compiles, blanks the item at each error's place and goes on, about 2,600 runs in 60 s. An error that follows from an item blanked
before counts for the reason of that one. So:
- *uses/files* are exact, from the rewrites or a count over the text (regular expressions on text without comments).
- *lost* is items/fns blanked for this reason with all that followed from them. It **depends on order**: what is hit first gets the blame, and what
  is rewritten loses nothing. Good for "is this 10 or 1,000", not for more. Errors were sorted by their text; 95 items/118 fns fit nothing.
- For alloc there are only counts of uses: it needs an image of core, which does not exist.

## Core: what to do, in order

Cheap things that stop whole files first, then what most depends on. "Branch": being worked on there.

| # | Feature | uses/files | lost | Notes |
|---|---|---|---|---|
| 1 | `f32`, `f64`, `i128`, `u128` | 702/30, 427/45 | 693/809 | Branch `numbers`. The lists for macros (`impl_x! { u8 .. u128 }`) name them everywhere, so *most impls of traits for integers hang on it*. `f16`, `f128` (488/23, lost 127) can stay out: blank them by `cfg` or a list |
| 2 | Const generics, with defaults and `as` in the arguments | 256/44 | 640/1,108 | Branch `surface`. `impl Iterator for array::IntoIter<T, N>` alone pulls 113 items down, and `==` on arrays hangs on it. The largest single thing |
| 3 | Raw strings, `r#name`, `c".."`, `k#name` | few | 7/7 | Raw strings and `r#` are done in `numbers`. Whole files stop without them. Missing after that: `c".."`, `k#` (reserved prefix in edition 2021+) |
| 4 | Macros: `macro` items (2.0), macros by path and `use`, built-in macros as items (`#[rustc_builtin_macro]`), `${count()} ${index()} ${ignore()}` | 84/29, 60/10, 51/4 | 133/194 | 2.0 may act like `macro_rules!` with other scoping (hygiene of items matters in few places). Built-in ones: 60, of which 9 are there. Derives are macros too: `use fmt::macros::Debug` **Done, but for `mir!` (`transparent`).** |
| 5 | **The traits known by name become lang items**: `Copy Clone Drop Sized Fn FnMut FnOnce` and `size_of` defined in the text of core | 7 traits | 68/77 | Today derust *is* core here. Needs impls of `Clone`, `Copy` for `!`, `&T`, `*const T`, impls of `Fn*` for `&F`, for own types (`impl FnOnce for X`), `extern "rust-call"`, `clone_from`. `Eq` is lang item `eq` and `PartialEq` `partial_eq` upstream; ours have it the other way |
| 6 | Traits that hold by themselves: `auto trait` (Send Sync Unpin Freeze UnwindSafe ..), negative impls, and those the compiler answers: `Pointee Tuple DiscriminantKind Destruct FnPtr Unsize` | 9/2, 29/15, 17/4; impls by hand 112/28 | not measured (rewritten) | An auto trait is a query over fields, cheap with a cache as for `Copy`. `Pointee::Metadata` and `Discriminant` are associated types the compiler computes |
| 7 | **`?Sized` everywhere**: associated types (`Deref::Target`), type arguments that are `str`, `[T]`, `dyn`; fields of unsized types last in a struct (`CStr`, `ByteStr`, `Wtf8`); `*const [T]`, `*const str` with casts and metadata | 316/59, 197/26 | 174/348 | Generic pointers become thin or fat per instance; niche and layout work. Planned in core-2 |
| 8 | **`dyn Trait`**: objects, vtables, `dyn A + 'a`, `dyn A + Send`, inherent impls on `dyn A`, upcasting | 97/11 | 821/1,414 (*) | Few uses, but `fmt::Formatter` holds a `&mut dyn Write`, and all of `Debug` and `Display` hangs on that. (*) From an earlier run in which `dyn X` was not rewritten to a struct. Needed for `println!` anyway |
| 9 | Inherent impls on more built-in types: `*const [T]`, `*mut T` for unsized T, `!`, tuples; several `impl` blocks per type in several modules | - | 17/171 (**) | `const_ptr.rs`, `mut_ptr.rs`: every method on raw pointers, 3,900 lines. (**) Before main had impls on `*const T`; it has them now for sized T |
| 10 | `impl Trait` as argument type and as result | 185/47 | 142/210 | As argument: a type parameter without name, small. As result: a type known only after the body; also in traits (`async fn`, 2/1, can wait) |
| 11 | Const traits: `const trait`, `const impl`, `[const] Trait`, calls of trait methods in constants | 629/80, 568/54 | 0 (rewritten) | To *read over* the keywords is little work and enough for running code. The evaluator then needs to select impls. It must know which core consts call trait methods (`TypeId`, `Layout`, `NonZero`) **Done as proposed: fns of a `const trait` and a `const impl` are `const fn`s, the evaluator rejects those of other impls. That a bound lacks `[const]` is not noticed; closures do not run in constants.** |
| 12 | Specialization: `default fn`, `default type`, impls that overlap | 94/24 | 40/55 | Selection takes the more special impl; at instantiation, not in checking. Also `#[marker]` traits. Many of these impls only make things faster; those could be cut by `cfg` instead, but `alloc` relies on it too (43/22) |
| 13 | Intrinsics | 277/5 | 0 (rewritten) | See below: about 95 of 277 matter |
| 14 | `union`; `MaybeUninit`, `ManuallyDrop` as in core | 4/4 | 0 (rewritten) | Few, but `MaybeUninit` is under arrays, iterators, sort, `Vec` |
| 15 | `#[default]` in `derive(Default)` of enums; derives `ConstParamTy`, `From`, `CoercePointee`; `derive_const` | 27/15 | 57/83 | Small |
| 16 | GATs with lifetimes only (`type X<'a>`), bounds in paths (`Pattern<Searcher: Clone>`), `for<'a>` in more places, `use<>` | 73/6, 16/3 | 69/69 | Lifetimes are read over, so mostly the parser. `str::Pattern` needs them **Done: GATs, bounds in paths.** |
| 17 | Atomics: `target_has_atomic_*` (there), type `Atomic<T>` with `AtomicPrimitive` per width | - | with 2, 4 | Library text; intrinsics `atomic_*` with constant generic order |
| 18 | `format_args!`, `panic!` with arguments, `#[track_caller]` and `Location` | 18/7, 306/51 | not reached | Needs 8 |
| 19 | Pattern types (`pattern_type!(u32 is 1..)`) for `NonNull`, `NonZero` | 26/4 | 0 (rewritten) | The niches of `NonZero` hang on it; in the meantime the attribute-like list by name that the niche work has |
| 20 | `offset_of!`, `extern type`, trait aliases, `try {}` blocks, let chains, blocks with labels, `unsafe`-binder, view types, `async`, coroutines | 5, 1, 1, 50/23, 5, 2, .. | 12/12 | `try` 50 uses: a small rewrite in the parser. *Let chains and `'a: {}` are stable features that are missing in general* |
| 21 | Read over: `safe fn` in extern blocks (154/3), `impl(crate) trait` (11/7), `final fn` (2), `#[splat]`, 969 `rustc_*`, `lint::` and `diagnostic::` attributes, `#[lang]` names not known | 1,140/96 | | Little work, first of all if the original text is to be used. Attributes that must not be read over: `rustc_layout_*`, `fundamental`, `rustc_paren_sugar`, `marker`, `may_dangle` **Done; `impl(crate)` and `final` are read, not checked.** |

Leave out by `cfg`: `core_arch` (own repository), `portable-simd` and `simd_*` intrinsics, `offload`, `contracts`, `va_list`, `autodiff`, GPU,
`f16`/`f128`, `mem::type_info`.

Found on the way, missing for ordinary programs too: `extern "C" { fn printf(f: *const i8, ...); }`, `impl Trait` for arguments, `union`,
`offset_of!`, `'a: { break 'a x }`, `if let .. && ..`, `#[default]`, `c".."`, `core::sync::atomic`. Of these
I would put `impl Trait` arguments first, and after it `dyn` with `println!`.

## Lang items
Upstream has 217 uses of `#[lang]` in core, 3 in alloc, and 4 in std that matter. Derust knows 45 names; 9 of those upstream does not have
(`Debug Default Eq Hash Ord PartialEq PartialOrd Result into_iterator`): derives find their traits by path there, `Ok`/`Err` and `into_iter` have their own.

- **Now, with 5 to 8**: `sized clone copy drop fn fn_mut fn_once fn_once_output deref_target receiver receiver_target partial_eq eq next into_iter
  Some None Ok Err phantom_data manually_drop maybe_uninit unsafe_cell sync send freeze unpin tuple_trait pointee_trait metadata_type
  discriminant_kind discriminant_type unsize coerce_unsized dispatch_from_dyn drop_glue destruct meta_sized pointee_sized structural_peq`.
- **For `?`, `for`, ranges**: `Try branch from_output from_residual Continue Break into_try_type range_inclusive_new RangeCopy RangeFromCopy
  RangeInclusiveCopy RangeToInclusiveCopy`.
- **For panics and formatting**: `panic panic_fmt panic_nounwind panic_bounds_check panic_display panic_location panic_info panic_impl const_panic_fmt
  panic_cannot_unwind panic_in_cleanup panic_misaligned_pointer_dereference panic_null_pointer_dereference panic_invalid_enum_construction
  format_arguments format_argument` and the 11 overflow messages `panic_const_*` (made by a macro).
- **Of alloc and std**: `owned_box global_alloc_ty String`; `start termination eh_personality begin_panic`.
- **Later**: `Poll Ready Pending Context pin future_trait future_output poll into_future get_context ResumeTy`, all `coroutine*`, `async_*`; `CStr`
  (with `c".."`), `c_void`, `va_list`, `offset_of`, `type_id`.
- **Not needed for stable programs**: `field_* contract_* fn_static* reborrow coerce_shared project_place* deref_place* use_cloned move_trait
  type_info_generic type_kind VariantId variant_getter RangeMin RangeMax RangeSub transmute_trait`.

## Intrinsics
277 declarations. 1. and 2. are what core, alloc and the usual parts of std call.
1. **First (57)**: `size_of align_of size_of_val align_of_val needs_drop type_id type_id_eq type_name variant_count discriminant_value`,
   `transmute transmute_unchecked read_via_copy write_via_move copy copy_nonoverlapping write_bytes compare_bytes raw_eq typed_swap_nonoverlapping forget`,
   `offset arith_offset ptr_offset_from ptr_offset_from_unsigned ptr_metadata aggregate_raw_ptr slice_get_unchecked ptr_mask ptr_guaranteed_cmp`,
   `add_with_overflow sub_with_overflow mul_with_overflow`, `wrapping_*` (3), `saturating_*` (2), `unchecked_*` (add sub mul div rem shl shr), `exact_div
   three_way_compare`, `unreachable assume cold_path select_unpredictable black_box abort_immediate`, `ub_checks overflow_checks const_eval_select
   is_val_statically_known`.
2. **Next (38)**: `ctpop ctlz ctlz_nonzero cttz cttz_nonzero bswap bitreverse rotate_left rotate_right disjoint_bitor carrying_mul_add`; `atomic_*` (17);
   `volatile_load volatile_store`; `caller_location catch_unwind`; `vtable_size vtable_align`; `assert_inhabited assert_zero_valid
   assert_mem_uninitialized_valid`; `float_to_int_unchecked`.
3. **Floats (23)**: `sqrt floor ceil trunc round round_ties_even fabs copysign fma fmuladd minimum* maximum*` have instructions; `sin cos exp exp2 log
   log2 log10 powf powi` are calls to libm.
4. **Leave out**: `simd_*` (75), `sve_*`, `type_id_*` (reflection, 32), `*_fast *_algebraic`, `offload* autodiff gpu_* amdgpu_*`, `va_*`, `contract_*`.

`ub_checks` as `false` and `const_eval_select` as "take the run-time arm" at first save much work in bodies. Many intrinsics have a body in
core as a fallback (`#[miri::intrinsic_fallback_is_spec]`, 21): derust may simply compile that.

## Alloc
Uses per files, of 98 (`tests` in it included):

| `?Sized` | `const fn` | `impl Trait` | const generics | specialization | `dyn` | `&raw` | pointers to unsized | `let else` | const block | `may_dangle` | const traits | `try {}` |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 412/28 | 113/19 | 100/20 | 53/19 | 43/22 | 42/9 | 38/6 | 31/11 | 28/16 | 19/13 | 14/9 | 35/8 | 10/3 |

Beyond what core needs, in order:
1. `Box`: lang item `owned_box`, its drop and move out of `*b`, `Box<dyn T>`, coercion with `CoerceUnsized` through `Unique`/`NonNull` (as `Rc`, `Arc`, `Pin`).
2. The allocator: `#[global_allocator]`, symbols `__rust_alloc` ..(`rustc_std_internal_symbol`), `A: Allocator = Global` as a default type parameter everywhere.
3. Specialization is part of `Vec::from_iter`, `extend`, `to_vec`, `ToString`; without it they must be cut by `cfg` or by a changed text.
4. `#[may_dangle]` can be read over until there is a borrow checker. Inherent impls on types of another crate (`rustc_allow_incoherent_impl`, 44/7:
   `impl<T> [T] { fn to_vec }`, `impl str { fn to_string.. }`): methods of built-in types from several crates.
5. `vec!`, `format!` as macros of the library.

`std` was not run. Its text needs `extern "C"` variadics, thread locals (`#[thread_local]`), libc bindings and unwinding or `panic=abort`.

## What I would do next
1. Merge `numbers` and `surface`, then run the tool again: 1, 2, 3 should fall away.
2. Reading over (21), macros (4), lang items (5): these make the original text readable. Few lines each, and the tool's rewrites can go one by one.
3. `?Sized` (7) and `dyn` (8) in one design, since both are "pointer with metadata". This is the largest part.
4. Auto traits (6), impls on every type (9), `impl Trait` (10), specialization (12).
5. Intrinsics group 1; then alloc.

Until 3 is there, our own core stays. From then on, a sensible step between is real files one at a time (`cmp.rs`, `option.rs`, `result.rs`,
`ops/`, `iter/`) in place of ours: the tool tells which are clean.

## Found and fixed on the way
A derive on a type whose parameters have bounds (`#[derive(Debug)] struct D<I: Iterator> { i: I }`) was an error: derived impls had only `I: Debug`. They now
have the bounds of the type, and one for each projection in a field (`I::Item: Debug`), as in rustc. In core this alone hid all bodies: 641 items
were blamed on it. Also new: `cfg_select!` (stable, much used in core), `cfg(target_has_atomic_load_store)`.

Not fixed: our core hashes all integers as `u64` (`Hasher::write` gets 8 bytes for a `u32`), so hashes differ from those of the real library.

## Limits of this
The run stops when an error is at a place that is blank already (methods of raw pointers that are gone), so there may be more in bodies, and
nothing was generated or run. Intrinsics without a body became `loop {}`, therefore 17 constants "take a long time": not a fault of the evaluator. A
rewrite may hide a problem (counts "0, rewritten"). `f16` and `f128` are in many lists; once blanked, some lists no longer match their macro (88 items).
