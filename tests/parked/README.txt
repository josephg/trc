Tests that only branches had which were deleted on 28 December 2026. No step runs them, and not all pass: try each against rustc 1.101.0
and move it to its folder in tests/, or delete it. Each line: the branch it is from, its file there.

borrowck-impls2 tests/invariants/impls.txt
borrowck-impls2 tests/invariants/items_for_any.txt
both-ways tests/many_names.py
lean tests/run/lookup_len.rs
loans5 tests/reject_borrowck/around_at.rs
loans5 tests/reject_borrowck/callee_first.rs
loans5 tests/reject_borrowck/ends_with_let.rs
loans5 tests/reject_borrowck/let_nothing.rs
loans5 tests/reject_borrowck/used_in_assign.rs
loans5 tests/reject_borrowck/used_in_index.rs
loans5 tests/run_bugs/borrowed_in_order.rs
o3 tests/run_opt/store_far.rs
strict-sample tests/reject_open/valid_converted_on_return.rs
strict-sample-wip tests/reject_bugs/borrows_in_matches.rs
strict-sample-wip tests/reject_bugs/dropped_in_parts.rs
strict-sample-wip tests/reject_bugs/lent_in_last_expression.rs
strict-sample-wip tests/reject_bugs/temporaries_of_super_let.rs
threads-own tests/run/consts_before_signatures.rs
valid4 tests/reject_gaps/twin_bounds.rs
valid4 tests/reject_gaps/twin_projection_bound.rs
warnings tests/run_bugs/drop_of_recursive_type.rs
warnings tests/said_warnings/deprecated_in_constants.rs
warnings tests/said_warnings/deprecated_in_constants.txt
warnings tests/said_warnings/deprecated_in_macros.rs
warnings tests/said_warnings/deprecated_in_macros.txt
warnings tests/said_warnings/needless_tokens.rs
warnings tests/said_warnings/needless_tokens.txt
warnings tests/said_warnings/only_written.rs
warnings tests/said_warnings/only_written.txt
bck-land10 tests/reject_open/valid_subtype_of_open_type.rs (valid; E0308 only with the borrow checker on: a gap of type inference)
