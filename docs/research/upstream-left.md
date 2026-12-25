# What the tests that do not pass would take

tests/ui of rustc 1.100.1 with derust b5c5057f (syntax79) and the real library, x86_64 Linux, 2026-12-25. Of 22,404 tests 4,060 are skipped and 3
are only about the size of a future; of the others 16,089 pass and **2,252 do not**. Each of these is in one row, by what would make it pass, not by
how it fails. Sorted by a script from the flags, the features, the first error that rustc names and the names of the tests, so a single test may be in
the wrong row.

## Others bring it, or nobody

| What it takes | Tests |
|---|---|
| Borrow checker: what bodies borrow, and bounds on lifetimes | 960 |
| Lifetimes within types, compared outside of bodies | 83 |
| Unstable features | 258 |
| What no user of stable can meet: `rustc_attrs`, the next solver, `staged_api`, the form of rustc's messages | 356 |

## What is left: 595

| Cause | Tests | Of these |
|---|---|---|
| Lints that miss a case | 104 | `unreachable_code` 6, `redundant_imports` 4, `unused_parens` 4, `improper_ctypes` 6, `dead_code` 7, diagnostic attributes 6, `unused_extern_crates` 2; some 50 others with one to three |
| Another error first, or at another line: types | 42 | what follows an expression that never returns 7; one trait bound named for another 12 |
| Another error first: imports and macros | 40 | unresolved imports 7; the rest single |
| Recursion limits, cycles and overflow, told in rustc's words | 38 | E0391 9, E0275 9, too deep instances 4 |
| Lints for a move to a newer edition | 36 | closures of 2021 8, drop order of 2024 6, `rust_2024_prelude_collisions` 4, outlives 3 |
| Constants: what may be in one, what their evaluation finds | 29 | cells in promoted temporaries (E0492) 3, dangling and invalid values 9 |
| Syntax | 28 | 16 are only wrong within `#[cfg(false)]`, which stays by decision |
| Lints that are unstable, or about unstable things | 26 | `must_not_suspend` 7, `exported_private_dependencies` 5, `staged_api` 5 |
| Layouts and ABIs, types of 2 GiB, inline assembly | 25 | 2 GiB 10 |
| Places and words of rustc's own output, its options | 24 | |
| Valid: `for<'a>` in inference, leak check | 15 | |
| Libraries that only the compiler may have (panic runtimes, allocators), linking | 14 | |
| Lifetime of a trait object that nothing says (E0228), and other rules on names of lifetimes | 12 | E0228 5 |
| `T: Sized` of opaque types, bounds that only a drop needs | 10 | opaque types 4, drop 4 |
| Valid: `eii` in a helper crate | 10 | |
| Names of other crates' macros (hygiene) | 8 | |
| Nothing to gain: missing MIR, depth of queries | 5 | |
| Single cases | 129 | wrong place 60, accepted 40, valid and rejected 25, wrong result 4 |

## In order of tests for the work

1. Opaque types without `Sized`, and the bounds that a drop needs: 8 tests, two checks; both accept wrong programs today.
2. What follows an expression that never returns: `unreachable_code` for operands 6 tests, and types at the right line 7.
3. Imports: `redundant_imports` and `unused_extern_crates` 8 with the editions, unresolved ones at the right place 7.
4. `unused_parens`, `rust_2024_prelude_collisions`, `deprecated_safe_2024`: 10 tests, each a small list or one more place.
5. Cells in promoted temporaries of constants 3, and too deep instances 4.
6. The rest has one or two tests for each cause. More than half of the 595 is places and words of errors, or lints that few people turn on.

## Since then

The tables above are of b5c5057f. Done after that:

- valid81: points 1 to 4 for the most part, and of the leak check the choice between impls that `for<'a>` rules out.
- valid82: closures whose result is only known from what is expected of the call (issue-90638, the pattern of `yoke`); imports that fail only because
  another one does; `recursion_limit` for references, `Deref`, `concat!` and never-taken recursion; bounds that ask for ever larger types; what a
  variable of a constant once held (E0492); `&e.await` for a `&T`; missing `unsafe` told only if all types are right.

Left of point 5: recursion-issue-139659 (an opaque type that holds itself by way of a trait), infinite-instantiation-via-nested-closures (instances in a
library that nobody calls), layout-type-err-nested-structs-114435 (only with debug info). query_depth counts how deep rustc's own queries go.

To replace later: `near_fn_type` in core/src/forall.rs goes by the text, whether a `fn(` type is written in the statement before. It stands for lifetimes
within types, which bodies do not know yet. The lifetimes of the borrow checker (branch borrowck-flow) can tell that. `names_any_fn` there, which looks for
`for<'a> fn(` in a signature, is of the same kind.
