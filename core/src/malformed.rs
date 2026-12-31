//! What is wrong with the arguments of an attribute, of which only is known that they are malformed. Which attribute
//! takes what is as in `rustc_attr_parsing` (MIT or Apache-2.0). Only for errors.
use crate::fail::CompileError;
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;

/// These take no arguments.
const ALONE: [&str; 101] = [
    "allow_internal_unsafe",
    "as_ptr",
    "automatically_derived",
    "cold",
    "compiler_builtins",
    "const_continue",
    "coroutine",
    "default_lib_allocator",
    "export_stable",
    "ffi_const",
    "ffi_pure",
    "fundamental",
    "loop_match",
    "macro_escape",
    "marker",
    "may_dangle",
    "needs_allocator",
    "needs_panic_runtime",
    "never_returns_null_ptr",
    "no_builtins",
    "no_core",
    "no_implicit_prelude",
    "no_link",
    "no_main",
    "no_mangle",
    "no_std",
    "non_exhaustive",
    "panic_handler",
    "panic_runtime",
    "pin_v2",
    "prelude_import",
    "proc_macro",
    "proc_macro_attribute",
    "profiler_runtime",
    "rustc_allocator",
    "rustc_allocator_zeroed",
    "rustc_allow_incoherent_impl",
    "rustc_allow_lifetime_dependent_specialization",
    "rustc_always_gca",
    "rustc_canonical_symbol",
    "rustc_capture_analysis",
    "rustc_coherence_is_core",
    "rustc_coinductive",
    "rustc_comptime",
    "rustc_const_stable_indirect",
    "rustc_conversion_suggestion",
    "rustc_deallocator",
    "rustc_delayed_bug_from_inside_query",
    "rustc_deny_explicit_impl",
    "rustc_do_not_const_check",
    "rustc_dump_clauses",
    "rustc_dump_def_parents",
    "rustc_dump_generics",
    "rustc_dump_hidden_type_of_opaques",
    "rustc_dump_inferred_outlives",
    "rustc_dump_item_bounds",
    "rustc_dump_object_lifetime_defaults",
    "rustc_dump_user_args",
    "rustc_dump_variances",
    "rustc_dump_variances_of_opaques",
    "rustc_dump_vtable",
    "rustc_dyn_incompatible_trait",
    "rustc_effective_visibility",
    "rustc_eii_foreign_item",
    "rustc_evaluate_where_clauses",
    "rustc_has_incoherent_inherent_impls",
    "rustc_inherit_overflow_checks",
    "rustc_insignificant_dtor",
    "rustc_intrinsic",
    "rustc_intrinsic_const_stable_indirect",
    "rustc_lint_opt_ty",
    "rustc_lint_query_instability",
    "rustc_lint_untracked_query_information",
    "rustc_main",
    "rustc_must_match_exhaustively",
    "rustc_no_implicit_autorefs",
    "rustc_no_implicit_bounds",
    "rustc_no_mir_inline",
    "rustc_no_writable",
    "rustc_non_const_trait_method",
    "rustc_nonnull_optimization_guaranteed",
    "rustc_nounwind",
    "rustc_offload_kernel",
    "rustc_panics_when_zero",
    "rustc_paren_sugar",
    "rustc_pass_by_value",
    "rustc_pass_indirectly_in_non_rustic_abis",
    "rustc_preserve_ub_checks",
    "rustc_proc_macro_decls",
    "rustc_pub_transparent",
    "rustc_reallocator",
    "rustc_regions",
    "rustc_specialization_trait",
    "rustc_splat",
    "rustc_std_internal_symbol",
    "rustc_strict_coherence",
    "rustc_trivial_field_reads",
    "rustc_unchecked_type_alias",
    "should_not_be_called_on_const_items",
    "thread_local",
    "track_caller",
];
/// These take a list with one word or number.
const ONE: [&str; 13] = [
    "collapse_debuginfo",
    "coverage",
    "inline",
    "instruction_set",
    "link_ordinal",
    "macro_export",
    "must_not_suspend",
    "optimize",
    "rustc_abi",
    "rustc_if_this_changed",
    "rustc_scalable_vector",
    "test_runner",
    "rustc_show_spans",
];
/// These take a list of words.
const WORDS: [&str; 9] = [
    "allow_internal_unstable",
    "feature",
    "macro_use",
    "proc_macro_derive",
    "repr",
    "rustc_allow_const_fn_unstable",
    "rustc_dump_layout",
    "rustc_must_implement_one_of",
    "unstable_feature_bound",
];

/// `error` about the attribute whose name is at `name`, with the place in it that is at fault.
#[cold]
pub fn explained(g: &G, error: CompileError, name: u32) -> CompileError {
    let Some(of) = error.more.as_ref().and_then(|more| more.malformed.clone()) else {
        return error;
    };
    if !matches!(error.number(), 0 | 539) {
        return error;
    }
    // The literal in `repr("C")`.
    if matches!(g.tok(name).kind(), k::INT..=k::BSTR) {
        let whole = CompileError { tok: crate::around::opener(g, name) - 1, ..error };
        return if of == "doc" {
            whole.with_code(539).beside(name, Extent::Token, "expected a string literal here")
        } else {
            whole.with_code(565).beside(name, Extent::Token, "expected a valid identifier here")
        };
    }
    let next = g.tok(name + 1);
    let list = (next.kind() == k::LP).then(|| name + 1);
    if ALONE.contains(&&of[..]) {
        let end = match list {
            Some(open) => g.behind_tree(open),
            None if next == k::EQ => g.skip_expr(name + 2),
            None => return error,
        };
        return error
            .with_code(565)
            .beside(name + 1, Extent::UpTo(end), "didn't expect any arguments here");
    }
    let Some(open) = list else {
        return error;
    };
    let elements = crate::spans::list(g, open + 1, open + g.tok(open).payload());
    if ONE.contains(&&of[..]) && elements.len() != 1 {
        let what = if elements.is_empty() { "an" } else { "a single" };
        let label = format!("expected {what} argument here");
        return error.with_code(805).beside(open, Extent::UpTo(g.behind_tree(open)), label);
    }
    let is_literal =
        |q: &u32| matches!(g.tok(*q).kind(), k::INT..=k::BSTR) || [kw(s::TRUE), kw(s::FALSE)].contains(&g.tok(*q));
    match elements.into_iter().find(is_literal) {
        Some(literal) if WORDS.contains(&&of[..]) => {
            error
                .with_code(565)
                .beside(literal, Extent::Token, "expected a valid identifier here")
        }
        _ => error,
    }
}
