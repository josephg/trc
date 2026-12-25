# What the tests that do not pass would take

tests/ui of rustc 1.100.1 with derust 92bda90c (valid83, which has valid82) and the real library, x86_64 Linux, 2026-12-25. Of 22,404 tests 4,062 are
skipped and 3 are only about the size of a future; of the others 16,184 pass and **2,155 do not**. Each of these is in one row, counted by scripts from the
flags, the features, the first error or lint that rustc names and the directory, so a single test may be in the wrong row.

## Others bring it, or nobody

| What it takes | Tests |
|---|---|
| Borrow checker: what bodies borrow, and bounds on lifetimes | 960 |
| Lifetimes within types, compared outside of bodies | 83 |
| Unstable features | 257 |
| What no user of stable can meet: `rustc_attrs`, the next solver, `staged_api`, the form of rustc's messages | 350 |

## What is left: 505

| Lints: 128 | Tests | Of these |
|---|---|---|
| Lints that miss a case | 87 | `unused_attributes` 5, `improper_ctypes` 4 and `improper_ctypes_definitions` 2, `unused` 4, `unused_imports` 3, `unused_qualifications` 3, `dead_code_pub_in_binary` 3, `unreachable_code` 2; some 40 others with one or two |
| Lints for a move to a newer edition | 20 | closures of 2021 8, drop order of 2024 6, `explicit_outlives_requirements` 3, `impl_trait_overcaptures` 2 |
| Unstable lints, or about unstable things | 21 | `must_not_suspend` 7, `exported_private_dependencies` 5, `stable_features` 5, casts of pointers 3 |

| Others, by what rustc names: 377 | Tests | Of these |
|---|---|---|
| E0277, a bound that does not hold | 24 | |
| Syntax (tests/ui/parser) | 23 | most are only wrong within `#[cfg(false)]`, which stays by decision |
| E0080, constants that fail | 19 | |
| E0308, mismatched types | 18 | most are errors at another line |
| Constants without a code (tests/ui/consts) | 13 | |
| E0282, E0283, E0284, annotations needed | 12 | |
| E0275, overflow of a requirement | 10 | |
| E0658, a feature that is needed | 10 | |
| Valid: `eii` in a helper crate | 10 | |
| E0391, cycles | 9 | |
| Const generics | 9 | |
| Names of other crates' macros (hygiene) | 8 | |
| Macros (tests/ui/macros) | 8 | |
| Options and stability of lints (tests/ui/lint) | 8 | |
| E0119, overlapping impls | 7 | |
| Panic runtimes that only the compiler may have | 7 | |
| Types of 2 GiB (tests/ui/limits) | 5 | |
| E0228, the lifetime of a trait object that nothing says | 5 | |
| Single cases | 172 | wrong result 4 |

## What to take next

1. Lints that users see in each build: `unused_imports` for a `*` that brings nothing and for a trait whose methods another import gives,
   `unused_attributes`, `deprecated` for structs and variants, `overflowing_literals`, `async_fn_in_trait`, `unused_assignments`.
2. E0277, E0275 and E0391: 43 tests, of which those in the first error of a file are often one check for several.
3. Constants: E0080 and tests/ui/consts, 32 tests.
4. The rest has one or two tests for each cause.

## Looked at, and left

- lint-unconditional-recursion passes, though of a branch on a constant we have only one side, so that nothing is told there.
- recursion-issue-139659 (rejected, in other words and without a line), infinite-instantiation-via-nested-closures (instances in a library that nobody
  calls), layout-type-err-nested-structs-114435 (only with debug info), query_depth (how deep rustc's own queries go).
- issue-55810: the type of a binding would have to come from the arms behind it.
- lack-of-wfcheck: a constant argument of an associated type within `dyn`, and `dyn` of a trait with constants.
- issue-71113: `_Recursive: ToOwned` holds only by its own `where`.

To replace later: `near_fn_type` in core/src/forall.rs goes by the text, whether a `fn(` type is written in the statement before. It stands for lifetimes
within types, which bodies do not know yet. The lifetimes of the borrow checker (branch borrowck-flow) can tell that. `names_any_fn` there, which looks for
`for<'a> fn(` in a signature, is of the same kind.
