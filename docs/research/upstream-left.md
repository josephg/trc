# What the tests that do not pass would take

tests/ui of rustc 1.100.1 with derust 0fa8f098 (places13) and the real library, x86_64 Linux, 2026-12-25. Of 22,404 tests 4,060 are skipped; of the
other 18,344, 15,934 pass and **2,410 do not**. Each of these is in one row, by what would make it pass, not by how it fails.

Sorted by a script from the flags, the features and the first error that rustc names; groups (c), (d), (f) and (g) were read through, of the others a
sample. So single tests may be in the wrong row, mostly between (b), (e) and (h).

| | What it takes | Tests | Of these |
|---|---|---|---|
| a | Borrow checker: what bodies borrow, and bounds on lifetimes | 976 | 949 wait for it by decision; 27 are lifetimes that an `impl Trait` hides (E0700 and the like) |
| a2 | Lifetimes within types, compared outside of bodies: impl against trait, `for<'a>` against another, invariance | 87 | E0308 37, E0276 7, E0283 7, E0803 7, E0599 5, E0367 4 |
| b | Unstable features: reject them as rustc does, or stay without | 263 | `type_alias_impl_trait` 56, `unboxed_closures` 14, `const_trait_impl` 16, `ergonomic_clones` 10, `decl_macro` 10; 56 name no feature and want E0658 or the like |
| c | Lints that are not there, or miss a case | 238 | about 110 lints; the largest have 5 to 8 tests |
| d | Errors that we do not find | 155 | without a code 62 (most of the parser and macros), E0277 15, E0582 8, E0080 8, E0195 5, E0228 5; 30 more codes with 1 to 4 |
| e | Error found, but told at another place, or a different one first | 253 | without a code 112, E0308 20, E0277 17, E0080 11, E0658 10, E0432 8, E0391 8, E0275 8, E0282 7 |
| f | Valid programs that we reject | 74 | `for<'a> fn` types as different types 15, `eii` in a helper crate 10, hygiene across crates 5, layouts and ABIs 5, types of 2 GiB 3; the rest single |
| g | Compiled, and does the wrong thing | 8 | 5 are the identity of types with lifetimes (a2); backtrace of a dylib, `#[track_caller]` over FFI, overflow of a range from two crates |
| h | What no user of stable can meet | 356 | `rustc_attrs` 140, the next solver 69, `staged_api` 31, `core_intrinsics` 12, symbol names 11, the form of rustc's messages |

So 1,063 of the 2,410 (44 %) need lifetimes in types or the borrow checker, and 356 (15 %) are of no use to anyone. Without (a), (a2), (b) and (h)
**728 are left**, and a third of these are places of errors.

## What is worth it, by tests for the work

1. **Checks on the names of lifetimes** (d): E0582 and E0581, a lifetime in a result or a binding that no parameter names; E0195, another number
   of lifetimes than in the trait; E0726 and E0226. 16 tests, done on branch left77; none needs lifetimes in types.
2. **Syntax that we let through** (d): 62 have no code. About 16 of them are wrong only within items that `#[cfg(false)]` takes out, which are
   not parsed, by decision: every program with such items would pay for it. The rest is a line or two each.
3. **Lints** (c): done on branch left77, about 45 tests: `mismatched_lifetime_syntaxes`, `dangling_pointers_from_temporaries`, `unused_must_use` for traits
   and closures, `deprecated` for calls, `meta_variable_misuse`, `invalid_doc_attributes`, `dropping_*` and `forgetting_*`, and a dozen small ones. What is
   left has one to four tests each: `unreachable_code` of operands, `missing_docs`, `unused_macro_rules`, `redundant_imports`, `trivial_casts`. Those for old
   editions (`rust_2021_*`, `rust_2024_*`, `if_let_rescope`, `tail_expr_drop_order`) come last: whoever has no old code never sees them.
4. **Valid programs** (f): what is left is single, except for `for<'a> fn` types, which wait for (a2).
