//! Lints of rustc: what is no error of the language, but a program can have looked for. Nothing here costs a program
//! that asks for none: whether one does is noted where attributes are read anyway, see `attr::lints`, and on the
//! command line. Only then are the tokens of the program read once more for the levels and for what can be seen in the
//! text, and `Fx` notes facts about bodies, see `Facts`.
use crate::ir::op;
use crate::{
    glob::*,
    lex::{k, kw, s, tok},
    load::X0,
    mac::CTX,
    why::{explained, Cause},
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
        Mutex,
    },
};

pub const ALLOW: u8 = 1;
pub const WARN: u8 = 2;
pub const DENY: u8 = 3;
pub const FORBID: u8 = 4;
/// `--force-warn`
pub const FORCE: u8 = 5;
/// Those that are looked for: name, usual level, whether it is one of the group `unused`.
macro_rules! lints { ($($n:ident $l:ident $u:literal)*) => {
    #[allow(non_camel_case_types, dead_code)] #[repr(u8)] enum L_ { $($n),* }
    #[allow(non_upper_case_globals)] pub mod l { $(pub const $n: u8 = super::L_::$n as u8;)* }
    pub const NAMES: &[(&str, u8, bool)] = &[$((stringify!($n), $l, $u)),*];
} }
lints! { warnings WARN false renamed_and_removed_lints WARN false unknown_lints WARN false
non_snake_case WARN false non_upper_case_globals WARN false non_camel_case_types WARN false
unused_parens WARN true while_true WARN false redundant_semicolons WARN true unsafe_code ALLOW false
unused_variables WARN true unused_unsafe WARN true unused_mut WARN true unreachable_code WARN true
unused_must_use WARN true unreachable_patterns WARN true unused_imports WARN true dead_code WARN true
dead_code_pub_in_binary ALLOW false
arithmetic_overflow DENY false overflowing_literals DENY false unconditional_panic DENY false
deref_nullptr DENY false mutable_transmutes DENY false
undropped_manually_drops DENY false enum_intrinsics_non_enums DENY false let_underscore_lock DENY false
let_underscore_drop_guard DENY false invalid_reference_casting DENY false invalid_null_arguments DENY false
dangerous_implicit_autorefs DENY false static_mut_refs DENY false
no_mangle_const_items DENY false ill_formed_attribute_input DENY false aligned_fields_in_packed DENY false
ambiguous_associated_items DENY false bindings_with_variant_name DENY false invalid_atomic_ordering DENY false
unstable_imports DENY false ambiguous_panic_imports WARN false macro_expanded_macro_exports_accessed_by_absolute_paths DENY false
text_direction_codepoint_in_literal DENY false text_direction_codepoint_in_comment DENY false
unused_labels WARN true unused_braces WARN true ellipsis_inclusive_range_patterns WARN false
path_statements WARN true unused_comparisons WARN false unnameable_test_items WARN false
unused_lifetimes ALLOW false single_use_lifetimes ALLOW false keyword_idents_2018 ALLOW false
keyword_idents_2024 ALLOW false absolute_paths_not_starting_with_crate ALLOW false unused_attributes WARN true
unused_macros WARN true improper_ctypes WARN false improper_ctypes_definitions WARN false
dropping_references WARN false dropping_copy_types WARN false forgetting_references WARN false
forgetting_copy_types WARN false for_loops_over_fallibles WARN false map_unit_fn WARN true
unused_allocation WARN true
function_casts_as_integer WARN false deprecated WARN false non_shorthand_field_patterns WARN false
unused_import_braces ALLOW false non_ascii_idents ALLOW false break_with_label_and_loop WARN false
unused_assignments WARN true async_fn_in_trait WARN false ambiguous_negative_literals ALLOW false
mismatched_lifetime_syntaxes WARN false
missing_docs ALLOW false missing_debug_implementations ALLOW false missing_copy_implementations ALLOW false
trivial_casts ALLOW false trivial_numeric_casts ALLOW false
redundant_imports ALLOW false unused_extern_crates ALLOW false rust_2024_prelude_collisions ALLOW false
deprecated_safe_2024 ALLOW false rust_2021_incompatible_closure_captures ALLOW false if_let_rescope ALLOW false
rust_2021_incompatible_or_patterns ALLOW false semicolon_in_expressions_from_non_local_macros ALLOW false
let_underscore_drop ALLOW false unused_macro_rules ALLOW false missing_abi WARN false
missing_unsafe_on_extern ALLOW false unsafe_attr_outside_unsafe ALLOW false
meta_variable_misuse ALLOW false invalid_doc_attributes WARN false dangling_pointers_from_temporaries WARN false
drop_bounds WARN false dyn_drop WARN false coherence_leak_check WARN false
unnecessary_transmutes WARN false suspicious_double_ref_op WARN false closure_returning_async_block ALLOW false
ptr_to_integer_transmute_in_consts WARN false late_bound_lifetime_arguments WARN false unit_bindings ALLOW false
variant_size_differences ALLOW false bare_trait_objects WARN false elided_lifetimes_in_paths ALLOW false
named_arguments_used_positionally WARN false forbidden_lint_groups WARN false
ambiguous_derive_helpers WARN false varargs_without_pattern DENY false unknown_diagnostic_attributes WARN false
malformed_diagnostic_format_literals WARN false unsafe_op_in_unsafe_fn ALLOW false
unused_crate_dependencies ALLOW false c_void_returns WARN false invalid_macro_export_arguments DENY false
unconditional_recursion WARN false irrefutable_let_patterns WARN false overlapping_range_endpoints WARN false
non_contiguous_range_endpoints WARN false
unnameable_types ALLOW false refining_impl_trait_reachable WARN false refining_impl_trait_internal WARN false
unexpected_cfgs WARN false }
/// Other names that rustc knows.
const OTHERS: &str = " aarch64_softfloat_neon ambiguous_glob_imports binary_asm_labels \
    default_overrides_default_fields duplicate_features duplicate_tools explicit_builtin_cfgs_in_flags \
    incomplete_include ineffective_unstable_reexports ineffective_unstable_trait_impl \
    invalid_from_utf8_unchecked invalid_macro_export_arguments invalid_runtime_symbol_definitions \
    invalid_type_param_default legacy_derive_helpers long_running_const_eval  named_asm_labels \
    never_type_fallback_flowing_into_unsafe no_link_attributes out_of_scope_macro_calls \
    patterns_in_fns_without_body proc_macro_derive_resolution_fallback pub_use_of_private_extern_crate \
    semicolon_in_expressions_from_macros uninhabited_static unknown_crate_types unstable_imports \
    useless_deprecated varargs_without_pattern x86_softfloat_sse \
ambiguous_glob_imported_traits ambiguous_glob_reexports ambiguous_import_visibilities \
anonymous_parameters array_into_iter asm_sub_register bad_asm_style bare_trait_objects boxed_slice_into_iter \
break_with_label_and_loop clashing_extern_declarations confusable_idents const_evaluatable_unchecked \
const_item_interior_mutations const_item_mutation dangling_pointers_from_locals \
    dangling_pointers_from_temporaries deprecated deprecated_where_clause_location double_negations drop_bounds \
    dropping_copy_types dropping_references duplicate_macro_attributes dyn_drop \
    exported_private_dependencies float_literal_f32_fallback \
    for_loops_over_fallibles forbidden_lint_groups forgetting_copy_types forgetting_references \
    function_casts_as_integer function_item_references hidden_glob_reexports incomplete_features \
    inline_no_sanitize integer_to_ptr_transmutes internal_eq_trait_method_impls internal_features \
    invalid_doc_attributes invalid_from_utf8 invalid_value irrefutable_let_patterns large_assignments \
    late_bound_lifetime_arguments linker_messages map_unit_fn mismatched_lifetime_syntaxes missing_abi \
    mixed_script_confusables named_arguments_used_positionally non_contiguous_range_endpoints \
    non_local_definitions noop_method_call opaque_hidden_inferred_bound overlapping_range_endpoints \
    path_statements private_bounds private_interfaces ptr_to_integer_transmute_in_consts \
    refining_impl_trait_internal refining_impl_trait_reachable repeated_reprs self_constructor_from_outer_item \
    semicolon_in_expressions_from_non_local_macros special_module_name stable_features suspicious_double_ref_op \
    tail_call_track_caller tyvar_behind_raw_pointer uncommon_codepoints unconditional_recursion \
    uncovered_param_in_projection unfulfilled_lint_expectations unknown_diagnostic_attributes \
    malformed_diagnostic_attributes malformed_diagnostic_format_literals misplaced_diagnostic_attributes \
    unnecessary_transmutes unreachable_patterns unstable_name_collisions unstable_syntax_pre_expansion \
    unsupported_calling_conventions unused_associated_type_bounds unused_doc_comments unused_features \
    unused_must_use unused_visibilities \
ambiguous_negative_literals closure_returning_async_block deprecated_in_future deprecated_llvm_intrinsic \
deprecated_safe_2024 deref_into_dyn_supertrait edition_2024_expr_fragment_specifier elided_lifetimes_in_paths \
explicit_outlives_requirements ffi_unwind_calls if_let_rescope impl_trait_overcaptures \
impl_trait_redundant_captures implicit_provenance_casts let_underscore_drop linker_info macro_use_extern_crate \
meta_variable_misuse missing_copy_implementations missing_docs missing_unsafe_on_extern \
multiple_supertrait_upcastable must_not_suspend non_ascii_idents non_exhaustive_omitted_patterns \
redundant_imports redundant_lifetimes resolving_to_items_shadowing_supertrait_items \
rust_2021_incompatible_closure_captures rust_2021_incompatible_or_patterns \
rust_2021_prefixes_incompatible_syntax rust_2021_prelude_collisions \
rust_2024_guarded_string_incompatible_syntax rust_2024_incompatible_pat rust_2024_prelude_collisions \
shadowing_supertrait_items tail_expr_drop_order trivial_casts trivial_numeric_casts unit_bindings \
unnameable_types unqualified_local_imports unreachable_pub unsafe_attr_outside_unsafe unsafe_op_in_unsafe_fn \
unused_crate_dependencies unused_extern_crates unused_macro_rules unused_qualifications unused_results \
unused_allocation non_shorthand_field_patterns no_mangle_generic_items improper_gpu_kernel_arg \
variant_size_differences unstable_features ungated_async_fn_track_caller invalid_nan_comparisons \
ambiguous_wide_pointer_comparisons unpredictable_function_pointer_comparisons unused_import_braces \
non_fmt_panics missing_debug_implementations todo_lint rust_2018_idioms rust_2018_compatibility \
rust_2021_compatibility rust_2024_compatibility future_incompatible let_underscore keyword_idents \
refining_impl_trait deprecated_safe unknown_or_malformed_diagnostic_attributes nonstandard_style bad_style \
unused warnings \
broken_intra_doc_links private_intra_doc_links missing_crate_level_docs missing_doc_code_examples \
private_doc_tests invalid_codeblock_attributes invalid_html_tags non_autolinks ";
const RENAMED: &str = " single_use_lifetime elided_lifetime_in_path bare_trait_object unstable_name_collision \
    unused_doc_comment async_idents exceeding_bitshifts redundant_semicolon overlapping_patterns \
    disjoint_capture_migration or_patterns_back_compat non_fmt_panic unused_tuple_struct_fields static_mut_ref \
    temporary_cstring_as_ptr elided_named_lifetimes fuzzy_provenance_casts lossy_provenance_casts ";
const REMOVED: &str = " intra_doc_link_resolution_failure rustdoc unknown_features unsigned_negation \
    negate_unsigned raw_pointer_derive raw_pointer_deriving drop_with_repr_extern fat_ptr_transmutes \
    deprecated_attr transmute_from_fn_item_types hr_lifetime_in_assoc_type inaccessible_extern_crate \
    super_or_self_in_global_path overlapping_inherent_impls illegal_floating_point_constant_pattern \
    illegal_struct_or_enum_constant_pattern lifetime_underscore extra_requirement_in_impl legacy_imports \
    coerce_never resolve_trait_on_defaulted_unit private_no_mangle_fns private_no_mangle_statics bad_repr \
    duplicate_matcher_binding_name incoherent_fundamental_impls legacy_constructor_visibility \
    legacy_directory_ownership safe_extern_statics parenthesized_params_in_types_and_modules \
    duplicate_macro_exports nested_impl_trait plugin_as_library unsupported_naked_functions \
    mutable_borrow_reservation_conflict const_err safe_packed_borrows unaligned_references private_in_public \
    invalid_alignment implied_bounds_entailment coinductive_overlap_in_coherence \
    illegal_floating_point_literal_pattern nontrivial_structural_match suspicious_auto_trait_impls \
    const_patterns_without_partial_eq indirect_structural_match deprecated_cfg_attr_crate_type_name \
    pointer_structural_match box_pointers byte_slice_in_packed_struct_with_derive \
    writes_through_immutable_pointer const_eval_mutable_ptr_in_final_value where_clauses_object_safety \
    cenum_impl_drop_cast ptr_cast_add_auto_to_object unsupported_fn_ptr_calling_conventions \
    undefined_naked_function_abi abi_unsupported_vector_types missing_fragment_specifier wasm_c_abi \
    soft_unstable inline_always_mismatching_target_features repr_transparent_external_private_fields \
    repr_transparent_non_zst_fields dependency_on_unit_never_type_fallback conflicting_repr_hints ";
fn among(list: &str, n: &str) -> bool {
    list.contains(&format!(" {n} "))
}

const _: () = assert!(NAMES.len() <= 128);
/// The names that some lints have now, where they are looked for.
const NOW: &[(&str, &str)] = &[
    ("single_use_lifetime", "single_use_lifetimes"),
    ("redundant_semicolon", "redundant_semicolons"),
    ("exceeding_bitshifts", "arithmetic_overflow"),
    ("overlapping_patterns", "overlapping_range_endpoints"),
    ("disjoint_capture_migration", "rust_2021_incompatible_closure_captures"),
    ("or_patterns_back_compat", "rust_2021_incompatible_or_patterns"),
    ("static_mut_ref", "static_mut_refs"),
    ("temporary_cstring_as_ptr", "dangling_pointers_from_temporaries"),
    ("elided_named_lifetimes", "mismatched_lifetime_syntaxes"),
    ("bare_trait_object", "bare_trait_objects"),
    ("unused_tuple_struct_fields", "dead_code"),
    ("elided_lifetime_in_path", "elided_lifetimes_in_paths"),
    ("unstable_name_collision", "unstable_name_collisions"),
    ("unused_doc_comment", "unused_doc_comments"),
    ("async_idents", "keyword_idents_2018"),
    ("non_fmt_panic", "non_fmt_panics"),
    ("fuzzy_provenance_casts", "implicit_provenance_casts"),
    ("lossy_provenance_casts", "implicit_provenance_casts"),
];
/// Why some lints are gone, in the words of rustc. Most of the others are errors now.
const WHY: &[(&str, &str)] = &[
    ("unknown_features", "replaced by an error"),
    ("negate_unsigned", "cast a signed value instead"),
    ("raw_pointer_derive", "using derive with raw pointers is ok"),
    ("raw_pointer_deriving", "using derive with raw pointers is ok"),
    ("drop_with_repr_extern", "drop flags have been removed"),
    ("deprecated_attr", "use `deprecated` instead"),
    ("transmute_from_fn_item_types", "always cast functions before transmuting them"),
    ("bad_repr", "replaced with a generic attribute input check"),
    ("plugin_as_library", "plugins have been deprecated and retired"),
    ("private_no_mangle_fns", "no longer a warning, `#[no_mangle]` functions always exported"),
    ("private_no_mangle_statics", "no longer a warning, `#[no_mangle]` statics always exported"),
    ("soft_unstable", "the general soft-unstable mechanism has been removed"),
    ("wasm_c_abi", "the wasm C ABI has been fixed"),
];
#[cold]
fn renamed(n: &str) -> String {
    format!("lint `{n}` has been renamed to `{}`", NOW.iter().find(|x| x.0 == n).map_or("", |x| x.1))
}
#[cold]
fn removed(n: &str) -> String {
    format!(
        "lint `{n}` has been removed: {}",
        WHY.iter()
            .find(|x| x.0 == n)
            .map_or("it is a hard error now, or no longer needed", |x| x.1)
    )
}
/// The lints of that name or group.
pub fn members(n: &str) -> Vec<u8> {
    let n = NOW.iter().find(|x| x.0 == n).map_or(n, |x| x.1);
    let of = |f: &dyn Fn(&(&str, u8, bool)) -> bool| {
        NAMES.iter().enumerate().filter(|x| f(x.1)).map(|x| x.0 as u8).collect()
    };
    match n {
        "unused" => of(&|x| x.2),
        "nonstandard_style" | "bad_style" => {
            of(&|x| matches!(x.0, "non_snake_case" | "non_upper_case_globals" | "non_camel_case_types"))
        }
        "keyword_idents" => of(&|x| x.0.starts_with(n)),
        "rust_2024_compatibility" => of(&|x| {
            matches!(
                x.0,
                "keyword_idents_2024"
                    | "static_mut_refs"
                    | "missing_unsafe_on_extern"
                    | "unsafe_attr_outside_unsafe"
                    | "rust_2024_prelude_collisions"
                    | "deprecated_safe_2024"
                    | "if_let_rescope"
                    | "unsafe_op_in_unsafe_fn"
            )
        }),
        "refining_impl_trait" => of(&|x| x.0.starts_with(n)),
        "rust_2018_idioms" => of(&|x| x.0 == "unused_extern_crates"),
        "future_incompatible" => of(&|x| {
            matches!(
                x.0,
                "unstable_imports"
                    | "ambiguous_panic_imports"
                    | "ambiguous_associated_items"
                    | "aligned_fields_in_packed"
                    | "macro_expanded_macro_exports_accessed_by_absolute_paths"
            )
        }),
        "let_underscore" => of(&|x| matches!(x.0, "let_underscore_drop" | "let_underscore_lock")),
        "unknown_or_malformed_diagnostic_attributes" => {
            of(&|x| matches!(x.0, "unknown_diagnostic_attributes" | "malformed_diagnostic_format_literals"))
        }
        "rust_2021_compatibility" => of(&|x| x.0.starts_with("rust_2021_incompatible")),
        "rust_2018_compatibility" => {
            of(&|x| matches!(x.0, "keyword_idents_2018" | "absolute_paths_not_starting_with_crate"))
        }
        _ => of(&|x| x.0 == n),
    }
}
/// In the tokens `a..b`, the lint has this level.
#[derive(Clone, Copy)]
struct Rule {
    a: u32,
    b: u32,
    lint: u8,
    lvl: u8,
    /// Where its name is.
    at: u32,
    /// `forbid` with a group.
    all: bool,
}
/// What the command line says, in its order.
#[derive(Clone, Default)]
pub struct Said {
    pub levels: Vec<(u8, String)>,
    /// `--cap-lints`
    pub cap: u8,
    /// `--warnings`: tell also what rustc tells without being asked.
    pub all: bool,
}
#[derive(Default)]
pub struct Lints {
    lib: bool,
    /// See advice.rs.
    pub deprecated: std::sync::OnceLock<Vec<(u32, u32, u32)>>,
    /// Is anything looked for?
    pub on: bool,
    /// Has the text been searched for levels?
    looked: bool,
    /// Was something found in an expansion? Then they are kept from there on, for its place and its level.
    hold: AtomicBool,
    /// What: a bit per lint.
    want: u128,
    /// These only warn, whatever is said of them.
    forced: u128,
    said: Vec<(u8, u8)>,
    cap: u8,
    all: bool,
    rules: Mutex<Vec<Rule>>,
    pub(crate) found: Mutex<Vec<(u32, u8, String)>>,
    /// What stands beside the marked place of some of them.
    labels: Mutex<Vec<(u32, u8, String)>>,
    /// The same in the middle of a token, and where that is.
    pub(crate) placed: Mutex<Vec<(u32, u8, String, Option<(&'static crate::load::File, usize)>)>>,
    pub facts: Mutex<Facts>,
}
/// Those of words.rs.
const WORDS: &[u8] = &[
    l::unused_macro_rules,
    l::missing_abi,
    l::missing_unsafe_on_extern,
    l::unsafe_attr_outside_unsafe,
    l::unused_lifetimes,
    l::single_use_lifetimes,
    l::keyword_idents_2018,
    l::keyword_idents_2024,
    l::absolute_paths_not_starting_with_crate,
    l::unused_attributes,
    l::unused_macros,
    l::unused_import_braces,
    l::non_ascii_idents,
    l::break_with_label_and_loop,
    l::ambiguous_negative_literals,
    l::drop_bounds,
    l::dyn_drop,
    l::meta_variable_misuse,
    l::invalid_doc_attributes,
    l::rust_2021_incompatible_or_patterns,
    l::closure_returning_async_block,
    l::ambiguous_derive_helpers,
    l::varargs_without_pattern,
    l::unknown_diagnostic_attributes,
    l::malformed_diagnostic_format_literals,
    l::c_void_returns,
];
/// Has an attribute with a level been read, 1, and has one been read in a body before anything was looked for, 2?
static SEEN: AtomicU8 = AtomicU8::new(0);
pub fn seen() {
    SEEN.fetch_or(1, Relaxed);
}
/// One that nobody had seen before the bodies: all begins again. Not if `start` has looked at them all, nor if none of
/// them asks for a lint that there is, as with `--cap-lints=allow` and `#![deny(clippy::all)]`.
pub fn late(g: &'static G) -> bool {
    !g.lint.on
        && !g.lint.looked
        && SEEN.load(Relaxed) & 1 != 0
        && SEEN.fetch_or(2, Relaxed) & 2 == 0
        && levels(g, false).iter().any(|r| r.lvl.min(g.lint.cap) >= WARN)
}

/// What the command line says.
pub static SAID: std::sync::OnceLock<Said> = std::sync::OnceLock::new();
impl Said {
    /// From the options and their values, in their order.
    pub fn new(l: &[(&str, &str)]) -> Said {
        let mut r = Said::default();
        for &(o, v) in l {
            let lvl = match o {
                "-A" | "--allow" => ALLOW,
                "-W" | "--warn" => WARN,
                "--force-warn" => FORCE,
                "-D" | "--deny" => DENY,
                "-F" | "--forbid" => FORBID,
                "--warnings" => {
                    r.all = true;
                    continue;
                }
                "--cap-lints" => {
                    r.cap = match v {
                        "allow" => ALLOW,
                        "warn" => WARN,
                        "deny" => DENY,
                        _ => FORBID,
                    };
                    continue;
                }
                _ => continue,
            };
            r.levels.extend(v.split(',').map(|n| (lvl, n.replace('-', "_"))));
        }
        r
    }
}
/// What `Fx` notes about the bodies that it reads.
#[derive(Default)]
pub struct Facts {
    /// Where the name last asked for by `bsym` is, and by the number of a variable where its name is.
    last: (u32, u32),
    names: Vec<u32>,
    /// By the place of the name of a variable: is it read, may it be changed?
    vars: HashMap<u32, u8>,
    /// Where values are assigned to it, by the same place.
    writes: HashMap<u32, Vec<u32>>,
    /// What the borrow checker knows, by the same place: does it have to be `mut`?
    muts: HashMap<u32, bool>,
    /// The outermost `unsafe` block around, or 0. By place: whether it is needed.
    pub block: u32,
    /// In the body of an `unsafe fn`, what needs a block is told, see `Fx::risky`.
    pub open: bool,
    blocks: std::cell::RefCell<HashMap<u32, bool>>,
    /// Statements and expressions that are never reached.
    dead: Vec<u32>,
    /// Operands that never give a value: where a `return` or the like begins, or a call ends.
    gone: Vec<u32>,
    /// Where a `return` begins whose operand never has a value.
    outer: Vec<u32>,
    /// Was something told that is not reached because of what ended last?
    pub told: bool,
    /// The fns called last, with the ends of the arguments; values that are not used but should be.
    calls: Vec<(u32, u32)>,
    unused: Vec<(u32, String)>,
    /// Statements that are only a path, and whether they drop a value.
    paths: Vec<(u32, bool)>,
    /// See exh.rs. The places of the nodes of patterns; arms, and those of a whole `match`; patterns that are never
    /// reached. Lets that are a condition by themselves, or have an `else`: where the pattern is, and whether it has no
    /// parts. Was there a branch on a constant? Where the last call of a method ends that gave the reference it was
    /// called for, and where its name is.
    pub lets: Vec<(u32, bool)>,
    pub folded: bool,
    pub same: (u32, u32),
    /// Where a field is named, by `.` or in `offset_of!`, with the struct it is of: by its `Adt::tok`.
    pub fields: Vec<(u32, u32)>,
    /// Where the name of a fn is that is called, and the fn; or that of a variable, and `NONE`.
    called: Vec<(u32, u32)>,
    /// Where a method is named, and the trait it was found in, or `NONE`.
    pub methods: Vec<(u32, u32)>,
    /// A union is made by a field of this name, and has others.
    pub filled: Vec<(u32, u32)>,
    pub at: Vec<u32>,
    pub arms: Vec<crate::fx::exh::Arm>,
    pub matches: Vec<crate::fx::exh::Arms>,
    idle: Vec<u32>,
}
const READ: u8 = 1;
const CHANGED: u8 = 2;
/// Of what kind is a variable that is named?
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// One of an enclosing body: the closure may be called again.
    Captured,
    /// A reference or pointer: what `*` finds is no part of it.
    Pointer,
    /// `+=` only reads and writes it, and calls nothing.
    Number,
    Other,
}
impl Facts {
    pub fn name(&mut self, q: u32, sym: u32) {
        self.last = (q, sym);
    }
    /// The variable with number `i` begins. If its name `sym` is not the last, the program does not name it.
    pub fn var(&mut self, i: usize, sym: u32) {
        if self.names.len() <= i {
            self.names.resize(i + 1, 0);
        }
        let (q, n) = std::mem::take(&mut self.last);
        self.names[i] = if n == sym { q } else { 0 };
        if self.names[i] != 0 {
            self.called.push((q, NONE));
            self.vars.entry(q).or_insert(0);
        }
    }
    /// Variable `i` is named at `q`.
    pub fn used(&mut self, g: &G, i: usize, q: u32, kind: Kind) {
        let owner = kind != Kind::Pointer;
        let Some(n) = self.names.get(i).filter(|n| **n != 0) else {
            return;
        };
        self.called.push((q, NONE));
        let prev = |mut p: u32| {
            p -= 1;
            while g.tok(p) & 63 == k::NTO {
                p -= 1;
            }
            g.tok(p)
        };
        let mut z = q + 1;
        while g.tok(z) & 63 == k::NTC {
            z += 1;
        }
        let next = g.tok(z);
        let written = match next & 63 {
            k::EQ => true,
            k::MULEQ..=k::OREQ => kind == Kind::Number,
            _ => false,
        };
        let begins = matches!(prev(q) & 63, k::SEMI | k::LC | k::RC | k::FATARROW);
        let to = written && begins && kind != Kind::Captured;
        if to {
            self.writes.entry(*n).or_default().push(q);
        }
        // Without the borrow checker, which knows better: a guess that has too many.
        let changed = g.bck == 0
            && (matches!(next & 63, k::EQ..=k::OREQ | k::DOT | k::LB | k::LP)
                || prev(q) == kw(s::MUT)
                || matches!(prev(q) & 63, k::LP)
                || written_to(g, q)
                || lent(g, q)
                || owner && g.tok(q - 1) == k::STAR && starred(g, q)
                || g.tok(q) == kw(s::SELF));
        // `*x = 1` changes what `x` refers to.
        let changed = changed
            && !(!owner && prev(q) == k::STAR && matches!(next & 63, k::EQ..=k::OREQ))
            && !(to && first_value(g, *n, q));
        *self.vars.entry(*n).or_insert(0) |= if to { 0 } else { READ } | if changed { CHANGED } else { 0 };
    }
    /// The borrow checker has seen the variable whose name is at `q`; `changed`: it has to be `mut`.
    pub fn checked(&mut self, q: u32, changed: bool) {
        *self.muts.entry(q).or_insert(false) |= changed;
    }
    /// An `unsafe` block at `q` begins. Returns what is around it.
    fn enter(&mut self, q: u32) -> u32 {
        self.blocks.get_mut().entry(q).or_insert(false);
        if self.block == 0 {
            std::mem::replace(&mut self.block, q)
        } else {
            self.block
        }
    }
    /// Something needs the `unsafe` block around it. Is there one?
    pub fn need(&self) -> bool {
        if self.block != 0 {
            self.blocks.borrow_mut().insert(self.block, true);
        }
        self.block != 0
    }
    /// Fn `f` is called, with arguments that end at `q`.
    pub fn call(&mut self, g: &G, f: usize, q: u32) {
        if g.tok(q) & 63 == k::RP {
            let mut name = open(g, q) - 1;
            if matches!(g.tok(name), k::GT | k::SHR) {
                name = crate::spans::open_angle(g, name) - 2;
            }
            if g.mine(name) && g.tok(name) & 63 == k::IDENT && g.tok(name) >> 6 == g.fns[f].name {
                self.called.push((name, f as u32));
            }
            if g.fns[f].ret == t::NEVER {
                self.leaves(g, q);
            }
            self.calls.push((f as u32, q));
        }
    }
    /// Node `i` of a pattern is made at `q`.
    pub fn node(&mut self, i: usize, q: u32) {
        self.at.truncate(i);
        self.at.resize(i, 0);
        self.at.push(q);
    }
    pub fn dead_pattern(&mut self, q: u32) {
        self.idle.push(q);
    }
    /// What is at `q` leaves. The arguments of a macro are looked at where they are written. What a procedural macro
    /// makes itself has the place of its name, a token that is another one and says nothing about what is around.
    pub fn leaves(&mut self, g: &G, q: u32) {
        let Some(p) = g.given(q).filter(|p| g.tok(*p) == g.tok(q)) else {
            return;
        };
        self.gone.push(p);
        self.told |= after(g, p).is_some() || in_format(g, p);
    }
    /// The operand of the `return` at `q` never has a value.
    pub fn outer(&mut self, q: u32) {
        if !self.told {
            self.told = true;
            self.outer.push(q);
        }
    }
    /// A statement begins at `q`; `never`: nothing comes there. Of all that is behind one end only the first is told.
    pub fn statement(&mut self, g: &G, q: u32, never: bool) {
        if !never {
            self.told = false;
        } else if !self.told && !g.item_at(q) {
            self.told = true;
            self.dead.push(q);
        }
    }
    /// The body is done, however often it was read.
    fn done(&mut self, g: &G) {
        let mut all = g.lint.facts.lock().unwrap();
        for (q, x) in self.vars.drain() {
            *all.vars.entry(q).or_insert(0) |= x;
        }
        for (q, mut l) in self.writes.drain() {
            all.writes.entry(q).or_default().append(&mut l);
        }
        for (q, x) in self.blocks.get_mut().drain() {
            *all.blocks.get_mut().entry(q).or_insert(false) |= x;
        }
        all.dead.append(&mut self.dead);
        all.gone.append(&mut self.gone);
        all.outer.append(&mut self.outer);
        all.unused.append(&mut self.unused);
        all.paths.append(&mut self.paths);
        all.idle.append(&mut self.idle);
        all.fields.append(&mut self.fields);
        all.called.append(&mut self.called);
        all.methods.append(&mut self.methods);
        all.filled.append(&mut self.filled);
        self.names.clear();
        self.block = 0;
    }
}

impl crate::fx::Fx<'_> {
    /// Fn `f` will be read; of the program, or of a library.
    #[cold]
    pub fn begin_facts(&mut self, f: usize) {
        self.lnt = if f >= self.g.base.fns as usize {
            Some(Default::default())
        } else {
            None
        };
        // All variables then go through `slow_var`.
        if self.lnt.is_some() {
            self.fast = 0;
        }
    }
    #[cold]
    pub fn end_facts(&mut self) {
        if let Some(mut l) = self.lnt.take() {
            l.done(self.g);
        }
    }
    /// The value of a statement whose `;` was just read is dropped.
    #[cold]
    #[inline(never)]
    pub fn unused_value(&mut self, e: crate::fx::E) {
        let g = self.g;
        let z = if g.tok(self.p - 1) == k::SEMI {
            self.p - 2
        } else {
            self.p - 1
        };
        let l = self.lnt.as_mut().unwrap();
        while l.calls.last().is_some_and(|c| c.1 > z) {
            l.calls.pop();
        }
        let f = l.calls.last().filter(|c| c.1 == z).map(|c| c.0);
        let t = self.norm(e.ty(), true);
        if t == t::NEVER {
            return;
        }
        let a = begins(g, z);
        if g.tok(z + 1) == k::SEMI
            && (a..=z).all(|q| matches!(g.tok(q) & 63, k::IDENT | k::PATH) || g.tok(q) == kw(s::SELF))
        {
            let drops = self.nd(t);
            self.lnt.as_mut().unwrap().paths.push((a, drops));
        }
        let what = self
            .needs_use(t, false)
            .map(|n| format!("unused {n} that must be used"))
            .or_else(|| {
                // With an impl the trait says it.
                f.map(|f| crate::dead::in_trait(g, f).unwrap_or(f))
                    .filter(|f| *f >= NBF && crate::collect::fn_attr(g, *f, "must_use").is_some())
                    .map(|f| format!("unused return value of `{}` that must be used", g.name(g.fns[f as usize].name)))
            });
        // An assignment: what is called last gives the value that is assigned.
        if assigns(g, a, z) {
            return;
        }
        let what = what.or_else(|| {
            if matches!(g.tok(z) & 63, k::RC) {
                None
            } else {
                operation(g, a, z)
            }
            .map(|o| format!("unused {o} that must be used"))
        });
        if let Some(m) = what {
            // What a macro of a library has written stays there: nobody is told of it.
            let w = g.written(a);
            if g.mine(w) && !crate::mac::in_prelude(w) {
                self.lnt.as_mut().unwrap().unused.push((g.srcpos(a), m));
            }
        }
    }
    /// Is the type `t` one whose values must be used? Says what it is, or what they are if there are several.
    fn needs_use(&self, t: Ty, many: bool) -> Option<String> {
        let g = self.g;
        let s = if many { "s" } else { "" };
        if let Some(a) = self.adt_of(t) {
            let known = t & LOCAL == 0;
            if known && g.is_box(t) {
                return self.needs_use(g.boxed(t), many).map(|n| format!("boxed {n}"));
            }
            let args = if let Tk::App(_, p, n) = if known { g.tys[t as usize] } else { Tk::Prim } {
                g.tylist.slice(p as usize, n as usize)
            } else {
                &[]
            };
            let a = &g.adts[a as usize];
            if g.name(a.name) == "Pin" && args.len() == 1 && !g.mine(a.tok) {
                return self.needs_use(args[0], many).map(|n| format!("pinned {n}"));
            }
            let mut q = a.tok;
            while q > 1 && !matches!(g.tok(q), x if x == kw(s::STRUCT) || x == kw(s::ENUM) || x == crate::lex::UNI) {
                q -= 1;
            }
            crate::collect::item_attr(g, q, "must_use")?;
            // Nothing can be wrong, and nothing is lost.
            if let [first, second] = *args {
                let (value, other) = match g.name(a.name) {
                    "Result" => (first, second),
                    "ControlFlow" => (second, first),
                    _ => (first, t::UNIT),
                };
                if self.no_value(other) {
                    return self.needs_use(value, many);
                }
            }
            return Some(format!("`{}`", g.name(a.name)));
        }
        if t & LOCAL != 0 || mods(t) != 0 {
            return None;
        }
        match g.tys[t as usize] {
            Tk::Tuple(a, n) => (0..n).find_map(|i| {
                self.needs_use(g.tylist[(a + i) as usize], many)
                    .map(|x| format!("{x} in tuple element {i}"))
            }),
            Tk::Array(e, n) if n != 0 => self.needs_use(e, true).map(|n| format!("array{s} of {n}")),
            Tk::Closure(..) if g.coro(t).is_none() => Some(format!("closure{s}")),
            Tk::Closure(c, _) => {
                let tr = g.lang[crate::glob::G::flow_tr(g.clos[c as usize].kind) as usize];
                self.trait_to_use(&[Bound { tr, args: t }])
                    .map(|n| format!("implementer{s} of `{n}`"))
            }
            Tk::Proj(it, _) => {
                let x = g.atys[it as usize];
                let mut l = g.bounds.slice(x.b0 as usize, x.nb as usize).to_vec();
                g.supers(&mut l);
                // Not what holds for the associated types of its trait.
                l.retain(|b| {
                    b.tr & BIND == 0 && {
                        let me = g.trargs(b.tr, &b.args)[0];
                        mods(me) == 0 && !matches!(g.tys[me as usize], Tk::Proj(other, _) if other != it)
                    }
                });
                self.trait_to_use(&l).map(|n| format!("implementer{s} of `{n}`"))
            }
            Tk::Dyn(..) => {
                let b = g.dyn_ref(t, t)?;
                self.trait_to_use(&[b]).map(|n| format!("`{n}` trait object{s}"))
            }
            _ => None,
        }
    }
    /// The first trait in `bounds` that is `#[must_use]`.
    fn trait_to_use(&self, bounds: &[Bound]) -> Option<&str> {
        let g = self.g;
        bounds.iter().filter(|b| b.tr & BIND == 0).find_map(|b| {
            let x = &g.traits[b.tr as usize];
            let mut q = x.tok;
            while q > 1 && g.tok(q) != kw(s::TRAIT) {
                q -= 1;
            }
            crate::collect::item_attr(g, q, "must_use").map(|_| g.name(x.name))
        })
    }
    fn no_value(&self, t: Ty) -> bool {
        t == t::NEVER
            || t & LOCAL == 0
                && mods(t) == 0
                && matches!(self.g.tys[t as usize], Tk::Enum(a) if self.g.adts[a as usize].nvariants == 0)
    }
    /// `let` with the pattern `pat..eq` and without a type gets a value of type `t`.
    #[cold]
    pub fn unit_let(&self, pat: u32, eq: u32, t: Ty) {
        let g = self.g;
        let empty = |q: u32| g.tok(q) & 63 == k::LP && g.tok(q + 1) & 63 == k::RP;
        if !g.lint.wants(l::unit_bindings)
            || pat >= X0
            || empty(pat)
            || empty(eq + 1) && g.tok(eq + 3) == k::SEMI
            || self.norm(t, true) != t::UNIT
        {
            return;
        }
        g.lint.note(g, pat, l::unit_bindings, "binding has unit type `()`".into());
    }
    /// The constant whose name is at `q` stands for a pattern, where a name of small letters looks like a variable.
    #[cold]
    pub fn constant_as_pattern(&self, q: u32) {
        let g = self.g;
        let Some(n) = g.name_at(q) else { return };
        if g.tok(q - 1) != k::PATH && g.tok(q + 1) != k::PATH && n.chars().any(char::is_lowercase) {
            g.lint.note(
                g,
                q,
                l::non_upper_case_globals,
                format!("constant in pattern `{n}` should have an upper case name"),
            );
        }
    }
    /// An `unsafe` block at the cursor.
    #[cold]
    pub fn noted_unsafe(&mut self, want: Ty, dst: crate::fx::Dst) -> crate::fx::E {
        let old = self.lnt.as_mut().unwrap().enter(self.p - 1);
        // Also in an `unsafe fn`, what needs the block says so.
        let uns = std::mem::replace(&mut self.uns, false);
        let e = self.block(want, dst);
        self.uns = uns;
        if let Some(l) = &mut self.lnt {
            l.block = old;
        }
        e
    }
}
impl Lints {
    /// Notes that lint `l` found something at `q`.
    pub fn note(&self, g: &G, q: u32, l: u8, m: String) {
        if q >= X0 {
            // In a body of a library that is made for this program. Nobody is told of it, and its place says nothing
            // once the next body is read: only the expansions in bodies of the program stay.
            // (What is deprecated is told also if a macro of another crate names it.)
            if l != l::deprecated && !g.mine(g.written(q)) {
                return;
            }
            self.hold.store(true, Relaxed);
        }
        self.found.lock().unwrap().push((q, l, m));
    }
    /// The same, with a label for the place.
    #[cold]
    pub fn note_labelled(&self, g: &G, q: u32, l: u8, m: String, label: String) {
        self.labels.lock().unwrap().push((q, l, label));
        self.note(g, q, l, m);
    }
    /// Are the expansions in bodies looked at once all are read?
    #[inline]
    pub fn keeps(&self) -> bool {
        self.on || self.hold.load(Relaxed)
    }
    pub fn wants(&self, l: u8) -> bool {
        self.want >> l & 1 != 0
    }
    /// The same, also for a constant that has its value before it is known what is looked for: then, whether anything
    /// may be.
    #[cold]
    pub fn may_want(&self, l: u8) -> bool {
        self.wants(l)
            || !self.looked && (SEEN.load(Relaxed) != 0 || SAID.get().is_some_and(|s| s.all || !s.levels.is_empty()))
    }
    fn wanted(&mut self, l: u8, lvl: u8) {
        if lvl < WARN {
            return;
        }
        self.want |= 1u128 << l;
        if l == l::warnings && lvl > WARN {
            for (i, n) in NAMES.iter().enumerate() {
                if n.1 == WARN {
                    self.want |= 1u128 << i;
                }
            }
        }
    }
}
/// Looks for the levels that attributes give, before bodies are read.
/// `lib`: the crate is a library.
pub fn start(g: &'static G, lib: bool) {
    let Some(said) = SAID.get() else { return };
    let lint = g.lint.get_mut();
    // What was found before the bodies stays.
    *lint = Lints {
        lib,
        found: std::mem::take(&mut lint.found),
        cap: if said.cap == 0 { FORBID } else { said.cap },
        all: said.all,
        ..Default::default()
    };
    if g.edition_of(g.base.tok) >= "2024" {
        lint.said.push((l::unsafe_op_in_unsafe_fn, WARN));
        lint.wanted(l::unsafe_op_in_unsafe_fn, WARN);
    }
    for (lvl, n) in &said.levels {
        let n = n.replace('-', "_");
        for l in members(&n) {
            if *lvl == FORCE {
                lint.forced |= 1u128 << l;
            } else {
                lint.said.push((l, *lvl));
            }
            lint.wanted(l, *lvl);
        }
        if *lvl != ALLOW && among(REMOVED, &n) {
            lint.found
                .get_mut()
                .unwrap()
                .push((0, l::renamed_and_removed_lints, removed(&n)));
        }
        if *lvl != ALLOW && among(RENAMED, &n) {
            lint.found
                .get_mut()
                .unwrap()
                .push((0, l::renamed_and_removed_lints, renamed(&n)));
        }
        if !n.contains("::")
            && ![RENAMED, REMOVED, OTHERS].iter().any(|l| among(l, &n))
            && !NAMES.iter().any(|x| x.0 == n)
        {
            lint.found
                .get_mut()
                .unwrap()
                .push((0, l::unknown_lints, format!("unknown lint: `{n}`")));
        }
    }
    // Of a crate that cargo has from elsewhere only what is forced can be told. Cargo forces this one for most crates.
    // It needs nothing of what the others do. Nor does the other: only the bodies of unsafe fns are asked.
    let only = 1u128 << l::unused_crate_dependencies;
    let few = only | 1u128 << l::unsafe_op_in_unsafe_fn;
    if said.cap == ALLOW {
        lint.want &= lint.forced;
        lint.on = lint.want & !few != 0;
        if lint.want & only != 0 {
            unused_crates(g);
        }
        return;
    }
    if !said
        .levels
        .iter()
        .any(|x| x.0 >= WARN && x.1.replace('-', "_") != "unused_crate_dependencies")
        && SEEN.load(Relaxed) == 0
        && !said.all
    {
        lint.want &= only;
        if lint.want != 0 {
            unused_crates(g);
        }
        return;
    }
    if said.all {
        for (i, n) in NAMES.iter().enumerate() {
            if n.1 == WARN {
                lint.want |= 1u128 << i;
            }
        }
    }
    lint.looked = true;
    let l = levels(g, false);
    for r in &l {
        lint.wanted(r.lint, r.lvl);
    }
    lint.rules = Mutex::new(l);
    lint.on = lint.want & !few != 0;
    if lint.wants(l::unused_crate_dependencies) {
        unused_crates(g);
    }
}
/// Crates given with `--extern nounused:NAME=FILE`: that nothing names them is no lint.
pub static SILENT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
/// The crates that the command line gives and no token of the program names.
#[cold]
fn unused_crates(g: &G) {
    let own = g.crates.last().unwrap();
    let silent = |n: &str| {
        n.starts_with('<')
            || matches!(n, "core" | "alloc" | "std" | "test" | "proc_macro")
            || SILENT.get().is_some_and(|l| l.iter().any(|x| x == n))
    };
    let asked: Vec<(&str, Option<u32>)> = own
        .externs
        .iter()
        .map(|(n, _)| &n[..])
        .filter(|n| !silent(n))
        .map(|n| (n, g.syms.find(n)))
        .collect();
    // The program is read once for all of them, as there may be hundreds, and mostly not to its end.
    let mut missing: std::collections::HashSet<u32> = asked.iter().filter_map(|x| x.1).collect();
    // Which names may be one of them, by their last bits: quicker than the set.
    let mut may = [false; 4096];
    for s in &missing {
        may[*s as usize & 4095] = true;
    }
    for q in regions(g, true).iter().flat_map(|r| r.0..r.1) {
        if missing.is_empty() {
            break;
        }
        let t = g.tok(q);
        if t & 63 == k::IDENT && may[(t >> 6) as usize & 4095] {
            missing.remove(&(t >> 6));
        }
    }
    for (n, s) in asked {
        if s.is_none_or(|s| missing.contains(&s)) {
            g.lint.note(
                g,
                own.tok,
                l::unused_crate_dependencies,
                format!("extern crate `{n}` is unused in crate `{}`", own.name),
            );
        }
    }
}
/// The end of the group that opens at `q`, also of one that ends in another chunk.
pub fn close(g: &G, q: u32) -> u32 {
    if g.tok(q) >> 6 != 0 {
        return q + (g.tok(q) >> 6);
    }
    let (mut d, mut p) = (0, q);
    loop {
        let t = g.tok(p);
        match t & 63 {
            k::LP | k::LB | k::LC | k::NTO if t >> 6 != 0 => p += t >> 6,
            k::LP | k::LB | k::LC => d += 1,
            k::RP | k::RB | k::RC => {
                d -= 1;
                if d == 0 {
                    return p;
                }
            }
            k::EOF => return p,
            k::GAP => {
                p += t >> 6;
                continue;
            }
            _ => {}
        }
        p += 1;
    }
}
/// The tokens of the program: of each file, and with `made` what macros have made.
pub fn regions(g: &G, made: bool) -> Vec<(u32, u32)> {
    let mut l: Vec<(u32, u32)> = vec![];
    // `all`: also those that macros name.
    for c in g.files.own().into_iter().filter(|c| c.file.items()) {
        match l.last_mut() {
            Some(x) if g.cut(x.0).is_some_and(|b| std::ptr::eq(b.file, c.file)) => x.1 = c.base + c.n,
            _ => l.push((c.base, c.base + c.n)),
        }
    }
    // `#![cfg(..)]` at the start may cut out the whole file.
    l.retain(|x| guard(|| crate::collect::inner(g, x.0).1 & crate::attr::OFF == 0).unwrap_or(true));
    if made {
        l.push((g.base.xtok, g.mac.xnext.0.load(Relaxed) as u32));
    }
    l
}
/// `skip_angles`, for tokens that macros have made: there may be a piece that was given up half way, and it is no
/// error.
pub fn angles(g: &G, q: u32) -> u32 {
    guard(|| g.skip_angles(q)).unwrap_or(q + 1)
}
/// Is there one of the pairs at `q` that an expansion begins with, see `X::begin`? They are no tokens.
pub fn context(g: &G, q: u32) -> bool {
    if q < X0 || g.tok(q + 1) & 63 != 63 {
        return false;
    }
    // The first of a pair is where the call is, a number that may end in 63 too: then the pair begins there. Pairs of
    // one expansion have the same number.
    g.tok(q + 2) & 63 != 63 || g.tok(q + 2) == g.tok(q)
}
/// Is there a `{` at `q` with `#![cfg(..)]` behind it that cuts out all of it?
pub fn hollow(g: &G, q: u32) -> bool {
    g.tok(q + 1) == k::HASH && g.tok(q + 2) == k::BANG && guard(|| crate::collect::hollow(g, q)).unwrap_or(false)
}
/// Is `#[test]` among the attributes at `q`? Without `--test` such a fn is not there.
fn is_test(g: &G, mut q: u32) -> bool {
    while g.tok(q) == k::HASH && g.tok(q + 1) & 63 == k::LB {
        if g.tok(q + 3) & 63 == k::RB && matches!(g.name_at(q + 2), Some("test" | "bench")) {
            return true;
        }
        q = close(g, q + 1) + 1;
    }
    false
}
/// If the attributes at `q` cut out what is behind them: where that ends. Not only in bodies.
pub fn cut_out(g: &G, q: u32, end: u32) -> Option<u32> {
    let cut = guard(|| crate::collect::cut_from(g, q)).ok()?.is_some();
    if !cut && (*g.testing || !is_test(g, q)) {
        return None;
    }
    // This may read all that is left of a file, so it is not asked for an item.
    let e = || {
        if cut {
            guard(|| crate::collect::cut_out(g, q, end)).ok().flatten()
        } else {
            Some(end)
        }
    };
    let mut z = q;
    while g.tok(z) == k::HASH && g.tok(z + 1) & 63 == k::LB {
        z = close(g, z + 1) + 1;
    }
    if g.tok(z) & 63 == k::MACID && g.tok(z + 1) == k::BANG {
        let p = crate::collect::call_group(g, z);
        if g.tok(p) & 63 == k::LC {
            return Some(close(g, p) + 1);
        }
    }
    // `pub` may also begin a field.
    let mut p = z;
    if g.tok(p) == kw(s::PUB) {
        p += 1;
        if g.tok(p) & 63 == k::LP {
            p = close(g, p) + 1;
        }
    }
    if g.tok(p) == kw(s::PUB)
        || !g.item_at(p) && !matches!(g.tok(p), t if t == kw(s::UNSAFE) || t == kw(s::ASYNC))
        || g.tok(p) == kw(s::UNSAFE) && g.tok(p + 1) & 63 == k::LC
    {
        return e();
    }
    guard(|| g.skip_item(z)).ok().or_else(e)
}
/// Where what the attributes before `q` belong to ends.
pub fn extent(g: &G, q: u32, end: u32) -> u32 {
    let (mut a, mut d, item) = (q, 0, g.item_at(q));
    let semi = item && {
        let mut p = q;
        while matches!(g.tok(p) & 63, k::KW | k::LP) && (g.tok(p) == kw(s::PUB) || g.tok(p) & 63 == k::LP) {
            p = if g.tok(p) & 63 == k::LP { close(g, p) } else { p } + 1;
        }
        let t = g.tok(p);
        t == kw(s::USE) || t == kw(s::STATIC) || t == kw(s::TYPE) || t == kw(s::CONST) && !g.const_fn(p)
    };
    while a < end {
        let t = g.tok(a);
        match t & 63 {
            k::COMMA if d <= 0 && !item => return a,
            k::SEMI => return a + 1,
            k::RP | k::RB | k::RC => return a,
            k::LC => {
                a = close(g, a);
                let n = g.tok(a + 1);
                if item && !semi && d <= 0
                    || !item
                        && !matches!(n & 63, k::DOT | k::COMMA | k::SEMI | k::RP | k::RB | k::RC | k::ODD | k::FATARROW)
                        && n != kw(s::ELSE)
                {
                    return a + 1;
                }
            }
            k::LP | k::LB | k::NTO => a = close(g, a),
            k::GAP => {
                a += t >> 6;
                continue;
            }
            k::LT => d += 1,
            k::SHL => d += 2,
            k::GT => d -= 1,
            k::SHR => d -= 2,
            _ => {}
        }
        a += 1;
    }
    end
}
/// Where the item begins whose body opens at `q`, behind its attributes.
pub fn head(g: &G, mut q: u32) -> u32 {
    loop {
        match g.tok(q - 1) & 63 {
            k::SEMI | k::LC | k::RC | k::EOF | k::GAP => return q,
            k::RP | k::RB => {
                let a = open(g, q - 1);
                if g.tok(a - 1) == k::HASH || g.tok(a - 1) == k::BANG && g.tok(a - 2) == k::HASH {
                    return q;
                }
                q = a;
            }
            _ => q -= 1,
        }
    }
}
/// The levels in the attributes of the program, or in those that macros have made.
fn levels(g: &'static G, made: bool) -> Vec<Rule> {
    let mut l = vec![];
    for (a, b) in if made {
        regions(g, true).split_off(regions(g, false).len())
    } else {
        regions(g, false)
    } {
        // Groups that are open, with their ends.
        let (mut up, mut q) = (vec![(a, b)], a);
        while q < b {
            if context(g, q) {
                q += 2;
                continue;
            }
            let t = g.tok(q);
            while up.len() > 1 && up.last().unwrap().1 <= q {
                up.pop();
            }
            match t & 63 {
                k::GAP => {
                    q += t >> 6;
                    continue;
                }
                k::LC if hollow(g, q) => {
                    q = close(g, q) + 1;
                    continue;
                }
                k::LP | k::LB | k::LC => {
                    let e = close(g, q);
                    up.push((q, e));
                }
                k::MACID if t >> 6 == s::MACRO_RULES && g.tok(q + 1) == k::BANG => {
                    q = close(g, crate::collect::call_group(g, q)) + 1;
                    continue;
                }
                k::HASH if g.tok(q + 1) & 63 == k::LB => {
                    // An expression with attributes in the arguments of a macro may be anything.
                    if let Some(e) = cut_out(g, q, up.last().unwrap().1) {
                        q = e.max(q + 1);
                        continue;
                    }
                    let mut z = q;
                    while g.tok(z) == k::HASH && g.tok(z + 1) & 63 == k::LB {
                        z = close(g, z + 1) + 1;
                    }
                    let mut e = 0;
                    let known = !up[1..]
                        .iter()
                        .any(|x| g.tok(x.0 - 1) == k::BANG && g.tok(x.0 - 2) & 63 == k::MACID);
                    while q < z {
                        let c = close(g, q + 1);
                        let n = l.len();
                        let _ = guard(|| attr(g, q + 2, c, known, &mut l));
                        if l.len() > n {
                            if e == 0 {
                                e = extent(g, z, up.last().unwrap().1);
                            }
                            for r in &mut l[n..] {
                                (r.a, r.b) = (q, e);
                            }
                        }
                        q = c + 1;
                    }
                    continue;
                }
                k::HASH if g.tok(q + 1) == k::BANG && g.tok(q + 2) & 63 == k::LB => {
                    let (c, n) = (close(g, q + 2), l.len());
                    let _ = guard(|| attr(g, q + 3, c, true, &mut l));
                    let x = *up.last().unwrap();
                    let from = if x.0 == a { a } else { head(g, x.0) };
                    for r in &mut l[n..] {
                        (r.a, r.b) = (from, x.1);
                    }
                    q = c + 1;
                    continue;
                }
                _ => {}
            }
            q += 1;
        }
    }
    l
}
/// The levels in the attribute at `p..end`. Not in the arguments of a macro, `known`, it must name lints that there
/// are.
fn attr(g: &G, p: u32, end: u32, known: bool, l: &mut Vec<Rule>) {
    if g.tok(p) == tok(k::IDENT, s::CFG_ATTR) {
        return crate::collect::each_cfg_attr(g, p, |a, e| attr(g, a, e, known, l));
    }
    if g.tok(p) & 63 != k::IDENT || g.tok(p + 1) & 63 != k::LP {
        return;
    }
    let lvl = match g.name(g.tok(p) >> 6) {
        "allow" | "expect" => ALLOW,
        "warn" => WARN,
        "deny" => DENY,
        "forbid" => FORBID,
        _ => return,
    };
    let mut q = p + 2;
    while q < end - 1 {
        if g.tok(q) & 63 == k::IDENT && g.tok(q + 1) != k::PATH && g.tok(q + 1) != k::EQ {
            let n = g.name(g.tok(q) >> 6);
            // To forbid a group forbids nothing that says otherwise further in.
            let m = members(n);
            let one = m.len() == 1 && NAMES[m[0] as usize].0 == n;
            l.extend(m.iter().map(|x| Rule {
                a: 0,
                b: 0,
                lint: *x,
                lvl: if one { lvl } else { lvl.min(DENY) },
                at: q,
                all: !one && lvl == FORBID || lvl == FORBID && *x == l::warnings,
            }));
            let say = |l, m| g.lint.get_mut().found.get_mut().unwrap().push((q, l, m));
            if q >= X0 || !known {
            } else if among(RENAMED, n) {
                say(l::renamed_and_removed_lints, renamed(n))
            } else if among(REMOVED, n) {
                say(l::renamed_and_removed_lints, removed(n))
            } else if !NAMES.iter().any(|x| x.0 == n) && !among(OTHERS, n) {
                say(l::unknown_lints, format!("unknown lint: `{n}`"))
            }
        }
        while q < end - 1 && g.tok(q) != k::COMMA {
            q += 1;
        }
        q += 1;
    }
}
impl G {
    /// Was the token at `q` made by a macro that is a program, or by one of the compiler, and not taken from any text?
    /// Nobody can mend that where it is called.
    fn by_program(&self, mut q: u32) -> bool {
        while q >= X0 {
            let w = self.sidew(q);
            if w & CTX != 0 && self.sidew((w & !CTX) + 1) & !crate::mac::INNER == 0 {
                return true;
            }
            // With the place of the call, where another token is: only of brackets the rest of the word may differ.
            if w & CTX == 0 {
                let (t, o) = (self.tok(q), self.tok(w));
                if t & 63 != o & 63 || matches!(t & 63, k::IDENT | k::KW) && t != o {
                    return true;
                }
            }
            q = self.writer(q);
        }
        false
    }
    /// The level of lint `l` at `q`, 0 if nothing says it, and the name in the attribute that does, or 0.
    fn said(&self, rules: &[Rule], l: u8, mut q: u32) -> (u8, u32) {
        if self.lint.forced >> l & 1 != 0 {
            return (WARN, 0);
        }
        let mut hard = (0, 0);
        let mut r = (0, 0);
        loop {
            let mut a = 0;
            let mut near = (0, 0);
            for x in rules {
                if x.lint == l && x.a <= q && q < x.b {
                    if x.a >= a {
                        (a, near) = (x.a, (x.lvl, x.at));
                    }
                    if x.lvl == FORBID {
                        hard = (FORBID, x.at);
                    }
                }
            }
            if r.0 == 0 {
                r = near;
            }
            // To the call that made it, or the `mod` that names the file.
            // What counts is what it is within, not who wrote it: another macro may pass it on.
            if q >= X0 {
                let call = self.head_of(q).map_or(0, |h| self.tok(h));
                let w = self.sidew(q);
                q = if call != 0 && call < q {
                    call
                } else if w & CTX == 0 {
                    w
                } else {
                    self.tok(w & !CTX)
                };
                continue;
            }
            let Some(c) = self.cut(q) else { break };
            q = if c.file.at != 0 { c.file.at } else { c.file.by };
            if q == 0 {
                break;
            }
        }
        for x in &self.lint.said {
            if x.0 == l {
                if x.1 == FORBID {
                    hard = (FORBID, 0);
                }
            }
        }
        if hard.0 != 0 {
            return hard;
        }
        if r.0 == 0 {
            r.0 = self.lint.said.iter().rev().find(|x| x.0 == l).map_or(0, |x| x.1);
        }
        r
    }
}
/// What was found, where it is not allowed: messages, and whether each is an error.
pub fn finish(g: &'static G) -> Vec<(CompileError, bool)> {
    let lint = &g.lint;
    let mut found = std::mem::take(&mut *lint.found.lock().unwrap());
    let turned = if crate::load::TURNED.load(Relaxed) {
        crate::load::turned(g)
    } else {
        vec![]
    };
    if !lint.on && found.is_empty() && turned.is_empty() {
        return vec![];
    }
    let mut rules = lint.rules.lock().unwrap();
    // What is denied without being asked for may be all that was found: then the levels matter only now.
    if !lint.on && !lint.looked {
        rules.extend(levels(g, false));
    }
    rules.extend(levels(g, true));
    if lint.on {
        asked(g, &rules, &mut found);
    }
    // Mostly not what a macro of another crate writes; `deprecated` counts there, too.
    let ours = |q: u32, l: u8| {
        g.mine(q)
            && !crate::mac::in_prelude(g.written(q))
            && (l == l::deprecated || !g.by_program(q) && g.mine(g.written(q)))
    };
    found.retain(|x| (lint.wants(x.1) || NAMES[x.1 as usize].1 == DENY) && (x.0 == 0 || ours(x.0, x.1)));
    found.sort_by_key(|x| (g.order(g.srcpos(x.0)), x.0, x.1));
    // What a macro made several times is said once. Two places in one expansion may also be two in the macro; to know
    // that takes another expansion.
    let mut looks = 0..100;
    let mut apart = |a: u32, b: u32| {
        a >= X0
            && b >= X0
            && a != b
            && g.sidew(a) == g.sidew(b)
            && looks.next().is_some()
            && crate::glob::guard(|| g.text_of(a) != g.text_of(b)).unwrap_or(false)
    };
    found.dedup_by(|x, y| x.1 == y.1 && g.srcpos(x.0) == g.srcpos(y.0) && x.2 == y.2 && !apart(x.0, y.0));
    let mut r = vec![];
    let named = |l: u8, msg: String| format!("{msg} [{}]", NAMES[l as usize].0);
    // Where a level is said nowhere the usual one holds, and what warns then is only told if all is asked for.
    let level = |l: u8, tk: u32| {
        if lint.forced >> l & 1 != 0 {
            return (WARN, Cause::Forced);
        }
        let (mut lvl, mut at) = g.said(&rules, l, tk);
        let mut cause = if at == 0 { Cause::Option } else { Cause::Attribute(at) };
        let plain = lvl == 0;
        if plain {
            lvl = NAMES[l as usize].1;
            cause = Cause::Usual;
        }
        if lvl == WARN && l != l::forbidden_lint_groups {
            let w = g.said(&rules, l::warnings, tk);
            if w.0 != 0 {
                (lvl, at) = w;
                cause = if at == 0 { Cause::Option } else { Cause::Attribute(at) };
            } else if plain && !lint.all {
                return (ALLOW, cause);
            }
        }
        (lvl.min(if lint.cap == 0 { FORBID } else { lint.cap }), cause)
    };
    if crate::opts::EXTERNS.load(Relaxed) && found.iter().any(|x| x.1 == l::unused_crate_dependencies) {
        let names: Vec<String> = found
            .iter()
            .filter(|x| x.1 == l::unused_crate_dependencies)
            .filter_map(|x| x.2.split('`').nth(1))
            .map(|n| n.into())
            .collect();
        let lvl = level(l::unused_crate_dependencies, g.crates.last().unwrap().tok).0;
        let how = if lint.forced >> l::unused_crate_dependencies & 1 != 0 {
            "force-warn"
        } else {
            match lvl {
                WARN => "warn",
                DENY => "deny",
                _ => "forbid",
            }
        };
        if lvl >= WARN {
            crate::opts::unused(how, &names);
        }
        found.retain(|x| x.1 != l::unused_crate_dependencies);
    }
    let labels = std::mem::take(&mut *lint.labels.lock().unwrap());
    for (tk, l, msg) in found {
        let (lvl, cause) = level(l, tk);
        if lvl >= WARN {
            let mut error = CompileError::new(tk, named(l, msg));
            if let Some(label) = labels.iter().find(|x| (x.0, x.1) == (tk, l)) {
                error = error.label(label.2.clone());
            }
            r.push((explained(g, error, l, lvl, cause), lvl > WARN));
        }
    }
    for (tk, l, msg, at) in std::mem::take(&mut *lint.placed.lock().unwrap()) {
        let (lvl, cause) = level(l, tk);
        if lvl >= WARN {
            let e = CompileError { at, ..CompileError::new(if at.is_some() { 0 } else { tk }, named(l, msg)) };
            r.push((explained(g, e, l, lvl, cause), lvl > WARN));
        }
    }
    for (tk, l, at) in turned {
        let (lvl, cause) = level(l, tk);
        if lvl >= WARN {
            let e =
                CompileError::at(at, named(l, "unicode codepoint changing visible direction of text present".into()));
            r.push((explained(g, e, l, lvl, cause), lvl > WARN));
        }
    }
    r
}
/// Attributes that allow what one around them forbids with the name of a group: for now that holds.
fn overruled(g: &G, rules: &[Rule], found: &mut Vec<(u32, u8, String)>) {
    for f in rules.iter().filter(|x| x.all) {
        for r in rules
            .iter()
            .filter(|x| x.lvl < DENY && x.at != f.at && x.a >= f.a && x.b <= f.b)
        {
            if r.lint != f.lint && (f.lint != l::warnings || NAMES[r.lint as usize].1 != WARN) {
                continue;
            }
            let how = if r.lvl == ALLOW { "allow" } else { "warn" };
            found.push((
                r.at,
                l::forbidden_lint_groups,
                format!("{how}({}) incompatible with previous forbid", g.name(g.tok(r.at) >> 6)),
            ));
        }
    }
}
/// The variant of enum `a` that is more than three times as large as the next.
fn large_variant(g: &G, a: u32) -> Option<(u32, u8, String)> {
    let ad = &g.adts[a as usize];
    if !ad.is_enum() || ad.np != 0 || ad.nvariants < 2 {
        return None;
    }
    let tag = g.enc(ad.ty);
    if tag.one != NONE {
        return None;
    }
    let end = |v: &Variant| {
        (0..v.nfields)
            .map(|i| g.field_off(ad.ty, v.fields + i) + g.layout(g.fields[(v.fields + i) as usize].ty).size as u64)
            .max()
            .unwrap_or(0)
    };
    let mut sizes: Vec<(u64, u32)> = (ad.variants..ad.variants + ad.nvariants)
        .map(|v| (end(&g.variants[v as usize]).saturating_sub(1 << (tag.kind & 3)), v))
        .collect();
    sizes.sort_by_key(|x| std::cmp::Reverse(x.0));
    let (largest, v) = sizes[0];
    if sizes[1].0 == 0 || largest <= 3 * sizes[1].0 {
        return None;
    }
    let name = g.variants[v as usize].name;
    let q = (ad.tok..extent(g, ad.tok, u32::MAX))
        .find(|q| g.tok(*q) == tok(k::IDENT, name) && matches!(g.tok(q - 1) & 63, k::LC | k::COMMA | k::RB))?;
    Some((
        q,
        l::variant_size_differences,
        format!("enum variant is more than three times larger ({largest} bytes) than the next largest"),
    ))
}
/// What is only found if something asks for it.
fn asked(g: &'static G, rules: &[Rule], found: &mut Vec<(u32, u8, String)>) {
    let lint = &g.lint;
    if lint.wants(l::forbidden_lint_groups) {
        overruled(g, rules, found);
    }
    let mut t = Text { g, found: vec![] };
    for (a, b) in regions(g, true) {
        t.read(a, b);
    }
    found.append(&mut t.found);
    let [fields, filled, methods, called] = bodies(g, found);
    if WORDS.iter().any(|x| lint.wants(*x)) {
        found.extend(crate::words::read(g));
    }
    if lint.wants(l::variant_size_differences) {
        found.extend((g.base.adts as usize..g.adts.len()).filter_map(|a| guard(|| large_variant(g, a as u32)).ok()?));
    }
    if lint.wants(l::elided_lifetimes_in_paths) {
        found.extend(
            crate::life::hidden(g).into_iter().map(|q| {
                (q, l::elided_lifetimes_in_paths, "hidden lifetime parameters in types are deprecated".into())
            }),
        );
    }
    if lint.wants(l::mismatched_lifetime_syntaxes) {
        found.extend(
            crate::life::mismatched(g)
                .into_iter()
                .map(|(q, m)| (q, l::mismatched_lifetime_syntaxes, m)),
        );
    }
    if lint.wants(l::improper_ctypes) || lint.wants(l::improper_ctypes_definitions) {
        found.extend(crate::ctypes::read(g));
    }
    if lint.wants(l::unused_assignments) {
        found.extend(crate::stores::read(g));
    }
    let public = [
        l::async_fn_in_trait,
        l::missing_docs,
        l::unnameable_types,
        l::missing_debug_implementations,
        l::missing_copy_implementations,
    ]
    .iter()
    .any(|x| lint.wants(*x));
    let (old, dead) = (
        lint.wants(l::deprecated),
        (lint.wants(l::dead_code) || lint.wants(l::dead_code_pub_in_binary)) && !*g.mac.procs,
    );
    let mut items = (public || old || dead).then(|| crate::dead::items(g, &fields, &called, old));
    if let Some(items) = items.as_mut().filter(|_| public) {
        found.extend(crate::dead::public::read(g, items));
    }
    if lint.wants(l::unused_imports) {
        found.extend(
            crate::used::unused(g, &methods)
                .into_iter()
                .map(|(q, m)| (q, l::unused_imports, m)),
        );
    }
    if lint.wants(l::redundant_imports) {
        found.extend(crate::used::redundant(g).into_iter().map(|(q, m)| (q, l::redundant_imports, m)));
    }
    if lint.wants(l::unused_extern_crates) {
        found.extend(crate::used::crates(g).into_iter().map(|(q, m)| (q, l::unused_extern_crates, m)));
    }
    let me = g.crates.last().unwrap();
    if lint.lib && !snake(&me.name) {
        // Named by an attribute, or by an option.
        let q = (me.tok..me.tok + 200)
            .find(|q| {
                g.tok(*q) == k::BANG && g.tok(q + 2) & 63 == k::IDENT && g.name(g.tok(q + 2) >> 6) == "crate_name"
            })
            .map_or(0, |q| q + 2);
        found.push((q, l::non_snake_case, format!("crate `{}` should have a snake case name", me.name)));
    }
    if let Some(items) = items.as_mut().filter(|_| old) {
        found.extend(
            crate::dead::olds::read(g, items)
                .into_iter()
                .map(|(q, m)| (q, l::deprecated, m)),
        );
    }
    if let Some(items) = items.filter(|_| dead) {
        let allowed = |q: u32| g.said(rules, l::dead_code, q).0 == ALLOW;
        found.extend(
            crate::dead::dead(g, items, lint.lib, &filled, &allowed)
                .into_iter()
                .map(|(q, m, public)| {
                    (
                        q,
                        if public {
                            l::dead_code_pub_in_binary
                        } else {
                            l::dead_code
                        },
                        m,
                    )
                }),
        );
    }
}
/// In place of an operation: see `deref_null`.
const NULL: u8 = u8::MAX;
impl crate::fx::Fx<'_> {
    /// Operation `o` of two constants panics, or it did not fit what is known of its type yet.
    #[cold]
    #[inline(never)]
    pub fn doubt(&mut self, o: u8, ty: Ty, x: i64, y: i64) {
        // The library allows what it does on purpose, and cargo hides the lints of other crates.
        let g = self.g;
        let z = self.p - 1;
        // What a call gives, as `size_of`, is not known to rustc here.
        let called = |q: u32| g.tok(q) & 63 == k::LP && matches!(g.tok(q - 1) & 63, k::IDENT | k::GT);
        if self.doubts_here(z) && !(begins(g, z)..z).any(called) {
            self.sures.push((z, o, ty, x, y));
        }
    }
    /// Are operations looked at that end at `z`? As in rustc not those of `async` blocks and other coroutines.
    pub fn doubts_here(&self, z: u32) -> bool {
        !self.dead && (!self.cmode || self.prom) && !self.g.old.making && self.g.mine(z) && !self.in_coroutine()
    }
    /// rustc writes how far is shifted with its type, as `8_i32`. Here that is known only of a literal, at `q`.
    fn with_type_of_shift(&self, text: String, q: u32) -> String {
        let g = self.g;
        if !text.starts_with("attempt to shift") || g.tok(q) & 63 != k::INT {
            return text;
        }
        let literal = g.tok_text(g.tok(q));
        let ty = literal.find(['i', 'u']).map_or("i32", |at| &literal[at..]);
        text.replace("`, which", &format!("_{ty}`, which"))
    }
    /// The types are known now.
    #[cold]
    #[inline(never)]
    pub fn doubts(&mut self) {
        for (q, o, ty, x, y) in std::mem::take(&mut self.sures) {
            if o == NULL {
                self.null(q, ty);
                continue;
            }
            if crate::fx::denied::special(o) {
                self.settle_denied(q, o, ty, x, y);
                continue;
            }
            let kd = self.kind(self.norm(ty, true));
            if o != op::CHKIDX && (kd == 0 || crate::ir::fold(o, x, y, kd).is_some()) {
                continue;
            }
            let (l, m) = if matches!(o, op::CHKIDX | op::DIV | op::REM) {
                (l::unconditional_panic, "this operation will panic at runtime")
            } else {
                (l::arithmetic_overflow, "this arithmetic operation will overflow")
            };
            let label = if o == op::CHKIDX {
                format!("index out of bounds: the length is {y} but the index is {x}")
            } else {
                let text = crate::ir::unfolded(o, x, y, kd, &self.tn(ty));
                self.with_type_of_shift(text, q)
            };
            self.g.lint.note_labelled(self.g, q, l, m.into(), label);
        }
    }
}
impl crate::fx::Fx<'_> {
    /// The null pointer is dereferenced at `q`, to something of type `ty`. While a cast waits for its type it stands
    /// for the value: the next reading knows.
    #[cold]
    #[inline(never)]
    pub fn deref_null(&mut self, q: u32, ty: Ty) {
        if !self.dead && !self.cmode && !self.g.old.making && self.casts.is_empty() && self.g.mine(q) {
            self.sures.push((q, NULL, ty, 0, 0));
        }
    }
    /// The same, when the type is known: nothing is read of what has no size.
    fn null(&self, q: u32, ty: Ty) {
        let ty = self.norm(ty, true);
        if self.conc(ty) && !self.g.hasj(ty) && !self.g.no_size(ty) && self.g.layout(ty).size == 0 {
            return;
        }
        self.g
            .lint
            .note(self.g, q, l::deref_nullptr, "dereferencing a null pointer".into());
    }
    /// The same in a constant: an address is no number there. Of a constant that stands alone its value says so.
    #[cold]
    pub fn address_in_const(&self, a: Ty, b: Ty, q: u32) {
        if mods(a) == 0 || self.g.deref(a).0 <= MUTREF || !is_int(b) || !self.g.mine(q) {
            return;
        }
        self.g.lint.note(
            self.g,
            q,
            l::ptr_to_integer_transmute_in_consts,
            "pointers cannot be transmuted to integers during const eval".into(),
        );
    }
    /// A `transmute` from `a` to `b` at `q`.
    pub fn made_mutable(&self, a: Ty, b: Ty, q: u32) {
        if mods(a) == 0
            || mods(b) == 0
            || self.g.deref(a).0 != REF
            || self.g.deref(b).0 != MUTREF
            || self.g.old.making
            || !self.g.mine(q)
        {
            return;
        }
        let m = "transmuting &T to &mut T is undefined behavior, even if the reference is unused, consider instead \
            using an UnsafeCell";
        self.g.lint.note(self.g, q, l::mutable_transmutes, m.into());
    }
}
/// The names of the traits in `impl A + ?Sized + 'a` at `q`, but not `Sized`, which is always one.
fn bound_names(g: &G, mut q: u32) -> std::collections::BTreeSet<u32> {
    let mut l = std::collections::BTreeSet::new();
    loop {
        // Behind `impl` or `+`.
        q += 1;
        let maybe = g.tok(q) == crate::lex::odd::QUEST;
        let mut name = NONE;
        while !matches!(g.tok(q) & 63, k::PLUS | k::LC | k::SEMI | k::EOF | k::GAP) && g.tok(q) != kw(s::WHERE) {
            if g.tok(q) == k::LT {
                q = angles(g, q);
                continue;
            }
            if matches!(g.tok(q) & 63, k::LP | k::LB) {
                q = close(g, q);
            } else if g.tok(q) & 63 == k::IDENT {
                name = g.tok(q) >> 6;
            }
            q += 1;
        }
        if name != NONE && !maybe && name != s::SIZED {
            l.insert(name);
        }
        if g.tok(q) != k::PLUS {
            return l;
        }
    }
}
/// `names`, with those of all traits that the traits of these names ask for.
fn with_supers(g: &G, mut names: std::collections::BTreeSet<u32>) -> std::collections::BTreeSet<u32> {
    let mut open: Vec<u32> = names.iter().copied().collect();
    while let Some(n) = open.pop() {
        for i in (0..g.traits.len()).filter(|i| g.traits[*i].name == n) {
            if g.traits[i].state == 0 {
                crate::decls::trait_bounds(g, i);
            }
            let t = &g.traits[i];
            for b in g
                .bounds
                .slice(t.b0 as usize, t.nb as usize)
                .iter()
                .filter(|b| b.tr & crate::glob::BIND == 0)
            {
                let up = g.traits[b.tr as usize].name;
                if names.insert(up) {
                    open.push(up);
                }
            }
        }
    }
    names
}
impl crate::fx::Fx<'_> {
    /// Fn `f` of an impl may say more of what it returns than fn `tf` of the trait, which returns `impl ..`: callers
    /// can use that.
    #[cold]
    pub fn refines(&self, im: &TImpl, tf: &Func, f: &Func) {
        let g = self.g;
        if !g.lint.wants(l::refining_impl_trait_reachable) && !g.lint.wants(l::refining_impl_trait_internal)
            || f.derived()
            || f.asyn
            || tf.asyn
        {
            return;
        }
        let result = |f: &Func| {
            let e = f.sig + (g.tok(f.sig) >> 6) + 1;
            (g.tok(f.sig) & 63 == k::LP && g.tok(e) == k::ARROW).then_some(e + 1)
        };
        let Some(of) = result(tf).filter(|q| g.tok(*q) == kw(s::IMPL)) else {
            return;
        };
        let same = match result(f) {
            Some(q) if g.tok(q) == kw(s::IMPL) => {
                let (own, asked) = (bound_names(g, q), bound_names(g, of));
                own.is_subset(&asked) || own.is_subset(&with_supers(g, asked))
            }
            // Another way to write an opaque type.
            Some(_) => matches!(g.tys[(f.ret & BASE) as usize], Tk::Proj(..)),
            None => false,
        };
        if same {
            return;
        }
        let public = |module: u32, name: u32| g.open(g.names.get(module, name).tvis);
        let of = &g.traits[im.tr as usize];
        let lint = if public(of.module, of.name)
            && self.adt_of(g.trargs(im.tr, &im.args)[0]).is_none_or(|a| {
                let a = &g.adts[a as usize];
                public(a.module, a.name)
            }) {
            l::refining_impl_trait_reachable
        } else {
            l::refining_impl_trait_internal
        };
        g.lint.note(
            g,
            result(f).unwrap_or(f.sig),
            lint,
            "impl trait in impl method signature does not match trait method signature".into(),
        );
    }
}
/// From the facts about bodies.
fn bodies(g: &G, found: &mut Vec<(u32, u8, String)>) -> [Vec<(u32, u32)>; 4] {
    let f = std::mem::take(&mut *g.lint.facts.lock().unwrap());
    let naked = g.nakeds.lock().unwrap().clone();
    // A naked fn has its parameters in registers, and cannot name them.
    let of_naked = |q: u32| {
        naked
            .iter()
            .any(|b| q < *b && (q..*b).all(|q| !matches!(g.tok(q) & 63, k::SEMI | k::LC | k::RC)))
    };
    for (&q, &x) in &f.vars {
        let t = g.tok(q);
        if t & 63 != k::IDENT {
            continue;
        }
        let n = g.name(t >> 6);
        if x & READ == 0 && !n.starts_with('_') && !of_naked(q) {
            // Where the pattern begins that makes it: `ref mut x`.
            let mut at = q;
            while g.tok(at - 1) == kw(s::MUT) || g.tok(at - 1) == kw(s::REF) {
                at -= 1;
            }
            let mut writes = f.writes.get(&q).cloned().unwrap_or_default();
            // A body may be read several times.
            writes.sort_unstable();
            writes.dedup();
            let message = if writes.is_empty() {
                format!("unused variable: `{n}`")
            } else {
                format!("variable `{n}` is assigned to, but never used")
            };
            found.push((at, l::unused_variables, message));
            let lost = |q: u32| (q, l::unused_assignments, format!("value assigned to `{n}` is never read"));
            found.extend(writes.into_iter().map(lost));
        }
        // The name of a field is not that of a variable.
        let field = matches!(g.tok(q - 1) & 63, k::LC | k::COMMA)
            || matches!(g.tok(q - 1), x if x == kw(s::MUT) || x == kw(s::REF));
        let short = field && matches!(g.tok(q + 1) & 63, k::COMMA | k::RC) && short(g, q);
        // A name that a macro is given may be that of a type or a constant too.
        if q < X0 && !short && !snake(n) {
            found.push((q, l::non_snake_case, format!("variable `{n}` should have a snake case name")));
        }
    }
    let guessed = f.vars.iter().filter(|_| g.bck == 0).map(|(q, x)| (*q, x & CHANGED != 0));
    for (q, changed) in guessed.chain(f.muts) {
        let named = g.tok(q) == kw(s::SELF) || g.name_at(q).is_some_and(|n| !n.starts_with('_'));
        // `ref mut x`, `&mut x` and `&'a mut self` are something else.
        let by_mut = g.tok(q - 1) == kw(s::MUT)
            && g.tok(q - 2) != kw(s::REF)
            && !matches!(g.tok(q - 2) & 63, k::AND | k::ANDAND | k::LIFE);
        if !changed && named && by_mut {
            found.push((q, l::unused_mut, "variable does not need to be mutable".into()));
        }
    }
    for (q, used) in f.blocks.into_inner() {
        if !used {
            found.push((q, l::unused_unsafe, "unnecessary `unsafe` block".into()));
        }
    }
    for q in f.idle {
        found.push((q, l::unreachable_patterns, "unreachable pattern".into()));
    }
    for (q, drops) in f.paths {
        found.push((
            q,
            l::path_statements,
            if drops {
                "path statement drops value; use `drop` to say so"
            } else {
                "path statement with no effect"
            }
            .into(),
        ));
    }
    for (q, m) in f.unused {
        found.push((q, l::unused_must_use, m));
    }
    // What macros make is often so, and an item is always there.
    for q in f.dead.into_iter().filter(|q| *q < X0 && !g.item_at(*q)) {
        found.push((q, l::unreachable_code, "unreachable statement".into()));
    }
    for q in f.outer {
        found.push((q, l::unreachable_code, "unreachable expression".into()));
    }
    for q in f.gone {
        if let Some((q, m)) = after(g, q) {
            found.push((q, l::unreachable_code, m.into()));
        }
    }
    [f.fields, f.filled, f.methods, f.called]
}
/// Is the `return` at `q` an argument of a macro that prints or formats? The rest of that is not reached.
fn in_format(g: &G, q: u32) -> bool {
    let mut o = q - 1;
    while !matches!(g.tok(o) & 63, k::LP | k::LB | k::LC | k::EOF | k::GAP) {
        o = if matches!(g.tok(o) & 63, k::RP | k::RB | k::RC) {
            open(g, o)
        } else {
            o
        } - 1;
    }
    g.tok(o - 1) == k::BANG
        && matches!(
            g.name(g.tok(o - 2) >> 6),
            "print" | "println" | "eprint" | "eprintln" | "format" | "write" | "writeln" | "format_args" | "panic"
        )
}
/// What is never reached because the operand at `q` leaves: the next one, or what they are operands of. `q` is where a
/// `return` begins or a call ends; only operands in a list are looked at, and only if nothing else is around them.
fn after(g: &G, q: u32) -> Option<(u32, &'static str)> {
    let (mut a, mut e) = (q, q + 1);
    if g.tok(q) & 63 == k::RP {
        a = open(g, q);
        while matches!(g.tok(a - 1) & 63, k::IDENT | k::PATH) {
            a -= 1;
        }
    } else {
        while !matches!(g.tok(e) & 63, k::COMMA | k::SEMI | k::RP | k::RB | k::RC | k::EOF | k::GAP) {
            e = if matches!(g.tok(e) & 63, k::LP | k::LB | k::LC) {
                close(g, e)
            } else {
                e
            } + 1;
        }
    }
    if let Some(x) = around(g, a, e) {
        return Some(x);
    }
    // `name: ` or `..` in a struct literal.
    let mut b = a - 1;
    let named = g.tok(b) == k::COLON && g.tok(b - 1) & 63 == k::IDENT;
    let rest = g.tok(b) == k::DOT2;
    if named {
        b -= 2;
    } else if rest {
        b -= 1;
    }
    if !matches!(g.tok(b) & 63, k::COMMA | k::LP | k::LB | k::LC) {
        return None;
    }
    // The bracket around.
    let mut o = b;
    while !matches!(g.tok(o) & 63, k::LP | k::LB | k::LC | k::EOF | k::GAP) {
        o = if matches!(g.tok(o) & 63, k::RP | k::RB | k::RC) {
            open(g, o)
        } else {
            o
        } - 1;
    }
    let before = g.tok(o - 1);
    let named_by = matches!(before & 63, k::IDENT | k::GT);
    let literal = g.tok(o) & 63 == k::LC;
    if literal != (named || rest) || literal && !named_by || before == k::BANG {
        return None;
    }
    let (sep, next) = (g.tok(e), g.tok(e + 1) & 63);
    if matches!(sep & 63, k::COMMA | k::SEMI) && !matches!(next, k::RP | k::RB | k::RC) {
        if sep & 63 == k::SEMI && g.tok(o) & 63 != k::LB {
            return None;
        }
        // The length of an array is no operand.
        return if sep & 63 == k::SEMI {
            Some((o, "unreachable expression"))
        } else {
            Some((e + 1, "unreachable expression"))
        };
    }
    if g.tok(o) & 63 == k::LP && named_by {
        let mut c = o - 1;
        while before & 63 == k::IDENT && g.tok(c - 1) == k::PATH {
            c -= 2;
        }
        return Some((c, "unreachable call"));
    }
    // `(return)` alone is no tuple.
    if g.tok(o) & 63 == k::LP && sep & 63 != k::COMMA && b == o {
        return None;
    }
    Some((if literal { o - 1 } else { o }, "unreachable expression"))
}
/// The same where `a..e` is the right operand of an operator, or all that the block of a condition or of a `return`
/// does.
fn around(g: &G, a: u32, e: u32) -> Option<(u32, &'static str)> {
    let before = g.tok(a - 1);
    let binary = matches!(
        before & 63,
        k::PLUS
            | k::MINUS
            | k::STAR
            | k::SLASH
            | k::PCT
            | k::AND
            | k::OR
            | k::XOR
            | k::EQEQ
            | k::NE
            | k::LE
            | k::GE
            | k::SHL
    );
    if binary {
        return left_operand(g, a - 1).map(|q| (q, "unreachable expression"));
    }
    let end = if g.tok(e) == k::SEMI { e + 1 } else { e };
    if g.tok(a - 1) & 63 != k::LC || g.tok(end) & 63 != k::RC || end != close(g, a - 1) {
        return None;
    }
    let (what, next) = (g.tok(a - 2), g.tok(end + 1));
    if (what == kw(s::WHILE) || what == kw(s::IF)) && next & 63 == k::LC {
        return Some((end + 1, "unreachable block in `if` or `while` expression"));
    }
    // Of several `return {return ..}` the innermost is told.
    (what == kw(s::RETURN) && g.tok(a + 1) & 63 != k::LC).then_some((a - 2, "unreachable expression"))
}
/// Where the only operand begins that the operator at `op` has on its left, in a statement, behind `=` or in a list.
fn left_operand(g: &G, op: u32) -> Option<u32> {
    let mut q = op - 1;
    if !ends_operand(g.tok(q)) {
        return None;
    }
    loop {
        let t = g.tok(q);
        match t & 63 {
            k::RP | k::RB => q = open(g, q),
            k::SEMI | k::LC | k::LP | k::LB | k::COMMA | k::EQ | k::RC => return Some(q + 1),
            k::IDENT | k::INT | k::FLOAT | k::STR | k::DOT | k::PATH => {}
            _ => return None,
        }
        q -= 1;
    }
}
fn ends_operand(t: u32) -> bool {
    matches!(t & 63, k::IDENT | k::INT | k::FLOAT | k::STR | k::RP | k::RB) || t == kw(s::SELF)
}
/// Where the expression begins that ends at `z` and is a statement.
pub fn begins(g: &G, z: u32) -> u32 {
    let mut q = z;
    loop {
        match g.tok(q) & 63 {
            k::RP | k::RB | k::RC => {
                let brace = g.tok(q) & 63 == k::RC;
                let next = g.tok(q + 1);
                if brace
                    && q < z
                    && !matches!(next & 63, k::DOT | k::COMMA | k::ODD | k::RP | k::RB)
                    && next != kw(s::ELSE)
                    && next != kw(s::AS)
                {
                    return q + 1;
                }
                q = open(g, q);
            }
            k::SEMI | k::LC | k::LP | k::LB | k::EOF | k::GAP | k::FATARROW => return q + 1,
            _ => {}
        }
        q -= 1;
    }
}
/// `let mut x; .. x = 1;`: does the assignment at `q` give the variable that is declared at `n` its first value, on
/// every way and only once?
fn first_value(g: &G, n: u32, q: u32) -> bool {
    if n >= X0 || q >= X0 || g.tok(n - 1) != kw(s::MUT) || g.tok(n - 2) != kw(s::LET) {
        return false;
    }
    let mut p = n + 1;
    // Its type, but no value.
    while g.tok(p) & 63 != k::SEMI {
        if g.tok(p) & 63 == k::EQ || matches!(g.tok(p) & 63, k::RC | k::EOF | k::GAP) {
            return false;
        }
        p = if matches!(g.tok(p) & 63, k::LP | k::LB | k::LC) {
            close(g, p)
        } else {
            p
        } + 1;
    }
    // In the same block, and not named before.
    while p < q {
        if matches!(g.tok(p) & 63, k::LP | k::LB | k::LC) {
            let e = close(g, p);
            if e > q || (p..e).any(|i| g.tok(i) == g.tok(n)) {
                return false;
            }
            p = e;
        } else if g.tok(p) == g.tok(n) || matches!(g.tok(p) & 63, k::RC | k::EOF | k::GAP) {
            return false;
        }
        p += 1;
    }
    true
}
/// Is a part of the variable at `q` borrowed by a `ref mut`: `match x { A(ref mut y) => ..`, `let A(ref mut y) = x`?
fn lent(g: &G, q: u32) -> bool {
    let borrows = |a: u32, b: u32| (a..b).any(|i| g.tok(i) == kw(s::REF) && g.tok(i + 1) == kw(s::MUT));
    if g.tok(q - 1) == kw(s::MATCH) {
        let mut a = q + 1;
        while !matches!(g.tok(a) & 63, k::LC | k::SEMI | k::EOF | k::RC) {
            a = if matches!(g.tok(a) & 63, k::LP | k::LB) {
                close(g, a)
            } else {
                a
            } + 1;
        }
        return g.tok(a) & 63 == k::LC && borrows(a, close(g, a));
    }
    if g.tok(q - 1) != k::EQ {
        return false;
    }
    let mut a = q - 1;
    while a > 0 && g.tok(a) != kw(s::LET) && !matches!(g.tok(a) & 63, k::SEMI | k::EOF) {
        a -= 1;
    }
    borrows(a, q)
}
/// Is what `*` finds in the variable at `q` borrowed for a change, or `(*x)` followed by a method or an assignment?
fn starred(g: &G, q: u32) -> bool {
    let mut p = q - 1;
    while g.tok(p) == k::STAR {
        p -= 1;
    }
    g.tok(p) == kw(s::MUT)
        || g.tok(p) & 63 == k::LP
            && g.tok(q + 1) & 63 == k::RP
            && matches!(g.tok(q + 2) & 63, k::EQ..=k::OREQ | k::DOT | k::LB)
        || lent(g, p + 1)
}
/// Is the variable at `q` an operand of `asm!` that is written, or one of several that are assigned: `(a, b) = ..`?
fn written_to(g: &G, q: u32) -> bool {
    if g.tok(q - 1) & 63 == k::RP {
        let w = g.tok(open(g, q - 1) - 1);
        if w & 63 == k::IDENT && matches!(g.name(w >> 6), "out" | "lateout" | "inout" | "inlateout") {
            return true;
        }
    }
    if g.tok(q - 1) == k::FATARROW && g.tok(q - 3) & 63 == k::RP {
        return true;
    }
    let mut e = q + 1;
    loop {
        match g.tok(e) & 63 {
            k::RP | k::RB | k::RC => {
                if g.tok(e + 1) == k::EQ {
                    return true;
                }
                if !matches!(g.tok(e + 1) & 63, k::COMMA | k::RP | k::RB | k::RC) {
                    return false;
                }
            }
            k::COMMA | k::IDENT | k::COLON | k::DOT | k::DOT2 => {}
            k::KW if g.tok(e) == kw(s::UNDERSCORE) => {}
            k::LP | k::LB | k::LC => e = close(g, e),
            _ => return false,
        }
        e += 1;
    }
}
/// Is there a `=` or the like in the statement at `a..=z`, outside of all brackets?
pub fn assigns(g: &G, a: u32, z: u32) -> bool {
    let mut q = a;
    while q <= z {
        match g.tok(q) & 63 {
            k::EQ..=k::OREQ => return true,
            k::LP | k::LB | k::LC => q = close(g, q),
            _ => {}
        }
        q += 1;
    }
    false
}
/// The bracket that the one at `q` closes.
pub fn open(g: &G, mut q: u32) -> u32 {
    let mut d = 0;
    loop {
        match g.tok(q) & 63 {
            k::RP | k::RB | k::RC => d += 1,
            k::LP | k::LB | k::LC => {
                d -= 1;
                if d == 0 {
                    return q;
                }
            }
            k::EOF => return q,
            _ => {}
        }
        q -= 1;
    }
}
/// The expression at `a..=z` only computes something.
fn operation(g: &G, mut a: u32, z: u32) -> Option<&'static str> {
    while g.tok(a) == k::HASH && g.tok(a + 1) & 63 == k::LB {
        a = close(g, a + 1) + 1;
    }
    let t = g.tok(a);
    if t & 63 == k::KW && t >> 6 != s::SELF && t >> 6 != s::TRUE && t >> 6 != s::FALSE {
        return None;
    }
    let (mut q, mut due, mut r) = (a, true, None);
    let mut unary = match t & 63 {
        k::AND | k::ANDAND => Some("borrow"),
        k::BANG | k::MINUS => Some("unary operation"),
        _ => None,
    };
    while q <= z {
        let t = g.tok(q);
        match t & 63 {
            k::EQ..=k::OREQ => return None,
            k::KW if matches!(t >> 6, s::RETURN | s::BREAK | s::MOVE) && r.is_none() => return None,
            // A cast is not looked at.
            k::KW if t >> 6 == s::AS => {
                unary = None;
                due = true;
                q += 1;
                continue;
            }
            k::OR | k::OROR if due => return None,
            k::LT if due => {
                q = angles(g, q);
                due = false;
                continue;
            }
            k::ANDAND | k::OROR if !due => r = Some("logical operation"),
            k::EQEQ | k::NE | k::LE | k::GE | k::LT | k::GT if !due && r.is_none() => r = Some("comparison"),
            k::PLUS | k::MINUS | k::STAR | k::SLASH | k::PCT if !due && r.is_none() => r = Some("arithmetic operation"),
            k::PATH if g.tok(q + 1) == k::LT => {
                q = angles(g, q + 1);
                due = false;
                continue;
            }
            k::LP | k::LB | k::LC | k::NTO if t >> 6 != 0 => {
                q += (t >> 6) + 1;
                due = false;
                continue;
            }
            _ => {}
        }
        due = !matches!(t & 63, k::IDENT | k::INT | k::STR | k::RP | k::RB | k::RC | k::ODD | k::BSTR)
            && !(t & 63 == k::KW);
        q += 1;
    }
    r.or(unary)
}
/// `--cfg X` of a name that other options decide: the lint `explicit_builtin_cfgs_in_flags`, an error by default.
pub fn own_cfg(c: &str) -> Option<String> {
    let (n, v) = c.split_once('=').map_or((c, None), |(n, v)| (n.trim(), Some(v.trim())));
    let own = match n {
        "overflow_checks"
        | "debug_assertions"
        | "ub_checks"
        | "contract_checks"
        | "proc_macro"
        | "unix"
        | "windows"
        | "target_thread_local" => v.is_none(),
        "panic" => matches!(v, Some("\"abort\"" | "\"unwind\"" | "\"immediate-abort\"")),
        "sanitize"
        | "sanitizer_cfi_generalize_pointers"
        | "sanitizer_cfi_normalize_integers"
        | "target_abi"
        | "target_env"
        | "target_vendor"
        | "target_has_threads"
        | "fmt_debug" => true,
        "target_feature"
        | "relocation_model"
        | "target_arch"
        | "target_endian"
        | "target_family"
        | "target_object_format"
        | "target_os"
        | "target_pointer_width"
        | "target_has_atomic"
        | "target_has_atomic_primitive_alignment"
        | "target_has_atomic_load_store" => v.is_some(),
        _ => n.starts_with("target_has_reliable_f") || n.starts_with("target_c_"),
    };
    // Also if a group allows it: `-A X` for the lint itself.
    let allowed = SAID.get().is_some_and(|s| {
        s.cap == ALLOW
            || s.levels
                .iter()
                .rev()
                .find(|x| x.1 == "explicit_builtin_cfgs_in_flags")
                .is_some_and(|x| x.0 < DENY)
    });
    (own && !allowed).then(|| format!("unexpected `--cfg {c}` flag"))
}
/// Is the name at `q` one of a field in `S { x, .. }`?
fn short(g: &G, q: u32) -> bool {
    let mut p = q;
    loop {
        p -= 1;
        match g.tok(p) & 63 {
            k::LC => return g.tok(p - 1) & 63 == k::IDENT || g.tok(p - 1) == kw(s::SELFTY) || closes(g.tok(p - 1)),
            k::LP | k::LB | k::SEMI | k::FATARROW | k::EOF | k::RC | k::EQ | k::OR => return false,
            _ => {}
        }
    }
}
fn closes(t: u32) -> bool {
    matches!(t & 63, k::GT | k::SHR)
}
fn snake(n: &str) -> bool {
    let n = n.trim_start_matches('\'').trim_matches('_');
    !n.contains("__") && n.chars().all(|c| c.to_lowercase().eq([c]))
}
fn camel(n: &str) -> bool {
    let n = n.trim_matches('_');
    let Some(c) = n.chars().next() else { return true };
    let l: Vec<char> = n.chars().collect();
    let case = |c: char| !c.to_lowercase().eq(c.to_uppercase());
    !c.is_lowercase()
        && !n.contains("__")
        && !l.windows(2).any(|w| w[0] == '_' && case(w[1]) || case(w[0]) && w[1] == '_')
}
/// What a group is the body of.
#[derive(Clone, Copy, PartialEq)]
enum In {
    Else,
    Trait,
    Impl,
    ImplOf,
    Extern,
    Enum,
    Fields,
}
/// Reads the tokens for what can be seen in them.
struct Text {
    g: &'static G,
    found: Vec<(u32, u8, String)>,
}
impl Text {
    fn say(&mut self, q: u32, l: u8, m: String) {
        self.found.push((q, l, m));
    }
    fn case(&mut self, q: u32, l: u8, what: &str) {
        let n = self.g.name(self.g.tok(q) >> 6);
        let (ok, how) = match l {
            l::non_snake_case => (snake(n), "a snake case"),
            l::non_camel_case_types => (camel(n), "an upper camel case"),
            _ => (!n.chars().any(char::is_lowercase), "an upper case"),
        };
        if !ok {
            self.say(q, l, format!("{what} `{n}` should have {how} name"));
        }
    }
    /// The parameters in the list at `q`.
    fn generics(&mut self, q: u32) {
        let g = self.g;
        if g.tok(q) != k::LT {
            return;
        }
        let e = angles(g, q);
        let mut p = q + 1;
        while p < e - 1 {
            while g.tok(p) == k::HASH {
                p = close(g, p + 1) + 1;
            }
            match g.tok(p) & 63 {
                k::LIFE => self.case(p, l::non_snake_case, "lifetime"),
                k::IDENT => self.case(p, l::non_camel_case_types, "type parameter"),
                k::KW if g.tok(p) == kw(s::CONST) => self.case(p + 1, l::non_upper_case_globals, "const parameter"),
                _ => {}
            }
            p = g.skip_field(p, e - 1);
        }
    }
    fn read(&mut self, a: u32, b: u32) {
        let g = self.g;
        let (mut up, mut q, mut next): (Vec<(u32, In)>, _, _) = (vec![], a, In::Else);
        // Does an attribute of the next item say that its name or its form is not up to it?
        let (mut mangle, mut reprc) = (false, false);
        // The body of a fn is to come; where the last item with braces ends.
        let (mut body, mut item) = (false, 0);
        while q < b {
            if context(g, q) {
                q += 2;
                continue;
            }
            let t = g.tok(q);
            while up.last().is_some_and(|x| x.0 <= q) {
                up.pop();
            }
            // What a macro makes may be for the impl of a trait.
            let me = up.last().map_or(if q < X0 { In::Else } else { In::ImplOf }, |x| x.1);
            let n = g.tok(q + 1);
            match t & 63 {
                k::GAP => {
                    q += t >> 6;
                    continue;
                }
                k::MACID if n == k::BANG => {
                    q = crate::collect::call_group(g, q);
                    if matches!(g.tok(q) & 63, k::LP | k::LB | k::LC) {
                        q = close(g, q);
                    }
                    q += 1;
                    continue;
                }
                k::HASH if n & 63 == k::LB || n == k::BANG => {
                    if n != k::BANG {
                        if let Some(e) = cut_out(g, q, up.last().map_or(b, |x| x.0)) {
                            q = e.max(q + 1);
                            continue;
                        }
                    }
                    let o = q + 1 + (n == k::BANG) as u32;
                    if g.tok(o) & 63 != k::LB {
                        q += 1;
                        continue;
                    }
                    let c = close(g, o);
                    for p in o..c {
                        if g.tok(p) & 63 == k::IDENT {
                            match g.name(g.tok(p) >> 6) {
                                "no_mangle" | "export_name" => mangle = true,
                                "C" => reprc |= g.tok(o + 1) == tok(k::IDENT, s::REPR),
                                _ => {}
                            }
                        }
                    }
                    q = c + 1;
                    continue;
                }
                k::LC if hollow(g, q) => {
                    q = close(g, q) + 1;
                    continue;
                }
                k::LIFE if n == k::COLON && q < X0 => self.label(q),
                k::DOT2 if n == k::DOT && q < X0 => self.old_range(q),
                k::LP | k::LB | k::LC => {
                    if t & 63 == k::LP {
                        self.parens(q, me);
                    } else if t & 63 == k::LC && q < X0 && me == In::Else {
                        self.braces(q);
                    }
                    let what = if t & 63 != k::LC {
                        In::Else
                    } else if me == In::Enum {
                        In::Fields
                    } else {
                        std::mem::replace(&mut next, In::Else)
                    };
                    up.push((close(g, q), what));
                    if t & 63 == k::LC && (body || !matches!(what, In::Else | In::Extern) && me != In::Enum) {
                        (body, item) = (false, close(g, q));
                    }
                    if what != In::Else {
                        (mangle, reprc) = (false, false);
                    }
                }
                k::SEMI if g.tok(up.last().map_or(q, |x| x.0)) & 63 == k::RB => {}
                k::SEMI => {
                    body = false;
                    if q < X0 && (n == k::SEMI || g.tok(q - 1) & 63 == k::LC || q == item + 1) {
                        let ends_nothing = g.tok(q - 1) & 63 == k::LC || q == item + 1;
                        let first = if ends_nothing { q } else { q + 1 };
                        while g.tok(q + 1) == k::SEMI {
                            q += 1;
                        }
                        let s = if q > first { "s" } else { "" };
                        self.say(first, l::redundant_semicolons, format!("unnecessary trailing semicolon{s}"));
                    }
                    (mangle, reprc, next) = (false, false, In::Else);
                }
                k::IDENT if me == In::Enum => {
                    let mut p = q - 1;
                    while g.tok(p) & 63 == k::RB {
                        let mut d = 0;
                        loop {
                            match g.tok(p) & 63 {
                                k::RB => d += 1,
                                k::LB => {
                                    d -= 1;
                                    if d == 0 {
                                        break;
                                    }
                                }
                                _ => {}
                            }
                            p -= 1;
                        }
                        p -= 2;
                    }
                    if matches!(g.tok(p) & 63, k::LC | k::COMMA) {
                        self.case(q, l::non_camel_case_types, "variant");
                    }
                    if g.tok(q + 1) == k::EQ {
                        while q < b && g.tok(q + 1) != k::COMMA && g.tok(q + 1) & 63 != k::RC {
                            q += 1;
                            if matches!(g.tok(q) & 63, k::LP | k::LB | k::LC) {
                                q = close(g, q);
                            }
                        }
                    }
                }
                k::IDENT
                    if me == In::Fields
                        && n == k::COLON
                        && matches!(g.tok(q - 1) & 63, k::LC | k::COMMA | k::RB | k::RP | k::KW) =>
                {
                    self.case(q, l::non_snake_case, "structure field")
                }
                k::IDENT if t == crate::lex::UNI && n & 63 == k::IDENT => {
                    if !reprc {
                        self.case(q + 1, l::non_camel_case_types, "type");
                    }
                    self.generics(q + 2);
                    next = In::Fields;
                    q += 1;
                }
                k::KW => match t >> 6 {
                    s::FN if n & 63 == k::IDENT => {
                        if me != In::ImplOf
                            && me != In::Extern
                            && !(mangle && g.tok(q - 1) != kw(s::PUB) && matches!(g.tok(q - 1) & 63, k::STR | k::KW))
                        {
                            self.case(
                                q + 1,
                                l::non_snake_case,
                                match me {
                                    In::Trait => "trait method",
                                    In::Impl => "method",
                                    _ => "function",
                                },
                            );
                        }
                        self.generics(q + 2);
                        body = true;
                        if me == In::Trait {
                            self.names(q + 2);
                        }
                        (mangle, reprc) = (false, false);
                        q += 1;
                        let mut p = q - 1;
                        while matches!(g.tok(p) & 63, k::KW | k::STR) && g.tok(p) != kw(s::UNSAFE) && p > a {
                            p -= 1;
                        }
                        if g.tok(p) == kw(s::UNSAFE) && me != In::Extern {
                            self.say(q - 1, l::unsafe_code, "declaration of an `unsafe` function".into());
                        }
                    }
                    s::STRUCT | s::ENUM | s::TRAIT if n & 63 == k::IDENT => {
                        if !reprc {
                            self.case(
                                q + 1,
                                l::non_camel_case_types,
                                if t >> 6 == s::TRAIT { "trait" } else { "type" },
                            );
                        }
                        if t >> 6 == s::TRAIT && g.tok(q - 1) == kw(s::UNSAFE) {
                            self.say(q - 1, l::unsafe_code, "declaration of an `unsafe` trait".into());
                        }
                        self.generics(q + 2);
                        next = match t >> 6 {
                            s::STRUCT => In::Fields,
                            s::ENUM => In::Enum,
                            _ => In::Trait,
                        };
                        q += 1;
                    }
                    s::TYPE if n & 63 == k::IDENT => {
                        if me != In::ImplOf {
                            self.case(
                                q + 1,
                                l::non_camel_case_types,
                                if me == In::Else { "type" } else { "associated type" },
                            );
                        }
                        self.generics(q + 2);
                        q += 1;
                    }
                    s::MOD if n & 63 == k::IDENT => {
                        self.case(q + 1, l::non_snake_case, "module");
                        q += 1;
                    }
                    s::CONST if n & 63 == k::IDENT && matches!(g.tok(q + 2), k::COLON) => {
                        if me != In::ImplOf {
                            self.case(
                                q + 1,
                                l::non_upper_case_globals,
                                if me == In::Else {
                                    "constant"
                                } else {
                                    "associated constant"
                                },
                            );
                        }
                        q += 1;
                    }
                    s::STATIC if n & 63 == k::IDENT || n == kw(s::MUT) && g.tok(q + 2) & 63 == k::IDENT => {
                        q += 1 + (n == kw(s::MUT)) as u32;
                        if !mangle && me != In::Extern {
                            self.case(q, l::non_upper_case_globals, "static variable");
                        }
                        mangle = false;
                    }
                    s::EXTERN if n & 63 == k::LC || n & 63 == k::STR && g.tok(q + 2) & 63 == k::LC => {
                        if g.tok(q - 1) == kw(s::UNSAFE) {
                            self.say(q - 1, l::unsafe_code, "usage of an `unsafe extern` block".into());
                        }
                        next = In::Extern;
                    }
                    s::IMPL
                        if g.item_at(q)
                            && matches!(g.tok(q - 1) & 63, k::RC | k::SEMI | k::LC | k::RB | k::EOF | k::GAP | 63)
                            || t >> 6 == s::IMPL && g.tok(q - 1) == kw(s::UNSAFE)
                            || q == a =>
                    {
                        if g.tok(q - 1) == kw(s::UNSAFE) {
                            self.say(q - 1, l::unsafe_code, "implementation of an `unsafe` trait".into());
                        }
                        self.generics(q + 1);
                        let mut p = if n == k::LT { angles(g, q + 1) } else { q + 1 };
                        next = In::Impl;
                        while g.tok(p) & 63 != k::LC && p < b {
                            if g.tok(p) == kw(s::FOR) && g.tok(p + 1) != k::LT {
                                next = In::ImplOf;
                            }
                            if g.tok(p) == kw(s::WHERE) {
                                break;
                            }
                            p += 1;
                        }
                    }
                    s::WHILE
                        if n == kw(s::TRUE) && g.tok(q + 2) & 63 == k::LC
                            || n & 63 == k::LP
                                && g.tok(q + 2) == kw(s::TRUE)
                                && g.tok(q + 3) & 63 == k::RP
                                && g.tok(q + 4) & 63 == k::LC =>
                    {
                        self.say(q, l::while_true, "denote infinite loops with `loop { ... }`".into())
                    }
                    s::UNSAFE if n & 63 == k::LC => self.say(q, l::unsafe_code, "usage of an `unsafe` block".into()),
                    _ => {}
                },
                _ => {}
            }
            q += 1;
        }
    }
    /// The names of the parameters in the list at `q` of a fn of a trait without a body: no `Fx` sees them.
    fn names(&mut self, q: u32) {
        let g = self.g;
        let q = if g.tok(q) == k::LT { angles(g, q) } else { q };
        if g.tok(q) & 63 != k::LP {
            return;
        }
        let e = close(g, q);
        let mut z = e;
        while !matches!(g.tok(z) & 63, k::SEMI | k::LC | k::EOF) {
            z += 1;
        }
        if g.tok(z) != k::SEMI {
            return;
        }
        let mut p = q + 1;
        while p < e {
            while g.tok(p) == k::HASH {
                p = close(g, p + 1) + 1;
            }
            if g.tok(p) & 63 == k::IDENT && g.tok(p + 1) == k::COLON {
                self.case(p, l::non_snake_case, "variable");
            }
            p = g.skip_field(p, e);
        }
    }
    /// Is it `(a..loop {})` or `(a..match b {})`?
    fn up_to_block(&self, q: u32, e: u32) -> bool {
        let g = self.g;
        (q + 1..e)
            .find(|i| g.tok(*i) == k::DOT2)
            .is_some_and(|i| g.tok(i + 1) == kw(s::LOOP) || g.tok(i + 1) == kw(s::MATCH))
    }
    /// Are the brackets at `q` and `e` around the trait of an object, or around an object, where nothing needs them?
    fn around_type(&self, q: u32, e: u32) -> bool {
        let g = self.g;
        let (before, first, next) = (g.tok(q - 1), g.tok(q + 1), g.tok(e + 1));
        let has = |t: u32| {
            let mut i = q + 1;
            while i < e {
                if g.tok(i) == t {
                    return true;
                }
                if matches!(g.tok(i) & 63, k::LP | k::LB | k::LC) {
                    i = close(g, i);
                }
                i += 1;
            }
            false
        };
        if before == kw(s::DYN) || before == kw(s::IMPL) {
            let old = before == kw(s::DYN) && first == k::PATH && g.edition_of(q) == "2015";
            return first & 63 != k::LIFE && !old && !(next == k::PLUS && has(k::ARROW));
        }
        let single = q + 1 < e && !has(k::COMMA) && !has(k::PLUS) && next != k::PLUS;
        if single && self.type_begins(q) {
            return true;
        }
        // `Option<(for<'a> fn(&'a u8))>`; what a `where` is about may be written so.
        if single && first == kw(s::FOR) && g.tok(q + 2) == k::LT && has(kw(s::FN)) {
            return before == k::GT || matches!(before & 63, k::LT | k::LP | k::COMMA) && next != k::COLON;
        }
        if first != kw(s::DYN) && first != kw(s::IMPL) {
            return false;
        }
        // `&(dyn A + B)` needs them, and so may what is before a `+`.
        let pointer = before == k::AND
            || before == kw(s::MUT)
            || before & 63 == k::LIFE && g.tok(q - 2) == k::AND
            || before == kw(s::CONST) && g.tok(q - 2) == k::STAR;
        pointer && !has(k::PLUS) && next != k::PLUS
    }
    /// Is it sure from what is before `q` that a type begins there: behind `->`, or that of a variable or constant?
    fn type_begins(&self, q: u32) -> bool {
        let g = self.g;
        let before = g.tok(q - 1);
        if before == k::ARROW {
            return true;
        }
        if before & 63 == k::LP {
            return self.type_begins(q - 1);
        }
        let named = before == k::COLON && (g.tok(q - 2) & 63 == k::IDENT || g.tok(q - 2) == kw(s::UNDERSCORE));
        named
            && [s::LET, s::CONST, s::STATIC]
                .iter()
                .any(|w| g.tok(q - 3) == kw(*w) || g.tok(q - 3) == kw(s::MUT) && g.tok(q - 4) == kw(*w))
    }
    /// Is it the length of the array type `[T; (3)]`?
    fn length(&self, q: u32) -> bool {
        let g = self.g;
        let mut o = q - 1;
        while !matches!(g.tok(o) & 63, k::LP | k::LB | k::LC | k::EOF | k::GAP) {
            o = if matches!(g.tok(o) & 63, k::RP | k::RB | k::RC) {
                open(g, o)
            } else {
                o
            } - 1;
        }
        g.tok(o) & 63 == k::LB && self.type_begins(o)
    }
    /// `'a:` at `q`: a label, or a lifetime with a bound.
    fn label(&mut self, q: u32) {
        let g = self.g;
        let begins = |q: u32| {
            let t = g.tok(q);
            t & 63 == k::LC || [s::LOOP, s::WHILE, s::FOR].iter().any(|w| t == kw(*w))
        };
        if !begins(q + 2) || g.name(g.tok(q) >> 6).trim_start_matches('\'').starts_with('_') {
            return;
        }
        let mut p = q + 2;
        let block = |p: u32| (p..).find(|p| g.tok(*p) & 63 == k::LC).unwrap();
        let end = if g.tok(p) & 63 == k::LC {
            close(g, p)
        } else {
            self.end_of_loop(p)
        };
        while p < end {
            if g.tok(p) == g.tok(q) {
                if g.tok(p + 1) != k::COLON || !begins(p + 2) {
                    return;
                }
                // One of that name in it: what is in there means that.
                p = close(g, block(p + 2));
            }
            p += 1;
        }
        self.say(q, l::unused_labels, "unused label".into());
    }
    /// Where the body of the loop at `q` ends. What it goes over may have braces too, in brackets or behind `match`:
    /// then the end is too early, and what is behind it is looked at by nobody.
    fn end_of_loop(&self, q: u32) -> u32 {
        let g = self.g;
        let mut p = q + 1;
        while g.tok(p) & 63 != k::LC {
            if matches!(g.tok(p) & 63, k::LP | k::LB) {
                p = close(g, p);
            }
            p += 1;
        }
        // `while match x {..} {..}`: the last of the blocks in a row.
        while g.tok(close(g, p) + 1) & 63 == k::LC {
            p = close(g, p) + 1;
        }
        close(g, p)
    }
    /// `...` at `q`: in a pattern, or for more arguments.
    fn old_range(&mut self, q: u32) {
        let begins = matches!(self.g.tok(q - 1) & 63, k::COMMA | k::LP | k::COLON);
        let ends = matches!(self.g.tok(q + 2) & 63, k::COMMA | k::RP);
        if !begins && !ends {
            self.say(q, l::ellipsis_inclusive_range_patterns, "`...` range patterns are deprecated".into());
        }
    }
    /// Is the `|` or `||` at `q` the last token of the parameters of a closure?
    fn ends_parameters(&self, q: u32) -> bool {
        let g = self.g;
        let mut o = q;
        if g.tok(q) == k::OR {
            o -= 1;
            while g.tok(o) != k::OR {
                match g.tok(o) & 63 {
                    k::RP | k::RB | k::RC => o = open(g, o),
                    k::LP | k::LB | k::LC | k::SEMI | k::EOF | k::GAP | k::FATARROW => return false,
                    _ => {}
                }
                o -= 1;
            }
        }
        let before = g.tok(o - 1);
        before == kw(s::MOVE)
            || before == kw(s::RETURN)
            || matches!(before & 63, k::LP | k::LB | k::LC | k::COMMA | k::SEMI | k::EQ | k::FATARROW)
    }
    /// Is the block at `q` only an expression, where nothing needs a block?
    fn braces(&mut self, q: u32) {
        let g = self.g;
        let e = close(g, q);
        let (before, after) = (g.tok(q - 1), g.tok(e + 1));
        let ends = matches!(after & 63, k::COMMA | k::RP);
        let block = after & 63 == k::LC;
        let end = matches!(after & 63, k::SEMI | k::RC | k::COMMA);
        let what = match before & 63 {
            k::KW if block => match before >> 6 {
                s::IF => "`if` condition",
                s::WHILE => "`while` condition",
                // The end of the block may drop something.
                s::IN if g.edition_of(q) < "2024" => "`for` iterator expression",
                _ => return,
            },
            k::KW if end && before == kw(s::RETURN) => "`return` value",
            k::KW if end && before == kw(s::BREAK) => "`break` value",
            k::EQ if after == k::SEMI && self.assigns(q - 1) => "assigned value",
            k::SEMI if after & 63 == k::RB && e == q + 2 && g.tok(q + 1) & 63 == k::INT => "const expression",
            k::LB if after & 63 == k::RB && matches!(g.tok(q - 2) & 63, k::IDENT | k::RP | k::RB) => "index expression",
            k::LP | k::COMMA if ends && g.edition_of(q) < "2024" => match self.argument(q - 1) {
                Some((what, _)) => what,
                None => return,
            },
            _ => return,
        };
        if e == q + 1 || g.src[g.offset(q)..g.offset(e)].contains(&b'\n') {
            return;
        }
        // Statements, what has a block itself, and what may end where the braces do.
        let kept = |t: u32| {
            matches!(t & 63, k::SEMI | k::HASH | k::LIFE)
                || t & 63 == k::KW
                    && matches!(
                        t >> 6,
                        s::LET
                            | s::IF
                            | s::MATCH
                            | s::LOOP
                            | s::WHILE
                            | s::FOR
                            | s::UNSAFE
                            | s::CONST
                            | s::ASYNC
                            | s::RETURN
                            | s::BREAK
                            | s::CONTINUE
                    )
        };
        let inner = g.tok(q + 1);
        let raw = inner == k::AND && g.name_at(q + 2) == Some("raw");
        if raw || inner & 63 == k::LC || (q + 1..e).any(|p| kept(g.tok(p)) || block && g.tok(p) & 63 == k::LC) {
            return;
        }
        // A macro may make a statement.
        if (q + 1..e).any(|p| g.tok(p) & 63 == k::MACID) {
            return;
        }
        self.say(q, l::unused_braces, format!("unnecessary braces around {what}"));
    }
    /// Is the `=` at `q` that of an assignment, and not of a `let` or an item?
    fn assigns(&self, q: u32) -> bool {
        let g = self.g;
        let mut p = q - 1;
        while !matches!(g.tok(p) & 63, k::SEMI | k::LC | k::RC | k::EOF | k::GAP) {
            if matches!(g.tok(p) & 63, k::RP | k::RB) {
                p = open(g, p);
            } else if g.tok(p) & 63 == k::KW && g.tok(p) != kw(s::SELF) || matches!(g.tok(p) & 63, k::OR | k::HASH) {
                return false;
            }
            p -= 1;
        }
        true
    }
    /// Behind the `(` or `,` at `at` is an argument of a call: of a fn or of a method? And where the list of them ends.
    fn argument(&self, at: u32) -> Option<(&'static str, u32)> {
        let g = self.g;
        let mut o = at;
        while g.tok(o) & 63 != k::LP {
            if matches!(g.tok(o) & 63, k::EOF | k::GAP | k::SEMI | k::LC | k::LB | k::LT) {
                return None;
            }
            o -= 1;
            if matches!(g.tok(o) & 63, k::RP | k::RB | k::RC) {
                o = open(g, o) - 1;
            }
        }
        if g.tok(o - 1) & 63 != k::IDENT || g.tok(o - 2) & 63 == k::KW {
            return None;
        }
        let what = if g.tok(o - 2) == k::DOT {
            "method argument"
        } else {
            "function argument"
        };
        Some((what, close(g, o)))
    }
    /// Is the `(` at `q` needed?
    fn parens(&mut self, q: u32, me: In) {
        let g = self.g;
        // In an expansion those that the call of the macro has, as in `twice!((1 + 2))`.
        if q >= X0 && g.given(q).is_none() || q < X0 && me != In::Else && me != In::Fields {
            return;
        }
        let e = close(g, q);
        let (mut before, mut after) = (q - 1, e + 1);
        while g.tok(before) & 63 == k::NTO && g.tok(after) & 63 == k::NTC {
            (before, after) = (before - 1, after + 1);
        }
        let (p, n) = (g.tok(before), g.tok(after));
        let (end, block) = (matches!(n & 63, k::SEMI | k::RC | k::EOF), n & 63 == k::LC);
        // Something in it at its top that the parentheses may be there for.
        let has = |f: &dyn Fn(u32, u32) -> bool| {
            let mut i = q + 1;
            while i < e {
                if f(g.tok(i), g.tok(i - 1)) {
                    return true;
                }
                if matches!(g.tok(i) & 63, k::LP | k::LB | k::LC | k::NTO) {
                    i = close(g, i);
                }
                i += 1;
            }
            false
        };
        if self.around_type(q, e) {
            return self.say(q, l::unused_parens, "unnecessary parentheses around type".into());
        }
        let ty = |t: u32| t == kw(s::DYN) || t == kw(s::IMPL) || t == kw(s::FOR) || t == kw(s::FN);
        let what = match p & 63 {
            k::KW if block => match p >> 6 {
                s::IF => "`if` condition",
                s::WHILE => "`while` condition",
                s::MATCH => "`match` scrutinee expression",
                s::IN => "`for` iterator expression",
                _ => return,
            },
            k::KW
                if p == kw(s::LET)
                    && matches!(n, k::EQ | k::COLON)
                    && !has(&|t, _| matches!(t & 63, k::OR | k::DOT2 | k::DOT2EQ)) =>
            {
                "pattern"
            }
            k::KW if end || n == k::COMMA => match p >> 6 {
                s::RETURN => "`return` value",
                s::BREAK => "`break` value",
                _ => return,
            },
            k::EQ if n & 63 == k::SEMI || n == kw(s::ELSE) => "assigned value",
            k::EQ if block && !has(&|t, _| matches!(t & 63, k::ANDAND | k::OROR | k::DOT2 | k::DOT2EQ)) => {
                "`let` scrutinee expression"
            }
            k::MULEQ..=k::OREQ if n & 63 == k::SEMI => "assigned value",
            k::FATARROW if end || n == k::COMMA => "match arm expression",
            // Behind a `}` it may be a call.
            k::LC | k::SEMI if n & 63 == k::RC && !(p & 63 == k::LC && g.tok(before - 1) == kw(s::USE)) => {
                "block return value"
            }
            k::LC | k::COMMA | k::RC if n == k::FATARROW && !has(&|t, _| matches!(t & 63, k::DOT2 | k::DOT2EQ)) => {
                // The macro may ask for them.
                if q >= X0 {
                    return;
                }
                "pattern"
            }
            k::SEMI if n & 63 == k::RB && self.length(q) => "const expression",
            k::LB if n & 63 == k::RB && matches!(g.tok(before - 1) & 63, k::IDENT | k::RP | k::RB) => {
                "index expression"
            }
            k::LP | k::COMMA if n == k::COMMA || n & 63 == k::RP => {
                // What a macro makes of what another passes on is let be.
                if q >= X0 && g.head_of(q).is_none_or(|h| g.tok(h) >= X0) {
                    return;
                }
                let Some((what, end)) = self.argument(before) else {
                    return;
                };
                // `Some((A | B)) =>` in a macro.
                let behind = g.tok(end + 1);
                if q >= X0 && (behind == k::FATARROW || behind == k::EQ) {
                    return;
                }
                what
            }
            k::OR | k::OROR
                if (end || matches!(n & 63, k::COMMA | k::RP | k::RB)) && q < X0 && self.ends_parameters(before) =>
            {
                "closure body"
            }
            _ => return,
        };
        let i = g.tok(q + 1);
        if e == q + 1 || has(&|t, _| t == k::COMMA || t & 63 == k::EQ || ty(t)) {
            return;
        }
        if i == k::AND && g.name(g.tok(q + 2) >> 6) == "raw" && g.tok(q + 2) & 63 == k::IDENT {
            return;
        }
        // `(match x {..} + 1)` would end early.
        if i & 63 == k::KW
            && matches!(
                i >> 6,
                s::IF | s::MATCH | s::LOOP | s::WHILE | s::FOR | s::UNSAFE | s::CONST | s::ASYNC | s::TRY | s::LET
            )
            || matches!(i & 63, k::LC | k::LIFE)
        {
            return;
        }
        // Braces at the end of what a block follows.
        if (block || n == kw(s::ELSE))
            && g.tok(e - 1) & 63 == k::RC
            && !(p == kw(s::IN) && self.up_to_block(q, e))
            && !(block && p == k::EQ && i & 63 == k::MACID)
        {
            return;
        }
        if block
            && has(&|t, p| {
                t & 63 == k::LC && (p & 63 == k::IDENT || closes(p) || p == kw(s::SELFTY))
                    || t & 63 == k::KW && matches!(t >> 6, s::RETURN | s::BREAK | s::CONTINUE | s::MOVE)
                    || t == k::OR
                    || t == k::OROR && p & 63 == k::LP
            })
        {
            return;
        }
        self.say(q, l::unused_parens, format!("unnecessary parentheses around {what}"));
    }
}
