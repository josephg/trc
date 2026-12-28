//! More about the form and the place of attributes, for those that programs rarely have, as in rustc's
//! `compiler/rustc_attr_parsing`: only in the crate that is compiled, and only when there is one of them. `attr::form`
//! has the common ones.
use crate::lex::Token;
use crate::{
    attr::*,
    fail::CompileError,
    glob::*,
    lex::{k, kw, s, str_bytes, tok},
    mac::{dollar, opens},
};

/// `name Kind` of each `#[lang]` item, from tools/features.py.
const LANGITEMS: &str = include_str!("langitems.txt");

pub fn text(g: &G, q: u32) -> Vec<u8> {
    str_bytes(g.lit(g.tok(q).payload()), 0)
}
fn is_str(g: &G, q: u32) -> bool {
    g.tok(q).kind() == k::STR
}
/// The name of the attribute or argument at `q`, or "".
fn word(g: &G, q: u32) -> &str {
    if g.tok(q).kind() == k::IDENT {
        g.name(g.tok(q).payload())
    } else {
        ""
    }
}
/// The next argument after `q`: at the comma or `e`.
fn next(g: &G, mut q: u32, e: u32) -> u32 {
    while q < e && g.tok(q) != k::COMMA {
        q += if matches!(g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO) {
            g.tok(q).payload()
        } else {
            0
        } + 1;
    }
    q
}

/// `name = value`: a literal without a suffix, or a macro.
pub fn literal(g: &G, p: u32, end: u32) {
    if g.tok(p + 1) != k::EQ {
        return;
    }
    let (mut q, mut e) = (p + 2, end);
    while g.tok(q).kind() == k::NTO {
        (q, e) = (q + 1, q + g.tok(q).payload());
    }
    let t = g.tok(q);
    // Before the call of a macro nothing would compute it.
    if t.kind() == k::MACID && word(g, p) == "doc" && {
        let q = item(g, end);
        g.tok(q).kind() == k::MACID && g.tok(q).payload() != s::MACRO_RULES
    } {
        return refuse(g, end, q, "attribute value must be a literal");
    }
    if t.kind() == k::MACID
        || t.kind() == k::IDENT && g.tok(q + 1) == k::PATH
        || t == k::PATH
        || matches!(t.payload(), s::CRATE | s::SELF | s::SUPER) && t.kind() == k::KW
        || dollar(t)
    {
        return;
    }
    if !matches!(t.kind(), k::INT..=k::BSTR) && t != kw(s::TRUE) && t != kw(s::FALSE)
        || q + 1 < e && g.tok(q + 1).kind() != k::ODD
    {
        return refuse(g, end, q, "attribute value must be a literal");
    }
    if matches!(t.kind(), k::INTBIG | k::FLOAT) {
        let l = g.lit(t.payload());
        let l = &l[..l
            .iter()
            .position(|c| !c.is_ascii_alphanumeric() && !matches!(c, b'_' | b'.'))
            .unwrap_or(l.len())];
        if !l.starts_with(b"0x") && l.iter().any(|c| matches!(c, b'u' | b'i' | b'f')) {
            refuse(g, end, q, "suffixed literals are not allowed in attributes");
        }
    }
}
/// Is there another attribute `n` before the one at `p`?
fn twice(g: &G, p: u32, end: u32, n: &str) {
    let mut b = p;
    while g.tok(b).kind() != k::LB {
        b -= 1;
    }
    let mut a = b - 1;
    if g.tok(a) == k::BANG {
        return;
    }
    while a > 1 && g.tok(a - 1).kind() == k::RB {
        let mut d = 1;
        a -= 1;
        while d > 0 {
            a -= 1;
            match g.tok(a).kind() {
                k::RB => d += 1,
                k::LB => d -= 1,
                _ => {}
            }
        }
        if g.tok(a - 1) != k::HASH {
            a += g.tok(a).payload() + 1;
            break;
        }
        a -= 1;
    }
    each(g, a, p, &mut |q, _| {
        if q < p && word(g, q) == n {
            refuse(g, end, p, format!("duplicate `{n}` attributes"));
        }
    });
}
/// The attribute `n` at `p`. `variant`: it is before one of an enum.
#[cold]
#[inline(never)]
pub fn check(g: &G, p: u32, end: u32, n: &str, variant: bool) {
    if g.core.1 == u32::MAX {
        return;
    } // core itself
    let t = g.tok(p + 1);
    let list = t.kind() == k::LP;
    if list && n == "deprecated" {
        if let Some(q) = (p + 2..end).find(|q| g.tok(*q).kind() == k::MACID && g.tok(*q - 1) == k::EQ) {
            return refuse(g, end, q, "expected a literal here, found a macro call");
        }
    }
    if (p + 1..end).any(|q| matches!(g.tok(q).kind(), k::NTO | k::MACID)) {
        return literal(g, p, end);
    }
    literal(g, p, end);
    if list && (p + 2..end - 1).any(|q| g.tok(q).kind() == k::STR && g.tok(q + 1).kind() == k::IDENT) {
        let q = (p + 2..end)
            .find(|q| g.tok(*q).kind() == k::STR && g.tok(*q + 1).kind() == k::IDENT)
            .unwrap();
        return refuse(g, end, q, "attribute items not separated with `,`");
    }
    let bad = || malformed(g, p, end);
    let at = |l: u32| placed(g, p, end, l);
    let place = place(g, p, end);
    match n {
        "deprecated" => {
            twice(g, p, end, n);
            if list {
                for q in p + 2..end {
                    if word(g, q) == "suggestion" && !g.writes("deprecated_suggestion") {
                        refuse(g, end, q, "suggestions on deprecated items are unstable");
                    }
                }
            }
        }
        "alloc_error_handler" => {
            if g.feature(n) && !oom_handler(g, end) {
                mismatched(end + 2, "a function with `#[alloc_error_handler]` must be a `fn(Layout) -> !`");
            }
        }
        "cfg_accessible" => {
            if g.feature(n) {
                accessible(g, p, end);
            }
        }
        "coverage" => {
            if !list
                || !matches!(word(g, p + 2), "on" | "off")
                || !(p + 4 == end || p + 5 == end && g.tok(p + 3) == k::COMMA)
            {
                return bad();
            }
            twice(g, p, end, n);
            at(FNS | MODULE | IMPL);
        }
        "forbid" => lints(g, p, end),
        "debugger_visualizer" => {
            let right = list
                && matches!(word(g, p + 2), "natvis_file" | "gdb_script_file")
                && g.tok(p + 3) == k::EQ
                && is_str(g, p + 4)
                && (p + 6 == end || p + 7 == end && g.tok(p + 5) == k::COMMA);
            if !right {
                bad();
            }
        }
        "optimize" => {
            if !list
                || !matches!(word(g, p + 2), "size" | "speed" | "none")
                || !(p + 4 == end || p + 5 == end && g.tok(p + 3) == k::COMMA)
            {
                return bad();
            }
            twice(g, p, end, n);
            at(FNS);
            if word(g, p + 2) == "none" && beside(g, p, end, |q| word(g, q) == "inline" && word(g, q + 2) != "never") {
                refuse(g, end, p, "`#[optimize(none)]` cannot be used with `#[inline]` attributes");
            }
        }
        "must_not_suspend" => at(ADTS | TRAIT),
        "rustc_lint_query_instability"
        | "rustc_inherit_overflow_checks"
        | "rustc_nounwind"
        | "rustc_deprecated_safe_2024"
        | "rustc_conversion_suggestion" => at(FNS),
        "rustc_comptime" => {
            at(FNS);
            if required(g, p, end) {
                refuse(g, end, p, format!("the `{n}` attribute cannot be used on required trait methods"));
            }
            if is_const(g, end) {
                refuse(g, end, p, "a function cannot be both `comptime` and `const`");
            }
        }
        "unstable_feature_bound" => {
            if required(g, p, end) {
                refuse(g, end, p, format!("the `{n}` attribute cannot be used on required trait methods"));
            }
        }
        "rustc_const_stable" | "rustc_const_unstable" => {
            stability(g, p, end, n);
            if place == 10 {
                refuse(g, end, p, format!("the `{n}` attribute cannot be used on macro defs"));
            }
            if place == 4 && !is_const(g, end) && !of_const(g, p) {
                refuse(
                    g,
                    end,
                    p,
                    "attributes `#[rustc_const_unstable]`, `#[rustc_const_stable]` and \
                    `#[rustc_const_stable_indirect]` require the function or method to be `const`",
                );
            }
        }
        "stable" | "unstable" => stability(g, p, end, n),
        "rustc_pub_transparent" => {
            at(ADTS);
            if !beside(g, p, end, |q| word(g, q) == "repr" && word(g, q + 2) == "transparent") {
                refuse(g, end, p, "attribute should be applied to `#[repr(transparent)]` types");
            }
        }
        "rustc_allowed_through_unstable_modules" => {
            if !beside(g, p, end, |q| word(g, q) == "stable") {
                refuse(g, end, p, format!("`{n}` attribute must be paired with a `stable` attribute"));
            }
        }
        "rustc_assert_variance" => {
            if !list
                || p + 4 != end
                || !matches!(word(g, p + 2), "covariant" | "invariant" | "contravariant" | "bivariant")
            {
                bad();
            }
        }
        "allow_internal_unstable" | "allow_internal_unsafe" => {
            if place == 4 && !beside(g, p, end, |q| word(g, q).starts_with("proc_macro")) {
                refuse(g, end, p, "attribute should be applied to a macro");
            }
        }
        "no_mangle" | "export_name" => {
            if matches!(g.tok(end + 1), t if t == k::OR || t == k::OROR || t == kw(s::MOVE)) {
                refuse(g, end, p, format!("the `{n}` attribute cannot be used on closures"));
            }
        }
        "lang" => {
            if let (k::EQ, true) = (t, is_str(g, p + 2)) {
                let v = text(g, p + 2);
                match LANGITEMS.lines().find(|l| l.split(' ').next().unwrap().as_bytes() == &v[..]) {
                    None => refuse(
                        g,
                        end,
                        p,
                        format!("definition of an unknown lang item: `{}`", String::from_utf8_lossy(&v)),
                    ),
                    Some(_) if matches!(place, 3 | 5..=8 | 10..=13) => {
                        refuse(g, end, p, format!("the `lang` attribute cannot be used on {}", PLACES[place as usize]))
                    }
                    Some(l) => lang(g, p, end, l),
                }
            }
        }
        "crate_name" => {
            if is_str(g, p + 2) && g.tok(p + 1) == k::EQ {
                if on_top(g, p) {
                    let s = text(g, p + 2);
                    let s = String::from_utf8_lossy(&s);
                    if s.is_empty() {
                        fail(p, "crate name must not be empty");
                    }
                    if let Some(c) = s.chars().find(|c| !c.is_alphanumeric() && *c != '_') {
                        fail(p + 2, format!("invalid character '{c}' in crate name: `{s}`"));
                    }
                }
                in_cfg(g, p, n);
            }
        }
        "crate_type" => in_cfg(g, p, n),
        "register_tool" | "register_attribute_tool" | "register_lint_tool" => {
            if place != 32 {
                return refuse(
                    g,
                    end,
                    p,
                    "crate-level attribute should be an inner attribute: add an exclamation mark: `#![register_tool]`",
                );
            }
            if !list || (p + 2..end - 1).any(|q| g.tok(q).kind() != if (q - p) % 2 == 0 { k::IDENT } else { k::COMMA })
            {
                bad();
            }
            if let Some(q) = (p + 2..end - 1).find(|q| word(g, *q) == "rustc") {
                fail(q, "tool name `rustc` is reserved and cannot be registered");
            }
        }
        "feature" => {
            if on_top(g, p) {
                let mut l = vec![];
                let e = end - 1;
                let top = g.mac.top.load(std::sync::atomic::Ordering::Relaxed);
                each_top(g, top, p, &mut |q, e| {
                    if word(g, q) == "feature" {
                        for q in q + 2..e - 1 {
                            if g.tok(q).kind() == k::IDENT {
                                l.push(g.tok(q));
                            }
                        }
                    }
                });
                for q in p + 2..e {
                    if g.tok(q).kind() == k::IDENT {
                        if l.contains(&g.tok(q)) {
                            fail(q, format!("the feature `{}` has already been enabled", word(g, q)));
                        }
                        l.push(g.tok(q));
                    }
                }
            }
        }
        _ => {}
    }
    if variant && matches!(n, "inline" | "repr" | "cold" | "track_caller") {
        refuse(g, end, p, format!("the `{n}` attribute cannot be used on enum variants"));
    }
}
/// Is the item after `#[lang = ".."]` what line `l` of `LANGITEMS` asks for?
#[cold]
fn lang(g: &G, p: u32, end: u32, l: &str) {
    let mut l = l.split(' ');
    let (name, kind, n) = (l.next().unwrap(), l.next().unwrap_or(""), l.next().unwrap_or(""));
    let (what, word) = match kind {
        "Trait" => ("a trait", s::TRAIT),
        "Fn" => ("a function", s::FN),
        "Struct" => ("a struct", s::STRUCT),
        "Enum" => ("an enum", s::ENUM),
        _ => return,
    };
    let mut q = item(g, end);
    while !matches!(g.tok(q), t if t == kw(s::TRAIT) || t == kw(s::FN) || t == kw(s::STRUCT) || t == kw(s::ENUM)
        || matches!(t.kind(), k::EOF | k::LC | k::SEMI))
    {
        q += 1;
    }
    if g.tok(q).kind() != k::KW {
        return;
    }
    if g.tok(q) != kw(word) {
        return refuse(g, end, p, format!("`{name}` lang item must be applied to {what}"));
    }
    if let Ok(least) = n.trim_end_matches('+').parse::<usize>() {
        let has = params(g, q + 2);
        let more = n.ends_with('+');
        if has < least || has > least && !more {
            return refuse(
                g,
                end,
                p,
                format!(
                    "`{name}` lang item must be applied to {what} with {}{least} generic argument{}",
                    if more { "at least " } else { "" },
                    if least == 1 { "" } else { "s" }
                ),
            );
        }
    }
    if name == "start" {
        mark(g, p, end);
    }
}
/// How many generic parameters there are in the `<..>` at `q`, if one is.
fn params(g: &G, q: u32) -> usize {
    if g.tok(q) != k::LT {
        return 0;
    }
    let end = g.skip_angles(q) - 1;
    let (mut n, mut open, mut q) = (0, false, q + 1);
    while q < end {
        match g.tok(q).kind() {
            k::COMMA => open = false,
            k::LT => {
                q = g.skip_angles(q);
                continue;
            }
            t => {
                if !open {
                    n += 1;
                }
                open = true;
                if matches!(t, k::LP | k::LB | k::LC) {
                    q += g.tok(q).payload();
                }
            }
        }
        q += 1;
    }
    n
}
/// The lang item `start` of this crate: `fn<T>(fn() -> T, isize, *const *const u8, u8) -> isize`.
fn start(g: &G, p: u32, f: FnId) {
    let x = &g.fns[f];
    if x.feat {
        fail(
            crate::attr::attr_of(g, x.sig - 1, "target_feature"),
            "`#[target_feature]` cannot be applied to a lang item function",
        );
    }
    let has: Vec<String> = g.list(x.params).iter().chain([&x.ret]).map(|t| g.tyname(*t)).collect();
    if has != ["fn() -> \u{E000}0\u{E001}", "isize", "*const *const u8", "u8", "isize"] {
        CompileError::new(x.sig, "lang item `start` function has wrong type")
            .with_code(308)
            .raise();
    }
    fail(p, "unsupported: a `start` lang item of a program");
}
/// Does this crate say `#![no_core]`?
#[cold]
pub fn coreless(g: &G) -> bool {
    let mut has = false;
    if g.feat(crate::mac::BARE) {
        each_top(g, g.mac.top.load(std::sync::atomic::Ordering::Relaxed), u32::MAX, &mut |q, _| {
            has |= word(g, q) == "no_core"
        });
    }
    has
}
/// `#![no_core]`: is there an own lang item for what this crate has? Only the first such error is told.
fn no_core(g: &G) {
    let from = g.base.tok;
    let mut q = from;
    let (mut own, mut first, mut later) = (vec![], None, None);
    while g.tok(q).kind() != k::EOF {
        let t = g.tok(q);
        // The library is there after all.
        if t == kw(s::EXTERN) && g.tok(q + 1) == kw(s::CRATE) {
            return;
        }
        if t == tok(k::IDENT, s::LANG) && g.tok(q + 1) == k::EQ && is_str(g, q + 2) {
            own.push(text(g, q + 2));
        }
        if t == kw(s::FN) && g.tok(q + 1).kind() == k::IDENT {
            first.get_or_insert(q);
            if g.is_async(q + 1) {
                later.get_or_insert(q);
            }
        }
        q += 1;
    }
    let has = |n: &str| own.iter().any(|x| x == n.as_bytes());
    if let (Some(q), false) = (first, has("sized")) {
        fail(q, "requires `sized` lang_item");
    }
    if let (Some(q), false) = (later, has("ResumeTy")) {
        fail(q, "requires `ResumeTy` lang_item");
    }
    // Those that would do something: here it is core's item that does.
    if let Some(n) = own
        .iter()
        .map(|x| String::from_utf8_lossy(x))
        .find(|x| matches!(&x[..], "drop" | "exchange_malloc" | "termination") || x.starts_with("panic"))
    {
        fail(first.unwrap_or(from), format!("unsupported: a lang item `{n}` of a program"));
    }
}
/// The module with its name at `at` hides a tool of that name from the attributes beside it.
#[cold]
pub(crate) fn hidden_tool(g: &G, at: u32) {
    let tool = g.tok(at);
    if g.feat(crate::mac::TOOL)
        && !matches!(g.name(tool.payload()), "rustfmt" | "clippy" | "diagnostic" | "miri" | "rust_analyzer")
        && !crate::attr::registered(g, tool, "register_attribute_tool")
    {
        return;
    }
    let ends = |q: u32| matches!(g.tok(q).kind(), k::EOF | k::RP | k::RB | k::RC | k::NTC);
    let opens = |q: u32| matches!(g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO);
    // To the start of what the module is in ..
    let (mut q, mut inner) = (at, 0u32);
    while q > 1 && g.tok(q - 1).kind() != k::EOF && (inner != 0 || !opens(q - 1)) {
        q -= 1;
        if ends(q) {
            inner += 1;
        } else if opens(q) {
            inner -= 1;
        }
    }
    // .. and through it.
    while !ends(q) {
        if g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB && g.tok(q + 2) == tool && g.tok(q + 3) == k::PATH {
            fail(
                q + 2,
                format!(
                    "`{}` is a tool and a module here, so this attribute is ambiguous or cannot be found",
                    g.name(tool.payload())
                ),
            );
        }
        q += if opens(q) { g.tok(q).payload() } else { 0 } + 1;
    }
}
/// The attributes `#![..]` of the crate from `q` to `p`, also those in `cfg_attr`.
pub fn each_top(g: &G, mut q: u32, p: u32, f: &mut dyn FnMut(u32, u32)) {
    while q < p && g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG {
        let e = q + 2 + g.tok(q + 2).payload();
        if e > p {
            return;
        }
        each_within(g, q + 3, e, f);
        q = e + 1;
    }
}
/// Crate attributes that `cfg_attr` may not make.
fn in_cfg(g: &G, p: u32, n: &str) {
    let mut q = g.mac.top.load(std::sync::atomic::Ordering::Relaxed);
    if !on_top(g, p) {
        return;
    }
    while q < p && g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG {
        let e = q + 2 + g.tok(q + 2).payload();
        if p < e {
            if g.tok(q + 3) == tok(k::IDENT, s::CFG_ATTR) {
                fail(p, format!("the `{n}` attribute is forbidden within a `cfg_attr` attribute"));
            }
            return;
        }
        q = e + 1;
    }
}
/// Has the item of the attribute at `p`, before or after it, another one for which `f`?
fn beside(g: &G, p: u32, end: u32, f: impl Fn(u32) -> bool) -> bool {
    let hit = std::cell::Cell::new(false);
    before(g, p, |q| {
        if f(q) {
            hit.set(true);
        }
    });
    let mut q = end;
    while matches!(g.tok(q).kind(), k::RP | k::RB) {
        q += 1;
    }
    while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        if f(q + 2) {
            hit.set(true);
        }
        q += 2 + g.tok(q + 1).payload();
    }
    hit.get()
}
/// `#[link_ordinal(N)]` is always an error: it needs a library of kind `raw-dylib`, which no target of ours has.
#[cold]
pub fn link_ordinal(g: &G, p: u32, end: u32) {
    let number = p + 2;
    if g.tok(p + 1).kind() != k::LP || p + 4 != end || g.tok(number).kind() != k::INT {
        crate::attr::malformed(g, p, end);
    }
    // Items that are only declared, in an `extern` block, end with a `;` and have no value.
    let mut q = end + 1;
    while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EQ | k::EOF) {
        q += if matches!(g.tok(q).kind(), k::LP | k::LB) {
            g.tok(q).payload()
        } else {
            0
        } + 1;
    }
    let place = crate::attr::place(g, p, end);
    if place < 32 && !matches!(place, 4 | 5) || g.tok(q) != k::SEMI {
        let what = crate::attr::PLACES.get(place as usize).unwrap_or(&"this");
        return refuse(g, end, p, format!("the `link_ordinal` attribute cannot be used on {what}"));
    }
    if beside(g, p, end, |q| word(g, q) == "link_name") {
        return refuse(g, end, p, "cannot use `#[link_name]` with `#[link_ordinal]`");
    }
    let ordinal = g.tok(number).payload();
    if ordinal > u16::MAX as u32 {
        return refuse(g, end, p, format!("ordinal value in `link_ordinal` is too large: `{ordinal}`"));
    }
    refuse(g, end, p, "`#[link_ordinal]` is only supported if link kind is `raw-dylib`");
}
/// `#[rustc_force_inline]`: only for fns that rustc could take in anywhere. Whether we do changes nothing that a
/// program sees.
#[cold]
pub fn force_inline(g: &G, p: u32, end: u32) {
    let text = |q: u32| g.tok(q).kind() == k::STR;
    let right = p + 1 == end
        || g.tok(p + 1) == k::EQ && text(p + 2) && p + 3 == end
        || g.tok(p + 1).kind() == k::LP && text(p + 2) && p + 4 == end;
    if !right {
        crate::attr::malformed(g, p, end);
    }
    g.needs(p, crate::mac::RUSTC);
    crate::attr::placed(g, p, end, crate::attr::FNS);
    let has = |name: &str| beside(g, p, end, |q| word(g, q) == name);
    if has("inline") {
        return refuse(g, end, p, "`#[rustc_force_inline]` and `#[inline]` cannot be used together");
    }
    let Some(list) = crate::attr::fn_behind(g, end) else {
        return;
    };
    let close = list + g.tok(list).payload();
    let variadic = g.tok(close - 1) == crate::lex::half::DOT && g.tok(close - 2) == k::DOT2;
    for (no, why) in
        [(has("rustc_no_mir_inline"), "#[rustc_no_mir_inline]"), (variadic, "C variadic"), (has("cold"), "cold")]
    {
        if no {
            return refuse(g, end, p, format!("this fn is incompatible with `#[rustc_force_inline]`: {why}"));
        }
    }
    g.forced.lock().unwrap().push(list);
}
/// Where the item after the attributes is, behind `pub`.
pub fn item(g: &G, end: u32) -> u32 {
    let mut q = end;
    while matches!(g.tok(q).kind(), k::RP | k::RB) {
        q += 1;
    }
    while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        q += 2 + g.tok(q + 1).payload();
        if g.tok(q).kind() == k::RB {
            q += 1;
        }
    }
    if g.tok(q) == kw(s::PUB) {
        q += 1;
        if g.tok(q).kind() == k::LP {
            q += g.tok(q).payload() + 1;
        }
    }
    q
}
pub fn is_const(g: &G, end: u32) -> bool {
    let mut q = item(g, end);
    while g.tok(q).kind() == k::KW && g.tok(q) != kw(s::FN) {
        if g.tok(q) == kw(s::CONST) {
            return true;
        }
        q += 1;
    }
    g.tok(q).kind() == k::IDENT
}
/// The `{` around the attribute at `p`, or 0.
pub fn around(g: &G, p: u32) -> u32 {
    let (mut q, mut d) = (p, 0);
    while q > 1 {
        q -= 1;
        match g.tok(q).kind() {
            k::RC => d += 1,
            k::LC => {
                if d == 0 {
                    return q;
                }
                d -= 1;
            }
            k::EOF => return 0,
            _ => {}
        }
    }
    0
}
/// The end of the file with the token `p`.
fn file_end(g: &G, mut p: u32) -> u32 {
    while g.tok(p).kind() != k::EOF {
        p += if matches!(g.tok(p).kind(), k::LC | k::LP | k::LB) {
            g.tok(p).payload()
        } else {
            1
        };
    }
    p
}
/// Is it in a trait or an impl that is `const`?
fn of_const(g: &G, p: u32) -> bool {
    let mut q = around(g, p);
    if q == 0 {
        return false;
    }
    while !matches!(g.tok(q - 1).kind(), k::LC | k::RC | k::SEMI | k::EOF) {
        q -= 1;
        if g.tok(q) == kw(s::CONST)
            && (g.tok(q + 1) == kw(s::IMPL) || g.tok(q + 1) == kw(s::TRAIT) || g.tok(q + 1).kind() == k::KW)
        {
            return true;
        }
    }
    false
}
/// Is it before a fn of a trait that has no body?
pub fn required(g: &G, p: u32, end: u32) -> bool {
    let mut q = item(g, end);
    while g.tok(q).kind() == k::KW && g.tok(q) != kw(s::FN) {
        q += 1;
    }
    if g.tok(q) != kw(s::FN) {
        return false;
    }
    loop {
        match g.tok(q).kind() {
            k::LC | k::EOF => return false,
            k::SEMI => break,
            k::LP | k::LB => q += g.tok(q).payload(),
            _ => {}
        }
        q += 1;
    }
    let mut q = around(g, p);
    if q == 0 {
        return false;
    }
    while !matches!(g.tok(q - 1).kind(), k::LC | k::RC | k::SEMI | k::RB | k::EOF) {
        q -= 1;
        if g.tok(q) == kw(s::TRAIT) {
            return true;
        }
    }
    false
}
/// `#[stable(feature = "..", since = "..")]` and the others.
fn stability(g: &G, p: u32, end: u32, n: &str) {
    if g.tok(p + 1).kind() != k::LP {
        return malformed(g, p, end);
    }
    let un = n.ends_with("unstable");
    let names: &[&str] = if un {
        &["feature", "issue", "reason", "implied_by", "soft", "internal", "old_name"]
    } else {
        &["feature", "since"]
    };
    let (mut q, e, mut l) = (p + 2, end - 1, [0; 7]);
    while q < e {
        let Some(i) = names.iter().position(|x| *x == word(g, q)) else {
            return malformed(g, p, end);
        };
        let flag = matches!(names[i], "soft" | "internal");
        let to = next(g, q, e);
        if l[i] != 0
            || if flag {
                q + 1 != to
            } else {
                q + 3 != to || g.tok(q + 1) != k::EQ || !is_str(g, q + 2)
            }
        {
            return malformed(g, p, end);
        }
        l[i] = q + 2 * !flag as u32;
        q = to + 1;
    }
    if l[0] == 0 {
        return refuse(g, end, p, "missing 'feature'");
    }
    if l[1] == 0 {
        return refuse(g, end, p, if un { "missing 'issue'" } else { "missing 'since'" });
    }
    let (f, v) = (text(g, l[0]), text(g, l[1]));
    if un && v != b"none" && !String::from_utf8_lossy(&v).parse::<u32>().is_ok_and(|x| x != 0) {
        return refuse(g, end, p, "`issue` must be a non-zero numeric string or \"none\"");
    }
    let name = String::from_utf8_lossy(&f).into_owned();
    let mut m = g.stabs.lock().unwrap();
    if let Some(x) = m
        .iter()
        .find(|x| x.0 == name && x.1 != 2 && (x.1 != un as u8 || !un && x.2 != v))
    {
        let _ = x;
        drop(m);
        return refuse(
            g,
            end,
            p,
            format!(
                "feature `{name}` is declared {}, but was previously declared otherwise",
                if un { "unstable" } else { "stable" }
            ),
        );
    }
    m.push((name, un as u8, if un { vec![] } else { v }, p));
    if l[3] != 0 && un {
        let i = String::from_utf8_lossy(&text(g, l[3])).into_owned();
        m.push((i, 2, f, p));
    }
}
/// Of a crate with `staged_api`, once all is read: has the crate itself a stability, and is there each feature that
/// another one is implied by?
#[cold]
pub fn staged(g: &G) {
    if g.core.1 == u32::MAX {
        return;
    }
    // Not with the list locked: an error may be raised here, and who asks for it next would crash.
    let m = g.stabs.lock().unwrap().clone();
    for x in m.iter().filter(|x| x.1 == 2) {
        if !m.iter().any(|y| y.1 != 2 && y.0 == x.0) {
            fail(x.3, format!("feature `{}` implying `{}` does not exist", x.0, String::from_utf8_lossy(&x.2)));
        }
    }
    let top = g.mac.top.load(std::sync::atomic::Ordering::Relaxed);
    let (mut any, mut q) = (false, top);
    each_top(g, top, u32::MAX, &mut |q, _| any |= matches!(word(g, q), "stable" | "unstable"));
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG {
        q += 3 + g.tok(q + 2).payload();
    }
    if !any {
        fail(q.saturating_sub(1), "module has missing stability attribute");
    }
}
/// `G::gate` for an attribute that ends before `end`, unless a `cfg` behind it takes both away.
fn gate(g: &G, end: u32, q: u32, n: &str) {
    if stays(g, end, q) {
        g.gate(q, n);
    }
}
/// The value of `#[doc = m!("..")]` at `q`, if the macro is one that may fail.
fn text_of_doc(g: &G, q: u32, end: u32) {
    let simple = g.tok(q).kind() == k::MACID
        && g.tok(q + 1) == k::BANG
        && g.tok(q + 2).kind() == k::LP
        && is_str(g, q + 3)
        && g.tok(q + 4).kind() == k::RP
        && q + 5 == end;
    if !simple {
        return;
    }
    let text = String::from_utf8_lossy(&text(g, q + 3)).into_owned();
    match g.tok(q).payload() {
        s::COMPILE_ERROR => refuse(g, end, q, text),
        _ => {}
    }
}
/// Is there each file that a `#![doc = include_str!("..")]` of the crate names? Not known while the attributes are
/// read: where they are is not yet.
#[cold]
#[inline(never)]
pub fn files_of_docs(g: &G) {
    let mut q = g.crates.last().unwrap().tok;
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2).kind() == k::LB {
        let end = q + 2 + g.tok(q + 2).payload();
        let from = g.tok(q + 3) == tok(k::IDENT, s::DOC)
            && g.tok(q + 4) == k::EQ
            && g.tok(q + 5) == tok(k::MACID, s::INCLUDE_STR)
            && g.tok(q + 6) == k::BANG;
        if from && opens(g.tok(q + 7)) {
            text_exists(g, q + 5);
        }
        q = end + 1;
    }
}
/// The attribute `doc` at `p`.
#[cold]
#[inline(never)]
pub fn doc(g: &G, p: u32, end: u32) {
    if g.core.1 == u32::MAX {
        return;
    }
    if g.tok(p + 1) == k::EQ {
        let mut q = p + 2;
        while g.tok(q).kind() == k::NTO {
            q += 1;
        }
        q = crate::attr::name_of_macro(g, q);
        // `crate::name!()`
        if (g.tok(q) == kw(s::CRATE) || dollar(g.tok(q))) && g.tok(q + 1) == k::PATH {
            q += 2;
        }
        // `#[doc = include_str!("..")] #[cfg(doctest)]`: nobody asks for that file.
        if g.tok(q).kind() == k::MACID && crate::attr::stays(g, end, p) {
            g.docmacs.lock().unwrap().push(q);
        }
        text_of_doc(g, p + 2, end);
        return literal(g, p, end);
    }
    if g.tok(p + 1).kind() != k::LP {
        return;
    }
    let (mut q, e) = (p + 2, end - 1);
    // Not what a module says of itself.
    let top = g.tok(p - 1).kind() == k::LB && g.tok(p - 2) == k::BANG && crate::attr::on_top(g, p);
    let place = place(g, p, end);
    while q < e {
        let (n, to) = (word(g, q), next(g, q, e));
        match n {
            "alias" => {
                if top {
                    return refuse(g, end, q, "`#![doc(alias = \"...\")]` isn't allowed as a crate-level attribute");
                }
                let one = |v: u32| {
                    if !is_str(g, v) {
                        return refuse(
                            g,
                            end,
                            v,
                            if matches!(g.tok(v).kind(), k::IDENT | k::NTO) {
                                "expected a literal (`1u8`, `1.0f32`, `\"string\"`, etc.) here"
                            } else {
                                "malformed `doc` attribute input"
                            },
                        );
                    }
                    let l = text(g, v);
                    if l.is_empty() {
                        return refuse(g, end, v, "`#[doc(alias = \"...\")]` attribute cannot have empty value");
                    }
                    if let Some(c) = l
                        .iter()
                        .find(|c| matches!(c, b'"' | b'\'') || c.is_ascii_whitespace() && **c != b' ')
                    {
                        return refuse(
                            g,
                            end,
                            v,
                            format!("{:?} character isn't allowed in `#[doc(alias = \"...\")]`", *c as char),
                        );
                    }
                    if l[0] == b' ' || l[l.len() - 1] == b' ' {
                        return refuse(g, end, v, "`#[doc(alias = \"...\")]` cannot start or end with ' '");
                    }
                    if matches!(place, 11 | 13) {
                        return refuse(
                            g,
                            end,
                            q,
                            format!("`#[doc(alias = \"...\")]` isn't allowed on {}", PLACES[place as usize]),
                        );
                    }
                    if place < 13 && place != 8 && place != 12 {
                        let mut i = item(g, end);
                        while g.tok(i).kind() == k::KW {
                            i += 1;
                        }
                        if g.tok(i).kind() == k::IDENT && g.name(g.tok(i).payload()).as_bytes() == l {
                            refuse(g, end, v, "`#[doc(alias = \"...\")]` is the same as the item's name");
                        }
                    }
                };
                if g.tok(q + 1) == k::EQ && q + 3 == to {
                    one(q + 2);
                } else if g.tok(q + 1).kind() == k::LP {
                    let (mut v, z) = (q + 2, q + 1 + g.tok(q + 1).payload());
                    while v < z {
                        one(v);
                        v = next(g, v, z) + 1;
                    }
                } else if !(q + 1..to).any(|q| g.tok(q).kind() == k::NTO) {
                    return refuse(
                        g,
                        end,
                        q,
                        "doc alias attribute expects a string `#[doc(alias = \"a\")]` or a list \
                        of strings `#[doc(alias(\"a\", \"b\"))]`",
                    );
                }
            }
            "cfg" | "auto_cfg" => gate(g, end, q, "doc_cfg"),
            "masked" => gate(g, end, q, "doc_masked"),
            "notable_trait" => gate(g, end, q, "doc_notable_trait"),
            "keyword" | "attribute" | "fake_variadic" | "search_unbox" | "rust_logo" => {
                if !g.writes("rustdoc_internals") {
                    return refuse(g, end, q, "this subset of the `doc` attribute is meant for internal use only");
                }
                if matches!(n, "keyword" | "attribute") {
                    if top {
                        return refuse(
                            g,
                            end,
                            q,
                            format!("`#![doc({n} = \"...\")]` isn't allowed as a crate-level attribute"),
                        );
                    }
                    if place != 32 && place != 6 {
                        return refuse(
                            g,
                            end,
                            q,
                            format!("`#[doc({n} = \"...\")]` should be used on anonymous constants"),
                        );
                    }
                }
            }
            "inline" => {
                if (p + 2..e).any(|q| word(g, q) == "no_inline")
                    || beside(g, p, end, |q| word(g, q) == "doc" && word(g, q + 2) == "no_inline")
                {
                    return refuse(g, end, q, "conflicting doc inlining attributes");
                }
            }
            _ => {}
        }
        q = to + 1;
    }
}
/// The call at `q` of `include_str!` in `#[doc = ..]` must give a text. Of a file with a plain name that is not read.
fn text_exists(g: &G, q: u32) {
    if is_str(g, q + 3) {
        let name = String::from_utf8_lossy(&text(g, q + 3)).into_owned();
        if let Err(e) = std::fs::metadata(crate::project::real(g.env, &g.beside(q, &name))) {
            fail(q, format!("couldn't read `{name}`: {e}"));
        }
        return;
    }
    let mut name = String::new();
    if plain_text(g, q + 3, &mut name) != Some(q + 2 + g.tok(q + 2).payload()) {
        return;
    }
    match std::fs::read(crate::project::real(g.env, &g.beside(q, &name))) {
        Err(e) => fail(q, format!("couldn't read `{name}`: {e}")),
        Ok(b) => {
            if std::str::from_utf8(&b).is_err() {
                fail(q, format!("`{name}` wasn't a utf-8 file"));
            }
        }
    }
}
/// Adds the text at `q` if that is a literal, or `concat!` and `env!` of literals; behind it. Nothing is expanded here:
/// that would take places that others count on.
fn plain_text(g: &G, q: u32, out: &mut String) -> Option<u32> {
    if is_str(g, q) {
        out.push_str(&String::from_utf8_lossy(&text(g, q)));
        return Some(q + 1);
    }
    if g.tok(q + 1) != k::BANG || !opens(g.tok(q + 2)) {
        return None;
    }
    let end = q + 2 + g.tok(q + 2).payload();
    let mut p = q + 3;
    match if g.tok(q).kind() == k::MACID {
        g.name(g.tok(q).payload())
    } else {
        word(g, q)
    } {
        "env" if is_str(g, p) => {
            let name = String::from_utf8_lossy(&text(g, p)).into_owned();
            out.push_str(&g.var(&name)?);
        }
        "concat" => {
            while p < end {
                p = plain_text(g, p, out)?;
                if p < end {
                    if g.tok(p) != k::COMMA {
                        return None;
                    }
                    p += 1;
                }
            }
        }
        _ => return None,
    }
    Some(end + 1)
}
/// Is the argument in `x` a literal, or a macro that may give one?
fn is_piece(g: &G, x: &std::ops::Range<u32>) -> bool {
    let is_negative = g.tok(x.start) == k::MINUS;
    let t = g.tok(x.start + is_negative as u32);
    let is_number = matches!(t.kind(), k::INT | k::INTBIG | k::FLOAT);
    t.kind() == k::NTO
        || crate::mac::at_mac(g, x.start)
        || x.len() == 1 + is_negative as usize
            && (is_number || !is_negative && crate::mac::literal(t) && t.kind() != k::BSTR)
}
/// Rejects `#[doc = name!()]` if nothing anywhere is a macro `name`: these are not expanded.
#[cold]
pub fn doc_macros(g: &G) {
    let l = std::mem::take(&mut *g.docmacs.lock().unwrap());
    let known = |n: u32| {
        matches!(g.name(n), "include_str" | "concat" | "stringify" | "env")
            || g.all(&g.mac.list).any(|i| g.mac_of(i).name == n)
            || (0..g.imports.len()).any(|i| g.imports[i].name == n)
    };
    let named = |n: u32, (a, b): (u32, u32)| {
        (a..b).any(|q| {
            g.tok(q).payload() == n
                && matches!(g.tok(q).kind(), k::IDENT | k::MACID)
                && matches!(g.tok(q + 1).kind(), k::LP | k::LB | k::LC)
                && matches!(g.tok(q - 1).kind(), k::BANG | k::KW)
        })
    };
    for q in l {
        let n = g.tok(q).payload();
        if matches!(g.name(n), "include_str") && g.own(q) && g.tok(q + 1) == k::BANG && opens(g.tok(q + 2)) {
            text_exists(g, q);
        }
        // One of the crate with such a name takes what it likes.
        let own = || {
            g.all(&g.mac.list)
                .any(|i| g.mac_of(i).name == n && matches!(g.mac_of(i).native, crate::mac::Native::No))
        };
        if matches!(g.name(n), "concat" | "env") && g.own(q) && g.tok(q + 1) == k::BANG && opens(g.tok(q + 2)) && !own()
        {
            let l = crate::mac::arguments(g, q + 3, q + 2 + g.tok(q + 2).payload());
            if g.name(n) == "env" && !(1..3).contains(&l.len()) {
                fail(q, "`env!()` takes 1 or 2 arguments");
            }
            if g.name(n) == "concat" {
                if let Some(x) = l.iter().find(|x| !is_piece(g, x)) {
                    fail(x.start, "expected a literal");
                }
            }
        }
        if known(n) || crate::lint::regions(g, true).into_iter().any(|x| named(n, x)) {
            continue;
        }
        if g.tok(q - 1) == k::PATH {
            let place = if dollar(g.tok(q - 2)) {
                "`$crate`"
            } else {
                "the crate root"
            };
            CompileError::new(q, format!("cannot find `{}` in {place}", g.name(n)))
                .with_code(433)
                .raise();
        }
        fail(q, format!("cannot find macro `{}` in this scope", g.name(n)));
    }
}
/// Lint groups that are named in `allow` after a `forbid` of one of theirs.
const GROUPS: [(&str, &[&str]); 3] = [
    (
        "unused",
        &[
            "dead_code",
            "deprecated_in_future",
            "map_unit_fn",
            "path_statements",
            "redundant_semicolons",
            "unreachable_code",
            "unreachable_patterns",
            "unused_allocation",
            "unused_assignments",
            "unused_attributes",
            "unused_braces",
            "unused_doc_comments",
            "unused_extern_crates",
            "unused_features",
            "unused_imports",
            "unused_labels",
            "unused_macros",
            "unused_must_use",
            "unused_mut",
            "unused_parens",
            "unused_unsafe",
            "unused_variables",
        ],
    ),
    ("nonstandard_style", &["non_camel_case_types", "non_snake_case", "non_upper_case_globals"]),
    ("bad_style", &["non_camel_case_types", "non_snake_case", "non_upper_case_globals"]),
];
/// Rejects `allow`, `warn` and `expect` of a lint that a `forbid` around it is about. One of a group only warns.
#[cold]
pub fn forbids(g: &G) {
    if g.core.1 == u32::MAX {
        return;
    }
    let mut l = std::mem::take(&mut *g.lintat.lock().unwrap());
    let given = &g.orders.forbid[..];
    if l.is_empty() {
        return;
    }
    l.sort_unstable_by_key(|x| g.order(x.0));
    l.dedup();
    let names = |p: u32, end: u32| {
        let mut v = vec![];
        let mut q = p + 2;
        while q + 1 < end {
            if g.tok(q).kind() == k::IDENT && g.tok(q + 1) != k::EQ {
                let mut n = g.name(g.tok(q).payload()).to_string();
                while g.tok(q + 1) == k::PATH && g.tok(q + 2).kind() == k::IDENT {
                    q += 2;
                    n = n + "::" + g.name(g.tok(q).payload());
                }
                v.push((q, n));
            }
            q = next(g, q, end) + 1;
        }
        v
    };
    let has = |n: &str, a: u32, e: u32| {
        if g.own(a) && matches!(word(g, a), "allow" | "warn" | "expect") {
            if let Some((q, m)) = names(a, e)
                .into_iter()
                .find(|(_, m)| *m == n || GROUPS.iter().any(|x| x.0 == *m && x.1.contains(&n)))
            {
                fail(q, format!("{}({m}) incompatible with previous forbid", word(g, a)));
            }
        }
    };
    let group = |n: &str| n == "warnings" || GROUPS.iter().any(|x| x.0 == n);
    for n in given.iter().filter(|n| !group(n)) {
        for &(a, e) in &l {
            has(n, a, e);
        }
    }
    for (i, &(p, end)) in l.iter().enumerate() {
        // The words of another crate may just be written.
        if !g.own(p) || word(g, p) != "forbid" {
            continue;
        }
        let inner = g.tok(p - 1).kind() == k::LB && g.tok(p - 2) == k::BANG;
        // Where it holds: all, up to the end of the braces around it, or of what follows it.
        let to = if inner && on_top(g, p) {
            u32::MAX
        } else if inner {
            let a = around(g, p);
            if a == 0 {
                file_end(g, p)
            } else {
                a + g.tok(a).payload()
            }
        } else {
            let mut q = item(g, end);
            loop {
                let t = g.tok(q);
                match t.kind() {
                    k::LC => break q + t.payload(),
                    k::SEMI | k::COMMA | k::EOF | k::RC => break q,
                    k::LP | k::LB => q += t.payload(),
                    _ => {}
                }
                q += 1;
            }
        };
        for (_, n) in names(p, end) {
            // rustc alone does not know the lints of tools.
            if group(&n) || n.contains("::") {
                continue;
            }
            for &(a, e) in &l[i + 1..] {
                if to == u32::MAX || (p..to).contains(&a) || p < crate::load::X0 && (p..to).contains(&g.srcpos(a)) {
                    has(&n, a, e);
                }
            }
        }
    }
}

/// The fn whose signature is at `sig`.
fn fn_at(g: &G, sig: u32) -> Option<FnId> {
    g.own_fns().find(|f| g.fns[*f].sig == sig)
}
/// The fn with `#[rustc_main]`.
#[cold]
pub fn marked_main(g: &G) -> Option<Def> {
    let l = g.marks.lock().unwrap();
    let mut l = l
        .iter()
        .filter(|x| word(g, x.0) == "rustc_main")
        .filter_map(|x| fn_at(g, fn_behind(g, x.1)?).map(|f| (x.0, f)));
    let f = l.next()?;
    if let Some(x) = l.next() {
        fail(x.0, "multiple functions with a `#[rustc_main]` attribute");
    }
    Some(f.1.def())
}
/// Is `#[thread_local]` among the attributes from `a` to `b`? `later` comes too soon for items that macros in bodies
/// make.
pub fn per_thread(g: &G, a: u32, b: u32) -> bool {
    a != b
        && g.marks
            .lock()
            .unwrap()
            .iter()
            .any(|x| (a..b).contains(&x.0) && word(g, x.0) == "thread_local")
}
/// What `attr::other` has marked, now that all signatures are known.
#[cold]
#[inline(never)]
pub fn later(g: &G, lib: bool) {
    let l = g.marks.lock().unwrap().clone();
    for (p, end) in l {
        match word(g, p) {
            "panic_handler" => {
                if let Some(f) = fn_behind(g, end).and_then(|q| fn_at(g, q)) {
                    handler(g, p, end, f);
                    if !lib && g.lang[crate::glob::La::VALIST as usize] == 0 {
                        fail(p, "unsupported attribute `panic_handler` without the core of Rust");
                    }
                }
            }
            "thread_local" => {
                let Some(c) = g
                    .own_consts()
                    .filter(|i| g.consts[*i].tok > end)
                    .min_by_key(|i| g.consts[*i].tok)
                else {
                    continue;
                };
                // One in a body may not be there yet, and then this is another.
                let mut q = end + 1;
                while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
                    q += 2 + g.tok(q + 1).payload();
                }
                if crate::attr::head_of(g, g.consts[c].tok - 1) != q {
                    continue;
                }
                if g.exports
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|x| x.0 == LinkedBits::from(c) && x.1 == ALLOCATOR)
                {
                    fail(crate::attr::head_of(g, g.consts[c].tok - 1), "allocators cannot be `#[thread_local]`");
                }
                g.consts.at(c).tls = true;
            }
            "rustc_must_implement_one_of" => one_of(g, p, end),
            "lang" => {
                if let Some(f) = fn_behind(g, end).and_then(|q| fn_at(g, q)) {
                    start(g, p, f);
                }
            }
            "no_core" => {
                if !g.mac.named.lock().unwrap().iter().any(|n| g.name(*n) == "no_core") {
                    fail(p, "the `no_core` attribute is an experimental feature");
                }
                no_core(g);
            }
            "linkage" => {
                let Some(c) = g
                    .own_consts()
                    .map(|i| &g.consts[i])
                    .filter(|c| c.tok > end)
                    .min_by_key(|c| c.tok)
                else {
                    continue;
                };
                if place(g, p, end) != 5 || c.import.is_none() {
                    continue;
                }
                if g.tok(c.tok - 2) == kw(s::MUT) {
                    fail(p, "extern mutable statics are incompatible with the `linkage` attribute");
                }
                let fit = match g.deref(c.ty.peek()) {
                    (CPTR | MPTR, _) if mods(c.ty.peek()) != 0 => true,
                    _ => {
                        mods(c.ty.peek()) == 0
                            && matches!(g.itself(c.ty.peek()), Some(Tk::App(a, s)) if s.len() == 1
                                && g.is_lang(a, La::OPTION)
                                && { let t = g.list(s)[0]; mods(t) == 0
                                    && matches!(g.tys[t], Tk::FnPtr(_, _)) })
                    }
                };
                if !fit {
                    fail(c.tok + 1, "invalid type for variable with `#[linkage]` attribute");
                }
            }
            _ => {}
        }
    }
}
fn handler(g: &G, p: u32, end: u32, f: FnId) {
    let x = &g.fns[f];
    if x.np != 0 {
        fail(x.sig - 1, "`#[panic_handler]` function should have no type parameters");
    }
    if x.track {
        fail(
            crate::attr::attr_of(g, x.sig - 1, "track_caller"),
            "`#[panic_handler]` function is not allowed to have `#[track_caller]`",
        );
    }
    if x.feat {
        fail(
            crate::attr::attr_of(g, x.sig - 1, "target_feature"),
            "`#[target_feature]` cannot be applied to a `#[panic_handler]` function",
        );
    }
    if x.params.len() == 0 && coreless(g) {
        fail(x.sig, "requires `panic_info` lang_item");
    }
    let info = |t: Ty| {
        mods(t) != 0
            && matches!(g.deref(t), (REF, i)
                if g.adt(i).is_some_and(|a| g.name(a.name) == "PanicInfo" && g.older_type(a.ty)))
    };
    if x.params.len() != 1
        || !info(g.list(x.params)[0])
        || x.ret != t::NEVER
        || x.cabi
        || (x.sig..x.sig + g.tok(x.sig).payload())
            .any(|q| g.tok(q).kind() == k::LIFE && g.name(g.tok(q).payload()).ends_with("static"))
    {
        CompileError::new(x.sig, "`#[panic_handler]` function has wrong type")
            .with_code(308)
            .raise();
    }
    let mangled = std::cell::Cell::new(0);
    beside(g, p, end, |q| {
        let q = if g.tok(q) == kw(s::UNSAFE) { q + 2 } else { q };
        if matches!(word(g, q), "no_mangle" | "export_name") {
            mangled.set(q);
        }
        false
    });
    if mangled.get() != 0 {
        fail(mangled.get(), "`#[no_mangle]` and `#[export_name]` cannot be used on internal language items");
    }
    if !g.feat(crate::mac::NOSTD)
        || g.feat(crate::mac::WITHSTD)
        || g.exports.lock().unwrap().iter().any(|e| {
            e.0 != f.into()
                && e.1 == HANDLER
                && e.0
                    .as_fn()
                    .is_some_and(|f| g.unseen.std == NONE || g.crate_of(g.fns[f].module) != g.unseen.std)
        })
    {
        fail(p, "found duplicate lang item `panic_impl`");
    }
}
/// Has the fn behind the attribute that ends at `end` the form of a handler of failed allocations? What is no fn is
/// told elsewhere.
#[cold]
fn oom_handler(g: &G, end: u32) -> bool {
    if g.tok(end + 1) != kw(s::FN) || g.tok(end + 3).kind() != k::LP {
        return true;
    }
    let (open, close) = (end + 3, end + 3 + g.tok(end + 3).payload());
    let params = (open + 1..close).filter(|q| g.tok(*q) == k::COLON).count();
    params == 1
        && !(open..close).any(|q| g.tok(q) == k::AND)
        && g.tok(close + 1) == k::ARROW
        && g.tok(close + 2) == k::BANG
}
/// The form of `cfg_accessible(path)`.
#[cold]
fn accessible(g: &G, p: u32, end: u32) {
    if g.tok(p + 1).kind() != k::LP {
        fail(p, "malformed `cfg_accessible` attribute input");
    }
    let what = match () {
        _ if p + 3 == end => "is not specified",
        _ if (p + 2..end - 1).any(|q| g.tok(q) == k::COMMA) => "is given more than once",
        _ if matches!(g.tok(p + 2).kind(), k::STR | k::INT) => "cannot be a literal",
        _ if (p + 2..end - 1).any(|q| g.tok(q) == k::EQ || g.tok(q).kind() == k::LP) => "cannot accept arguments",
        _ => return,
    };
    fail(p, format!("`cfg_accessible` path {what}"))
}
/// `rustc_must_implement_one_of(a, b)` of a trait: an impl must have one of these fns.
fn one_of(g: &G, p: u32, end: u32) {
    let l: Vec<u32> = if g.tok(p + 1).kind() == k::LP {
        (p + 2..end - 1).filter(|q| g.tok(*q) != k::COMMA).collect()
    } else {
        vec![]
    };
    if l.len() < 2 || l.iter().any(|q| g.tok(*q).kind() != k::IDENT) {
        malformed(g, p, end);
    }
    placed(g, p, end, TRAIT);
    for (i, a) in l.iter().enumerate() {
        if l[..i].iter().any(|b| g.tok(*b) == g.tok(*a)) {
            fail(*a, "functions names are duplicated");
        }
    }
    let Some(tr) = g
        .own_traits()
        .filter(|i| g.traits[*i].tok > end)
        .min_by_key(|i| g.traits[*i].tok)
    else {
        return;
    };
    let t = &g.traits[tr];
    let own: Vec<u32> = l
        .iter()
        .map(|q| {
            let Some(k) = (0..t.nf).find(|k| g.fns[t.f0.nth(*k)].name == g.tok(*q).payload()) else {
                fail(*q, "function not found in this trait")
            };
            if !g.fns[t.f0.nth(k)].has_body() {
                fail(g.fns[t.f0.nth(k)].sig, "function doesn't have a default implementation");
            }
            k
        })
        .collect();
    for i in g.own_timpls() {
        let im = &g.timpls[i];
        if im.tr != tr || im.neg || own.iter().any(|k| g.iitems[(im.items + k) as usize].is_some()) {
            continue;
        }
        fail(
            im.tok,
            format!(
                "not all trait items implemented, missing one of: {}",
                l.iter()
                    .map(|q| format!("`{}`", g.name(g.tok(*q).payload())))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }
}
