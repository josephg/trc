//! Attributes other than those that `collect::attrs` knows by their number: found by text, as they are rare.
use crate::{collect::*, glob::*, lex::*};
use std::sync::atomic::Ordering::*;

/// From `attrs`: there is one that names a symbol for the linker.
pub const SYMBOL: u8 = 1 << 2;
/// From `attrs`: `#[repr]`.
pub const REPR: u8 = 1 << 3;

/// Hints, lints and what only tools or other crates see.
const IGNORED: &[&str] = &["allow_internal_unsafe", "allow_internal_unstable", "automatically_derived", "collapse_debuginfo", "coverage", "crate_name", "debugger_visualizer", "deprecated", "do_not_recommend", "forbid",
    "fundamental", "ignore", "instruction_set", "must_not_suspend", "no_builtins", "no_link", "no_std", "non_exhaustive", "optimize", "patchable_function_entry", "pattern_complexity_limit", "move_size_limit", "rustc_clean", "rustc_const_stable",
    "rustc_const_unstable", "rustc_deprecated_safe_2024", "rustc_diagnostic_item", "rustc_dummy", "rustc_inherit_overflow_checks", "rustc_no_mir_inline", "rustc_nounwind", "rustc_on_unimplemented", "rustc_promotable", "sanitize",
    "should_panic", "stable", "target_feature", "track_caller", "type_length_limit", "unstable", "used", "windows_subsystem"];
/// Others that rustc has, but for most of its own (`rustc_..`).
const KNOWN: &[&str] = &["alloc_error_handler", "cfg_accessible", "cfg_eval", "cfi_encoding", "coroutine", "custom_mir", "define_opaque", "derive_const", "ffi_const", "ffi_pure", "global_allocator", "lang", "link_ordinal", "link_section",
    "linkage", "loop_match", "const_continue", "marker", "may_dangle", "naked", "needs_allocator", "needs_panic_runtime", "no_core", "no_implicit_prelude", "no_main", "panic_handler", "panic_runtime", "pin_v2", "prelude_import", "proc_macro",
    "proc_macro_attribute", "proc_macro_derive", "profiler_runtime", "reexport_test_harness_main", "register_tool", "register_attribute_tool", "register_lint_tool", "test_runner", "thread_local", "unstable_feature_bound", "compiler_builtins"];
/// Features that change what a program means without another syntax. All others are accepted: where they matter, what they allow is an error.
const FEATURES: &[&str] = &["never_type_fallback", "no_core", "ref_pat_eat_one_layer_2024", "ref_pat_eat_one_layer_2024_structural"];

/// The attribute at `p`, which ends before `end`, and to which something stays that no `cfg` cut out.
#[cold]
#[inline(never)]
pub fn other(g: &G, p: u32, end: u32, r: &mut u8) {
    let t = g.tok(p);
    // A `$x:meta`, `unsafe(..)`.
    if t & 63 == k::NTO { return attr(g, p + 1, p + (t >> 6), r); }
    if t == kw(s::UNSAFE) { if g.tok(p + 1) & 63 != k::LP { fail(p + 1, "expected `(`"); } return attr(g, p + 2, p + 1 + (g.tok(p + 1) >> 6), r); }
    if t & 63 != k::IDENT { fail(p, "expected identifier"); }
    let n = g.name(t >> 6);
    if g.tok(p + 1) == k::PATH {
        if matches!(n, "rustfmt" | "clippy" | "diagnostic" | "miri" | "rust_analyzer") { return; }
        if matches!(n, "core" | "std") { fail(p, "unsupported: path to an attribute of the library"); }
        fail(p, format!("cannot find `{n}`, of which an attribute is used here"));
    }
    match n {
        // Without `--test` these fns do not exist.
        "test" | "bench" | "test_case" => *r |= OFF,
        "no_mangle" | "export_name" | "link_name" => { if n != "no_mangle" { value(g, p, end); } *r |= SYMBOL; }
        "link" => link(g, p, end),
        "crate_type" => { let v = value(g, p, end); if g.lit(v)[..].starts_with(b"\"bin\"") { return; } fail(p, "unsupported: crate types other than `bin`") }
        "recursion_limit" => {
            let v = value(g, p, end);
            match std::str::from_utf8(&str_bytes(g.lit(v), 0)).ok().and_then(|x| x.parse().ok()) { Some(n) => g.mac.limit.store(n, Relaxed), None => fail(p, "`limit` must be a non-negative integer") }
        }
        "feature" => {
            if g.tok(p + 1) & 63 != k::LP { fail(p, "malformed `feature` attribute input"); }
            for q in p + 2..end - 1 { let t = g.tok(q); if t & 63 == k::IDENT { let n = g.name(t >> 6); if FEATURES.contains(&n) { fail(q, format!("unsupported feature `{n}`")); } } else if t != k::COMMA { fail(q, "malformed `feature` attribute input"); } }
        }
        _ if IGNORED.contains(&n) => {}
        _ if KNOWN.contains(&n) || n.starts_with("rustc_") => fail(p, format!("unsupported attribute `{n}`")),
        _ => fail(p, format!("cannot find attribute `{n}` in this scope")),
    }
}
/// The string in `name = ".."` at `p`: symbol of the literal.
fn value(g: &G, p: u32, end: u32) -> u32 {
    let mut q = p + 2;
    while g.tok(q) & 63 == k::NTO { q += 1; }
    if g.tok(p + 1) != k::EQ || g.tok(q) & 63 != k::STR || q >= end { fail(p, format!("malformed `{}` attribute input", g.name(g.tok(p) >> 6))); }
    g.tok(q) >> 6
}
/// `#[link(name = "..")]`: only what is linked anyway.
fn link(g: &G, p: u32, end: u32) {
    if g.tok(p + 1) & 63 != k::LP { fail(p, "malformed `link` attribute input"); }
    let (mut q, mut name) = (p + 2, None);
    while q < end - 1 {
        let n = g.name(g.tok(q) >> 6);
        if g.tok(q) & 63 != k::IDENT || !matches!(n, "name" | "kind") { fail(q, "unsupported argument of `link`"); }
        let v = str_bytes(g.lit(value(g, q, end)), 0);
        if n == "name" { name = Some(v); } else if v != b"dylib" { fail(q, "unsupported: kind of library"); }
        q += 3;
        if q < end - 1 { if g.tok(q) != k::COMMA { fail(q, "expected `,`"); } q += 1; }
    }
    match name { None => fail(p, "link attribute must include a `name`"), Some(n) => if !matches!(&n[..], b"c" | b"m" | b"pthread" | b"dl" | b"rt" | b"util" | b"System") { fail(p, "unsupported: only the C library can be linked") } }
}
/// The name for the linker that the attributes at `p..end` of an item give, if they do: `NONE` for its own name, or the symbol of a literal.
/// `ext`: does the item stand for one from outside?
#[cold]
pub fn symbol(g: &G, mut p: u32, end: u32, ext: bool) -> Option<u32> {
    fn one(g: &G, mut p: u32, mut end: u32, ext: bool, out: &mut Option<u32>) {
        loop { let t = g.tok(p); if t & 63 == k::NTO { (p, end) = (p + 1, p + (t >> 6)); } else if t == kw(s::UNSAFE) { (p, end) = (p + 2, p + 1 + (g.tok(p + 1) >> 6)); } else { break; } }
        let t = g.tok(p);
        if t & 63 != k::IDENT { return; }
        if t >> 6 == s::CFG_ATTR { return each_cfg_attr(g, p, |a, e| one(g, a, e, ext, out)); }
        match g.name(t >> 6) { "no_mangle" if !ext && out.is_none() => *out = Some(NONE), "export_name" if !ext => *out = Some(value(g, p, end)), "link_name" if ext => *out = Some(value(g, p, end)), _ => {} }
    }
    let mut r = None;
    while p < end && g.tok(p) == k::HASH { let e = p + 1 + (g.tok(p + 1) >> 6); one(g, p + 2, e, ext, &mut r); p = e + 1; }
    r
}
/// What `#[repr]` asks for: the type of the discriminants, `C`, the most that fields are aligned to and the least that all of it is; 0 for nothing.
#[derive(Clone, Copy, Default)]
pub struct Repr { pub int: u8, pub c: bool, pub pack: u8, pub align: u8, pub thin: bool }
/// Has a `transparent` type at most one field that is not empty?
#[cold]
pub fn thin(g: &G, a: &Adt) {
    let l = if a.kind == 3 { if a.nvariants != 1 { fail(a.tok, format!("transparent enum needs exactly one variant, but has {}", a.nvariants)); } let v = &g.variants[a.variants as usize]; (v.fields, v.nfields) } else { (a.fields, a.nfields) };
    if g.fields.slice(l.0 as usize, l.1 as usize).iter().filter(|f| !g.plain(f.ty) || g.layout(f.ty).size != 0).count() > 1 { fail(a.tok, "transparent type needs at most one field of a size or alignment that is not trivial"); }
}
/// That of the item with the attributes at `p..end`.
#[cold]
pub fn repr(g: &G, mut p: u32, end: u32, en: bool, name: u32) -> Repr {
    fn one(g: &G, mut p: u32, mut end: u32, en: bool, r: &mut Repr, all: &mut (u32, u32)) {
        loop { let t = g.tok(p); if t & 63 == k::NTO { (p, end) = (p + 1, p + (t >> 6)); } else if t == kw(s::UNSAFE) { (p, end) = (p + 2, p + 1 + (g.tok(p + 1) >> 6)); } else { break; } }
        let t = g.tok(p);
        if t == tok(k::IDENT, s::CFG_ATTR) { return each_cfg_attr(g, p, |a, e| one(g, a, e, en, r, all)); }
        if t != tok(k::IDENT, s::REPR) { return; }
        if g.tok(p + 1) & 63 != k::LP { fail(p, "malformed `repr` attribute input"); }
        let (mut q, e) = (p + 2, p + 1 + (g.tok(p + 1) >> 6));
        while q < e {
            let (at, t) = (q, g.tok(q));
            if t & 63 != k::IDENT && t & 63 != k::KW { fail(q, "unrecognized representation hint"); }
            let n = g.name(t >> 6);
            q += 1;
            let arg = (g.tok(q) & 63 == k::LP).then(|| {
                let v = match g.tok(q + 1) { x if x & 63 == k::INT => Some((x >> 6) as u64), x if x & 63 == k::INTBIG => int_lit(g.lit(x >> 6), 0).filter(|x| x.1 == 0).map(|x| x.0 as u64), _ => None };
                if g.tok(q) >> 6 != 2 { fail(q, "incorrect `repr` attribute format"); }
                q += 3;
                match v { Some(v) if v.is_power_of_two() && v <= 1 << 29 => v, _ => fail(at, format!("invalid `repr({n})` attribute: not a power of two that is at most 2^29")) }
            });
            all.0 += 1;
            match (n, arg) {
                ("C", None) => r.c = true,
                ("Rust", None) => {}
                ("transparent", None) => all.1 += 1,
                ("packed", v) => { if en { fail(at, "attribute should be applied to a struct"); } let v = v.unwrap_or(1).min(128) as u8; if r.pack != 0 && r.pack != v { fail(at, "type has conflicting packed representation hints"); } r.pack = v; }
                ("align", Some(v)) => { if v > 16 { fail(at, "unsupported: alignment above 16"); } r.align = r.align.max(v as u8); }
                ("align", None) => fail(at, "`align` needs an argument"),
                (_, None) if (s::I8..=s::USIZE).contains(&(t >> 6)) => {
                    if !en { fail(at, "attribute should be applied to an enum"); }
                    let v = (t >> 6) - s::I8 + t::I8;
                    if r.int != 0 && r.int as u32 != v { fail(at, "conflicting representation hints"); }
                    r.int = v as u8;
                }
                ("i128" | "u128", None) => fail(at, "unsupported: 128 bits"),
                _ => fail(at, "unrecognized representation hint"),
            }
            if q < e { if g.tok(q) != k::COMMA { fail(q, "expected `,`"); } q += 1; }
        }
    }
    let (first, mut r, mut all) = (p, Repr::default(), (0, 0));
    while p < end && g.tok(p) == k::HASH { let e = p + 1 + (g.tok(p + 1) >> 6); one(g, p + 2, e, en, &mut r, &mut all); p = e + 1; }
    if all.1 != 0 && all.0 != all.1 { fail(first, format!("transparent type `{}` cannot have other repr hints", g.name(name))); }
    r.thin = all.1 != 0;
    if r.pack != 0 && r.align != 0 { fail(first, "type has conflicting packed and align representation hints"); }
    r
}
/// In `Func::import` of a fn without a body: it is another one of the program; or, before linking, the symbol of the literal that names it.
pub const OWN: u32 = 1 << 31; const LINK: u32 = 1 << 30;
impl G {
    /// What the linker calls a fn from outside.
    pub fn link_name(&self, f: &Func) -> &str { if f.import & (LINK | OWN) != LINK { self.name(f.name) } else { self.linked(f.name, f.import & !LINK) } }
    fn linked(&self, name: u32, lit: u32) -> &str {
        if lit == NONE { return self.name(name); }
        let b = str_bytes(self.lit(lit), 0);
        // `\x01` says that nothing may be put in front, as `_` on macOS.
        Box::leak(String::from_utf8_lossy(b.strip_prefix(b"\x01_").unwrap_or(&b)).into_owned().into_boxed_str())
    }
    /// Connects declarations in `extern` blocks with fns of this program that have a name for the linker.
    pub fn connect(&self) {
        let l = self.exports.lock().unwrap();
        if l.is_empty() { return; }
        let mut names = std::collections::HashMap::new();
        for &(f, lit) in l.iter() {
            let x = self.fns.at(f as usize);
            if x.body == 0 { x.import = lit | LINK; continue; }
            let n = self.linked(x.name, lit);
            if n == "main" || names.insert(n, f).is_some() { fail(x.sig, format!("symbol `{n}` is already defined")); }
        }
        for i in 0..self.fns.len() {
            let x = &self.fns[i];
            if x.body != 0 || x.tr != 0 { continue; }
            let Some(&f) = names.get(self.link_name(x)) else { continue };
            if !self.fns[f as usize].cabi { fail(x.sig, "unsupported: this names a fn of the program that is not `extern \"C\"`"); }
            self.fns.at(i).import = f | OWN;
        }
    }
}
