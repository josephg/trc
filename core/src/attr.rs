//! Attributes other than those that `collect::attrs` knows by their number: found by text, as they are rare.
use crate::{attributes::*, collect::*, glob::*, lex::*, link::LibKind, mac::Fragment};
use std::{
    collections::HashMap,
    sync::{atomic::Ordering::*, LazyLock},
};

/// Do any two of these have a bit in common?
pub const fn apart(l: &[u32]) -> bool {
    let (mut i, mut all) = (0, 0);
    while i < l.len() {
        if l[i] == 0 || all & l[i] != 0 {
            return false;
        }
        all |= l[i];
        i += 1;
    }
    true
}
/// In `Adt::der`.
pub const OPEN: u8 = 1 << 7;

/// Hints, lints and what only tools or other crates see.
const IGNORED: &[&str] = &[
    "allow_internal_unsafe",
    "allow_internal_unstable",
    "automatically_derived",
    "collapse_debuginfo",
    "coverage",
    "debugger_visualizer",
    "deprecated",
    "forbid",
    "ignore",
    "must_not_suspend",
    "no_builtins",
    "no_core",
    "no_link",
    "no_std",
    "non_exhaustive",
    "optimize",
    "pattern_complexity_limit",
    "move_size_limit",
    "must_use",
    "rustc_const_stable",
    "rustc_const_unstable",
    "sanitize",
    "should_panic",
    "stable",
    "target_feature",
    "type_length_limit",
    "unstable",
    "unstable_feature_bound",
    "used",
    "windows_subsystem",
];
/// Fns of core that lints are about, by `rustc_diagnostic_item`.
const LOOKED: &[&str] = &[
    "mem_drop",
    "ptr_drop_in_place",
    "ptr_drop_in_place_self",
    "mem_discriminant",
    "mem_variant_count",
    "ptr_null",
    "ptr_null_mut",
    "ptr_read",
    "ptr_read_unaligned",
    "ptr_replace",
    "ptr_write",
    "ptr_write_bytes",
    "ptr_write_unaligned",
    "slice_from_raw_parts",
    "slice_from_raw_parts_mut",
    "ptr_copy",
    "ptr_copy_nonoverlapping",
    "ptr_swap",
    "ptr_swap_nonoverlapping",
];
/// Those of them that need a feature.
const GATED: &[(&str, Feature)] = &[
    ("allow_internal_unsafe", Feature::AllowInternalUnsafe),
    ("allow_internal_unstable", Feature::AllowInternalUnstable),
    ("coverage", Feature::CoverageAttribute),
    ("move_size_limit", Feature::LargeAssignments),
    ("must_not_suspend", Feature::MustNotSuspend),
    ("pattern_complexity_limit", Feature::RustcAttrs),
    ("sanitize", Feature::Sanitize),
    ("stable", Feature::StagedApi),
    ("unstable", Feature::StagedApi),
    ("unstable_feature_bound", Feature::StagedApi),
    ("rustc_const_stable", Feature::StagedApi),
    ("rustc_const_unstable", Feature::StagedApi),
];
/// The same with `rustc_` before it: for messages, lints, stability, constants, and what may be implemented where.
/// `scalable_vector`: such a type is a struct like others, and its instructions are not known.
const RUSTC_IGNORED: &[&str] = &[
    "allow_const_fn_unstable",
    "allow_incoherent_impl",
    "allowed_through_unstable_modules",
    "assert_variance",
    "clean",
    "coherence_is_core",
    "comptime",
    "confusables",
    "const_stable_indirect",
    "conversion_suggestion",
    "default_body_unstable",
    "deny_explicit_impl",
    "paren_sugar",
    "deprecated_safe_2024",
    "diagnostic_item",
    "diagnostic_opaque",
    "do_not_const_check",
    "doc_primitive",
    "dummy",
    "dyn_incompatible_trait",
    "has_incoherent_inherent_impls",
    "inherit_overflow_checks",
    "insignificant_dtor",
    "intrinsic_const_stable_indirect",
    "lint_opt_deny_field_access",
    "lint_opt_ty",
    "legacy_const_generics",
    "lint_query_instability",
    "no_implicit_autorefs",
    "no_implicit_bounds",
    "no_mir_inline",
    "no_writable",
    "non_const_trait_method",
    "nonnull_optimization_guaranteed",
    "nounwind",
    "on_unimplemented",
    "preserve_ub_checks",
    "promotable",
    "pub_transparent",
    "show_spans",
    "unchecked_type_alias",
    "scalable_vector",
    "simd_monomorphize_lane_limit",
    "trivial_field_reads",
];
/// Others that rustc has, but for most of its own (`rustc_..`).
const KNOWN: &[&str] = &[
    "alloc_error_handler",
    "cfg_accessible",
    "cfi_encoding",
    "custom_mir",
    "derive_const",
    "ffi_const",
    "ffi_pure",
    "instruction_set",
    "patchable_function_entry",
    "lang",
    "link_ordinal",
    "loop_match",
    "const_continue",
    "needs_allocator",
    "needs_panic_runtime",
    "panic_runtime",
    "pin_v2",
    "prelude_import",
    "proc_macro",
    "proc_macro_attribute",
    "proc_macro_derive",
    "profiler_runtime",
    "reexport_test_harness_main",
    "register_tool",
    "register_attribute_tool",
    "register_lint_tool",
    "test_runner",
    "compiler_builtins",
];
/// Features that change what a program means without another syntax. All others are accepted: where they matter, what
/// they allow is an error.
const FEATURES: &[&str] =
    &["never_type_fallback", "ref_pat_eat_one_layer_2024", "ref_pat_eat_one_layer_2024_structural"];

enum Named {
    Known,
    Removed,
}
/// All names that rustc knows, from tools/features.py. `-NAME`: it was removed.
static FEATURE_NAMES: LazyLock<HashMap<&str, Named, Bh>> = LazyLock::new(|| {
    let read = |line: &'static str| match line.strip_prefix('-') {
        Some(name) => (name, Named::Removed),
        None => (line, Named::Known),
    };
    include_str!("features.txt").lines().map(read).collect()
});

/// Is there a feature `n`? A crate with `staged_api` makes its own, and libraries may.
fn known(g: &G, q: u32, n: &str) {
    let no = match FEATURE_NAMES.get(n) {
        Some(Named::Removed) => CompileError::new(q, "feature has been removed")
            .with_code(557)
            .label("feature has been removed")
            .raise(),
        Some(Named::Known) => return,
        None => "unknown feature",
    };
    if no == "unknown feature"
        && (g.feature("staged_api")
            || named_on_top(g, "staged_api")
            || g.crates.last().is_some_and(|c| {
                c.externs
                    .iter()
                    .any(|e| !matches!(&e.0[..], "core" | "alloc" | "std" | "proc_macro" | "test"))
            }))
    {
        return;
    }
    fail(q, format!("{no} `{n}`"));
}
/// Is `name` anywhere in the attributes `#![..]` at the start of the crate? `feature` may come later than what needs
/// it.
#[cold]
fn named_on_top(g: &G, name: &str) -> bool {
    let mut q = g.mac.top.load(Relaxed);
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG {
        let end = q + 3 + g.tok(q + 2).payload();
        if (q + 3..end).any(|i| g.tok(i).kind() == k::IDENT && g.name(g.tok(i).payload()) == name) {
            return true;
        }
        q = end;
    }
    false
}
/// Is the attribute at `p` one of those `#![..]` at the start of the crate?
#[cold]
pub fn on_top(g: &G, p: u32) -> bool {
    let mut q = g.mac.top.load(Relaxed);
    while q < p && g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG {
        q += 3 + g.tok(q + 2).payload();
        if p < q {
            return true;
        }
    }
    false
}
/// Attributes that are macros of the library, so an import may hide them, `use tokio::test;`: their bits in
/// `Shared::shadow`, behind those of derives.
pub const TESTS: [(&str, u32); 3] = [("test", 1 << 30), ("bench", 1 << 31), ("test_case", 1 << 29)];
/// Is the attribute at `p` one of those, and a foreign macro has its name?
#[cold]
pub fn hidden(g: &G, p: u32) -> bool {
    g.tok(p).kind() == k::IDENT
        && g.tok(p - 1) != k::PATH
        && g.tok(p + 1) != k::PATH
        && TESTS
            .iter()
            .any(|x| g.mac.shadow.peek() & x.1 != 0 && x.0 == g.name(g.tok(p).payload()))
}
/// The attribute at `p`, which ends before `end`, and to which something stays that no `cfg` cut out.
#[cold]
#[inline(never)]
pub fn other(g: &G, p: u32, end: u32, r: &mut Attributes) {
    let t = g.tok(p);
    if odd::wrongs(t) != 0 {
        return;
    }
    // A `$x:meta`, `unsafe(..)`.
    if t.kind() == k::NTO {
        if !matches!(g.fragment_at(p), Fragment::Meta | Fragment::Path) {
            fail(p, "expected identifier, found metavariable");
        }
        return attr(g, p + 1, p + t.payload(), r);
    }
    if t == kw(s::UNSAFE) {
        if g.tok(p + 1).kind() != k::LP {
            fail(p + 1, "expected `(`");
        }
        let n = g.tok(p + 2);
        if n == kw(s::UNSAFE) {
            fail(p + 2, "expected identifier, found keyword `unsafe`");
        }
        if n.kind() == k::IDENT
            && matches!(
                g.name(n.payload()),
                "inline"
                    | "cold"
                    | "derive"
                    | "repr"
                    | "allow"
                    | "warn"
                    | "deny"
                    | "expect"
                    | "test"
                    | "must_use"
                    | "macro_use"
                    | "macro_export"
                    | "doc"
                    | "path"
                    | "link_name"
                    | "track_caller"
                    | "feature"
                    | "recursion_limit"
                    | "global_allocator"
            )
            || n.kind() == k::IDENT && IGNORED.contains(&g.name(n.payload()))
        {
            refuse(g, end, p + 2, format!("`{}` is not an unsafe attribute", g.name(n.payload())));
        }
        if n.kind() == k::IDENT && g.name(n.payload()) == "diagnostic" && g.tok(p + 3) == k::PATH && !crate::inside() {
            refuse(g, end, p + 2, "this is not an unsafe attribute");
        }
        return attr(g, p + 2, p + 1 + g.tok(p + 1).payload(), r);
    }
    let first = p + (t == k::PATH) as u32;
    if g.tok(first).kind() != k::IDENT
        && !(g.tok(first).kind() == k::KW
            && g.tok(p + 1) == k::PATH
            && (matches!(g.tok(first).payload(), s::CRATE | s::SELF | s::SUPER)
                || crate::pm::is_crate(g, g.tok(first))))
    {
        fail(first, "expected identifier");
    }
    let n = g.name(g.tok(first).payload());
    if first != p || g.tok(p + 1) == k::PATH {
        let mut q = first;
        while g.tok(q + 1) == k::PATH {
            q += 2;
            if !matches!(g.tok(q).kind(), k::IDENT | k::KW) {
                fail(q, "expected identifier");
            }
        }
        if matches!(n, "rustfmt" | "clippy" | "diagnostic" | "miri" | "rust_analyzer") {
            if n == "diagnostic" && g.tok(p + 2).kind() == k::IDENT {
                crate::attrform::literal(g, p + 2, end);
            }
            return;
        }
        if n == "lint" || registered(g, g.tok(first), "register_attribute_tool") {
            return g.needs(p, Feature::RegisterTool);
        }
        // `core::prelude::v1::derive`: as if it were there without the path.
        if let Some((q, m)) = lib_path(g, p, end) {
            if (m.is_empty() && g.writes("derive_macro_global_path") || m.starts_with("prelude"))
                && matches!(g.name(g.tok(q).payload()), "derive" | "test" | "bench" | "global_allocator" | "cfg_eval")
            {
                return attr(g, q, end, r);
            }
        }
        if matches!(n, "core" | "std")
            && g.tok(first + 1) == k::PATH
            && g.name(g.tok(first + 2).payload()) == "contracts"
            && !g.feature("contracts")
        {
            return refuse(g, end, p, "use of unstable library feature `contracts`");
        }
        if matches!(n, "core" | "std") {
            refuse(g, end, p, "unsupported: this path to an attribute of the library");
            return;
        }
        if g.mac.procs.peek() {
            r.add(Attribute::Foreign);
            return;
        }
        refuse(g, end, first, format!("cannot find module or crate `{n}` in this scope"));
        return;
    }
    if g.mac.shadow.peek() != 0 && hidden(g, p) {
        r.add(Attribute::Foreign);
        return;
    }
    plain(g, p, end, n, r)
}
/// The same for one of the language, `n`, or of a macro.
pub fn plain(g: &G, p: u32, end: u32, n: &str, r: &mut Attributes) {
    if g.tok(p + 1) == k::EQ && g.tok(p + 2).kind() == k::INTBIG {
        number(g, p + 2);
    }
    form(g, p, end, n);
    // Bodies of other crates were checked when they were compiled.
    let lib = crate::inside() || !g.own(p);
    if !lib {
        crate::attrform::check(g, p, end, n, r.of_variant);
    }
    match n {
        "test" | "ignore" | "should_panic" if g.testing.peek() => g.tests.lock().unwrap().push((
            p,
            match n {
                "test" => 0,
                "ignore" => IGNORE,
                _ => SHOULD_PANIC,
            },
        )),
        "bench" if g.testing.peek() && g.real_std("rt", "lang_start", 1).is_some() => {
            g.tests.lock().unwrap().push((p, BENCH))
        }
        "proc_macro" | "proc_macro_attribute" | "proc_macro_derive" if g.procmac.peek() => {
            if n == "proc_macro_derive" {
                mac_name(g, p);
            } else if p + 1 != end {
                malformed(g, p, end);
            }
            g.tests.lock().unwrap().push((
                p,
                match n {
                    "proc_macro" => 16,
                    "proc_macro_attribute" => 32,
                    _ => 48,
                },
            ));
        }
        // `cargo test` does not say that the crate is one of macros.
        "proc_macro" | "proc_macro_attribute" | "proc_macro_derive" if g.testing.peek() => {}
        // Without `--test` these fns do not exist.
        "test" | "bench" | "test_case" => {
            if !lib {
                on_item(g, p, end, n);
            }
            r.add(Attribute::CutOut)
        }
        "no_mangle" | "export_name" | "link_section"
            if !lib
                && g.edition_of(p) >= "2024"
                && !(g.tok(p - 1).kind() == k::LP && g.tok(p - 2) == kw(s::UNSAFE)) =>
        {
            fail(p, "unsafe attribute used without unsafe")
        }
        "no_mangle" | "export_name" | "link_name" => {
            if n != "no_mangle" && called(g, p, end).is_none() && str_bytes(g.lit(value(g, p, end)), 0).contains(&0) {
                fail(p, format!("`{n}` may not contain null characters"));
            }
            let written = AttrText { at: p, end };
            r.add(Attribute::Symbol(match n {
                "no_mangle" => Symbol::NoMangle,
                "export_name" => Symbol::Export(written),
                _ => Symbol::Link(written),
            }));
        }
        "rustc_intrinsic" => {
            g.gate(p, "intrinsics");
            r.add(Attribute::Intrinsic);
        }
        // The checks of `assert_unsafe_precondition!`: taken in they would leave no room for what they guard.
        "rustc_no_mir_inline" => {
            g.needs(p, Feature::RustcAttrs);
            if !r.of_variant {
                r.add(Attribute::Inline(Inline::Never));
            }
        }
        "track_caller" => r.add(Attribute::TrackCaller),
        "target_feature" => {
            r.add(Attribute::TargetFeature);
            if g.tok(p + 1).kind() == k::LP {
                crate::features::check(g, p, end);
            }
        }
        "global_allocator" => r.add(Attribute::GlobalAllocator),
        "rustc_builtin_macro" => {
            g.needs(p, Feature::RustcAttrs);
            r.add(Attribute::BuiltinMacro { is_named: g.tok(p + 1).kind() == k::LP });
        }
        "default" if r.of_variant => {
            if p + 1 != end {
                fail(p, "`#[default]` attribute does not accept a value");
            }
            if r.has(Attribute::DefaultVariant) {
                fail(default_at(g, p), "multiple declared defaults");
            }
            r.add(Attribute::DefaultVariant);
        }
        // Ours: a `Drop` that does nothing but drop what the value holds. Only in core.
        // What a `cfg` cuts out no derive sees anyway.
        "cfg_eval" if p + 1 == end && g.writes("cfg_eval") => {}
        "rustc_strict_coherence" => {
            g.needs(p, Feature::RustcAttrs);
            g.needs(end + 1, Feature::WithNegativeCoherence);
        }
        "rustc_specialization_trait" => {
            g.needs(p, Feature::RustcAttrs);
            r.add(Attribute::SpecializationTrait);
        }
        "rustc_allow_lifetime_dependent_specialization" | "rustc_unsafe_specialization_marker" => {
            g.needs(p, Feature::RustcAttrs);
            r.add(Attribute::SpecializationMarker);
        }
        "rustc_coinductive" => {
            g.needs(p, Feature::RustcAttrs);
            r.add(Attribute::Coinductive);
        }
        "fundamental" => {
            g.needs(p, Feature::Fundamental);
            r.add(Attribute::Fundamental);
        }
        "marker" => {
            if p + 1 != end {
                malformed(g, p, end);
            }
            g.needs(p, Feature::MarkerTraitAttr);
            if !lib && !of_trait(g, end) {
                refuse(g, end, p, "the `marker` attribute can only be used on traits");
            }
            r.add(Attribute::Marker);
        }
        // What a value drops may be gone already: only a borrow checker would ask.
        "may_dangle" => {
            if !lib {
                g.needs(p, Feature::DropckEyepatch);
                if !of_drop(g, end) {
                    refuse(
                        g,
                        end,
                        p,
                        "`#[may_dangle]` must be applied to a lifetime or type generic parameter in `Drop` impl",
                    );
                }
            }
        }
        "non_exhaustive" => r.add(Attribute::NonExhaustive),
        "no_implicit_prelude" => {
            if p + 1 != end {
                malformed(g, p, end);
            }
            g.mac.feats.add(Feature::NoImplicitPrelude);
            r.add(Attribute::NoPrelude);
        }
        "link" => {
            link(g, p, end);
            r.add(Attribute::Library(AttrText { at: p, end }));
        }
        // `opts` has read them.
        // Before an item it means nothing.
        "crate_type"
            if !on_top(g, p)
                && g.tok(p + 1) == k::EQ
                && g.tok(p + 2).kind() == k::MACID
                && g.name(g.tok(p + 2).payload()) == "concat" => {}
        "crate_type" | "crate_name" => {
            value(g, p, end);
        }
        // For the crate only where it starts. Anywhere else they do nothing, but must be right, as with rustc; that may
        // also be in what a wrong cut takes for a module.
        "recursion_limit" => {
            let v = value(g, p, end);
            match std::str::from_utf8(&str_bytes(g.lit(v), 0)).ok().and_then(|x| x.parse().ok()) {
                Some(n) => {
                    if on_top(g, p) {
                        g.mac.limit.store(n, Relaxed);
                    }
                }
                None => fail(p, "`limit` must be a non-negative integer"),
            }
        }
        "feature" => {
            if g.tok(p + 1).kind() != k::LP {
                fail(p, "malformed `feature` attribute input");
            }
            let on = on_top(g, p);
            for q in p + 2..end - 1 {
                let t = g.tok(q);
                if (q - p) % 2 != 0 {
                    if t != k::COMMA {
                        fail(q, "malformed `feature` attribute input");
                    }
                    continue;
                }
                if t.kind() != k::IDENT {
                    fail(q, "malformed `feature` attribute input");
                }
                if !on {
                    continue;
                }
                let n = g.name(t.payload());
                g.mac.named.lock().unwrap().push(t.payload());
                for feature in Feature::named(n) {
                    g.mac.feats.add(*feature);
                }
                if !lib {
                    known(g, q, n);
                }
                if FEATURES.contains(&n) && !lib {
                    fail(q, format!("unsupported feature `{n}`"));
                }
            }
            // Also if all of them are stable by now.
            if on && !lib && end - 1 > p + 2 && !crate::UNSTABLE.load(Relaxed) {
                let start = if g.tok(p - 2) == k::BANG { p - 3 } else { p };
                CompileError::new(start, "`#![feature]` may not be used on the stable release channel")
                    .with_code(554)
                    .marking(crate::marks::Extent::UpTo(end + 1))
                    .raise();
            }
        }
        "no_std" | "no_core" if n == "no_std" || lib => {
            if on_top(g, p) {
                g.mac.feats.add(Feature::NoStd);
            }
        }
        // As if without a prelude: what the compiler itself needs of the library stays that of core.
        "no_core" => {
            if p + 1 != end {
                malformed(g, p, end);
            }
            if on_top(g, p) {
                g.mac.feats.add(Feature::NoStd);
                g.mac.feats.add(Feature::NoImplicitPrelude);
                r.add(Attribute::NoPrelude);
                mark(g, Late::NoCore, p, end);
            }
        }
        // The one named `prelude`, see `prelude_of`.
        "prelude_import" if lib || g.core.peek().is_open() => {}
        // How a type is written in checks of calls that we do not make.
        "cfi_encoding" if lib => {}
        "register_tool" | "register_attribute_tool" | "register_lint_tool" => g.needs(p, Feature::RegisterTool),
        // Of a macro: `semiopaque` is what a `macro_rules!` is, `opaque` a `macro`.
        "rustc_macro_transparency" => {
            g.needs(p, Feature::RustcAttrs);
            match &str_bytes(g.lit(value(g, p, end)), 0)[..] {
                b"semiopaque" | b"semitransparent" | b"transparent" => r.add(Attribute::SemiOpaque),
                b"opaque" => {}
                _ => fail(p, "unsupported attribute `rustc_macro_transparency` with this value"),
            }
        }
        // The real core has no other name for these.
        "rustc_diagnostic_item" if crate::inside() => {
            if g.tok(p + 2).kind() == k::STR {
                let l = &str_bytes(g.lit(value(g, p, end)), 0)[..];
                let l: &[u8] = match l {
                    b"PartialEq" => b"partial_eq",
                    b"Eq" => b"eq",
                    b"IntoIterator" => b"into_iterator",
                    b"Debug" | b"Default" | b"Hash" | b"Ord" | b"Result" => l,
                    _ => {
                        if LOOKED.contains(&std::str::from_utf8(l).unwrap_or("")) {
                            r.add(Attribute::Looked);
                        }
                        return;
                    }
                };
                if let Some(lang) = La::named(l) {
                    r.add(Attribute::Lang(lang));
                }
            }
        }
        "rustc_no_implicit_autorefs" if crate::inside() => r.add(Attribute::Looked),
        _ if IGNORED.contains(&n) => {
            if let Some(x) = GATED.iter().find(|x| x.0 == n) {
                g.needs(p, x.1);
            }
        }
        // More pairs of impls conflict with it, but no program has another meaning.
        // An old name of `macro_use`.
        "macro_escape" if p + 1 == end => r.add(Attribute::MacroEscape),
        "rustc_splat" => {
            g.needs(p, Feature::Splat);
            let (mut q, mut d) = (p - 2, 0);
            if matches!(g.tok(q - 1).kind(), k::LP | k::COMMA | k::RB) {
                loop {
                    q -= 1;
                    match g.tok(q).kind() {
                        k::RP | k::RB | k::RC => d += 1,
                        k::LP if d == 0 => break,
                        k::LP | k::LB if d != 0 => d -= 1,
                        k::LC if d != 0 => d -= 1,
                        k::LC | k::LB | k::EOF => {
                            q = 0;
                            break;
                        }
                        _ => {}
                    }
                }
            } else {
                q = 0;
            }
            if q == 0 {
                fail(p, "the `rustc_splat` attribute cannot be used here");
            }
            if g.tok(q - 1) == kw(s::FN) {
                fail(p, "unsupported: `rustc_splat` in the type of a fn pointer");
            }
            r.add(Attribute::Splat);
        }
        "rustc_scalable_vector" if g.target.arch != crate::target::Arch::Arm64 => {
            fail(p, "scalable vectors are not supported on this architecture")
        }
        _ if n.strip_prefix("rustc_").is_some_and(|n| RUSTC_IGNORED.contains(&n)) => g.needs(p, Feature::RustcAttrs),
        // Of std: the fns that core and alloc call without knowing them, and what says nothing here or, for `linkage`,
        // only to the linker.
        "panic_handler" if lib => r.add(Attribute::Symbol(Symbol::PanicHandler)),
        "rustc_std_internal_symbol" if lib => r.add(Attribute::Symbol(Symbol::OfStd)),
        // Ours, see `Collect::global_asm`.
        "rustc_global_asm" => r.add(Attribute::Symbol(Symbol::GlobalAsm)),
        "panic_handler" => {
            placed(g, p, end, FNS);
            r.add(Attribute::Symbol(Symbol::PanicHandler));
            mark(g, Late::PanicHandler, p, end);
        }
        "rustc_main" if !lib => {
            g.needs(p, Feature::RustcAttrs);
            mark(g, Late::Main, p, end);
        }
        "rustc_must_implement_one_of" if !lib => {
            g.needs(p, Feature::RustcAttrs);
            mark(g, Late::MustImplementOneOf, p, end);
        }
        // Whatever needs to see what a `cfg` leaves sees it anyway.
        "cfg_eval" => g.needs(p, Feature::CfgEval),
        // A macro of std's own, for its documentation.
        "rustdoc_skip_body" if lib => {}
        "no_main" => {
            if on_top(g, p) && !lib {
                g.mac.feats.add(Feature::NoMain);
            }
        }
        // Of assembler, for stack probes. Nothing in Rust names these fns.
        "naked" if lib => r.add(Attribute::CutOut),
        "naked" => {
            if g.tok(p - 1).kind() != k::LP || g.tok(p - 2) != kw(s::UNSAFE) {
                fail(p, "unsafe attribute used without unsafe");
            }
            naked(g, end, p);
        }
        "compiler_builtins" if lib => {}
        "coroutine" => {
            g.needs(p, Feature::Coroutines);
            if !starts_closure(g, end + 1) {
                placed(g, p, end, 0);
                refuse(g, end, p, "the `coroutine` attribute can only be used on closures");
            }
        }
        "rustc_capture_analysis" => {
            if p + 1 != end {
                malformed(g, p, end);
            }
            g.needs(p, Feature::RustcAttrs);
            if !starts_closure(g, end + 1) {
                refuse(g, end, p, "the `rustc_capture_analysis` attribute can only be used on closures");
            }
        }
        "link_ordinal" if !lib => crate::attrform::link_ordinal(g, p, end),
        "rustc_force_inline" if !lib => crate::attrform::force_inline(g, p, end),
        _ if !lib && n.starts_with("rustc_dump_") => crate::dump::attribute(g, p, end, &n[11..]),
        "define_opaque" => {
            if g.tok(p + 1).kind() != k::LP || p + 2 + g.tok(p + 1).payload() != end {
                malformed(g, p, end);
            }
            g.needs(p, Feature::TypeAliasImplTrait);
            if fn_behind(g, end).is_none() && const_behind(g, end).is_none() {
                refuse(g, end, p, "`#[define_opaque]` attribute cannot be used here");
            }
            g.definers.lock().unwrap().push(p + 2);
        }
        "linkage" if lib && &str_bytes(g.lit(value(g, p, end)), 0)[..] == b"extern_weak" => {
            r.add(Attribute::ExternWeak)
        }
        // Of other libraries and programs. What says how names clash is nothing to us, as there is one of each.
        "linkage" if !lib => {
            g.needs(p, Feature::Linkage);
            placed(g, p, end, FNS | STATIC);
            if fn_behind(g, end).is_some() && crate::attrform::is_const(g, end) {
                refuse(g, end, p, "`const fn` are incompatible with the `linkage` attribute");
            }
            match &str_bytes(g.lit(value(g, p, end)), 0)[..] {
                b"extern_weak" => {
                    r.add(Attribute::ExternWeak);
                    mark(g, Late::Linkage, p, end);
                }
                b"available_externally" | b"linkonce" | b"linkonce_odr" | b"weak" | b"weak_odr" => {}
                _ => malformed(g, p, end),
            }
        }
        "link_section" => section(g, p, end, r),
        "alloc_error_handler"
        | "ffi_const"
        | "ffi_pure"
        | "linkage"
        | "panic_runtime"
        | "needs_allocator"
        | "needs_panic_runtime"
        | "default_lib_allocator"
        | "unstable_removed"
            if lib => {}
        "lang" if lib => {}
        "thread_local" => {
            g.needs(p, Feature::ThreadLocal);
            placed(g, p, end, STATIC);
            r.add(Attribute::ThreadLocal);
            mark(g, Late::ThreadLocal, p, end);
        }
        _ if lib && n.starts_with("rustc_") => {}
        "instruction_set"
            if g.tok(p + 1).kind() == k::LP
                && g.tok(p + 2).kind() == k::IDENT
                && g.name(g.tok(p + 2).payload()) == "arm" =>
        {
            fail(p, "this target does not support `#[instruction_set(arm::*)]`")
        }
        "proc_macro" | "proc_macro_attribute" | "proc_macro_derive" if fn_behind(g, end).is_none() => {
            refuse(g, end, p, format!("the `{n}` attribute cannot be used on this item"))
        }
        _ if KNOWN.contains(&n) || n.starts_with("rustc_") => refuse(g, end, p, missing(g, n)),
        // Of a derive, or a macro.
        _ if g.mac.procs.peek() => {
            if !g.mac.helpers.iter().any(|h| h == n) || g.mac.attrs.iter().any(|a| a == n) {
                r.add(Attribute::Foreign);
            }
        }
        _ => match renamed(g, p).map(|s| (s, g.name(s))) {
            Some((s, "derive")) => crate::collect::attr_as(g, p, end, r, s),
            Some((_, n @ ("test" | "bench" | "global_allocator" | "cfg_eval"))) => plain(g, p, end, n, r),
            _ => refuse(g, end, p, format!("cannot find attribute `{n}` in this scope")),
        },
    }
}
/// What of the library the name at `p`, of an attribute, stands for by a `use X as name;` in this file: the nearest one
/// before it, or else behind it.
#[cold]
pub fn renamed(g: &G, p: u32) -> Option<u32> {
    let t = g.tok(p);
    let ends = |i: &u32| *i == 0 || g.tok(*i).kind() == k::EOF;
    let of = |i: &u32| {
        if g.tok(*i) != t || g.tok(*i - 1) != kw(s::AS) || g.tok(*i - 2).kind() != k::IDENT {
            return None;
        }
        let mut q = *i - 2;
        while !matches!(g.tok(q), k::SEMI | k::EOF) && g.tok(q) != kw(s::USE) {
            q -= 1;
        }
        if g.tok(q) != kw(s::USE) {
            return None;
        }
        q += 1 + (g.tok(q + 1) == k::PATH) as u32;
        (q == *i - 2 || g.tok(q).kind() == k::LC || matches!(g.name(g.tok(q).payload()), "core" | "std"))
            .then(|| g.tok(*i - 2).payload())
    };
    (4..p)
        .rev()
        .take_while(|i| !ends(i))
        .find_map(|i| of(&i))
        .or_else(|| (p..).take_while(|i| !ends(i)).find_map(|i| of(&i)))
}
/// Is there a closure at `q`, behind other attributes?
#[cold]
fn starts_closure(g: &G, mut q: u32) -> bool {
    while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        q += 2 + g.tok(q + 1).payload();
    }
    while [s::MOVE, s::STATIC, s::ASYNC, s::CONST].iter().any(|w| g.tok(q) == kw(*w)) {
        q += 1;
    }
    matches!(g.tok(q), k::OR | k::OROR)
}
/// Has the closure at `q` a `#[rustc_capture_analysis]`?
#[cold]
pub fn shows_captures(g: &G, q: u32) -> bool {
    let mut before = g.back(q);
    while before.step_if(|t| [s::MOVE, s::STATIC, s::ASYNC, s::CONST].iter().any(|w| t == kw(*w))) {}
    std::iter::from_fn(|| before.attribute()).any(|(open, _)| {
        let name = g.tok(open + 1);
        name.kind() == k::IDENT && g.name(name.payload()) == "rustc_capture_analysis"
    })
}
/// Notes the attribute at `p`, for `attrform::later`.
pub fn mark(g: &G, what: Late, p: u32, end: u32) {
    g.marks.lock().unwrap().push((what, AttrText { at: p, end }));
}
/// `link_section = "..."`: where something is does not matter, but for a static with fns that are called before `main`,
/// see `Fx::before_main`, and for those between the bounds of a section that somebody asks for, see `link::sections`.
#[cold]
fn section(g: &G, p: u32, end: u32, r: &mut Attributes) {
    let literal = value(g, p, end);
    let v = str_bytes(g.lit(literal), 0);
    if v.contains(&0) {
        fail(p, "`link_section` may not contain null characters");
    }
    if g.target.os == "macos" {
        let l: Vec<_> = v.split(|c| *c == b',').map(|x| x.trim_ascii()).collect();
        if l.len() < 2 || l[0].len() > 16 || !(1..=16).contains(&l[1].len()) {
            fail(p, "invalid Mach-O section specifier");
        }
    }
    // In a library of Rust's this is for programs whose `main` is not of Rust.
    if !crate::inside() && matches!(g.target.os, "macos" | "linux" | "freebsd") && of_static(g, end) {
        r.add(Attribute::Section(literal));
    }
    if crate::linknames::early(g, &v).is_some() {
        return;
    }
    let has = |n: &[u8]| v.windows(n.len()).any(|w| w == n);
    // The names of another format are names like any others.
    let names: &[&[u8]] = match g.target.os {
        "macos" => &[b"mod_init_func", b"mod_term_func"],
        "windows" => &[b".CRT$"],
        _ => &[b"init_array", b"fini_array", b".ctors", b".dtors", b".init", b".fini"],
    };
    if names.iter().any(|n| has(n)) {
        refuse(g, end, p, "unsupported: code that runs before `main`");
    }
}
/// Is the item with the attribute that ends at `q` a static?
fn of_static(g: &G, mut q: u32) -> bool {
    while !matches!(g.tok(q).kind(), k::SEMI | k::EQ | k::LC | k::EOF) && g.tok(q) != kw(s::FN) {
        if g.tok(q) == kw(s::STATIC) {
            return true;
        }
        q += if g.tok(q) == k::HASH {
            1 + g.tok(q + 1).payload()
        } else {
            0
        } + 1;
    }
    false
}
/// Calls `f` with where the name is of each attribute in front of the one that `p` is in.
#[cold]
pub fn before(g: &G, p: u32, f: impl Fn(u32)) {
    let mut b = p;
    while g.tok(b).kind() != k::LB {
        b -= 1;
    }
    let mut before = g.back(b);
    before.step_if(|t| t == k::HASH);
    while let Some((open, _)) = before.attribute() {
        f(open + 1);
    }
}
/// `#[unsafe(naked)]`: is there only a `naked_asm!` in the fn behind it?
#[cold]
fn naked(g: &G, end: u32, p: u32) {
    let mut q = end + 2;
    // Other attributes, and what is in front of the body.
    let other = |q: u32| {
        if g.tok(q).kind() == k::IDENT
            && matches!(
                g.name(g.tok(q).payload()),
                "inline" | "track_caller" | "target_feature" | "test" | "optimize" | "no_sanitize"
            )
        {
            fail(q, "attribute incompatible with `#[unsafe(naked)]`");
        }
    };
    before(g, p, other);
    while !matches!(g.tok(q), t if t == kw(s::FN)) {
        if g.tok(q).kind() == k::LB {
            other(q + 1);
        }
        if matches!(g.tok(q).kind(), k::LB | k::LP) {
            q += g.tok(q).payload();
        } else if matches!(g.tok(q).kind(), k::LC | k::EOF) {
            fail(p, "`#[naked]` can only be applied to functions with a body");
        }
        q += 1;
    }
    // The first group in parentheses has the parameters: a name or `_` before each colon.
    let mut params = true;
    while g.tok(q).kind() != k::LC {
        if params && g.tok(q).kind() == k::LP {
            params = false;
            let (from, e) = (q + 1, q + g.tok(q).payload());
            let mut i = from;
            while i < e {
                if g.tok(i) == k::COLON
                    && !((g.tok(i - 1).kind() == k::IDENT
                        || g.tok(i - 1) == kw(s::UNDERSCORE)
                        || g.tok(i - 1) == kw(s::SELF))
                        && (i - 1 == from || matches!(g.tok(i - 2).kind(), k::COMMA | k::RB | k::LT)))
                {
                    fail(i - 1, "patterns not allowed in naked function parameters");
                }
                i += if matches!(g.tok(i).kind(), k::LB | k::LP | k::LC) {
                    g.tok(i).payload() + 1
                } else {
                    1
                };
            }
        }
        if matches!(g.tok(q).kind(), k::LB | k::LP) {
            q += g.tok(q).payload();
        } else if matches!(g.tok(q), k::SEMI | k::EOF) {
            fail(p, "`#[naked]` can only be applied to functions with a body");
        }
        q += 1;
    }
    g.nakeds.lock().unwrap().push(q);
    let mut e = q + g.tok(q).payload();
    // Blocks around it, then the path of the macro.
    loop {
        q += 1;
        let u = (g.tok(q) == kw(s::UNSAFE)) as u32;
        if g.tok(q + u).kind() != k::LC {
            break;
        }
        q += u;
        let i = q + g.tok(q).payload();
        if i + 1 != e && !(g.tok(i + 1) == k::SEMI && i + 2 == e) {
            break;
        }
        e = i;
    }
    while g.tok(q) == k::PATH
        || g.tok(q).kind() == k::IDENT && g.tok(q + 1) == k::PATH
        || matches!(g.tok(q), t if t == kw(s::CRATE))
    {
        q += 1;
    }
    let i = q + 2 + g.tok(q + 2).payload();
    if g.tok(q).kind() != k::MACID
        || g.name(g.tok(q).payload()) != "naked_asm"
        || g.tok(q + 1).kind() != k::BANG
        || !matches!(g.tok(q + 2).kind(), k::LP | k::LB | k::LC)
        || i + 1 != e && !(g.tok(i + 1) == k::SEMI && i + 2 == e)
    {
        fail(p, "naked functions must contain a single `naked_asm!` invocation");
    }
}
/// Fails at `p`, unless a later `cfg` cuts out what the attribute that ends before `end` is of.
#[cold]
/// For a path at `p` into the library: where its last name is, and the module before that with where it is.
pub fn lib_path(g: &G, p: u32, end: u32) -> Option<(u32, String)> {
    let mut q = p + (g.tok(p) == k::PATH) as u32;
    if g.tok(q).kind() != k::IDENT || !matches!(g.name(g.tok(q).payload()), "core" | "std") {
        return None;
    }
    let mut m = String::new();
    loop {
        if g.tok(q + 1) != k::PATH || g.tok(q + 2).kind() != k::IDENT || q + 2 >= end {
            return None;
        }
        q += 2;
        if g.tok(q + 1) != k::PATH {
            return Some((q, m));
        }
        if !m.is_empty() {
            m += "::";
        }
        m += g.name(g.tok(q).payload());
    }
}
pub fn refuse(g: &G, end: u32, p: u32, e: impl Into<String>) {
    if stays(g, end, p) {
        fail(p, e);
    }
}
/// Does what the attribute at `p` is for, which ends before `end`, stay in spite of any `cfg` between them?
pub fn stays(g: &G, end: u32, p: u32) -> bool {
    let end = end + (g.tok(end).kind() == k::RP && g.tok(end + 1).kind() == k::RB) as u32;
    let (mut q, on) = (end + 1, g.tok(end).kind() == k::RB && g.tok(p - 1).kind() != k::BANG);
    while on && g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        if g.tok(q + 2) == tok(k::IDENT, s::CFG) && g.tok(q + 3).kind() == k::LP && !g.cfg_ahead(&mut (q + 4)) {
            return false;
        }
        q += 2 + g.tok(q + 1).payload();
    }
    true
}
#[cold]
#[inline(never)]
pub fn malformed(g: &G, p: u32, end: u32) {
    // Another one behind a value.
    if let Some(q) =
        (p + 3..end).find(|q| g.tok(*q - 1) == k::EQ && g.tok(*q).kind() == k::STR && g.tok(*q + 1).kind() == k::IDENT)
    {
        refuse(g, end, q, "attribute items not separated with `,`");
    }
    refuse(g, end, p, format!("malformed `{}` attribute input", g.name(g.tok(p).payload())));
}
/// `#[test]` cuts off an item, but nothing else: a field, a variant, an arm.
#[cold]
fn on_item(g: &G, p: u32, end: u32, n: &str) {
    let q = crate::attrform::item(g, end);
    if (g.tok(q).kind() == k::IDENT || g.tok(q) == kw(s::UNDERSCORE))
        && matches!(g.tok(q + 1).kind(), k::COLON | k::COMMA | k::LP | k::LC | k::RC | k::EQ | k::FATARROW | k::OR)
    {
        fail(p, format!("expected non-macro attribute, found attribute macro `{n}`"));
    }
}
/// What an attribute may be before.
pub const PLACES: [&str; 14] = [
    "structs",
    "enums",
    "traits",
    "modules",
    "functions",
    "statics",
    "constants",
    "type aliases",
    "use statements",
    "unions",
    "macro defs",
    "impl blocks",
    "extern crates",
    "foreign modules",
];
pub const STRUCT: u32 = 1;
pub const ENUM: u32 = 2;
pub const TRAIT: u32 = 4;
pub const MODULE: u32 = 8;
pub const IMPL: u32 = 1 << 11;
pub const STATIC: u32 = 32;
pub const CONST: u32 = 64;
pub const TYPE: u32 = 128;
pub const UNIONS: u32 = 1 << 9;
pub const MACRO: u32 = 1 << 10;
pub const CRATE: u32 = 1 << 12;
pub const FNS: u32 = 16;
pub const NO_MACRO: u32 = !(1 << 10);
pub const ADTS: u32 = STRUCT | ENUM | UNIONS;
/// Fails unless the attribute at `p`, which ends before `end`, is before one of `at`, or before something that is no
/// item.
#[inline]
pub fn placed(g: &G, p: u32, end: u32, at: u32) {
    if at == FNS && (g.tok(end + 1) == kw(s::FN) || g.tok(end + 1) == kw(s::PUB) && g.tok(end + 2) == kw(s::FN)) {
        return;
    }
    let x = place(g, p, end);
    if x < 32 && at >> x & 1 == 0 {
        if g.name(g.tok(p).payload()) == "derive" {
            let start = (1..p).rev().find(|q| g.tok(*q) == k::HASH).unwrap_or(p);
            if stays(g, end, p) {
                let behind = g.behind_tree(start + 1);
                CompileError::new(start, "`derive` may only be applied to `struct`s, `enum`s and `union`s")
                    .marking(crate::marks::Extent::UpTo(behind))
                    .beside(behind, crate::marks::Extent::Item, "not a `struct`, `enum` or `union`")
                    .raise();
            }
            return;
        }
        refuse(
            g,
            end,
            p,
            format!("the `{}` attribute cannot be used on {}", g.name(g.tok(p).payload()), PLACES[x as usize]),
        );
    }
}
/// The item after the attribute: index in `PLACES`, or 32.
#[inline(never)]
pub fn place(g: &G, p: u32, end: u32) -> u32 {
    let (p, end) = if g.tok(end).kind() == k::RP && g.tok(p - 2) == kw(s::UNSAFE) {
        (p - 2, end + 1)
    } else {
        (p, end)
    };
    if g.tok(end).kind() != k::RB || g.tok(p - 1).kind() != k::LB || g.tok(p - 2) != k::HASH {
        return 32;
    }
    let mut q = end + 1;
    while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        q += 2 + g.tok(q + 1).payload();
    }
    if g.tok(q) == kw(s::PUB) {
        q += 1;
        if g.tok(q).kind() == k::LP {
            q += g.tok(q).payload() + 1;
        }
    }
    loop {
        let (t, n) = (g.tok(q), g.tok(q + 1));
        let id = n.kind() == k::IDENT;
        if t.kind() == k::IDENT {
            return match g.name(t.payload()) {
                "union" if id => 9,
                _ => 32,
            };
        }
        if t.kind() == k::MACID {
            return if g.name(t.payload()) == "macro_rules" { 10 } else { 32 };
        }
        if t.kind() != k::KW {
            return 32;
        }
        return match t.payload() {
            s::STRUCT => 0,
            s::ENUM => 1,
            s::TRAIT => 2,
            s::MOD => 3,
            s::FN if n.kind() != k::LP => 4,
            s::TYPE => 7,
            s::USE => 8,
            s::IMPL => 11,
            s::STATIC if id || n == kw(s::MUT) || n == kw(s::UNDERSCORE) => 5,
            s::CONST if id || n == kw(s::UNDERSCORE) => 6,
            s::EXTERN if n == kw(s::CRATE) => 12,
            s::EXTERN if n.kind() == k::LC || n.kind() == k::STR && g.tok(q + 2).kind() == k::LC => 13,
            s::EXTERN => {
                q += 1 + (n.kind() == k::STR) as u32;
                continue;
            }
            s::CONST | s::UNSAFE | s::ASYNC if n.kind() == k::KW || n == crate::lex::GENI => {
                q += 1;
                continue;
            }
            _ => 32,
        };
    }
}
/// Does the fn after the attribute that ends before `q` have another ABI than Rust's?
fn other_abi(g: &G, mut q: u32) -> bool {
    while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        q += 2 + g.tok(q + 1).payload();
    }
    while matches!(g.tok(q).kind(), k::KW | k::LP | k::IDENT)
        && !matches!(g.tok(q), x if x == kw(s::FN) || x == kw(s::EXTERN))
    {
        q += if g.tok(q).kind() == k::LP {
            g.tok(q).payload() + 1
        } else {
            1
        };
    }
    g.tok(q) == kw(s::EXTERN)
        && (g.tok(q + 1) == kw(s::FN)
            || g.tok(q + 1).kind() == k::STR && str_bytes(g.lit(g.tok(q + 1).payload()), 0) != b"Rust")
}
/// Are the arguments of attribute `n` at `p` in one of its forms, and is it before something that may have it?
fn form(g: &G, p: u32, end: u32, n: &str) {
    let (t, word) = (g.tok(p + 1), p + 1 == end);
    if g.tok(p - 1).kind() == k::LB
        && g.tok(p - 2) == k::BANG
        && g.tok(p - 3) == k::HASH
        && matches!(n, "derive" | "test" | "bench" | "test_case" | "global_allocator" | "cfg_eval" | "cfg_accessible")
    {
        fail(p, format!("`{n}` attribute cannot be used at crate level"));
    }
    // `$x:literal`, `concat!(..)`
    if (p + 1..end).any(|q| matches!(g.tok(q).kind(), k::NTO | k::MACID)) {
        return;
    }
    let text = || t == k::EQ && g.tok(p + 2).kind() == k::STR && p + 3 == end;
    // `(a = "..", b = "..")` with names of `l`, each once.
    let pairs = |l: &[&str]| {
        t.kind() == k::LP && {
            let (mut q, e, mut seen) = (p + 2, end - 1, 0u32);
            loop {
                if q == e {
                    break true;
                }
                let Some(i) = l
                    .iter()
                    .position(|x| g.tok(q).kind() == k::IDENT && *x == g.name(g.tok(q).payload()))
                else {
                    break false;
                };
                if g.tok(q + 1) != k::EQ
                    || g.tok(q + 2).kind() != k::STR
                    || seen >> i & 1 != 0
                    || q + 3 > e
                    || q + 3 < e && g.tok(q + 3) != k::COMMA
                {
                    break false;
                }
                seen |= 1 << i;
                q = (q + 4).min(e);
            }
        }
    };
    let ok = match n {
        "cold"
        | "track_caller"
        | "non_exhaustive"
        | "no_mangle"
        | "automatically_derived"
        | "no_core"
        | "no_std"
        | "no_link"
        | "no_builtins" => word,
        "must_use" | "ignore" => word || text(),
        "should_panic" => word || text() || pairs(&["expected"]),
        "deprecated" => word || text() || pairs(&["since", "note", "suggestion"]),
        "used" => {
            word || t.kind() == k::LP && p + 4 == end && matches!(g.name(g.tok(p + 2).payload()), "compiler" | "linker")
        }
        "target_feature" => {
            t.kind() == k::LP && p + 3 != end && (g.tok(p + 3) == k::EQ && g.tok(p + 4).kind() == k::STR)
        }
        "windows_subsystem" => {
            text() && matches!(&str_bytes(g.lit(g.tok(p + 2).payload()), 0)[..], b"console" | b"windows")
        }
        "test" => word,
        "global_allocator" => {
            if !word {
                fail(p, "malformed `global_allocator` attribute input");
            }
            if matches!(place(g, p, end), 0..=4 | 6..=31) {
                refuse(g, end, crate::attrform::item(g, end), "allocators must be statics");
            }
            true
        }
        _ => true,
    };
    if !ok {
        return malformed(g, p, end);
    }
    if n == "used" && !word && stays(g, end, p) {
        g.gate(p, "used_with_arg");
    }
    if n == "track_caller" && other_abi(g, end + 1) {
        fail(p, "`#[track_caller]` can only be used with the Rust ABI");
    }
    placed(
        g,
        p,
        end,
        match n {
            "non_exhaustive" => STRUCT | ENUM | MACRO,
            "export_name" => FNS | STATIC | MACRO,
            "track_caller" | "target_feature" => FNS | MACRO,
            "used" => STATIC,
            "test" => FNS,
            "no_link" => CRATE | MACRO,
            "collapse_debuginfo" => MACRO,
            "debugger_visualizer" => MODULE | CRATE,
            _ => return,
        },
    );
}
/// The names of lints in the attribute at `p`: `(a, b::c, reason = "..")`.
#[inline(never)]
pub fn lints(g: &G, p: u32, end: u32) {
    // Those of a dependency, in a body that is read again, are not for this crate.
    if !crate::inside() && g.own(p) {
        g.lintat.lock().unwrap().push((p, end));
        if g.tok(p).kind() == k::IDENT && matches!(g.name(g.tok(p).payload()), "warn" | "deny" | "forbid") {
            crate::lint::seen(g);
        }
    }
    if p + 1 == end || g.tok(p + 1).kind() != k::LP {
        if g.tok(p + 1).kind() != k::NTO {
            malformed(g, p, end);
        }
        return;
    }
    let (mut q, e) = (p + 2, end - 1);
    while q < e {
        let t = g.tok(q);
        if t.kind() == k::NTO {
            return;
        }
        if g.tok(q + 1) == k::EQ {
            if g.tok(q + 2).kind() == k::NTO {
                return;
            }
            if g.name(t.payload()) == "reason"
                && g.tok(q + 2).kind() == k::STR
                && (q + 3 == e || q + 4 == e && g.tok(q + 3) == k::COMMA)
            {
                return;
            }
            return malformed(g, p, end);
        }
        if t.kind() != k::IDENT {
            return malformed(g, p, end);
        }
        if g.tok(q + 1) == k::PATH
            && !matches!(
                g.name(t.payload()),
                "clippy" | "rustc" | "rustdoc" | "miri" | "rustfmt" | "diagnostic" | "rust_analyzer"
            )
            && !registered(g, t, "register_lint_tool")
        {
            return refuse(g, end, q, format!("unknown tool name `{}` found in scoped lint", g.name(t.payload())));
        }
        while g.tok(q + 1) == k::PATH && g.tok(q + 2).kind() == k::IDENT {
            q += 2;
        }
        q += 1;
        // Read before any `cfg`.
        if g.tok(q).kind() == k::LP && g.tok(q + 1).kind() == k::IDENT {
            fail(p, format!("malformed `{}` attribute input", g.name(g.tok(p).payload())));
        }
        if q < e && g.tok(q) != k::COMMA {
            return refuse(g, end, q, "expected `,`");
        }
        q += 1;
    }
}
/// The `kind = ".."` of a `link` at `q` is none that we have.
#[cold]
fn no_link_kind(g: &G, q: u32, kind: &[u8]) -> ! {
    let kind = String::from_utf8_lossy(kind);
    let elf = g.target.is_unix() && g.target.os != "macos";
    fail(
        q,
        match &kind[..] {
            "link-arg" if !g.feature("link_arg_attribute") => "link kind `link-arg` is unstable".into(),
            "raw-dylib" if elf && !g.feature("raw_dylib_elf") => {
                "link kind `raw-dylib` is unstable on ELF platforms".into()
            }
            "raw-dylib" if !elf => "link kind `raw-dylib` is only supported on Windows targets".into(),
            "link-arg" | "raw-dylib" => format!("unsupported: link kind `{kind}`"),
            _ => format!("malformed `link` attribute: there is no kind `{kind}`"),
        },
    )
}
/// The value of an attribute at `q` is a number, which must have the suffix of a type or none.
#[cold]
fn number(g: &G, q: u32) {
    let l = g.lit(g.tok(q).payload());
    let l = &l[..l
        .iter()
        .position(|c| !c.is_ascii_alphanumeric() && *c != b'_')
        .unwrap_or(l.len())];
    if l.starts_with(b"0x") {
        return;
    }
    let s = String::from_utf8_lossy(&l[l.iter().position(|c| !c.is_ascii_digit() && *c != b'_').unwrap_or(l.len())..])
        .into_owned();
    if !l.starts_with(b"0")
        && !s.is_empty()
        && !matches!(
            &s[..],
            "i8" | "i16"
                | "i32"
                | "i64"
                | "i128"
                | "isize"
                | "u8"
                | "u16"
                | "u32"
                | "u64"
                | "u128"
                | "usize"
                | "f16"
                | "f32"
                | "f64"
                | "f128"
        )
        && !s.starts_with(['e', 'E'])
    {
        fail(q, format!("invalid suffix `{s}` for number literal"));
    }
}
/// What to say of the attribute `n`, which we do not have: without its feature nobody has it.
#[cold]
fn missing(g: &G, n: &str) -> String {
    if n.starts_with("proc_macro") {
        return format!("the `{n}` attribute is only usable with crates of the `proc-macro` crate type");
    }
    let (feature, lib) = match n {
        "alloc_error_handler" | "cfg_accessible" => (n, true),
        "cfi_encoding"
        | "compiler_builtins"
        | "ffi_const"
        | "ffi_pure"
        | "needs_allocator"
        | "needs_panic_runtime"
        | "panic_runtime"
        | "patchable_function_entry"
        | "prelude_import"
        | "profiler_runtime" => (n, false),
        "custom_mir" => ("rustc_attrs", false),
        "pin_v2" => ("pin_ergonomics", false),
        "rustc_align" => ("fn_align", false),
        "rustc_align_static" => ("static_align", false),
        "rustc_unroll" => ("loop_hints", false),
        "rustc_always_gca" => ("gca_min_const_items", false),
        "test_runner" => ("custom_test_frameworks", false),
        _ if n.starts_with("rustc_") => return format!("cannot find attribute `{n}` in this scope"),
        _ => return format!("unsupported attribute `{n}`"),
    };
    if g.feature(feature) {
        return format!("unsupported attribute `{n}`");
    }
    if lib {
        format!("use of unstable library feature `{n}`")
    } else {
        format!("the `{n}` attribute is an experimental feature")
    }
}
/// Rejects the attributes at `q` that a parameter of a fn cannot have. Unknown ones are errors before that.
#[cold]
pub fn of_param(g: &G, mut q: u32) {
    while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        let (a, end) = (q + 2, q + 1 + g.tok(q + 1).payload());
        let n = if matches!(g.tok(a).kind(), k::IDENT | k::KW) && g.tok(a + 1) != k::PATH {
            g.name(g.tok(a).payload())
        } else {
            ""
        };
        match n {
            "" | "allow" | "cfg" | "cfg_attr" | "deny" | "expect" | "forbid" | "warn" | "rustc_splat" => {}
            "doc" => fail(a, "documentation comments cannot be applied to function parameters"),
            _ if IGNORED.contains(&n)
                || KNOWN.contains(&n)
                || matches!(
                    n,
                    "inline"
                        | "cold"
                        | "repr"
                        | "track_caller"
                        | "no_mangle"
                        | "export_name"
                        | "link_section"
                        | "path"
                        | "macro_use"
                        | "test"
                        | "naked"
                ) =>
            {
                fail(
                    a,
                    "allow, cfg, cfg_attr, deny, expect, forbid, and warn are the only allowed built-in attributes in \
                    function parameters",
                )
            }
            _ => {}
        }
        q = end + 1;
    }
}
/// Does the crate name `tool` in a `register_tool`, or in the attribute `one` that is for its attributes or its lints
/// alone?
#[cold]
pub(crate) fn registered(g: &G, tool: u32, one: &str) -> bool {
    let mut found = false;
    if g.writes("register_tool") || g.writes(one) {
        crate::attrform::each_top(g, g.mac.top.load(Relaxed), u32::MAX, &mut |q, e| {
            if matches!(g.name(g.tok(q).payload()), n if n == "register_tool" || n == one) {
                found |= (q + 2..e).any(|i| g.tok(i) == tool);
            }
        });
    }
    found
}
/// `#[macro_use..]` with arguments.
#[cold]
pub fn macro_use(g: &G, p: u32, end: u32) {
    if g.tok(p + 1).kind() == k::LP && place(g, p, end) == 3 {
        return refuse(g, end, p, "arguments to `macro_use` are not allowed here");
    }
    if g.tok(p + 1).kind() != k::LP
        || (p + 2..end - 1).any(|q| g.tok(q).kind() != if (q - p) % 2 == 0 { k::IDENT } else { k::COMMA })
    {
        malformed(g, p, end);
    }
}
/// The string in `name = ".."` at `p`: symbol of the literal.
/// The literals in the group at `q`, as one.
#[cold]
fn joined(g: &G, q: u32) -> Option<u32> {
    let (o, mut b) = (crate::collect::call_group(g, q - 1), vec![]);
    let mut behind_piece = false;
    for q in o + 1..o + g.tok(o).payload() {
        let t = g.tok(q);
        match t.kind() {
            k::NTO | k::NTC => continue,
            // What has no comma, or two, the macro tells.
            _ if (t == k::COMMA) != behind_piece => return None,
            k::STR => b.extend_from_slice(&str_bytes(g.lit(t.payload()), 0)),
            k::INT => b.extend(t.payload().to_string().into_bytes()),
            k::COMMA => {}
            _ => return None,
        }
        behind_piece = !behind_piece;
    }
    Some(g.new_text(format!("{:?}", String::from_utf8_lossy(&b)).as_bytes()))
}
/// The macro called in `export_name = prefix!()` at `p`, if that takes more than `value`.
#[cold]
fn called(g: &G, p: u32, end: u32) -> Option<u32> {
    let mut q = p + 2;
    while g.tok(q).kind() == k::NTO {
        q += 1;
    }
    q = name_of_macro(g, q);
    (g.tok(p + 1) == k::EQ
        && q + 1 < end
        && g.tok(q).kind() == k::MACID
        && (g.name(g.tok(q).payload()) != "concat" || joined(g, q + 1).is_none()))
    .then_some(q)
}
/// Where the name `concat` is in `::core::concat!(..)` at `q`; else `q`.
pub fn name_of_macro(g: &G, q: u32) -> u32 {
    let of_lib = q + (g.tok(q) == k::PATH) as u32;
    if g.tok(of_lib).kind() == k::IDENT
        && matches!(g.name(g.tok(of_lib).payload()), "core" | "std")
        && g.tok(of_lib + 1) == k::PATH
        && g.tok(of_lib + 2).kind() == k::MACID
    {
        of_lib + 2
    } else {
        q
    }
}
fn value(g: &G, p: u32, end: u32) -> u32 {
    let mut q = p + 2;
    while g.tok(q).kind() == k::NTO {
        q += 1;
    }
    q = name_of_macro(g, q);
    if g.tok(p + 1) == k::EQ
        && q + 1 < end
        && g.tok(q).kind() == k::MACID
        && g.name(g.tok(q).payload()) == "concat"
        && !matches!(g.name(g.tok(p).payload()), "crate_name" | "crate_type")
    {
        if let Some(v) = joined(g, q + 1) {
            return v;
        }
    }
    if g.tok(p + 1) != k::EQ || g.tok(q).kind() != k::STR || q >= end {
        fail(p, format!("malformed `{}` attribute input", g.name(g.tok(p).payload())));
    }
    g.tok(q).payload()
}
/// `#[link(name = "..")]`: see `link::native_libs`. `wasm_import_module` matters on wasm only, see `import_module`.
fn link(g: &G, p: u32, end: u32) {
    // Many old crates have this one, which does nothing.
    if g.tok(p + 1) == k::EQ && str_bytes(g.lit(value(g, p, end)), 0)[..] == *b"dl" {
        if g.own(p) {
            crate::fx::denied::found(
                g,
                p,
                crate::lint::l::ill_formed_attribute_input,
                "valid forms for the attribute are `#[link(name = \"...\")]` and those with more arguments",
            );
        }
        return;
    }
    if g.tok(p + 1).kind() != k::LP {
        fail(p, "malformed `link` attribute input");
    }
    let (mut q, mut name, mut wasm, mut kind, mut on) = (p + 2, None, false, LibKind::Dynamic, true);
    while q < end - 1 {
        let n = g.name(g.tok(q).payload());
        if n == "cfg" && g.tok(q + 1).kind() == k::LP {
            if !g.feature("link_cfg") {
                fail(q, "link cfg is unstable");
            }
            q += 2;
            on = g.cfg(&mut q);
            q += 1;
            if q < end - 1 {
                q += 1;
            }
            continue;
        }
        if g.tok(q).kind() != k::IDENT || !matches!(n, "name" | "kind" | "modifiers" | "wasm_import_module") {
            fail(q, "unsupported argument of `link`");
        }
        let v = str_bytes(g.lit(value(g, q, end)), 0);
        if n == "name" {
            name = Some(v);
        } else if n == "wasm_import_module" {
            wasm = true;
        } else if n == "kind" {
            kind = LibKind::named(std::str::from_utf8(&v).unwrap_or("")).unwrap_or_else(|| no_link_kind(g, q, &v));
        } else if v.windows(9).any(|w| w == b"as-needed") && g.own(p) && !g.feature("native_link_modifiers_as_needed") {
            fail(q, "linking modifier `as-needed` is unstable");
        }
        q += 3;
        if q < end - 1 {
            if g.tok(q) != k::COMMA {
                fail(q, "expected `,`");
            }
            q += 1;
        }
    }
    match name {
        None if wasm => {}
        None => fail(p, "link attribute must include a `name`"),
        Some(n) => {
            if n.is_empty() {
                fail(p, "link name must not be empty");
            }
            if on {
                g.libs.lock().unwrap().push((p, String::from_utf8_lossy(&n).into(), kind));
            }
        }
    }
}
/// Calls `f(from, end)` for each attribute at `p..end` that holds, also those in `cfg_attr`, `unsafe(..)` and
/// `$x:meta`.
#[cold]
pub fn each(g: &G, mut p: u32, end: u32, f: &mut dyn FnMut(u32, u32)) {
    while p < end && g.tok(p) == k::HASH {
        let e = p + 1 + g.tok(p + 1).payload();
        each_within(g, p + 2, e, f);
        p = e + 1;
    }
}
/// The same for what stands between the brackets of one attribute.
#[cold]
pub fn each_within(g: &G, mut p: u32, mut end: u32, f: &mut dyn FnMut(u32, u32)) {
    loop {
        let t = g.tok(p);
        if t.kind() == k::NTO {
            (p, end) = (p + 1, p + t.payload());
        } else if t == kw(s::UNSAFE) {
            (p, end) = (p + 2, p + 1 + g.tok(p + 1).payload());
        } else {
            break;
        }
    }
    if g.tok(p) == tok(k::IDENT, s::CFG_ATTR) {
        each_cfg_attr(g, p, |a, e| each_within(g, a, e, f));
    } else if g.tok(p).kind() == k::IDENT {
        f(p, end);
    }
}
/// Does a macro give the name for the linker in these attributes? Only who can call it may read the item.
#[cold]
pub fn named_by_macro(g: &G, attributes: &Attributes) -> bool {
    attributes.symbols().any(|s| match s {
        Symbol::Export(w) | Symbol::Link(w) => called(g, w.at, w.end).is_some(),
        _ => false,
    })
}
/// The name for the linker that the attributes of an item give, if they do: `NONE` for its own name, or the symbol of a
/// literal. `ext`: does the item stand for one from outside? `of`: what the macro called at a position gives.
#[cold]
pub fn symbol(g: &G, attributes: &Attributes, ext: bool, of: &mut dyn FnMut(u32) -> Option<u32>) -> Option<u32> {
    let mut r = None;
    let mut value = |w: AttrText| {
        called(g, w.at, w.end)
            .and_then(&mut *of)
            .unwrap_or_else(|| value(g, w.at, w.end))
    };
    for s in attributes.symbols() {
        match s {
            Symbol::NoMangle | Symbol::OfStd if !ext && r.is_none() => r = Some(NONE),
            Symbol::PanicHandler if !ext => r = Some(crate::linknames::HANDLER),
            Symbol::Export(w) if !ext => r = Some(value(w)),
            Symbol::Link(w) if ext => r = Some(value(w)),
            _ => {}
        }
    }
    r
}
/// The module of a wasm program's imports that the attributes of an `extern` block name.
#[cold]
pub fn import_module(g: &G, attributes: &Attributes) -> Option<u32> {
    let is_module = |q: &u32| g.tok(*q).kind() == k::IDENT && g.name(g.tok(*q).payload()) == "wasm_import_module";
    let named = attributes
        .libraries()
        .filter_map(|w| Some((w, (w.at + 2..w.end).rev().find(is_module)?)));
    named.last().map(|(w, q)| value(g, q, w.end))
}
/// The names in `#[macro_use(..)]`; `None` if there is one without a list.
pub fn uses(g: &G, attributes: &Attributes) -> Option<Vec<u32>> {
    let mut names = vec![];
    for a in attributes.iter() {
        let Attribute::MacroUse(w) = a else { continue };
        if w.at + 1 == w.end {
            return None;
        }
        // `macro_use` has looked at the form.
        names.extend((w.at + 2..w.end - 1).filter(|q| g.tok(*q).kind() == k::IDENT));
    }
    Some(names)
}
/// `Adt::repr`: in the bits `LOG` log2 of the alignment that `ALIGNED` asks for at least, or `PACKED` allows at most
/// for fields; in the bits `INT_TYPE` the integer type for the discriminant, or 0: see `Adt::int_type`.
pub const LOG: u32 = 31;
pub const ALIGNED: u32 = 32;
pub const PACKED: u32 = 64;
pub const C: u32 = 128;
pub const TRANSPARENT: u32 = 256;
/// Not from an attribute: it is a union.
pub const UNION: u32 = 512;
pub const INT: u32 = 10;
pub const INT_TYPE: u32 = 31 << INT;
/// Nor is this: there is an impl of `CoerceUnsized` for it.
pub const COERCE: u32 = 1 << 15;
/// One of `LegacyReceiver`.
pub const RECV: u32 = 1 << 16;
/// `repr(simd)`: a vector of the array in it.
pub const SIMD: u32 = 1 << 17;
/// `#[fundamental]`.
pub const LIKEREF: u32 = 1 << 18;
/// `type T;` of an `extern` block.
pub const FOREIGN: u32 = 1 << 19;
const _: () =
    assert!(apart(&[LOG, ALIGNED, PACKED, C, TRANSPARENT, UNION, INT_TYPE, COERCE, RECV, SIMD, LIKEREF, FOREIGN]));
const _: () = assert!(t::U128.bits() <= INT_TYPE >> INT);
/// The fields of such a type stay in the order in which they are written. That is only promised for the first two.
pub const IN_ORDER: u32 = C | INT_TYPE | COERCE | RECV | SIMD | LIKEREF | FOREIGN;
/// What `#[repr(..)]` among the attributes, which begin at `p`, says about `a`.
#[cold]
pub fn repr(g: &G, p: u32, attributes: &Attributes, a: &Adt) -> u32 {
    let (en, mut r, mut rust, mut any) = (a.is_enum(), 0u32, false, false);
    for AttrText { at: p, end } in attributes.reprs() {
        if g.tok(p + 1).kind() != k::LP {
            fail(p, "malformed `repr` attribute input");
        }
        let mut q = p + 2;
        while q < end - 1 {
            if g.tok(q).kind() != k::IDENT {
                fail(q, "malformed `repr` attribute input");
            }
            let (at, n) = (q, g.name(g.tok(q).payload()));
            any = true;
            q += 1;
            // The argument, if it has one.
            let mut arg = None;
            if g.tok(q).kind() == k::LP {
                let e = q + g.tok(q).payload();
                while g.tok(q + 1).kind() == k::NTO {
                    q += 1;
                }
                let t = g.tok(q + 1);
                let v = match t.kind() {
                    k::INT => t.payload() as u128,
                    k::INTBIG => match int_lit(g.lit(t.payload()), 0) {
                        Some((v, 0)) => v,
                        _ => fail(at, format!("invalid `repr({n})` attribute: not an unsuffixed integer")),
                    },
                    _ => 0,
                };
                if !v.is_power_of_two() {
                    fail(at, format!("invalid `repr({n})` attribute: not a power of two"));
                }
                (arg, q) = (Some(v.trailing_zeros()), e + 1);
            }
            match n {
                "packed" => {
                    if en {
                        fail(at, "attribute should be applied to a struct or union");
                    }
                    let x = PACKED | arg.unwrap_or(0).min(29);
                    if r & PACKED != 0 && r & (PACKED | LOG) != x {
                        fail(at, "type has conflicting packed representation hints");
                    }
                    r |= x;
                }
                "align" => match arg {
                    None => fail(at, "invalid `repr(align)` attribute: `align` needs an argument"),
                    Some(x) if x > 29 => fail(at, "invalid `repr(align)` attribute: larger than 2^29"),
                    Some(x) => {
                        if r & PACKED == 0 {
                            r = r & !LOG | ALIGNED | x.max(r & LOG);
                        } else {
                            r |= ALIGNED;
                        }
                    }
                },
                _ if arg.is_some() => fail(at, "unrecognized representation hint"),
                "C" => r |= C,
                "Rust" => rust = true,
                "transparent" => r |= TRANSPARENT,
                "simd" => {
                    if a.is_enum() {
                        fail(at, "attribute should be applied to a struct");
                    }
                    g.needs(at, Feature::ReprSimd);
                    r |= SIMD;
                }
                _ => {
                    let x = match n {
                        "u128" => t::U128,
                        "i128" => t::I128,
                        "u8" => t::U8,
                        "u16" => t::U16,
                        "u32" => t::U32,
                        "u64" => t::U64,
                        "usize" => t::USIZE,
                        "i8" => t::I8,
                        "i16" => t::I16,
                        "i32" => t::I32,
                        "i64" => t::I64,
                        "isize" => t::ISIZE,
                        _ => fail(at, "unrecognized representation hint"),
                    };
                    if !en {
                        fail(at, "attribute should be applied to an enum");
                    }
                    if r & INT_TYPE != 0 && r & INT_TYPE != x.bits() << INT {
                        fail(at, "conflicting representation hints");
                    }
                    r |= x.bits() << INT;
                }
            }
            if q < end - 1 {
                if g.tok(q) != k::COMMA {
                    fail(q, "expected `,`");
                }
                q += 1;
            }
        }
    }
    if r & PACKED != 0 && r & ALIGNED != 0 {
        fail(p, "type has conflicting packed and align representation hints");
    }
    if r & TRANSPARENT != 0 && r != TRANSPARENT {
        fail(p, "transparent type cannot have other repr hints");
    }
    if !en && r & SIMD != 0 && r & !(SIMD | PACKED | LOG) != 0 {
        fail(p, "conflicting representation hints");
    }
    if rust && r & !(ALIGNED | PACKED | LOG) != 0 {
        fail(p, "conflicting representation hints");
    }
    if en && any && a.nvariants == 0 {
        fail(p, "an enum without variants cannot have this representation");
    }
    if en && r & TRANSPARENT != 0 && a.nvariants != 1 {
        fail(a.tok, format!("transparent enum needs exactly one variant, but has {}", a.nvariants));
    }
    if r & PACKED != 0 {
        g.packed.store(true, Relaxed);
    }
    r
}
/// Has a `transparent` type at most one field that is not empty?
#[cold]
pub fn thin(g: &G, a: &Adt) {
    if a.repr & SIMD != 0 {
        if a.nf != 1 {
            fail(
                a.tok,
                if a.nf == 0 {
                    "SIMD vector cannot be empty"
                } else {
                    "SIMD vector cannot have multiple fields"
                },
            );
        }
        if !matches!(g.kind(g.fields[a.f0].ty), Tk::Array(..)) {
            fail(a.tok, "SIMD vector's only field must be an array");
        }
        return;
    }
    if g.fields.slice(a.f0, a.nf as usize).iter().filter(|f| !g.empty(f.ty)).count() > 1 {
        fail(a.tok, "transparent type needs at most one field of a size or alignment that is not trivial");
    }
}
/// The `const` at `at` has a name for the linker: rustc denies `no_mangle` there.
#[cold]
pub fn no_symbol(g: &G, attributes: &Attributes, at: u32) {
    for _ in attributes.symbols().filter(|s| *s == Symbol::NoMangle) {
        crate::fx::denied::found(
            g,
            at,
            crate::lint::l::no_mangle_const_items,
            "const items should never be `#[no_mangle]`",
        );
    }
}
/// Does a type that is `repr(C, packed)` have one in it that is `repr(C, align)`, within others that are `repr(C)`?
#[cold]
pub fn aligned_within(g: &G, a: &Adt) {
    fn has(g: &G, a: &Adt, on: &mut Vec<u32>) -> bool {
        g.fields.slice(a.f0, a.nf as usize).iter().any(|f| {
            g.adt(f.ty).filter(|_| mods(f.ty) == 0).is_some_and(|x| {
                if x.is_enum() || x.repr & C == 0 || on.contains(&x.tok) {
                    return false;
                }
                on.push(x.tok);
                x.repr & ALIGNED != 0 || has(g, x, on)
            })
        })
    }
    if has(g, a, &mut vec![a.tok]) {
        crate::fx::denied::found(
            g,
            a.tok,
            crate::lint::l::aligned_fields_in_packed,
            "packed type cannot transitively contain a `#[repr(align)]` type",
        );
    }
}
impl G {
    /// Is it promised that `a` is like its private field? Those of core that are `transparent` say so, by
    /// `rustc_pub_transparent`.
    fn as_inside(&self, a: &Adt) -> bool {
        a.repr & TRANSPARENT != 0 && self.in_core(a.module)
    }
    /// Has `t` neither size nor alignment, whatever its parameters are, and will it stay so? Not promised by `repr(C)`
    /// and types of other crates with private fields.
    #[cold]
    fn empty(&self, t: Ty) -> bool {
        if self.hasj(t) {
            return true;
        }
        if mods(t) != 0
            || self.plain(t) && {
                let l = self.layout(t);
                (l.size, l.lg) != (0, 0)
            }
        {
            return false;
        }
        match self.tys[t] {
            Tk::Array(e, n) => n.is_zero() && self.plain(e) || self.empty(e),
            Tk::Tuple(a) => self.list(a).iter().all(|i| self.empty(*i)),
            Tk::Struct(i) | Tk::Enum(i) | Tk::App(i, ..) => {
                if self.is_lang(i, La::PHANTOM) {
                    return true;
                }
                let a = &self.adts[i];
                let l = if let Some(Tk::App(_, s)) = self.itself(t) {
                    self.list(s)
                } else {
                    &[]
                };
                a.repr & C == 0
                    && (self.plain(t) || a.repr & ALIGNED == 0 && (!a.is_enum() || a.nvariants < 2))
                    && self.fields.slice(a.f0, a.nf as usize).iter().all(|f| {
                        !(i < self.base.adts && f.vis != Vis::EVERYWHERE && !self.as_inside(a))
                            && self.empty(self.subst(f.ty, l))
                    })
            }
            _ => self.plain(t),
        }
    }
    /// Is what `what` says anywhere in a value of type `t`, not behind pointers?
    #[cold]
    pub fn inside(&self, t: Ty, what: u32) -> bool {
        if mods(t) != 0 {
            return false;
        }
        match self.tys[t] {
            Tk::Array(e, _) => self.inside(e, what),
            Tk::Tuple(a) => self.list(a).iter().any(|i| self.inside(*i, what)),
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                let a = self.adt(t).unwrap();
                let l = if let Some(Tk::App(_, s)) = self.itself(t) {
                    self.list(s)
                } else {
                    &[]
                };
                a.repr & what != 0 || a.f0.run(a.nf).any(|i| self.inside(self.subst(self.fields[i].ty, l), what))
            }
            _ => false,
        }
    }
}
/// Is what follows the attribute that ends at `p` a trait?
#[cold]
fn of_trait(g: &G, mut p: u32) -> bool {
    p = behind(g, p);
    loop {
        match g.tok(p) {
            t if t == kw(s::TRAIT) => break,
            t if t.kind() == k::LP => p += t.payload(),
            t if t.kind() == k::NTO || t.kind() == k::KW || t == tok(k::IDENT, s::AUTO) => {}
            _ => return false,
        }
        p += 1;
    }
    // An alias is none.
    while !matches!(g.tok(p).kind(), k::LC | k::EQ | k::SEMI | k::EOF) {
        if g.tok(p) == k::LT {
            p = g.skip_angles(p);
        } else {
            p += 1;
        }
    }
    g.tok(p).kind() == k::LC
}
/// Is what ends at `p` an attribute of a lifetime or type in the list of an `impl Drop for`?
#[cold]
fn of_drop(g: &G, p: u32) -> bool {
    let mut p = behind(g, p);
    if g.tok(p).kind() != k::LIFE && g.tok(p).kind() != k::IDENT {
        return false;
    }
    let mut d = 1;
    while d > 0 {
        match g.tok(p).kind() {
            k::LT => d += 1,
            k::SHL => d += 2,
            k::GT => d -= 1,
            k::SHR => d -= 2,
            k::LP | k::LB | k::LC => p += g.tok(p).payload(),
            k::SEMI | k::EOF | k::RC => return false,
            _ => {}
        }
        p += 1;
    }
    let mut last = 0;
    while g.tok(p).kind() == k::IDENT || g.tok(p) == k::PATH {
        last = g.tok(p);
        p += 1;
    }
    last == tok(k::IDENT, s::TDROP) && g.tok(p) == kw(s::FOR)
}
/// Behind the attribute that ends at `p`, or that has this in a `cfg_attr`, and those after it.
fn behind(g: &G, mut p: u32) -> u32 {
    loop {
        match g.tok(p).kind() {
            k::RB => break,
            k::EOF | k::SEMI => return p,
            k::LP | k::LB | k::LC | k::NTO => p += g.tok(p).payload(),
            _ => {}
        }
        p += 1;
    }
    p += 1;
    while g.tok(p) == k::HASH && g.tok(p + 1).kind() == k::LB {
        p += 2 + g.tok(p + 1).payload();
    }
    p
}
/// Where the parameters are of the fn behind the attribute at `p`.
pub fn fn_behind(g: &G, mut p: u32) -> Option<u32> {
    p = behind(g, p);
    loop {
        match g.tok(p) {
            t if t == kw(s::FN) => break,
            t if t.kind() == k::LP => p += t.payload(),
            t if t.kind() == k::NTO => {}
            t if !matches!(t.kind(), k::KW | k::STR) => return None,
            _ => {}
        }
        p += 1;
    }
    p += 2;
    if g.tok(p) == k::LT {
        p = g.skip_angles(p);
    }
    (g.tok(p).kind() == k::LP).then_some(p)
}
/// `proc_macro_derive(Name, attributes(a, b))` at `p`.
fn mac_name(g: &G, p: u32) -> (String, Vec<String>) {
    if g.tok(p + 1).kind() != k::LP {
        fail(p, "malformed `proc_macro_derive` attribute input");
    }
    let id = |q: u32, what: &str| {
        let t = g.tok(q);
        if t.kind() == k::IDENT {
            g.name(t.payload()).to_string()
        } else if t.kind() == k::KW {
            fail(q, format!("`{}` cannot be a name of {what}", g.name(t.payload())))
        } else {
            fail(p, "malformed `proc_macro_derive` attribute input")
        }
    };
    let (name, end, mut l) = (id(p + 2, "derive macro"), p + 1 + g.tok(p + 1).payload(), vec![]);
    let mut q = p + 3;
    if g.tok(q) == k::COMMA {
        q += 1;
    }
    if q < end {
        if g.tok(q).kind() != k::IDENT || g.name(g.tok(q).payload()) != "attributes" || g.tok(q + 1).kind() != k::LP {
            fail(p, "malformed `proc_macro_derive` attribute input");
        }
        let e = q + 1 + g.tok(q + 1).payload();
        q += 2;
        while q < e {
            l.push(id(q, "derive helper attribute"));
            q += 1;
            if q < e && g.tok(q) != k::COMMA {
                fail(p, "malformed `proc_macro_derive` attribute input");
            }
            q += 1;
        }
        q = e + 1;
        if g.tok(q) == k::COMMA {
            q += 1;
        }
    }
    if q != end {
        fail(p, "malformed `proc_macro_derive` attribute input");
    }
    (name, l)
}
/// Where the `:` is of the const or static behind the attribute at `p`.
pub fn const_behind(g: &G, mut p: u32) -> Option<u32> {
    p = behind(g, p);
    if g.tok(p) == kw(s::PUB) {
        p += 1;
        if g.tok(p).kind() == k::LP {
            p += 1 + g.tok(p).payload();
        }
    }
    while g.tok(p).kind() == k::IDENT || matches!(g.tok(p), t if t == kw(s::UNSAFE)) {
        p += 1;
    }
    if g.tok(p) != kw(s::CONST) && g.tok(p) != kw(s::STATIC) {
        return None;
    }
    p += 1;
    if g.tok(p) == kw(s::MUT) {
        p += 1;
    }
    p += 1;
    if g.tok(p) == k::LT {
        p = g.skip_angles(p);
    }
    (g.tok(p) == k::COLON).then_some(p)
}
impl G {
    /// The type `TokenStream` of the real `proc_macro`.
    pub fn token_stream(&self) -> Ty {
        let m = self
            .crates
            .iter()
            .find(|c| c.name == "proc_macro" && c.metadata == "std")
            .map(|c| c.root);
        m.and_then(|m| self.syms.find("TokenStream").map(|n| self.lookup(m, n, 0)))
            .filter(|x| dk(*x) == d::TYPE)
            .map_or(Ty::NONE, |x| x.ty())
    }
    /// The macros that this crate of macros has, in the order of the source.
    pub fn mac_fns(&self) -> Vec<MacFn> {
        let g = self;
        let mut at = g.tests.lock().unwrap().clone();
        at.sort_unstable();
        at.dedup();
        let of: std::collections::HashMap<u32, FnId> = g
            .own_fns()
            .filter(|f| g.fns[*f].is_written())
            .map(|f| (g.fns[f].sig, f))
            .collect();
        let mut l: Vec<MacFn> = at
            .iter()
            .filter(|x| x.1 >= 16)
            .filter_map(|&(p, what)| {
                let what = what >> 4;
                let Some(q) = fn_behind(g, p) else {
                    fail(
                        p,
                        format!("the `#[{}]` attribute may only be used on bare functions", g.name(g.tok(p).payload())),
                    )
                };
                let f = *of.get(&q)?;
                let (name, helpers) = if what == 3 {
                    mac_name(g, p)
                } else {
                    (g.name(g.fns[f].name).to_string(), vec![])
                };
                Some(MacFn { f, at: p, kind: what, name, helpers })
            })
            .collect();
        // Where a macro put its tokens is another place in each run.
        l.sort_by_cached_key(|m| (g.srcpos(m.at), m.name.clone()));
        l
    }
    /// The tests, sorted by name.
    pub fn test_fns(&self) -> Vec<TestFn> {
        let g = self;
        let mut at = g.tests.lock().unwrap().clone();
        at.sort_unstable();
        at.dedup();
        let of: std::collections::HashMap<u32, FnId> = g
            .own_fns()
            .filter(|f| g.fns[*f].is_written())
            .map(|f| (g.fns[f].sig, f))
            .collect();
        let mut l: Vec<TestFn> = vec![];
        for &(p, what) in at.iter().filter(|x| x.1 & (IGNORE | SHOULD_PANIC) == 0 && x.1 < 16) {
            // It is not there if a `cfg` cuts it out.
            let Some(q) = fn_behind(g, p) else { continue };
            let Some(&f) = of.get(&q) else { continue };
            let x = &g.fns[f];
            // Nobody can name one in a body.
            if g.real(x.module) != x.module {
                if g.lint.wants(crate::lint::l::unnameable_test_items) {
                    crate::fx::denied::found(g, p, crate::lint::l::unnameable_test_items, "cannot test inner items");
                }
                continue;
            }
            if l.iter().any(|t| t.f == f) {
                continue;
            }
            let path = g.module_path(x.module);
            let name = path.split_once("::").map_or(String::new(), |x| format!("{}::", x.1)) + &g.raw(x.name);
            let mut n = q - 1;
            while g.tok(n - 1) != kw(s::FN) {
                n -= 1;
            }
            let n = g.srcpos(n);
            let (line, col) = g.place(n);
            l.push(TestFn {
                f,
                at: p,
                name,
                flags: what,
                why: vec![],
                expected: vec![],
                file: g.shown_path(g.cut(n).map_or(&g.path, |c| &c.file.path), n).to_string(),
                line,
                col,
                end: col + g.raw(x.name).chars().count(),
            });
        }
        for &(p, what) in at.iter().filter(|x| x.1 & (IGNORE | SHOULD_PANIC) != 0) {
            let Some(q) = fn_behind(g, p) else { continue };
            let Some(t) = l.iter_mut().find(|t| g.fns[t.f].sig == q) else {
                continue;
            };
            t.flags |= what;
            // `= ".."` or `(expected = "..")`.
            let q = if g.tok(p + 1) == k::EQ {
                p + 2
            } else if g.tok(p + 1).kind() == k::LP && g.tok(p + 3) == k::EQ {
                p + 4
            } else {
                continue;
            };
            let s = str_bytes(g.lit(g.tok(q).payload()), 0);
            if what == IGNORE {
                t.why = s;
            } else {
                t.expected = s;
            }
        }
        l.sort_by(|a, b| a.name.cmp(&b.name));
        l
    }
}

/// Where the expression starts that ends before `p`, or is at `p`, for messages: read backwards. Of a block that ends
/// in a value it is that one, unless `unit` says that there is none; of the block of a fn with a return type then that
/// type.
#[cold]
pub fn expr_start(g: &G, p: u32, unit: bool) -> u32 {
    // An `if` or a loop at the end is a value, an item is none.
    let empty = |q: u32| {
        matches!(g.tok(q).kind(), k::SEMI | k::LC)
            || g.tok(q).kind() == k::RC
                && (g.tok(start_of(g, p)).kind() != k::LC
                    || !matches!(g.tok(start_of(g, q + 1)), t if t.kind() == k::LIFE
                        || [s::IF, s::WHILE, s::FOR].iter().any(|w| t == kw(*w))))
    };
    if g.tok(p - 1).kind() == k::RC && (!unit || !empty(p - 2) && !cut_off(g, with_attributes(g, start_of(g, p)))) {
        // The bracket that it belongs to.
        let (mut q, mut depth) = (p, 0);
        loop {
            q -= 1;
            match g.tok(q).kind() {
                k::RC | k::RP | k::RB | k::NTC => depth += 1,
                k::EOF => return p - 1,
                t if t == k::LC || crate::mac::opens(g.tok(q)) => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        let mut head = q;
        // Not a struct's: `if x {`, `match x {` and `fn f() {` have their word before that.
        let named = matches!(g.tok(q - 1).kind(), k::IDENT | k::GT | k::SHR) || g.tok(q - 1) == kw(s::SELFTY);
        // How many `<` are still to come.
        let mut angles = 0;
        while named
            && !(matches!(g.tok(head - 1).kind(), k::SEMI | k::LC | k::RC | k::FATARROW | k::EOF)
                || angles <= 0 && matches!(g.tok(head - 1).kind(), k::EQ | k::LP | k::COMMA | k::ARROW))
            && ![s::IF, s::WHILE, s::MATCH, s::FOR].iter().any(|w| g.tok(head) == kw(*w))
        {
            head -= 1;
            angles += match g.tok(head).kind() {
                k::GT => 1,
                k::SHR => 2,
                k::LT => -1,
                k::SHL => -2,
                _ => 0,
            };
        }
        let block = !named
            || g.tok(head - 1) == k::ARROW
            || [s::IF, s::WHILE, s::MATCH, s::FOR].iter().any(|w| g.tok(head) == kw(*w));
        let last = p - 1 - (g.tok(p - 2).kind() == k::COMMA) as u32;
        if block && !matches!(g.tok(last - 1).kind(), k::SEMI | k::LC) {
            return expr_start(g, last, unit);
        }
    }
    // At the end of a block without a value it is the block. What `cfg` took away is none.
    let mut last = p;
    if g.tok(p).kind() == k::RC {
        while !matches!(g.tok(last - 1).kind(), k::SEMI | k::LC) {
            let q = with_attributes(g, start_of(g, last));
            if q >= last || !cut_off(g, q) {
                break;
            }
            last = q;
        }
    }
    let none = g.tok(p).kind() == k::RC && matches!(g.tok(last - 1).kind(), k::SEMI | k::LC);
    start_of(g, if none { p + 1 } else { last })
}
/// Has what starts at `q` a `cfg` that does not hold?
fn cut_off(g: &G, mut q: u32) -> bool {
    while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        let mut a = q + 3;
        if g.tok(q + 2).payload() == s::CFG && g.tok(a).kind() == k::LP {
            a += 1;
            if !g.cfg_ahead(&mut a) {
                return true;
            }
        }
        q += 2 + g.tok(q + 1).payload();
    }
    false
}
/// Where the item, field or variant with a word of its head at `q` begins, behind its attributes.
#[cold]
pub fn head_of(g: &G, mut q: u32) -> u32 {
    loop {
        match g.tok(q - 1).kind() {
            k::IDENT | k::KW | k::STR => q -= 1,
            k::RP => {
                // `pub(crate)`, `impl(crate)`
                let a = open_of(g, q - 1);
                let is_area = [s::CRATE, s::SUPER, s::SELF, s::IN]
                    .iter()
                    .any(|word| g.tok(a + 1) == kw(*word));
                if g.tok(a - 1) != kw(s::PUB) && !(is_area && g.tok(a - 1) == kw(s::IMPL)) {
                    return q;
                }
                q = a - 1;
            }
            _ => return q,
        }
    }
}
/// Where the attributes begin of what begins at `q`.
fn with_attributes(g: &G, q: u32) -> u32 {
    let mut before = g.back(q);
    while before.attribute().is_some() {}
    before.at()
}
/// The bracket that the one at `q` closes.
pub fn open_of(g: &G, q: u32) -> u32 {
    g.back(q + 1).group().map_or(q, |(open, _)| open)
}
/// The first attribute called `name` of the item with a word of its head at `q`, or where that begins.
#[cold]
pub fn attr_of(g: &G, q: u32, name: &str) -> u32 {
    let head = head_of(g, q);
    let (mut before, mut found) = (g.back(head), head);
    while let Some((open, _)) = before.attribute() {
        let word = open + 1 + 2 * (g.tok(open + 1) == kw(s::UNSAFE)) as u32;
        if g.tok(word).kind() == k::IDENT && g.name(g.tok(word).payload()) == name {
            found = before.at();
        }
    }
    found
}
/// Where the expression starts whose last token is before `end`.
pub fn start_of(g: &G, end: u32) -> u32 {
    let closes = |t: u32| matches!(t.kind(), k::RP | k::RB | k::RC | k::NTC);
    let block = g.tok(end - 1).kind() == k::RC;
    let mut q = end;
    // `q` is where it starts if nothing before that belongs to it.
    loop {
        let (t, next) = (g.tok(q - 1), g.tok(q));
        if closes(t) {
            // Behind a `}` something new starts, but for what goes on with the value.
            let goes_on = next == kw(s::ELSE)
                || matches!(next.kind(), k::DOT | k::LP | k::LB)
                || next == tok(k::ODD, 1)
                || next == kw(s::AS);
            if t.kind() == k::RC && q != end && !goes_on {
                return q;
            }
            // Behind the attributes of a statement.
            let behind = q;
            let mut depth = 0;
            loop {
                q -= 1;
                let t = g.tok(q);
                if closes(t) {
                    depth += 1;
                } else if crate::mac::opens(t) {
                    depth -= 1;
                } else if matches!(t.kind(), k::EOF) {
                    return end - 1;
                }
                if depth == 0 {
                    break;
                }
            }
            if t.kind() == k::RB && g.tok(q - 1) == k::HASH {
                return behind;
            }
            continue;
        }
        if let Some(start) = matches!(t.kind(), k::GT | k::SHR)
            .then(|| start_of_arguments(g, q - 1, next))
            .flatten()
        {
            q = start;
            continue;
        }
        if t == k::OR || t == k::OROR {
            if let Some(start) = start_of_closure(g, q - 1) {
                return start;
            }
        }
        // The result of a closure may be there too.
        let of_closure = matches!(g.tok(q - 2), k::OR | k::OROR);
        if block && t == k::ARROW && !of_closure {
            return q;
        }
        let is_pointer = t == kw(s::FN) && next.kind() == k::LP;
        let heads = !is_pointer && [s::IF, s::WHILE, s::MATCH, s::FOR, s::FN].iter().any(|w| t == kw(*w));
        if heads && block {
            if g.tok(q - 2) == kw(s::ELSE) {
                q -= 2;
                continue;
            }
            return q - 1;
        }
        // 63: before the first token of an expansion.
        let ends = crate::mac::opens(t)
            || matches!(t.kind(), 63 | k::EOF | k::SEMI | k::COMMA | k::COLON | k::FATARROW | k::EQ..=k::OREQ);
        if ends || heads || [s::RETURN, s::BREAK, s::IN, s::ELSE].iter().any(|w| t == kw(*w)) {
            return q;
        }
        q -= 1;
    }
}
/// Where the assignment starts whose `=` or `+=` is at `sign`; `None` if that gives a declaration its value.
#[cold]
pub fn assignment(g: &G, sign: u32) -> Option<u32> {
    if !matches!(g.tok(sign), k::EQ..=k::OREQ) {
        return None;
    }
    // Behind the type of a declaration: no place ends so, but for `Unit::<T>`.
    if matches!(g.tok(sign - 1).kind(), k::GT | k::SHR) && start_of_arguments(g, sign - 1, g.tok(sign)).is_none() {
        return None;
    }
    let start = start_of(g, sign);
    let is_declared = |q: u32| [s::LET, s::CONST, s::STATIC].iter().any(|word| g.tok(q) == kw(*word));
    let declares = g.tok(start - 1) == k::COLON || (start - 1..sign).any(is_declared);
    (!declares && start < sign).then_some(start)
}
/// Where the `<` is for the `>` at `close`, if that ends arguments and is no comparison. `next`: what comes behind it.
pub fn start_of_arguments(g: &G, close: u32, next: u32) -> Option<u32> {
    let (open, _) = g.back(close + 1).angles()?;
    (g.tok(open - 1) == k::PATH || next == k::PATH).then_some(open)
}
/// Where the closure begins whose parameters end with the `|` at `close`, if they do.
fn start_of_closure(g: &G, close: u32) -> Option<u32> {
    let mut open = close;
    if g.tok(close) == k::OR {
        loop {
            open -= 1;
            match g.tok(open).kind() {
                k::OR => break,
                k::RP | k::RB => open = open_of(g, open),
                k::LP | k::LB | k::LC | k::RC | k::SEMI | k::EOF => return None,
                _ => {}
            }
        }
    }
    if crate::spans::ends_operand(g.tok(open - 1)) {
        return None;
    }
    while [s::MOVE, s::ASYNC, s::STATIC].iter().any(|word| g.tok(open - 1) == kw(*word)) {
        open -= 1;
    }
    Some(open)
}
/// Where the last `derive(Default)` before `p` is.
#[cold]
pub fn default_at(g: &G, p: u32) -> u32 {
    let mut q = p;
    while g.tok(q).kind() != k::EOF && q != 0 {
        if g.tok(q).kind() == k::IDENT
            && g.name(g.tok(q).payload()) == "Default"
            && matches!(g.tok(q + 1).kind(), k::COMMA | k::RP)
        {
            return q;
        }
        q -= 1;
    }
    p
}
/// Where the name of type `a` is.
#[cold]
pub fn name_at(g: &G, a: &crate::glob::Adt) -> u32 {
    let mut q = a.tok - 1;
    while g.tok(q) != tok(k::IDENT, a.name)
        || !(g.tok(q - 1) == kw(s::STRUCT)
            || g.tok(q - 1) == kw(s::ENUM)
            || g.tok(q - 1).kind() == k::IDENT && g.name(g.tok(q - 1).payload()) == "union")
    {
        q -= 1;
        if q == 0 || g.tok(q).kind() == k::EOF {
            return a.tok - 1;
        }
    }
    q
}
/// Where variant `i` of `a` is, counted without those that are cut out.
#[cold]
pub fn variant_at(g: &G, a: &crate::glob::Adt, i: u32) -> u32 {
    let (mut p, end, mut left) = (a.tok + 1, a.tok + g.tok(a.tok).payload(), i);
    while p < end {
        let (x, r) = crate::collect::variant_attrs(g, p);
        if !r.cut_out() {
            if left == 0 {
                return x;
            }
            left -= 1;
        }
        p = g.skip_variant(x);
    }
    a.tok - 1
}
/// Where field `i` of type `a` is, counted over all variants, and where its type is.
#[cold]
pub fn field_at(g: &G, a: &crate::glob::Adt, i: u32) -> (u32, u32) {
    /// Finds the field in the group at `q`, if it is there.
    fn within(g: &G, q: u32, left: &mut u32) -> Option<(u32, u32)> {
        let (mut p, end) = (q + 1, q + g.tok(q).payload());
        while p < end {
            let (start, r) = crate::collect::attrs(g, p);
            if start >= end {
                break;
            }
            let mut x = start;
            if g.tok(x) == kw(s::PUB) {
                x += 1;
                let area = [s::CRATE, s::SUPER, s::SELF, s::IN].iter().any(|w| g.tok(x + 1) == kw(*w));
                if g.tok(x).kind() == k::LP && (g.tok(q).kind() == k::LC || area) {
                    x += 1 + g.tok(x).payload();
                }
            }
            if g.tok(q).kind() == k::LC {
                x += 2;
            }
            if !r.cut_out() {
                if *left == 0 {
                    return Some((start, x));
                }
                *left -= 1;
            }
            p = g.skip_ty(x);
            while p < end && g.tok(p) != k::COMMA {
                p += if crate::mac::opens(g.tok(p)) {
                    g.tok(p).payload()
                } else {
                    0
                } + 1;
            }
            p += 1;
        }
        None
    }
    let mut left = i;
    if !a.is_enum() {
        return within(g, a.tok, &mut left).unwrap_or((a.tok - 1, a.tok - 1));
    }
    let (mut p, end) = (a.tok + 1, a.tok + g.tok(a.tok).payload());
    while p < end {
        let (x, r) = crate::collect::variant_attrs(g, p);
        if x >= end {
            break;
        }
        if !r.cut_out() && matches!(g.tok(x + 1).kind(), k::LP | k::LC) {
            if let Some(x) = within(g, x + 1, &mut left) {
                return x;
            }
        }
        p = g.skip_variant(x);
    }
    (a.tok - 1, a.tok - 1)
}
/// Is there a `T::A` in the type of field `i` of `a` as it is written, for a parameter `T`? Only then a derived impl
/// has bounds for such types: not for `<T as Tr>::A`, or what an alias stands for.
#[cold]
pub fn names_types_of(g: &G, a: &crate::glob::Adt, i: u32) -> bool {
    let mut names = vec![];
    g.generics(a.gt, |n, _| names.push(n));
    let (mut p, mut angles) = (field_at(g, a, i).1, 0);
    loop {
        let t = g.tok(p);
        match t.kind() {
            k::EOF => return false,
            k::SEMI | k::RC | k::RP | k::COMMA if angles == 0 => return false,
            k::IDENT if g.tok(p + 1) == k::PATH && g.tok(p - 1) != k::PATH && names.contains(&t.payload()) => {
                return true
            }
            _ => {}
        }
        // Within brackets there are commas, too.
        angles += match t.kind() {
            k::LT | k::LP | k::LB | k::LC => 1,
            k::GT | k::RP | k::RB | k::RC => -1,
            k::SHR => -2,
            _ => 0,
        };
        p += 1;
    }
}
/// Calls `f` for the fields of `a`. An error that it puts right before the body of `a` is moved to the field, or to its
/// type.
pub fn each_field(g: &G, a: &crate::glob::Adt, ty: bool, mut f: impl FnMut(&crate::glob::Field)) {
    let mut at = 0;
    let l = g.fields.slice(a.f0, a.nf as usize);
    let Err(mut e) = crate::glob::guard(|| {
        for x in l {
            f(x);
            at += 1;
        }
    }) else {
        return;
    };
    if e.tok == a.tok - 1 || e.tok == a.tok {
        let x = field_at(g, a, at);
        e.tok = if ty { x.1 } else { x.0 };
    }
    std::panic::resume_unwind(Box::new(e))
}

/// What has to be derived for trait `tr`: that and what it stands on. Nothing if it is none that can be.
pub fn derived_with(g: &G, tr: TraitId) -> Vec<&'static str> {
    if !g.in_lib(g.traits[tr].module) {
        return vec![];
    }
    match g.name(g.traits[tr].name) {
        "Clone" => vec!["Clone"],
        "Copy" => vec!["Clone", "Copy"],
        "Debug" => vec!["Debug"],
        "Default" => vec!["Default"],
        "Hash" => vec!["Hash"],
        "PartialEq" => vec!["PartialEq"],
        "Eq" => vec!["Eq", "PartialEq"],
        "PartialOrd" => vec!["PartialEq", "PartialOrd"],
        "Ord" => vec!["Eq", "Ord", "PartialEq", "PartialOrd"],
        _ => vec![],
    }
}

/// Where a `derive` of the type whose name is at `q` names trait `name`: rustc says that calls in what it wrote are
/// there. `q` if that is not found.
pub fn derive_at(g: &G, q: u32, name: u32) -> u32 {
    let mut p = q;
    while !matches!(g.tok(p - 1).kind(), k::RB | k::SEMI | k::LC | k::RC | k::NTO | k::EOF) {
        p -= 1;
        if q - p > 12 {
            return q;
        }
    }
    while g.tok(p - 1).kind() == k::RB {
        let (end, mut d) = (p - 1, 0);
        loop {
            p -= 1;
            match g.tok(p).kind() {
                k::RB => d += 1,
                k::LB => d -= 1,
                k::EOF => return q,
                _ => {}
            }
            if d == 0 {
                break;
            }
        }
        if g.tok(p - 1) != k::HASH {
            return q;
        }
        if matches!(g.tok(p + 1), t if t.kind() == k::IDENT && matches!(g.name(t.payload()), "derive" | "cfg_attr")) {
            if let Some(mut x) = (p + 2..end)
                .find(|x| g.tok(*x) == tok(k::IDENT, name) && matches!(g.tok(*x + 1).kind(), k::COMMA | k::RP))
            {
                while g.tok(x - 1) == k::PATH {
                    x -= 1;
                    if g.tok(x - 1).kind() == k::IDENT {
                        x -= 1;
                    }
                }
                return x;
            }
        }
        p -= 1;
    }
    q
}
