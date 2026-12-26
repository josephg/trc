//! Skips the attributes in front of an item, and notes in one word what they say of it; what a `cfg` cuts out. The ones
//! that are rare are in attr.rs and attrform.rs.
use crate::{
    attr,
    attr::{HINT, NEVER, OFF, PROC},
    glob::*,
    lex::*,
    mac::*,
};

/// The file that `q` is in, as far as it is read: other files are not known yet.
fn around(g: &G, q: u32) -> (u32, u32) {
    let ends = |i: &u32| *i == 0 || g.tok(*i) & 63 == k::EOF;
    ((0..q).rev().find(ends).unwrap(), (q..).find(ends).unwrap())
}
/// The bit of the trait of the library that a `use` in this file gives the name in the `derive` at `q`.
#[cold]
pub fn renamed_derive(g: &G, q: u32) -> Option<u32> {
    let (from, to) = around(g, q);
    let i = (from + 3..to).find(|&i| {
        g.tok(i) == g.tok(q)
            && g.tok(i - 1) == kw(s::AS)
            && g.tok(i - 2) & 63 == k::IDENT
            && (g.tok(i - 3) & 63 == k::LC || matches!(g.tok(i - 3), k::PATH | k::COMMA) || g.tok(i - 3) == kw(s::USE))
    })?;
    derive_bit(g, g.tok(i - 2) >> 6)
}
/// Says what is wrong with the entry of a `derive` at `q`.
#[cold]
fn no_derive(g: &G, q: u32) -> ! {
    let t = g.tok(q);
    if t & 63 == k::STR {
        fail(q, "expected path to a trait, found literal");
    }
    if t & 63 == k::LP {
        fail(q, "traits in `#[derive(...)]` don't accept arguments");
    }
    if t == k::EQ {
        fail(q, "traits in `#[derive(...)]` don't accept values");
    }
    if t & 63 == k::KW {
        fail(q, format!("expected identifier, found keyword `{}`", g.name(t >> 6)));
    }
    if t & 63 != k::IDENT {
        fail(q, "expected identifier");
    }
    let name = g.name(t >> 6);
    let (from, to) = around(g, q);
    let written = |after: u32| (from + 1..to).any(|i| i != q && g.tok(i) == t && g.tok(i - 1) == after);
    if let Some(f) = [
        ("From", "derive_from"),
        ("CoercePointee", "derive_coerce_pointee"),
        ("Reborrow", "reborrow"),
        ("CoerceShared", "reborrow"),
    ]
    .iter()
    .find(|x| x.0 == name)
    {
        if !g.feature(f.1) && (g.tok(q - 1) == k::PATH || written(k::PATH)) {
            fail(q, format!("use of unstable library feature `{}`", f.1));
        }
        fail(q, "unsupported derive");
    }
    if g.tok(q - 1) == k::PATH
        && matches!(g.name(g.tok(q - 2) >> 6), "core" | "std")
        && g.tok(q - 3) != k::PATH
        && !DERIVES.iter().any(|x| x.0 == name)
        && !matches!(name, "Clone" | "Copy")
    {
        fail(q, format!("cannot find derive macro `{name}` in `{}`", g.name(g.tok(q - 2) >> 6)));
    }
    // Another name for one that we have, perhaps, or one of another crate.
    if DERIVES.iter().any(|x| x.0 == name)
        || matches!(name, "Clone" | "Copy" | "ConstParamTy")
        || name == "UnsizedConstParamTy"
        || written(kw(s::AS))
        || g.crates.iter().any(|c| !g.in_lib(c.root)) && (written(k::PATH) || written(k::LC) || written(k::COMMA))
    {
        fail(q, "unsupported derive");
    }
    fail(q, format!("cannot find derive macro `{name}` in this scope"))
}
/// Of a trait of the library that can be derived: its bit.
pub fn derive_bit(g: &G, sym: u32) -> Option<u32> {
    match sym {
        s::CLONE => Some(CLONE),
        s::COPY => Some(COPY),
        _ => DERIVES.iter().position(|x| x.0 == g.name(sym)).map(|i| 8 + i as u32),
    }
}
pub const NODERIVE: &str = "`derive` may only be applied to `struct`s, `enum`s and `union`s";
/// Skips attributes at `p`; returns the position after them, the traits derived, as in `Adt::derive`, and `USED`,
/// `EXPORTED` or `OFF`.
pub fn attrs(g: &G, p: u32) -> (u32, u32) {
    let (q, r) = item_attrs(g, p);
    if r & PROC != 0 {
        unknown(g, p, 0);
    }
    (q, r & !(HINT | NEVER))
}
/// The same before an item, where there may be `PROC`.
pub fn item_attrs(g: &G, p: u32) -> (u32, u32) {
    if g.tok(p + 1) == k::BANG {
        misplaced(p);
    }
    attrs1(g, p, 1, 0)
}
/// The same before a statement.
pub fn stmt_attrs(g: &G, p: u32) -> (u32, u32) {
    let r = item_attrs(g, p);
    if r.1 & PROC != 0 && !g.item_at(r.0) {
        unknown(g, p, 0);
    }
    r
}
/// The same before a variant, where there may be `#[default]`.
pub fn variant_attrs(g: &G, p: u32) -> (u32, u32) {
    if g.tok(p + 1) == k::BANG {
        misplaced(p);
    }
    let r = attrs1(g, p, 1, attr::HELPER);
    if r.1 & PROC != 0 {
        unknown(g, p, attr::HELPER);
    }
    r
}
/// The same for those like `#![..]`, where a file or a block starts.
pub fn inner(g: &G, p: u32) -> (u32, u32) {
    let r = attrs1(g, p, 2, 0);
    if r.1 & PROC != 0 {
        unknown(g, p, 0);
    }
    r
}
/// Is there a `{` at `q` with `#![cfg(..)]` behind it that cuts out the fn or module? Not if a macro is given it, for
/// which `#![..]` may mean anything.
#[inline]
pub fn hollow(g: &G, q: u32) -> bool {
    g.tok(q) & 63 == k::LC
        && g.tok(q + 1) == k::HASH
        && g.tok(q + 2) == k::BANG
        && g.tok(q - 1) != k::BANG
        && hollow1(g, q + 1)
}
#[cold]
fn hollow1(g: &G, mut q: u32) -> bool {
    let mut r = false;
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2) & 63 == k::LB {
        cuts(g, q + 3, &mut r);
        q += (g.tok(q + 2) >> 6) + 3;
    }
    r
}
/// Sets `r` if the attribute at `a` is a `cfg` that does not hold, or a `cfg_attr` that gives one.
fn cuts(g: &G, a: u32, r: &mut bool) {
    if *r {
        return;
    }
    if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
        if g.tok(a + 1) & 63 == k::LP && plain(g, a + 2, first_in(g, a + 1)) {
            each_cfg_attr(g, a, |a, _| cuts(g, a, r));
        }
    } else if g.tok(a) == tok(k::IDENT, s::CFG)
        && g.tok(a + 1) & 63 == k::LP
        && plain(g, a + 1, a + 1 + (g.tok(a + 1) >> 6))
    {
        *r |= !g.cfg_ahead(&mut (a + 2));
    }
}
// Not in a macro's rule or in the arguments of `quote!`.
fn plain(g: &G, a: u32, e: u32) -> bool {
    (a..e).all(|q| {
        matches!(g.tok(q) & 63, k::IDENT | k::KW | k::LP | k::RP | k::EQ | k::COMMA | k::STR | k::NTO | k::NTC)
    })
}
// Where the first of what is in the parentheses at `a` ends.
fn first_in(g: &G, a: u32) -> u32 {
    let (mut q, e) = (a + 1, a + (g.tok(a) >> 6));
    while q < e && g.tok(q) != k::COMMA {
        q += if opens(g.tok(q)) { g.tok(q) >> 6 } else { 0 } + 1;
    }
    q
}
/// If the attributes at `q` cut out what is behind them: where that begins.
pub fn cut_from(g: &G, mut q: u32) -> Option<u32> {
    let mut r = false;
    while g.tok(q) == k::HASH && g.tok(q + 1) & 63 == k::LB {
        cuts(g, q + 2, &mut r);
        q += (g.tok(q + 1) >> 6) + 2;
    }
    r.then_some(q)
}
/// If the attributes at `q` in a body cut out what is behind them, a statement, an arm, a field or an element: where
/// that ends.
#[cold]
pub fn cut_out(g: &G, first: u32, end: u32) -> Option<u32> {
    let q = cut_from(g, first)?;
    // A statement that ends with its block.
    let t = g.tok(q);
    if (t & 63 == k::LC
        || t & 63 == k::KW && matches!(t >> 6, s::IF | s::MATCH | s::WHILE | s::FOR | s::LOOP | s::UNSAFE))
        && matches!(g.tok(first - 1) & 63, k::LC | k::RC | k::SEMI)
    {
        let e = g.stmt_end(q);
        if g.tok(e) == k::SEMI {
            return Some(e + 1);
        }
        if g.tok(e) & 63 == k::RC || g.tok(e - 1) & 63 == k::RC && g.tok(e) != k::COMMA {
            return Some(e);
        }
    }
    if matches!(g.tok(first - 1) & 63, k::LC | k::RC | k::SEMI) && g.item_at(q) {
        return guard(|| g.skip_stmt(q, end)).ok();
    }
    // Up to the first comma that is not one between arguments of a type, or the `>` of generic parameters. A `<` may
    // also compare, but what is behind a comma then starts like a field. Not beyond the block around it, and nothing
    // behind that end is read: a block may have thousands of these.
    let (mut a, mut d) = (q, 0);
    while a < end && !closes(g.tok(a)) {
        let n = g.tok(a + 1);
        match g.tok(a) & 63 {
            k::COMMA
                if d <= 0
                    || a + 1 == end
                    || closes(n)
                    || matches!(n & 63, k::HASH | k::DOT2)
                    || n == kw(s::PUB)
                    || n & 63 == k::IDENT && g.tok(a + 2) == k::COLON =>
            {
                return Some(a + 1)
            }
            k::FATARROW => return Some(g.skip_arm(q, end)),
            k::SEMI => break,
            k::LP | k::LB | k::LC | k::NTO => a += g.tok(a) >> 6,
            k::LT => d += 1,
            k::SHL => d += 2,
            k::GT if d <= 0 && matches!(g.tok(first - 1) & 63, k::LT | k::COMMA) => return Some(a),
            k::GT => d -= 1,
            k::SHR => d -= 2,
            _ => {}
        }
        a += 1;
    }
    if matches!(g.tok(first - 1) & 63, k::LP | k::LB | k::COMMA)
        || g.tok(q) & 63 == k::IDENT && g.tok(q + 1) == k::COLON
    {
        return Some(a);
    }
    // In the arguments of a macro there may be anything.
    guard(|| g.skip_stmt(q, end)).ok()
}
#[cold]
fn misplaced(p: u32) -> ! {
    fail(p, "an inner attribute is not permitted in this context")
}
/// Fails at the one of the attributes at `p` that nobody knows, if there is one (`place`: `HELPER` before a variant): a
/// macro and a helper may have the same name, and no macro is called here.
#[cold]
pub fn unknown(g: &G, mut p: u32, place: u32) {
    fn one(g: &G, a: u32, e: u32, place: u32) {
        if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
            return each_cfg_attr(g, a, |a, e| one(g, a, e, place));
        }
        let mut r = place;
        attr(g, a, e, &mut r);
        let n = g.name(g.tok(a) >> 6);
        if r & PROC != 0 && (g.tok(a + 1) == k::PATH || !g.mac.helpers.iter().any(|h| h == n)) {
            fail(a, format!("cannot find attribute `{n}` in this scope"));
        }
    }
    while g.tok(p) == k::HASH {
        let a = p + 1 + (g.tok(p + 1) == k::BANG) as u32;
        let e = a + (g.tok(a) >> 6);
        one(g, a + 1, e, place);
        p = e + 1;
    }
}
/// Is the attribute in `a..e` a `derive(A!)`? That is no derive but an attribute macro with its name.
pub fn no_plain_derive(g: &G, a: u32, e: u32) -> bool {
    g.tok(a) == tok(k::IDENT, s::DERIVE) && (a + 2..e - 1).any(|q| g.tok(q) == k::BANG)
}
/// Is the attribute at `a` named like one of a crate of macros? `test` and `bench` are macros themselves, which others
/// may hide.
#[cold]
#[inline(never)]
pub fn twin(g: &G, a: u32) -> bool {
    g.tok(a + 1) != k::PATH && g.tok(a) & 63 == k::IDENT && {
        let n = g.name(g.tok(a) >> 6);
        !matches!(n, "test" | "bench" | "test_case" | "derive") && g.mac.attrs.iter().any(|x| x == n)
    }
}
/// `n`: 2 with `!`, or 1.
fn attrs1(g: &G, mut p: u32, n: u32, mut r: u32) -> (u32, u32) {
    let first = p;
    while g.tok(p) == k::HASH && (g.tok(p + 1) == k::BANG) as u32 == n - 1 {
        p += n;
        if g.tok(p) & 63 != k::LB {
            fail(p, "expected `[`");
        }
        let end = p + (g.tok(p) >> 6);
        let old = r;
        attr(g, p + 1, end, &mut r);
        if n == 2 {
            unstable_inner(g, first, p + 1, (r & !old) & PROC != 0);
        }
        p = end + 1;
    }
    (p, r)
}
/// Inner attributes of tools, and those that are macros (`proc`: of another crate), need a feature. `first`: where the
/// attributes start.
#[cold]
#[inline(never)]
fn unstable_inner(g: &G, first: u32, a: u32, proc: bool) {
    let mut q = a;
    while g.tok(q + 1) == k::PATH {
        q += 2;
    }
    let name = |q: u32| {
        if g.tok(q) & 63 == k::IDENT {
            g.name(g.tok(q) >> 6)
        } else {
            ""
        }
    };
    let tool = q != a && matches!(name(a), "rustfmt" | "clippy" | "miri" | "rust_analyzer");
    if !tool && !proc && !matches!(name(q), "test" | "bench") || !g.own(a) || g.feature("custom_inner_attributes") {
        return;
    }
    let mut p = first;
    while p < a {
        if g.tok(p + 3) == tok(k::IDENT, s::CFG) && !g.cfg_ahead(&mut (p + 5)) {
            return;
        }
        p += 3 + (g.tok(p + 2) >> 6);
    }
    fail(
        a,
        if tool {
            "custom inner attributes are unstable"
        } else {
            "inner macro attributes are unstable"
        },
    );
}
/// The attribute at `p`, which ends before `end`.
pub fn attr(g: &G, p: u32, end: u32, r: &mut u32) {
    if g.tok(p) & 63 != k::IDENT {
        if *r & OFF == 0 {
            attr::other(g, p, end, r);
        }
        return;
    }
    attr_as(g, p, end, r, g.tok(p) >> 6)
}
/// The same for one that stands for `sym`.
pub fn attr_as(g: &G, p: u32, end: u32, r: &mut u32, sym: u32) {
    match sym {
        s::REPR | s::INLINE if *r & attr::HELPER != 0 && !crate::inside() => {
            crate::attrform::check(g, p, end, g.name(g.tok(p) >> 6), true)
        }
        s::REPR if g.tok(p - 2) == k::BANG && !crate::inside() => {
            attr::refuse(g, end, p, "`repr` attribute cannot be used here: it belongs before a struct, enum or union")
        }
        s::REPR => {
            if g.tok(end + 1) == kw(s::FN) && !crate::inside() && crate::attrform::required(g, p, end) {
                fail(p, "the `repr` attribute cannot be used on required trait methods");
            }
            attr::placed(g, p, end, attr::NO_MACRO);
            *r |= attr::REPR;
        }
        s::INLINE if p + 1 != end => {
            if g.tok(p + 1) & 63 != k::LP
                || p + 4 != end && (p + 5 != end || g.tok(p + 3) != k::COMMA)
                || !matches!(g.name(g.tok(p + 2) >> 6), "always" | "never")
            {
                attr::malformed(g, p, end);
            } else {
                attr::placed(g, p, end, attr::FNS);
                *r |= if g.name(g.tok(p + 2) >> 6) == "never" {
                    NEVER
                } else {
                    HINT
                };
            }
        }
        s::INLINE => {
            attr::placed(g, p, end, attr::FNS);
            *r |= HINT;
        }
        s::ALLOW | s::WARN | s::DENY | s::EXPECT => attr::lints(g, p, end),
        s::DOC => {
            if *r & OFF == 0
                && !crate::inside()
                && !(g.tok(p + 1) == k::EQ && g.tok(p + 2) & 63 == k::STR && p + 3 == end)
            {
                crate::attrform::doc(g, p, end);
            }
        }
        s::COLD if p + 1 == end => {
            if *r & attr::HELPER == 0 {
                *r |= NEVER;
            }
        }
        s::MUST_USE if p + 1 == end => {}
        s::LANG if g.tok(p + 1) == k::EQ && g.tok(p + 2) & 63 == k::STR => {
            g.needs(p, LANGI);
            if !crate::inside() && g.own(p) {
                crate::attrform::check(g, p, end, "lang", false);
                if crate::attrform::coreless(g) {
                    return;
                }
            }
            let l = str_bytes(g.lit(g.tok(p + 2) >> 6), 0); // `eq` there is `PartialEq`, see `attr::other`

            if crate::inside() && l == b"eq" {
                return;
            }
            if let Some(i) = LANGS.iter().position(|x| x.as_bytes() == l) {
                *r |= (i as u32 + 1) << 16;
            }
        }
        s::FR_PATH => {
            if *r & OFF == 0 {
                path_lit(g, p, end);
            }
        }
        s::MACRO_USE if g.tok(p + 1) != k::PATH => {
            if p + 1 != end {
                attr::macro_use(g, p, end);
            }
            *r |= USED;
        }
        s::MACRO_EXPORT => {
            if p + 1 != end
                && (g.tok(p + 1) & 63 != k::LP || !(p + 4 == end && g.name(g.tok(p + 2) >> 6) == "local_inner_macros"))
            {
                if g.tok(p + 1) & 63 != k::LP {
                    attr::malformed(g, p, end);
                }
                g.lint.note(
                    p,
                    crate::lint::l::invalid_macro_export_arguments,
                    "valid forms for the attribute are `macro_export` and `macro_export(local_inner_macros)`".into(),
                );
            }
            *r |= EXPORTED;
            if p + 1 != end && g.tok(p + 1) & 63 == k::LP && g.name(g.tok(p + 2) >> 6) == "local_inner_macros" {
                *r |= crate::mac::LOCAL_INNER;
            }
        }
        s::DERIVE_CONST
            if {
                g.needs(p + 1, DERIVEC);
                false
            } => {}
        s::DERIVE | s::DERIVE_CONST if g.tok(p + 1) & 63 != k::LP || p + 1 == end => attr::malformed(g, p, end),
        s::DERIVE if g.tok(p - 2) == k::BANG => fail(p, "`derive` attribute cannot be used at crate level"),
        s::DERIVE | s::DERIVE_CONST => {
            attr::placed(g, p, end, attr::ADTS);
            let mut q = p + 1;
            while q + 2 < end {
                q += 1;
                if *r & OFF != 0 {
                    continue;
                }
                if g.tok(q) == k::COMMA {
                    if q == p + 2 || g.tok(q - 1) == k::COMMA {
                        fail(q, "expected identifier, found `,`");
                    }
                    continue;
                }
                if g.tok(q) & 63 == k::IDENT && g.tok(q - 1) & 63 == k::IDENT {
                    fail(q, format!("expected one of `(`, `,`, `::`, or `=`, found `{}`", g.name(g.tok(q) >> 6)));
                }
                if *g.mac.procs && matches!(g.tok(q) & 63, k::IDENT | k::MACID) && g.tok(q + 1) == k::BANG {
                    *r |= PROC;
                    q += 1;
                    continue;
                }
                let mut lib = false;
                if g.tok(q) == k::PATH || g.tok(q + 1) == k::PATH {
                    pub const AT: [(&str, &str); 10] = [
                        ("marker", "ConstParamTy"),
                        ("clone", "Clone"),
                        ("marker", "Copy"),
                        ("cmp", "PartialEq"),
                        ("cmp", "Eq"),
                        ("cmp", "PartialOrd"),
                        ("cmp", "Ord"),
                        ("hash", "Hash"),
                        ("default", "Default"),
                        ("fmt", "Debug"),
                    ];
                    match attr::lib_path(g, q, end - 1) {
                        Some((e, m))
                            if AT
                                .iter()
                                .any(|x| x.1 == g.name(g.tok(e) >> 6) && (x.0 == m || m.starts_with("prelude::"))) =>
                        {
                            (q, lib) = (e, true)
                        }
                        _ if *g.mac.procs => {
                            *r |= PROC;
                            while g.tok(q + 1) & 63 != k::COMMA && q + 2 < end {
                                q += 1;
                            }
                            continue;
                        }
                        _ => {
                            while g.tok(q) == k::PATH || g.tok(q + 1) == k::PATH {
                                q += 1;
                            }
                            no_derive(g, q)
                        }
                    }
                }
                let t = g.tok(q);
                let bit = match (t & 63 == k::IDENT).then(|| derive_bit(g, t >> 6)).flatten() {
                    Some(i) => i,
                    None if t & 63 == k::IDENT && g.name(t >> 6) == "ConstParamTy" => continue,
                    None if *g.mac.procs && t & 63 == k::IDENT => {
                        *r |= PROC;
                        continue;
                    }
                    _ => renamed_derive(g, q).unwrap_or_else(|| no_derive(g, q)),
                };
                // It may be a foreign one with the same name.
                if !lib && *g.mac.shadow >> bit & 1 != 0 {
                    *r |= PROC;
                    continue;
                }
                if *r >> bit & 1 != 0 {
                    fail(q, format!("conflicting implementations of trait `{}`: it is derived twice", g.name(t >> 6)));
                }
                *r |= 1 << bit;
            }
        }
        // What is behind a `cfg` that does not hold is not looked at.
        s::CFG | s::CFG_ATTR if *r & OFF != 0 => {}
        s::CFG | s::CFG_ATTR => {
            if g.tok(p + 1) & 63 != k::LP {
                fail(p + 1, "expected `(`");
            }
            let (mut q, e) = (p + 2, p + 1 + (g.tok(p + 1) >> 6));
            let on = g.cfg(&mut q);
            if g.tok(p) >> 6 == s::CFG {
                if q != e {
                    fail(q, "malformed `cfg`: it takes one predicate, such as `any(a, b)` or `all(a, b)`");
                }
                if !on {
                    *r |= OFF;
                }
            } else if g.tok(q) != k::COMMA {
                fail(q, "expected `,`");
            }
            // `q` is at a comma.
            else if on {
                each_cfg_attr(g, p, |a, q| {
                    if q == a {
                        fail(q, "expected an attribute");
                    }
                    attr(g, a, q, r)
                });
            }
        }
        // What is cut out may have any.
        _ => {
            if *r & OFF == 0 {
                attr::other(g, p, end, r)
            }
        }
    }
}
/// `f(start, end)` for the attributes in the `cfg_attr` at `p`, if they hold.
pub fn each_cfg_attr(g: &G, p: u32, mut f: impl FnMut(u32, u32)) {
    let (mut q, e) = (p + 2, p + 1 + (g.tok(p + 1) >> 6));
    if !g.cfg_ahead(&mut q) {
        return;
    }
    while q + 1 < e {
        let a = q + 1;
        q = a;
        while q < e && g.tok(q) != k::COMMA {
            q += if opens(g.tok(q)) { g.tok(q) >> 6 } else { 0 } + 1;
        }
        f(a, q);
    }
}

/// The literal of `path = ".."` at `p`.
fn path_lit(g: &G, p: u32, end: u32) -> u32 {
    let mut q = p + 2;
    while g.tok(q) & 63 == k::NTO {
        q += 1;
    }
    if g.tok(p + 1) != k::EQ || g.tok(q) & 63 != k::STR || q >= end {
        fail(p, "malformed `path` attribute input");
    }
    g.tok(q) >> 6
}
/// The first `path` among the attributes at `p..end`, also in a `cfg_attr`: symbol, or `NONE`.
#[cold]
pub fn path_attr(g: &G, mut p: u32, end: u32) -> u32 {
    fn one(g: &G, p: u32, end: u32) -> u32 {
        match g.tok(p) >> 6 {
            s::FR_PATH => path_lit(g, p, end),
            s::CFG_ATTR => {
                let mut r = NONE;
                each_cfg_attr(g, p, |a, e| {
                    if r == NONE {
                        r = one(g, a, e)
                    }
                });
                r
            }
            _ => NONE,
        }
    }
    while p < end && g.tok(p) == k::HASH {
        p += (g.tok(p + 1) == k::BANG) as u32;
        let e = p + 1 + (g.tok(p + 1) >> 6);
        let r = one(g, p + 2, e);
        if r != NONE {
            return r;
        }
        p = e + 1;
    }
    NONE
}
