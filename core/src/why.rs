//! Why an error or a warning of a lint is told: the notes that rustc writes below it.
use crate::fail::{Labelled, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lint::{members, ALLOW, DENY, FORBID, FORCE, NAMES, SAID, WARN};
use crate::marks::Extent;

/// What gives a lint its level.
#[derive(Clone, Copy)]
pub enum Cause {
    /// It always has it.
    Usual,
    /// The name of it, or of a group, in an attribute.
    Attribute(u32),
    /// The command line.
    Option,
    /// `--force-warn`
    Forced,
}

/// `e`, found by lint `l`, with the reason why that is told.
#[cold]
pub fn explained(g: &G, e: CompileError, l: u8, lvl: u8, cause: Cause) -> CompileError {
    let name = NAMES[l as usize].0;
    let note = |text: String| Remark { level: "note", text, once: true, ..Remark::default() };
    let e = with_future(g, e, name);
    match cause {
        Cause::Usual => {
            let level = if lvl == WARN { "warn" } else { "deny" };
            let group = GROUPS.iter().find(|x| x.1.split(' ').any(|n| n == name));
            let of = group.map_or(String::new(), |x| format!(" (part of `#[{level}({})]`)", x.0));
            e.remark(note(format!("`#[{level}({name})]`{of} on by default")))
        }
        Cause::Attribute(at) => {
            let place = Labelled { tok: at, extent: Extent::Path, label: String::new() };
            let e = e.remark(Remark { places: vec![place], ..note("the lint level is defined here".into()) });
            let given = g.name(g.tok(at).payload());
            if members(given).len() == 1 && given != "warnings" {
                return e;
            }
            let level = ["", "allow", "warn", "deny", "forbid"][lvl as usize];
            e.remark(note(format!("`#[{level}({name})]` implied by `#[{level}({given})]`")))
        }
        Cause::Option | Cause::Forced => {
            let forced = matches!(cause, Cause::Forced);
            let holds = |x: &&(u8, String)| {
                let given = x.1.replace('-', "_");
                (x.0 == FORCE) == forced && (members(&given).contains(&l) || given == "warnings")
            };
            let Some((level, given)) = SAID.get().and_then(|said| said.levels.iter().rev().find(holds)) else {
                return e;
            };
            let option = match *level {
                FORCE => "--force-warn",
                ALLOW => "-A",
                WARN => "-W",
                DENY => "-D",
                _ => "-F",
            };
            let dashed = name.replace('_', "-");
            if given.replace('_', "-") == dashed {
                return e.remark(note(format!("requested on the command line with `{option} {given}`")));
            }
            let e = e.remark(note(format!("`{option} {dashed}` implied by `{option} {}`", given.replace('_', "-"))));
            if forced || *level == FORBID {
                return e;
            }
            let text = format!("to override `{option} {}` add `#[allow({name})]`", given.replace('_', "-"));
            e.remark(Remark { level: "help", ..note(text) })
        }
    }
}

/// `e` with what will become of the lint `name` one day, if that is known.
fn with_future(g: &G, mut e: CompileError, name: &str) -> CompileError {
    let Some((_, becomes, more)) = FUTURE.iter().find(|x| x.0 == name) else {
        return e;
    };
    let remark = |level, text| Remark { level, text, ..Remark::default() };
    let text = match becomes.split_once(' ') {
        Some(("error", edition)) => format!(
            "this is accepted in the current edition (Rust {}) but is a hard error in Rust {edition}!",
            g.edition_of(g.base.tok)
        ),
        Some((_, edition)) => format!("this changes meaning in Rust {edition}"),
        None if becomes.is_empty() => String::new(),
        None => {
            "this was previously accepted by the compiler but is being phased out; it will become a hard error in a \
                 future release!"
                .into()
        }
    };
    if !text.is_empty() {
        e = e.remark(remark("warning", text));
    }
    if more.is_empty() {
        return e;
    }
    let link = if more.starts_with(|c: char| c.is_ascii_digit()) {
        format!("issue #{more} <https://github.com/rust-lang/rust/issues/{more}>")
    } else {
        format!("<https://doc.rust-lang.org/{more}>")
    };
    e.remark(remark("note", format!("for more information, see {link}")))
}

/// Groups that rustc names together with a lint of theirs that is on.
const GROUPS: [(&str, &str); 11] = [
    (
        "unused",
        "dead_code unused_must_use unused_assignments unused_variables unreachable_code unreachable_patterns \
         redundant_semicolons unused_imports unused_macros unused_mut unused_unsafe unused_parens unused_braces \
         unused_attributes unused_doc_comments unused_labels path_statements unused_features unused_allocation \
         map_unit_fn",
    ),
    (
        "future_incompatible",
        "ambiguous_glob_imports ill_formed_attribute_input method_call_on_diverging_infer_var conflicting_repr_hints \
         no_link_attributes unstable_imports legacy_derive_helpers invalid_type_param_default \
         uncovered_param_in_projection unsupported_calling_conventions semicolon_in_expressions_from_macros \
         out_of_scope_macro_calls recursion_depth_exceeding_limit ambiguous_panic_imports \
         ambiguous_glob_imported_traits const_evaluatable_unchecked proc_macro_derive_resolution_fallback \
         pub_use_of_private_extern_crate uninhabited_static ambiguous_import_visibilities coherence_leak_check \
         float_literal_f32_fallback unstable_name_collisions varargs_without_pattern invalid_macro_export_arguments \
         late_bound_lifetime_arguments macro_expanded_macro_exports_accessed_by_absolute_paths \
         forbidden_lint_groups ambiguous_associated_items partial_stack_protector repr_c_enums_larger_than_int \
         self_constructor_from_outer_item",
    ),
    ("let_underscore", "let_underscore_lock let_underscore_drop"),
    ("nonstandard_style", "non_camel_case_types non_snake_case non_upper_case_globals"),
    ("refining_impl_trait", "refining_impl_trait_internal refining_impl_trait_reachable"),
    ("rust_2018_compatibility", "anonymous_parameters tyvar_behind_raw_pointer"),
    (
        "rust_2021_compatibility",
        "bare_trait_objects non_fmt_panics array_into_iter ellipsis_inclusive_range_patterns",
    ),
    ("rust_2024_compatibility", "static_mut_refs boxed_slice_into_iter unsafe_op_in_unsafe_fn"),
    (
        "unknown_or_malformed_diagnostic_attributes",
        "malformed_diagnostic_attributes malformed_diagnostic_format_literals misplaced_diagnostic_attributes \
         unknown_diagnostic_attributes",
    ),
    ("keyword_idents", "keyword_idents_2018 keyword_idents_2024"),
    ("deprecated_safe", "deprecated_safe_2024"),
];

/// Lints that are about to become something else: `gone`, an error soon, `error 2021`, one from that edition on, or
/// `changes 2021`, another meaning there. And where more is said: an issue of rustc, or a page of its documentation.
const FUTURE: [(&str, &str, &str); 68] = [
    ("absolute_paths_not_starting_with_crate", "error 2018", "edition-guide/rust-2018/path-changes.html"),
    ("ambiguous_associated_items", "gone", "57644"),
    ("ambiguous_derive_helpers", "gone", "151276"),
    ("ambiguous_glob_imported_traits", "gone", "152822"),
    ("ambiguous_glob_imports", "gone", "114095"),
    ("ambiguous_import_visibilities", "gone", "149145"),
    ("ambiguous_panic_imports", "gone", "147319"),
    ("anonymous_parameters", "error 2018", "edition-guide/rust-2018/trait-fn-parameters.html"),
    ("array_into_iter", "changes 2021", "edition-guide/rust-2021/IntoIterator-for-arrays.html"),
    ("bare_trait_objects", "error 2021", "edition-guide/rust-2021/warnings-promoted-to-error.html"),
    ("boxed_slice_into_iter", "changes 2024", "edition-guide/rust-2024/intoiterator-box-slice.html"),
    ("coherence_leak_check", "", "56105"),
    ("conflicting_repr_hints", "gone", "68585"),
    ("const_evaluatable_unchecked", "gone", "76200"),
    ("dangling_pointers_from_locals", "", "reference/destructors.html"),
    ("dangling_pointers_from_temporaries", "", "reference/destructors.html"),
    ("deprecated_safe_2024", "error 2024", "edition-guide/rust-2024/newly-unsafe-functions.html"),
    (
        "edition_2024_expr_fragment_specifier",
        "changes 2024",
        "edition-guide/rust-2024/macro-fragment-specifiers.html",
    ),
    ("ellipsis_inclusive_range_patterns", "error 2021", "edition-guide/rust-2021/warnings-promoted-to-error.html"),
    ("float_literal_f32_fallback", "gone", "154024"),
    ("forbidden_lint_groups", "gone", "81670"),
    ("if_let_rescope", "changes 2024", "edition-guide/rust-2024/temporary-if-let-scope.html"),
    ("ill_formed_attribute_input", "gone", "57571"),
    ("impl_trait_overcaptures", "changes 2024", "edition-guide/rust-2024/rpit-lifetime-capture.html"),
    ("invalid_doc_attributes", "gone", ""),
    ("invalid_macro_export_arguments", "gone", "57571"),
    ("invalid_type_param_default", "gone", "36887"),
    ("keyword_idents_2018", "error 2018", "edition-guide/rust-2018/new-keywords.html"),
    ("keyword_idents_2024", "error 2024", "edition-guide/rust-2024/gen-keyword.html"),
    ("late_bound_lifetime_arguments", "gone", "42868"),
    ("legacy_derive_helpers", "gone", "79202"),
    ("macro_expanded_macro_exports_accessed_by_absolute_paths", "gone", "52234"),
    ("method_call_on_diverging_infer_var", "gone", "156047"),
    ("missing_unsafe_on_extern", "error 2024", "edition-guide/rust-2024/unsafe-extern.html"),
    ("no_link_attributes", "gone", "164032"),
    ("non_fmt_panics", "", "edition-guide/rust-2021/panic-macro-consistency.html"),
    ("out_of_scope_macro_calls", "gone", "124535"),
    ("partial_stack_protector", "gone", "154613"),
    ("patterns_in_fns_without_body", "gone", "35203"),
    ("private_macro_use", "gone", "120192"),
    ("proc_macro_derive_resolution_fallback", "gone", "83583"),
    ("pub_use_of_private_extern_crate", "gone", "127909"),
    ("recursion_depth_exceeding_limit", "gone", "159228"),
    ("repr_c_enums_larger_than_int", "gone", "124403"),
    ("rust_2021_incompatible_closure_captures", "", "edition-guide/rust-2021/disjoint-capture-in-closures.html"),
    ("rust_2021_incompatible_or_patterns", "error 2021", "edition-guide/rust-2021/or-patterns-macro-rules.html"),
    ("rust_2021_prefixes_incompatible_syntax", "changes 2021", "edition-guide/rust-2021/reserving-syntax.html"),
    ("rust_2021_prelude_collisions", "error 2021", "edition-guide/rust-2021/prelude.html"),
    ("rust_2024_guarded_string_incompatible_syntax", "error 2024", "edition-guide/rust-2024/reserved-syntax.html"),
    ("rust_2024_incompatible_pat", "changes 2024", "edition-guide/rust-2024/match-ergonomics.html"),
    ("rust_2024_prelude_collisions", "error 2024", "edition-guide/rust-2024/prelude.html"),
    ("self_constructor_from_outer_item", "gone", "124186"),
    ("semicolon_in_expressions_from_macros", "gone", "79813"),
    ("semicolon_in_expressions_from_non_local_macros", "gone", "79813"),
    ("static_mut_refs", "", "edition-guide/rust-2024/static-mut-references.html"),
    ("tail_expr_drop_order", "changes 2024", "edition-guide/rust-2024/temporary-tail-expr-scope.html"),
    ("temporary_cstring_as_ptr", "", "reference/destructors.html"),
    ("tyvar_behind_raw_pointer", "error 2018", "edition-guide/rust-2018/tyvar-behind-raw-pointer.html"),
    ("uncovered_param_in_projection", "gone", "124559"),
    ("uninhabited_static", "gone", "74840"),
    ("unsafe_attr_outside_unsafe", "error 2024", "edition-guide/rust-2024/unsafe-attributes.html"),
    ("unsafe_op_in_unsafe_fn", "", "edition-guide/rust-2024/unsafe-op-in-unsafe-fn.html"),
    ("unsafe_panic_handlers", "gone", "163263"),
    ("unstable_imports", "gone", "163160"),
    ("unstable_name_collisions", "", "48919"),
    ("unsupported_calling_conventions", "gone", "137018"),
    ("useless_deprecated", "gone", ""),
    ("varargs_without_pattern", "gone", "145544"),
];
