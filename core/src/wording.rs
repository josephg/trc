//! What rustc writes: names of types and parameters, and texts that depend on what is wrong. Only for errors.
use crate::glob::*;
use crate::lex::{k, kw, s};

/// `tyname` writes a type parameter as its number between these, as it does not know the names. Those come from the
/// item around the place of the error, in `with_names`.
pub const PARAM: char = '\u{E000}';
pub const PARAM_END: char = '\u{E001}';

/// `text` with the names of the parameters of the item around token `at`.
#[cold]
pub fn with_names(g: &G, text: &str, at: u32) -> String {
    if !text.contains(PARAM) {
        return text.into();
    }
    let names = params_around(g, at);
    replace_params(text, |i| names.get(i).cloned().unwrap_or_else(|| format!("T{i}")))
}

/// Is there a `_` for a type that is not known in the name of a type?
#[cold]
pub fn names_unknown(text: &str) -> bool {
    let is_word = |c: char| c == '_' || c.is_alphanumeric();
    text.split(|c| !is_word(c)).any(|word| word == "_")
}

/// `text` with `_` for each parameter: of impls, which rustc compares with their parameters open.
#[cold]
pub fn with_open_params(text: &str) -> String {
    replace_params(text, |_| "_".into())
}

pub fn replace_params(text: &str, name: impl Fn(usize) -> String) -> String {
    let mut parts = text.split(PARAM);
    let mut out = parts.next().unwrap().to_string();
    for part in parts {
        let (number, rest) = part.split_once(PARAM_END).unwrap();
        out += &name(number.parse().unwrap());
        out += rest;
    }
    out
}

/// An item with parameters: from which token to which, whether `Self` is the first of them, and the lists of the
/// others.
struct Scope {
    from: u32,
    to: u32,
    is_trait: bool,
    lists: [u32; 2],
}

/// The names of the type parameters where token `at` is, in the order of their numbers.
fn params_around(g: &G, at: u32) -> Vec<String> {
    let mut inner: Option<Scope> = None;
    let mut look = |scope: Scope| {
        if (scope.from..=scope.to).contains(&at) && inner.as_ref().is_none_or(|x| x.from <= scope.from) {
            inner = Some(scope);
        }
    };
    // Up to the end of the braces, or the `;` before any.
    let end = |mut q: u32| loop {
        match g.tok(q) & 63 {
            k::LC => break q + (g.tok(q) >> 6),
            k::SEMI | k::EOF | k::RC => break q,
            k::LP | k::LB => q += (g.tok(q) >> 6) + 1,
            _ => q += 1,
        }
    };
    for i in g.base.fns as usize..g.fns.len() {
        let f = &g.fns[i];
        if f.sig == 0 {
            continue;
        }
        let of = f.of_trait();
        let outer = of.map_or(f.igt, |t| g.traits[t as usize].gt);
        look(Scope { from: f.sig - 1, to: end(f.sig), is_trait: of.is_some(), lists: [outer, f.gt] });
    }
    for i in g.base.adts as usize..g.adts.len() {
        let a = &g.adts[i];
        if a.tok != 0 {
            look(Scope { from: a.tok - 1, to: end(a.tok), is_trait: false, lists: [a.gt, 0] });
        }
    }
    for i in g.base.aliases as usize..g.aliases.len() {
        let a = &g.aliases[i];
        look(Scope { from: a.tok - 1, to: end(a.tok), is_trait: false, lists: [a.gt, 0] });
    }
    for i in g.base.traits as usize..g.traits.len() {
        let t = &g.traits[i];
        if t.tok != 0 {
            let from = if t.gt == 0 { t.tok } else { t.gt & !GC };
            look(Scope { from: from - 1, to: end(t.tok), is_trait: true, lists: [t.gt, 0] });
        }
    }
    for im in (0..g.impls.len()).map(|i| &g.impls[i]) {
        let from = if im.gt == 0 { im.ty_tok } else { im.gt & !GC };
        look(Scope {
            from: from - 1,
            to: end(im.ty_tok.max(im.for_tok)),
            is_trait: false,
            lists: [im.gt, 0],
        });
    }
    let Some(scope) = inner else { return vec![] };
    let mut names = vec![];
    if scope.is_trait {
        names.push("Self".to_string());
    }
    for list in scope.lists.into_iter().filter(|q| *q != 0) {
        let _ = guard(|| g.generics(list, |name, _| names.push(g.name(name).into())));
    }
    names
}

impl G {
    /// The arguments `args` of trait `tr` behind `Self` that rustc writes: not the last ones if they are the default,
    /// which is `Self` for all traits of the library that have one, but for the allocator.
    #[cold]
    pub fn written_args<'a>(&self, tr: u32, me: Ty, args: &'a [Ty]) -> &'a [Ty] {
        let of = &self.traits[tr as usize];
        let gt = of.gt & !GC;
        if args.is_empty() || gt == 0 || !(gt..self.skip_angles(gt)).any(|q| self.tok(q) == k::EQ) {
            return args;
        }
        if matches!(args, [one] if *one == me) {
            return &[];
        }
        if of.tok == 0 || (me | args.iter().fold(0, |all, ty| all | ty)) & LOCAL != 0 {
            return args;
        }
        let is_default = |count: usize| {
            crate::fx::with_kept(self, false, |fx| {
                let mut all = args[..count].to_vec();
                guard(|| fx.defaults(of.gt, of.module, Some(me), &mut all)).is_ok() && all == args
            })
        };
        let count = (0..args.len()).find(|count| is_default(*count));
        &args[..count.unwrap_or(args.len())]
    }
}

/// What rustc says, with `#[rustc_on_unimplemented]` of its library, where the trait does not hold. `{0}` is the type,
/// `{1}` the first argument of the trait, or `Self`, if that is what it is by default.
const UNMET: &[(&str, &str)] = &[
    ("PartialEq", "can't compare `{0}` with `{1}`"),
    ("PartialOrd", "can't compare `{0}` with `{1}`"),
    ("Debug", "`{0}` doesn't implement `Debug`"),
    ("Display", "`{0}` doesn't implement `std::fmt::Display`"),
    ("Future", "`{0}` is not a future"),
    ("IntoFuture", "`{0}` is not a future"),
    ("Step", "`std::ops::Range<{0}>` is not an iterator"),
    ("Sum", "a value of type `{0}` cannot be made by summing an iterator over elements of type `{1}`"),
    ("Product", "a value of type `{0}` cannot be made by multiplying all elements of type `{1}` from an iterator"),
    ("FromIterator", "a value of type `{0}` cannot be built from an iterator over elements of type `{1}`"),
    ("Iterator", "`{0}` is not an iterator"),
    ("IntoIterator", "`{0}` is not an iterator"),
    ("Send", "`{0}` cannot be sent between threads safely"),
    ("Sync", "`{0}` cannot be shared between threads safely"),
    ("Sized", "the size for values of type `{0}` cannot be known at compilation time"),
    ("MetaSized", "the size for values of type `{0}` cannot be known"),
    ("PointeeSized", "values of type `{0}` may or may not have a size"),
    ("StructuralPartialEq", "the type `{0}` does not `#[derive(PartialEq)]`"),
    ("Unpin", "`{0}` cannot be unpinned"),
    ("Destruct", "can't drop `{0}`"),
    ("Tuple", "`{0}` is not a tuple"),
    ("ConstParamTy_", "`{0}` can't be used as a const parameter type"),
    ("Add", "cannot add `{1}` to `{0}`"),
    ("Sub", "cannot subtract `{1}` from `{0}`"),
    ("Mul", "cannot multiply `{0}` by `{1}`"),
    ("Div", "cannot divide `{0}` by `{1}`"),
    ("Rem", "cannot calculate the remainder of `{0}` divided by `{1}`"),
    ("AddAssign", "cannot add-assign `{1}` to `{0}`"),
    ("SubAssign", "cannot subtract-assign `{1}` from `{0}`"),
    ("MulAssign", "cannot multiply-assign `{0}` by `{1}`"),
    ("DivAssign", "cannot divide-assign `{0}` by `{1}`"),
    ("RemAssign", "cannot calculate and assign the remainder of `{0}` divided by `{1}`"),
    ("BitAnd", "no implementation for `{0} & {1}`"),
    ("BitOr", "no implementation for `{0} | {1}`"),
    ("BitXor", "no implementation for `{0} ^ {1}`"),
    ("Shl", "no implementation for `{0} << {1}`"),
    ("Shr", "no implementation for `{0} >> {1}`"),
    ("BitAndAssign", "no implementation for `{0} &= {1}`"),
    ("BitOrAssign", "no implementation for `{0} |= {1}`"),
    ("BitXorAssign", "no implementation for `{0} ^= {1}`"),
    ("ShlAssign", "no implementation for `{0} <<= {1}`"),
    ("ShrAssign", "no implementation for `{0} >>= {1}`"),
    ("Index", "the type `{0}` cannot be indexed by `{1}`"),
    ("IndexMut", "the type `{0}` cannot be mutably indexed by `{1}`"),
    ("SliceIndex", "the type `{1}` cannot be indexed by `{0}`"),
    ("UnwindSafe", "the type `{0}` may not be safely transferred across an unwind boundary"),
    (
        "RefUnwindSafe",
        "the type `{0}` may contain interior mutability and a reference may not be safely transferable across a \
         catch_unwind boundary",
    ),
    ("TransmuteFrom", "`{1}` cannot be safely transmuted into `{0}`"),
];

/// The text of a binary operator that a trait stands for.
pub fn operator(g: &G, t: u32) -> Option<String> {
    (k::MULEQ..=k::GE).contains(&t).then(|| g.tok_text(t))
}

/// The error where type `me` has no impl at all of the trait of an operator.
#[cold]
pub fn no_operator(g: &G, tok: u32, tr: u32, sign: &str, me: &str, others: &[String]) -> CompileError {
    let assigns = sign.ends_with('=') && !["==", "!=", "<=", ">="].contains(&sign);
    if assigns {
        let msg = format!("binary assignment operation `{sign}` cannot be applied to type `{me}`");
        return CompileError::new(tok, msg).with_code(368);
    }
    let msg = if sign.contains(['=', '>', '<']) && !matches!(sign, "<<" | ">>") {
        format!("binary operation `{sign}` cannot be applied to type `{me}`")
    } else {
        g.unmet_text(tr, me, others)
    };
    CompileError::new(tok, msg).with_code(369)
}

impl G {
    /// The error where type `me` does not implement trait `tr`, see `unmet_text`.
    #[cold]
    pub fn unmet_error(&self, tok: u32, tr: u32, me: &str, args: &[String]) -> CompileError {
        let unmet = Unmet { tr, me: NONE, name: me.into(), args: args.to_vec(), asked: tr };
        CompileError::new(tok, self.unmet_text(tr, me, args))
            .with_code(277)
            .unmet(unmet)
    }
    /// The first line where type `me` does not implement trait `tr` with the other arguments `args`, all as text.
    #[cold]
    pub fn unmet_text(&self, tr: u32, me: &str, args: &[String]) -> String {
        let t = &self.traits[tr as usize];
        let name = self.name(t.name);
        let own = UNMET.iter().find(|x| x.0 == name).filter(|_| self.in_lib(t.module));
        if let Some((_, text)) = own {
            return text.replace("{0}", me).replace("{1}", args.first().map_or(me, |x| x));
        }
        if let Some(text) = self.own_message(t) {
            return filled(self, t, &text, me, args);
        }
        if matches!(tr, FN | FNMUT | FNONCE) {
            let given = args.first().map_or("()", |x| x);
            let given = if given.starts_with('(') {
                given.into()
            } else {
                format!("({given})")
            };
            return format!("expected `{name}{given}` signature, found `{me}`");
        }
        let args = if args.is_empty() {
            String::new()
        } else {
            format!("<{}>", args.join(", "))
        };
        format!("the trait bound `{me}: {name}{args}` is not satisfied")
    }
}

impl G {
    /// What `#[diagnostic::on_unimplemented(message = "..")]` of trait `t` says.
    fn own_message(&self, t: &Trait) -> Option<String> {
        if t.tok == 0 || self.in_lib(t.module) {
            return None;
        }
        let head = (1..t.tok).rev().find(|q| self.tok(*q) == kw(s::TRAIT))?;
        let mut start = head;
        while matches!(self.tok(start - 1) & 63, k::KW | k::IDENT | k::RP) {
            start = if self.tok(start - 1) & 63 == k::RP {
                crate::lint::open(self, start - 1)
            } else {
                start - 1
            };
        }
        while self.tok(start - 1) & 63 == k::RB {
            let from = crate::lint::open(self, start - 1);
            let names = |q: u32, name: &str| self.tok(q) & 63 == k::IDENT && self.name(self.tok(q) >> 6) == name;
            let is = (from..start).any(|q| names(q, "on_unimplemented") || names(q, "rustc_on_unimplemented"));
            // Not one within `on(..)`, which is for some types.
            let mut q = from + 1;
            let mut depth = 0;
            while is && q + 2 < start {
                match self.tok(q) & 63 {
                    k::LP if depth == 1 => q += self.tok(q) >> 6,
                    k::LP => depth += 1,
                    _ => {}
                }
                if names(q, "message") && self.tok(q + 1) == k::EQ && self.tok(q + 2) & 63 == k::STR {
                    let text = crate::lex::str_bytes(self.lit(self.tok(q + 2) >> 6), 0);
                    return Some(String::from_utf8_lossy(&text).into());
                }
                q += 1;
            }
            start = from - 1;
        }
        None
    }
}

/// `text` of trait `t` with the types for `{Self}` and the parameters.
fn filled(g: &G, t: &Trait, text: &str, me: &str, args: &[String]) -> String {
    let mut out = text.replace("{Self}", me).replace("{This}", g.name(t.name));
    if t.gt != 0 {
        for (i, name) in param_names(g, t.gt).iter().filter(|name| !name.starts_with('\'')).enumerate() {
            out = out.replace(&format!("{{{name}}}"), args.get(i).map_or(me, |x| x));
        }
    }
    out.replace("{{", "{").replace("}}", "}")
}

/// What a type is, as in "no method named `f` found for struct `S`".
#[cold]
pub fn kind_of(g: &G, ty: Ty) -> &'static str {
    if ty & LOCAL != 0 {
        return "type";
    }
    if is_ptr(ty) {
        return match g.deref(ty).0 {
            REF => "reference",
            MUTREF => "mutable reference",
            _ => "raw pointer",
        };
    }
    if ty == t::UNIT {
        return "unit type";
    }
    match g.tys[ty as usize] {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => adt_kind(&g.adts[a as usize]),
        Tk::Param(_) => "type parameter",
        Tk::Proj(it, _) if g.opaque(it) => "opaque type",
        Tk::Proj(..) => "associated type",
        Tk::Tuple(..) => "tuple",
        Tk::Array(..) => "array",
        Tk::Slice(_) => "slice",
        Tk::FnPtr(..) => "fn pointer",
        Tk::FnDef(..) => "fn item",
        Tk::Closure(..) => "closure",
        Tk::Dyn(..) => "trait object",
        _ => "type",
    }
}
pub fn adt_kind(a: &Adt) -> &'static str {
    if a.is_enum() {
        "enum"
    } else if a.repr & crate::attr::UNION != 0 {
        "union"
    } else {
        "struct"
    }
}

/// What definition `x` is, as in "struct `S` is private".
#[cold]
pub fn kind_of_def(g: &G, x: Def) -> &'static str {
    match dk(x) {
        d::MOD => "module",
        d::TYPE => g.adt(di(x) as Ty).map_or("builtin type", adt_kind),
        d::VARIANT => match g.variants[di(x)].kind {
            0 => "variant",
            1 => "tuple variant",
            _ => "unit variant",
        },
        d::ALIAS => "type alias",
        d::FN => kind_of_fn(&g.fns[di(x)]),
        d::CONST if g.consts[di(x)].kind != 0 => "static",
        d::CONST if g.consts[di(x)].igt != 0 || g.consts[di(x)].tr != 0 => "associated constant",
        d::CONST => "constant",
        d::CTOR if g.adts[di(x)].kind == 1 => "tuple struct constructor",
        d::CTOR => "unit struct",
        d::TRAIT => "trait",
        d::ATYPE => "associated type",
        d::MACRO => "macro",
        _ => "item",
    }
}

pub fn kind_of_fn(f: &Func) -> &'static str {
    if f.has_self {
        "method"
    } else if f.self_ty != NONE || f.tr != 0 {
        "associated function"
    } else {
        "function"
    }
}

/// The error where `sym` of module `m`, which is `x`, is named from where it cannot be seen.
#[cold]
pub fn private(g: &G, m: u32, sym: u32, x: Def, tok: u32) -> CompileError {
    let imported = (0..g.imports.len()).any(|i| g.imports[i].module == m && g.imports[i].name == sym);
    let import = if imported { " import" } else { "" };
    CompileError::new(tok, format!("{}{import} `{}` is private", kind_of_def(g, x), g.name(sym))).with_code(603)
}

/// Where token `at` is, for "cannot call non-const function `f` in constants".
#[cold]
pub fn const_context(g: &G, at: u32, in_fn: bool) -> &'static str {
    let around = (g.base.consts as usize..g.consts.len()).map(|i| &g.consts[i]).filter(|c| {
        let mut end = c.tok;
        while !matches!(g.tok(end) & 63, k::SEMI | k::EOF) {
            end += if matches!(g.tok(end) & 63, k::LP | k::LB | k::LC) {
                g.tok(end) >> 6
            } else {
                0
            } + 1;
        }
        c.tok != 0 && (c.tok..end).contains(&at)
    });
    match around.max_by_key(|c| c.tok) {
        Some(c) if c.kind != 0 => "statics",
        None if in_fn => "constant functions",
        _ => "constants",
    }
}

/// The error of an item, `kind` and `name`, with `given` arguments: "struct takes 1 generic argument but 2 generic
/// arguments were supplied". `takes`: how many it needs, and how many it may have. `what`: generic or lifetime.
#[cold]
pub fn wrong_count(tok: u32, kind: &str, name: &str, what: &str, takes: (u32, u32), given: u32) -> CompileError {
    let (least, most) = takes;
    if given == 0 && what == "generic" && !name.is_empty() {
        return CompileError::new(tok, format!("missing generics for {kind} `{name}`")).with_code(107);
    }
    let (some, takes) = match given {
        _ if least == most => ("", most),
        n if n < least => ("at least ", least),
        _ => ("at most ", most),
    };
    let many = |n: u32| if n == 1 { "" } else { "s" };
    let were = if given == 1 { "was" } else { "were" };
    let msg = format!(
        "{kind} takes {some}{takes} {what} argument{} but {given} {what} argument{} {were} supplied",
        many(takes),
        many(given)
    );
    CompileError::new(tok, msg).with_code(107)
}

/// The names of all parameters in the list at `gt`, also of lifetimes.
#[cold]
pub fn param_names(g: &G, gt: u32) -> Vec<String> {
    let (mut q, end) = (gt & !GC, g.skip_angles(gt & !GC));
    let mut names = vec![];
    while q + 1 < end {
        q += 1;
        if g.tok(q) == kw(s::CONST) {
            continue;
        }
        if matches!(g.tok(q) & 63, k::LIFE | k::IDENT) {
            names.push(g.tok_text(g.tok(q)));
        }
        // To the next one, over bounds and defaults.
        let mut depth = 0;
        while q < end && !(depth == 0 && g.tok(q) == k::COMMA) {
            match g.tok(q) & 63 {
                k::LT => depth += 1,
                k::GT => depth -= 1,
                k::SHR => depth -= 2,
                k::LP | k::LB | k::LC => q += g.tok(q) >> 6,
                _ => {}
            }
            q += 1;
        }
    }
    names
}

/// How many arguments the list of parameters at `gt` needs, and how many it may have.
#[cold]
pub fn takes(g: &G, gt: u32) -> (u32, u32) {
    if gt & !GC == 0 {
        return (0, 0);
    }
    let mut params = vec![];
    let (_, end) = g.generics(gt, |_, q| params.push(q));
    let ends = params.iter().skip(1).copied().chain([end]);
    let needed = params
        .iter()
        .zip(ends)
        .filter(|(from, to)| !(**from..*to).any(|q| g.tok(q) == k::EQ));
    (needed.count() as u32, params.len() as u32)
}

/// How many lifetimes the generics at `lt` declare.
#[cold]
pub fn lifetimes(g: &G, lt: u32) -> u32 {
    let from = lt & !GC;
    let begins = |q: u32| matches!(g.tok(q - 1), k::LT | k::COMMA);
    (from + 1..g.skip_angles(from))
        .filter(|q| g.tok(*q) & 63 == k::LIFE && begins(*q))
        .count() as u32
}

/// `text` with `_` for each parameter of a type.
#[cold]
pub fn without_params(text: &str) -> String {
    let mut parts = text.split(PARAM);
    let mut all = parts.next().unwrap_or("").to_string();
    for part in parts {
        all += "_";
        all += part.split_once(PARAM_END).map_or(part, |x| x.1);
    }
    all
}

/// Token `q` as in "found `x`".
#[cold]
pub fn token(g: &G, q: u32) -> String {
    let t = g.tok(q);
    if matches!(t & 63, k::EOF | k::GAP) {
        return "`<eof>`".into();
    }
    if t & 63 == k::NTO {
        let mut text = String::new();
        g.write_text(q + 1, q + (t >> 6), &mut text);
        return format!("`{text}`");
    }
    let text = g.tok_text(t);
    match t & 63 {
        k::KW if t == kw(s::UNDERSCORE) => "reserved identifier `_`".into(),
        k::KW if t >> 6 < s::NPRE => format!("keyword `{text}`"),
        k::STR if g.lit(t >> 6)[0] == b'/' => "doc comment".into(),
        _ => format!("`{text}`"),
    }
}

/// `msg`, which says what is expected at token `q`, with what is there, and behind an expression also with what may go
/// on with it: rustc tells of all that it has looked for.
#[cold]
pub fn with_found(g: &G, msg: &str, q: u32) -> String {
    let complete = !msg.starts_with("expected ")
        || msg.contains(", found")
        || msg.starts_with("expected a closure")
        || msg.contains(" to ") && msg.contains(", but it ")
        || !["expression", "identifier", "type", "pattern", "item"].contains(&&msg[9..]) && !msg.ends_with('`');
    if complete || matches!(g.tok(q) & 63, k::NTO | k::NTC) {
        return msg.into();
    }
    let msg = match behind_expression(g, msg, q) {
        Some(all) => all,
        None => msg.into(),
    };
    format!("{msg}, found {}", token(g, q))
}

/// The list of all that rustc expects at `q` instead of the end of an expression, `msg`, if that is on the same line.
fn behind_expression(g: &G, msg: &str, q: u32) -> Option<String> {
    let ends: &[&str] = match msg {
        "expected `;`" if after_let(g, q) => &["`;`", "`else`"],
        "expected `;`" => &["`;`", "`}`"],
        "expected `,` or `)`" => &["`)`", "`,`"],
        "expected `,` or `}`" => &["`,`", "`}`"],
        "expected `,` or `]`" => &["`,`", "`]`"],
        _ => return None,
    };
    let last = g.tok(q - 1);
    let more: &[&str] = match last & 63 {
        k::IDENT => &["`!`", "`.`", "`::`", "`?`", "`{`"],
        k::INT | k::INTBIG | k::FLOAT | k::STR | k::CHAR | k::BYTE | k::BSTR | k::RP | k::RB => &["`.`", "`?`"],
        _ => return None,
    };
    if ends[0] == "`;`" && g.place(q - 1).0 != g.place(q).0 {
        return None;
    }
    let mut all: Vec<&str> = ends.iter().chain(more).copied().collect();
    all.sort();
    Some(format!("expected one of {}, or an operator", all.join(", ")))
}

/// Does the statement before `q` begin with `let`?
fn after_let(g: &G, mut q: u32) -> bool {
    loop {
        q -= 1;
        match g.tok(q) {
            t if t == kw(s::LET) => return true,
            t if matches!(t & 63, k::SEMI | k::LC | k::RC | k::EOF) => return false,
            t if matches!(t & 63, k::RP | k::RB) => q = crate::lint::open(g, q),
            _ => {}
        }
    }
}
