//! Reads the attributes in front of an item, and lists what they say of it (attributes.rs); what a `cfg` cuts out. The
//! ones that are rare are in attr.rs and attrform.rs.
use crate::{attr, attributes::*, glob::*, lex::*, load::X0, mac::*};

/// The file that `q` is in, as far as it is read: other files are not known yet.
fn around(g: &G, q: u32) -> (u32, u32) {
    let ends = |i: &u32| *i == 0 || g.tok(*i).kind() == k::EOF;
    ((0..q).rev().find(ends).unwrap(), (q..).find(ends).unwrap())
}
/// May a `use` in this file bring in the macro in the `derive` at `q`, that is not in the prelude? Of the code of a
/// macro that is not known.
#[cold]
fn maybe_imported(g: &G, q: u32) -> bool {
    let (from, to) = around(g, q);
    let named = |i: u32| {
        i != q
            && g.tok(i) == g.tok(q)
            && (matches!(g.tok(i - 1).kind(), k::PATH | k::LC | k::COMMA) || g.tok(i - 1) == kw(s::AS))
    };
    let glob = |i: u32| g.tok(i) == k::STAR && g.tok(i - 1) == k::PATH;
    q >= X0 || (from + 1..to).any(|i| named(i) || glob(i))
}
/// The bit of the trait of the library that a `use` in this file gives the name in the `derive` at `q`.
#[cold]
pub fn renamed_derive(g: &G, q: u32) -> Option<u32> {
    let (from, to) = around(g, q);
    let i = (from + 3..to).find(|&i| {
        g.tok(i) == g.tok(q)
            && g.tok(i - 1) == kw(s::AS)
            && g.tok(i - 2).kind() == k::IDENT
            && (g.tok(i - 3).kind() == k::LC
                || matches!(g.tok(i - 3), k::PATH | k::COMMA)
                || g.tok(i - 3) == kw(s::USE))
    })?;
    derive_bit(g, g.tok(i - 2).payload())
}
/// Says what is wrong with the entry of a `derive` at `q`.
#[cold]
fn no_derive(g: &G, q: u32) -> ! {
    let t = g.tok(q);
    if t.kind() == k::STR {
        crate::fail::syntax(q, "expected path to a trait, found literal");
    }
    if t.kind() == k::LP {
        fail(q, "traits in `#[derive(...)]` don't accept arguments");
    }
    if t == k::EQ {
        fail(q, "traits in `#[derive(...)]` don't accept values");
    }
    if t.kind() == k::KW {
        crate::fail::syntax(q, format!("expected identifier, found keyword `{}`", g.name(t.payload())));
    }
    if t.kind() != k::IDENT {
        crate::fail::syntax(q, "expected identifier");
    }
    let name = g.name(t.payload());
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
        crate::fail::unsupported(q, "unsupported derive");
    }
    if g.tok(q - 1) == k::PATH
        && matches!(g.name(g.tok(q - 2).payload()), "core" | "std")
        && g.tok(q - 3) != k::PATH
        && !DERIVES.iter().any(|x| x.0 == name)
        && !matches!(name, "Clone" | "Copy")
    {
        fail(q, format!("cannot find derive macro `{name}` in `{}`", g.name(g.tok(q - 2).payload())));
    }
    // Another name for one that we have, perhaps, or one of another crate.
    if DERIVES.iter().any(|x| x.0 == name)
        || matches!(name, "Clone" | "Copy" | "ConstParamTy")
        || name == "UnsizedConstParamTy"
        || written(kw(s::AS))
        || g.crates.iter().any(|c| !g.in_lib(c.root)) && (written(k::PATH) || written(k::LC) || written(k::COMMA))
    {
        crate::fail::unsupported(q, "unsupported derive");
    }
    fail(q, format!("cannot find derive macro `{name}` in this scope"))
}
/// Of a trait of the library that can be derived: its bit.
pub fn derive_bit(g: &G, sym: u32) -> Option<u32> {
    match sym {
        s::CLONE => Some(CLONE.bits()),
        s::COPY => Some(COPY.bits()),
        _ => DERIVES.iter().position(|x| x.0 == g.name(sym)).map(|i| 8 + i as u32),
    }
}
pub const NODERIVE: &str = "`derive` may only be applied to `struct`s, `enum`s and `union`s";
/// Skips the attributes at `p`; returns the position after them, and what they say.
pub fn attrs(g: &G, p: u32) -> (u32, Attributes) {
    let r = item_attrs(g, p);
    if r.1.foreign() {
        unknown(g, p, false);
    }
    r
}
/// The same before an item, which another crate's macros may explain.
pub fn item_attrs(g: &G, p: u32) -> (u32, Attributes) {
    if g.tok(p + 1) == k::BANG {
        misplaced(p);
    }
    attrs1(g, p, 1, Attributes::default())
}
/// The same before a variant, where there may be `#[default]`.
pub fn variant_attrs(g: &G, p: u32) -> (u32, Attributes) {
    if g.tok(p + 1) == k::BANG {
        misplaced(p);
    }
    let r = attrs1(g, p, 1, Attributes::of_variant());
    if r.1.foreign() {
        unknown(g, p, true);
    }
    r
}
/// The same for those like `#![..]`, where a file or a block starts.
pub fn inner(g: &G, p: u32) -> (u32, Attributes) {
    let r = attrs1(g, p, 2, Attributes::default());
    if r.1.foreign() {
        unknown(g, p, false);
    }
    r
}
/// Is there a `{` at `q` with `#![cfg(..)]` behind it that cuts out the fn or module? Not if a macro is given it, for
/// which `#![..]` may mean anything.
#[inline]
pub fn hollow(g: &G, q: u32) -> bool {
    g.tok(q).kind() == k::LC
        && g.tok(q + 1) == k::HASH
        && g.tok(q + 2) == k::BANG
        && g.tok(q - 1) != k::BANG
        && hollow1(g, q + 1)
}
#[cold]
fn hollow1(g: &G, mut q: u32) -> bool {
    let mut r = false;
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2).kind() == k::LB {
        cuts(g, q + 3, &mut r);
        q += g.tok(q + 2).payload() + 3;
    }
    r
}
/// Sets `r` if the attribute at `a` is a `cfg` that does not hold, or a `cfg_attr` that gives one.
fn cuts(g: &G, a: u32, r: &mut bool) {
    if *r {
        return;
    }
    if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
        if g.tok(a + 1).kind() == k::LP && plain(g, a + 2, first_in(g, a + 1)) {
            each_cfg_attr(g, a, |a, _| cuts(g, a, r));
        }
    } else if g.tok(a) == tok(k::IDENT, s::CFG)
        && g.tok(a + 1).kind() == k::LP
        && plain(g, a + 1, a + 1 + g.tok(a + 1).payload())
    {
        *r |= !g.cfg_ahead(&mut (a + 2));
    }
}
// Not in a macro's rule or in the arguments of `quote!`.
fn plain(g: &G, a: u32, e: u32) -> bool {
    (a..e).all(|q| {
        matches!(g.tok(q).kind(), k::IDENT | k::KW | k::LP | k::RP | k::EQ | k::COMMA | k::STR | k::NTO | k::NTC)
    })
}
// Where the first of what is in the parentheses at `a` ends.
fn first_in(g: &G, a: u32) -> u32 {
    let (mut q, e) = (a + 1, a + g.tok(a).payload());
    while q < e && g.tok(q) != k::COMMA {
        q += if opens(g.tok(q)) { g.tok(q).payload() } else { 0 } + 1;
    }
    q
}
/// If the attributes at `q` cut out what is behind them: where that begins.
pub fn cut_from(g: &G, mut q: u32) -> Option<u32> {
    let mut r = false;
    while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        cuts(g, q + 2, &mut r);
        q += g.tok(q + 1).payload() + 2;
    }
    r.then_some(q)
}
/// If the attributes at `q` in a body cut out what is behind them, a statement, an arm, a field or an element: where
/// that ends.
#[cold]
pub fn cut_out(g: &G, first: u32, end: u32) -> Option<u32> {
    let q = cut_from(g, first)?;
    let t = g.tok(q);
    if t == k::FATARROW {
        // `#[cfg(..)] => { .. }` is something that a macro is given.
        return None;
    }
    // A statement that ends with its block.
    if (t.kind() == k::LC
        || t.kind() == k::KW && matches!(t.payload(), s::IF | s::MATCH | s::WHILE | s::FOR | s::LOOP | s::UNSAFE))
        && matches!(g.tok(first - 1).kind(), k::LC | k::RC | k::SEMI)
    {
        let e = g.stmt_end(q);
        if g.tok(e) == k::SEMI {
            return Some(e + 1);
        }
        if g.tok(e).kind() == k::RC || g.tok(e - 1).kind() == k::RC && g.tok(e) != k::COMMA {
            return Some(e);
        }
    }
    if matches!(g.tok(first - 1).kind(), k::LC | k::RC | k::SEMI) && g.item_at(q) {
        return guard(|| g.skip_stmt(q, end)).ok();
    }
    // Up to the first comma that is not one between arguments of a type, or the `>` of generic parameters. A `<` may
    // also compare, but what is behind a comma then starts like a field. Not beyond the block around it, and nothing
    // behind that end is read: a block may have thousands of these.
    let (mut a, mut d) = (q, 0);
    while a < end && !closes(g.tok(a)) {
        let n = g.tok(a + 1);
        match g.tok(a).kind() {
            k::COMMA
                if d <= 0
                    || a + 1 == end
                    || closes(n)
                    || matches!(n.kind(), k::HASH | k::DOT2)
                    || n == kw(s::PUB)
                    || n.kind() == k::IDENT && g.tok(a + 2) == k::COLON =>
            {
                return Some(a + 1)
            }
            k::FATARROW => return Some(g.skip_arm(q, end)),
            k::SEMI => break,
            k::LP | k::LB | k::LC | k::NTO => a += g.tok(a).payload(),
            // The parameters of a closure.
            k::OR
                if a == q
                    || matches!(g.tok(a - 1).kind(), k::COLON | k::COMMA | k::EQ)
                    || g.tok(a - 1) == kw(s::MOVE) =>
            {
                a += 1;
                while a < end && g.tok(a) != k::OR {
                    a = g.behind_tree(a);
                }
            }
            k::LT => d += 1,
            k::SHL => d += 2,
            k::GT if d <= 0 && matches!(g.tok(first - 1).kind(), k::LT | k::COMMA) => return Some(a),
            k::GT => d -= 1,
            k::SHR => d -= 2,
            _ => {}
        }
        a += 1;
    }
    if matches!(g.tok(first - 1).kind(), k::LP | k::LB | k::COMMA)
        || g.tok(q).kind() == k::IDENT && g.tok(q + 1) == k::COLON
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
/// Fails at the one of the attributes at `p` that nobody knows, if there is one (`of_variant`: before a variant): a
/// macro and a helper may have the same name, and no macro is called here.
#[cold]
pub fn unknown(g: &G, mut p: u32, of_variant: bool) {
    fn one(g: &G, a: u32, e: u32, of_variant: bool) {
        if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
            return each_cfg_attr(g, a, |a, e| one(g, a, e, of_variant));
        }
        let mut r = if of_variant {
            Attributes::of_variant()
        } else {
            Attributes::default()
        };
        attr(g, a, e, &mut r);
        let n = g.name(g.tok(a).payload());
        if r.foreign() && (g.tok(a + 1) == k::PATH || !g.mac.helpers.iter().any(|h| h == n)) {
            fail(a, format!("cannot find attribute `{n}` in this scope"));
        }
    }
    while g.tok(p) == k::HASH {
        let a = p + 1 + (g.tok(p + 1) == k::BANG) as u32;
        let e = a + g.tok(a).payload();
        one(g, a + 1, e, of_variant);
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
    g.tok(a + 1) != k::PATH && g.tok(a).kind() == k::IDENT && {
        let n = g.name(g.tok(a).payload());
        !matches!(n, "test" | "bench" | "test_case" | "derive") && g.mac.attrs.iter().any(|x| x == n)
    }
}
/// `n`: 2 with `!`, or 1.
fn attrs1(g: &G, mut p: u32, n: u32, mut r: Attributes) -> (u32, Attributes) {
    let first = p;
    while g.tok(p) == k::HASH && (g.tok(p + 1) == k::BANG) as u32 == n - 1 {
        p += n;
        if g.tok(p).kind() != k::LB {
            crate::fail::syntax(p, "expected `[`");
        }
        let end = p + g.tok(p).payload();
        let was_foreign = r.foreign();
        attr(g, p + 1, end, &mut r);
        if n == 2 {
            unstable_inner(g, first, p + 1, !was_foreign && r.foreign());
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
        if g.tok(q).kind() == k::IDENT {
            g.name(g.tok(q).payload())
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
        p += 3 + g.tok(p + 2).payload();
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
pub fn attr(g: &G, p: u32, end: u32, r: &mut Attributes) {
    // What is wrong with one is told with all else.
    crate::fail::gather(g, || {
        if g.tok(p).kind() == k::IDENT {
            attr_as(g, p, end, r, g.tok(p).payload())
        } else if !r.cut_out() {
            attr::other(g, p, end, r)
        }
    });
}
/// The same for one that stands for `sym`.
pub fn attr_as(g: &G, p: u32, end: u32, r: &mut Attributes, sym: u32) {
    if sym == s::DERIVE_CONST {
        g.needs(p + 1, Feature::DeriveConst);
    }
    match sym {
        s::REPR | s::INLINE if r.of_variant && !crate::inside() => {
            crate::attrform::check(g, p, end, g.name(g.tok(p).payload()), true)
        }
        s::REPR if g.tok(p - 2) == k::BANG && !crate::inside() => {
            attr::refuse(g, end, p, "`repr` attribute cannot be used here: it belongs before a struct, enum or union")
        }
        s::REPR => {
            if g.tok(end + 1) == kw(s::FN) && !crate::inside() && crate::attrform::required(g, p, end) {
                fail(p, "the `repr` attribute cannot be used on required trait methods");
            }
            attr::placed(g, p, end, attr::NO_MACRO);
            r.add(Attribute::Repr(AttrText { at: p, end }));
        }
        s::INLINE => {
            let inline = if p + 1 == end {
                Some(Inline::Hint)
            } else {
                inline_word(g, p, end)
            };
            let Some(inline) = inline else {
                return attr::malformed(g, p, end);
            };
            attr::placed(g, p, end, attr::FNS);
            r.add(Attribute::Inline(inline));
        }
        s::ALLOW | s::WARN | s::DENY | s::EXPECT => attr::lints(g, p, end),
        s::DOC => {
            if !r.cut_out()
                && !crate::inside()
                && !(g.tok(p + 1) == k::EQ && g.tok(p + 2).kind() == k::STR && p + 3 == end)
            {
                crate::attrform::doc(g, p, end);
            }
        }
        s::COLD if p + 1 == end => {
            if !r.of_variant {
                r.add(Attribute::Inline(Inline::Never));
            }
        }
        s::MUST_USE if p + 1 == end => {}
        s::LANG if g.tok(p + 1) == k::EQ && g.tok(p + 2).kind() == k::STR => lang(g, p, end, r),
        s::FR_PATH => {
            if !r.cut_out() {
                r.add(Attribute::Path(path_lit(g, p, end)));
            }
        }
        s::MACRO_USE if g.tok(p + 1) != k::PATH => {
            if p + 1 != end {
                attr::macro_use(g, p, end);
            }
            r.add(Attribute::MacroUse(AttrText { at: p, end }));
        }
        s::MACRO_EXPORT => macro_export(g, p, end, r),
        s::DERIVE | s::DERIVE_CONST if g.tok(p + 1).kind() != k::LP || p + 1 == end => attr::malformed(g, p, end),
        s::DERIVE if g.tok(p - 2) == k::BANG => fail(p, "`derive` attribute cannot be used at crate level"),
        s::DERIVE | s::DERIVE_CONST => derive(g, p, end, r),
        // What is behind a `cfg` that does not hold is not looked at.
        s::CFG | s::CFG_ATTR if r.cut_out() => {}
        s::CFG | s::CFG_ATTR => conditional(g, p, r),
        // What is cut out may have any.
        _ => {
            if !r.cut_out() {
                attr::other(g, p, end, r)
            }
        }
    }
}
/// What `inline(always)` or `inline(never)` at `p` means.
fn inline_word(g: &G, p: u32, end: u32) -> Option<Inline> {
    let one = p + 4 == end || p + 5 == end && g.tok(p + 3) == k::COMMA;
    if g.tok(p + 1).kind() != k::LP || !one {
        return None;
    }
    match g.name(g.tok(p + 2).payload()) {
        "always" => Some(Inline::Always),
        "never" => Some(Inline::Never),
        _ => None,
    }
}
/// `lang = ".."` at `p`.
fn lang(g: &G, p: u32, end: u32, r: &mut Attributes) {
    g.needs(p, Feature::LangItems);
    if !crate::inside() && g.own(p) {
        crate::attrform::check(g, p, end, "lang", false);
        if crate::attrform::coreless(g) {
            return;
        }
    }
    let l = str_bytes(g.lit(g.tok(p + 2).payload()), 0);
    // `eq` there is `PartialEq`, see `attr::other`.
    if crate::inside() && l == b"eq" {
        return;
    }
    if let Some(lang) = La::named(&l) {
        r.add(Attribute::Lang(lang));
    }
}
/// `macro_export` or `macro_export(local_inner_macros)` at `p`. With other arguments it is only warned about.
fn macro_export(g: &G, p: u32, end: u32, r: &mut Attributes) {
    if p + 1 == end {
        return r.add(Attribute::MacroExport { local_inner: false });
    }
    let group = g.tok(p + 1).kind() == k::LP;
    if !group {
        attr::malformed(g, p, end);
    }
    let inner = group && g.name(g.tok(p + 2).payload()) == "local_inner_macros";
    r.add(Attribute::MacroExport { local_inner: inner });
    if !inner || p + 4 != end {
        g.lint.note(
            g,
            p,
            crate::lint::l::invalid_macro_export_arguments,
            "valid forms for the attribute are `macro_export` and `macro_export(local_inner_macros)`".into(),
        );
    }
}
/// `cfg(..)` or `cfg_attr(.., ..)` at `p`.
fn conditional(g: &G, p: u32, r: &mut Attributes) {
    if g.tok(p + 1).kind() != k::LP {
        crate::fail::syntax(p + 1, "expected `(`");
    }
    let (mut q, e) = (p + 2, p + 1 + g.tok(p + 1).payload());
    let on = g.cfg(&mut q);
    if g.tok(p).payload() == s::CFG {
        if q != e {
            fail(q, "malformed `cfg`: it takes one predicate, such as `any(a, b)` or `all(a, b)`");
        }
        if !on {
            r.add(Attribute::CutOut);
        }
        return;
    }
    if g.tok(q) != k::COMMA {
        crate::fail::syntax(q, "expected `,`");
    }
    if on {
        each_cfg_attr(g, p, |a, q| {
            if q == a {
                crate::fail::syntax(q, "expected an attribute");
            }
            attr(g, a, q, r)
        });
    }
}
/// The traits of the library that can be derived by a path: the module and the name.
const BY_PATH: [(&str, &str); 10] = [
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
/// `derive(..)` at `p`: notes the traits of the library, and whether there are others.
fn derive(g: &G, p: u32, end: u32, r: &mut Attributes) {
    attr::placed(g, p, end, attr::ADTS);
    let (before, mut here) = (r.derives(), Derives::default());
    let mut q = p + 1;
    while q + 2 < end {
        q += 1;
        if r.cut_out() {
            continue;
        }
        if g.tok(q) == k::COMMA {
            if q == p + 2 || g.tok(q - 1) == k::COMMA {
                crate::fail::syntax(q, "expected identifier, found `,`");
            }
            continue;
        }
        if g.tok(q).kind() == k::IDENT && g.tok(q - 1).kind() == k::IDENT {
            crate::fail::syntax(q, format!("expected one of `(`, `,`, `::`, or `=`, found `{}`", g.name(g.tok(q).payload())));
        }
        if g.mac.procs.peek() && matches!(g.tok(q).kind(), k::IDENT | k::MACID) && g.tok(q + 1) == k::BANG {
            r.add(Attribute::Foreign);
            q += 1;
            continue;
        }
        let mut lib = false;
        if g.tok(q) == k::PATH || g.tok(q + 1) == k::PATH {
            match attr::lib_path(g, q, end - 1) {
                Some((e, m))
                    if BY_PATH
                        .iter()
                        .any(|x| x.1 == g.name(g.tok(e).payload()) && (x.0 == m || m.starts_with("prelude::"))) =>
                {
                    (q, lib) = (e, true)
                }
                _ if g.mac.procs.peek() => {
                    r.add(Attribute::Foreign);
                    while g.tok(q + 1).kind() != k::COMMA && q + 2 < end {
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
        let bit = match (t.kind() == k::IDENT).then(|| derive_bit(g, t.payload())).flatten() {
            Some(i) => i,
            None if t.kind() == k::IDENT && g.name(t.payload()) == "ConstParamTy" => {
                if !lib && !maybe_imported(g, q) {
                    fail(q, "cannot find derive macro `ConstParamTy` in this scope");
                }
                continue;
            }
            None if g.mac.procs.peek() && t.kind() == k::IDENT => {
                r.add(Attribute::Foreign);
                continue;
            }
            _ => renamed_derive(g, q).unwrap_or_else(|| no_derive(g, q)),
        };
        // It may be a foreign one with the same name.
        if !lib && g.mac.shadow.peek() >> bit & 1 != 0 {
            r.add(Attribute::Foreign);
            continue;
        }
        if before.has(bit) || here.has(bit) {
            let text = format!("conflicting implementations of trait `{}`", g.name(t.payload()));
            let error = CompileError::new(q, text).marking(crate::marks::Extent::Token);
            // In this list or in one before it.
            let before = (q.saturating_sub(64)..q).rev().find(|p| g.tok(*p) == t);
            match before {
                Some(p) => error
                    .beside(p, crate::marks::Extent::Token, "first implementation here")
                    .raise(),
                None => error.raise(),
            }
        }
        here.add(bit);
    }
    if !here.is_empty() {
        r.add(Attribute::Derive(here));
    }
}
/// `f(start, end)` for the attributes in the `cfg_attr` at `p`, if they hold.
pub fn each_cfg_attr(g: &G, p: u32, mut f: impl FnMut(u32, u32)) {
    let (mut q, e) = (p + 2, p + 1 + g.tok(p + 1).payload());
    if !g.cfg_ahead(&mut q) {
        return;
    }
    while q + 1 < e {
        let a = q + 1;
        q = a;
        while q < e && g.tok(q) != k::COMMA {
            q += if opens(g.tok(q)) { g.tok(q).payload() } else { 0 } + 1;
        }
        f(a, q);
    }
}

/// The literal of `path = ".."` at `p`.
fn path_lit(g: &G, p: u32, end: u32) -> u32 {
    let mut q = p + 2;
    while g.tok(q).kind() == k::NTO {
        q += 1;
    }
    if g.tok(p + 1) != k::EQ || g.tok(q).kind() != k::STR || q >= end {
        crate::fail::malformed_attribute(p, "path");
    }
    g.tok(q).payload()
}
