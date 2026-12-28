//! What rustc writes: names of types and parameters, and texts that depend on what is wrong. Only for errors.
use crate::fail::unless_wrong;
use crate::glob::*;
use crate::lex::Token;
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
    /// The `(` of a fn, or 0.
    head: u32,
}

/// The texts of the `impl Trait` in the parameters of the fn whose `(` is at `open`: rustc calls their types so.
fn unnamed_params(g: &G, open: u32) -> Vec<String> {
    let text = |q: u32| {
        let place = crate::report::Stretch::of(g, q, crate::marks::Extent::Type, "")?;
        Some(String::from_utf8_lossy(&g.src[place.start..place.end]).into_owned())
    };
    (open..open + g.tok(open).payload())
        .filter(|q| g.tok(*q) == kw(s::IMPL))
        .map(|q| unless_wrong(|| text(q)).flatten().unwrap_or("impl Trait".into()))
        .collect()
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
        match g.tok(q).kind() {
            k::LC => break q + g.tok(q).payload(),
            k::SEMI | k::EOF | k::RC => break q,
            k::LP | k::LB => q += g.tok(q).payload() + 1,
            _ => q += 1,
        }
    };
    // The name before the list of parameters.
    let before = |list: u32, behind: u32| if list == 0 { behind - 1 } else { (list & !GC) - 1 };
    for i in g.own_fns() {
        let f = &g.fns[i];
        if f.sig == 0 {
            continue;
        }
        let of = f.of_trait();
        let outer = of.map_or(f.igt, |t| g.traits[t].gt);
        look(Scope {
            from: before(f.gt, f.sig),
            to: end(f.sig),
            is_trait: of.is_some(),
            lists: [outer, f.gt],
            head: f.sig,
        });
    }
    for i in g.own_adts() {
        let a = &g.adts[i];
        if a.tok != 0 {
            look(Scope {
                from: before(a.gt, a.tok),
                to: end(a.tok),
                is_trait: false,
                lists: [a.gt, 0],
                head: 0,
            });
        }
    }
    for i in g.own_aliases() {
        let a = &g.aliases[i];
        look(Scope {
            from: before(a.gt, a.tok),
            to: end(a.tok),
            is_trait: false,
            lists: [a.gt, 0],
            head: 0,
        });
    }
    for i in g.own_traits() {
        let t = &g.traits[i];
        if t.tok != 0 {
            let from = if t.gt == 0 { t.tok } else { t.gt & !GC };
            look(Scope { from: from - 1, to: end(t.tok), is_trait: true, lists: [t.gt, 0], head: 0 });
        }
    }
    for im in (0..g.impls.len()).map(|i| &g.impls[i]) {
        let from = if im.gt == 0 { im.ty_tok } else { im.gt & !GC };
        look(Scope {
            from: from - 1,
            to: end(im.ty_tok.max(im.for_tok)),
            is_trait: false,
            lists: [im.gt, 0],
            head: 0,
        });
    }
    let Some(scope) = inner else {
        // What a macro wrote is in the fn that calls it.
        let source = if at == NONE { at } else { g.srcpos(at) };
        return if source == at { vec![] } else { params_around(g, source) };
    };
    let mut names = vec![];
    if scope.is_trait {
        names.push("Self".to_string());
    }
    for list in scope.lists.into_iter().filter(|q| *q != 0) {
        let _ = unless_wrong(|| g.generics(list, |name, _| names.push(g.name(name).into())));
    }
    if scope.head != 0 {
        names.extend(unnamed_params(g, scope.head));
    }
    names
}

impl G {
    /// The arguments `args` of trait `tr` behind `Self` that rustc writes: not the last ones if they are the default,
    /// which is `Self` for all traits of the library that have one, but for the allocator.
    #[cold]
    pub fn written_args<'a>(&self, tr: TraitId, me: Ty, args: &'a [Ty]) -> &'a [Ty] {
        let of = &self.traits[tr];
        let gt = of.gt & !GC;
        if args.is_empty() || gt == 0 || !(gt..self.skip_angles(gt)).any(|q| self.tok(q) == k::EQ) {
            return args;
        }
        if matches!(args, [one] if *one == me) {
            return &[];
        }
        if of.tok == 0 || me.is_local() || args.iter().any(|ty| ty.is_local()) {
            return args;
        }
        let is_default = |count: usize| {
            crate::fx::with_kept(self, false, |fx| {
                let mut all = args[..count].to_vec();
                fx.unless_wrong(|fx| fx.defaults(of.gt, of.module, Some(me), &mut all))
                    .is_some()
                    && all == args
            })
        };
        let count = (0..args.len()).find(|count| is_default(*count));
        &args[..count.unwrap_or(args.len())]
    }
}

impl G {
    /// The error of the name `sym` at `tok`, which several globs of module `m` give. In another crate that is only a
    /// lint, as its author has to mend it.
    #[cold]
    pub fn ambiguous(&self, tok: u32, sym: u32, m: u32) -> CompileError {
        let own = self.own(self.modules[self.real(m) as usize].tok) && m >= self.root.peek();
        let lint = if own { "" } else { " [ambiguous_glob_imports]" };
        CompileError::new(tok, format!("`{}` is ambiguous{lint}", self.name(sym)))
    }
}

/// The text of a binary operator that a trait stands for.
pub fn operator(g: &G, t: u32) -> Option<String> {
    (k::MULEQ..=k::GE).contains(&t).then(|| g.tok_text(t))
}

/// The error where type `me` has no impl at all of the trait of an operator.
#[cold]
pub fn no_operator(g: &G, tok: u32, tr: TraitId, sign: &str, me: &str, others: &[String]) -> CompileError {
    let assigns = sign.ends_with('=') && !["==", "!=", "<=", ">="].contains(&sign);
    if assigns {
        let msg = format!("binary assignment operation `{sign}` cannot be applied to type `{me}`");
        let e = CompileError::new(tok, msg).with_code(368);
        return crate::fx::operands::beside_assignment(g, e, tr, me);
    }
    let msg = if sign.contains(['=', '>', '<']) && !matches!(sign, "<<" | ">>") {
        format!("binary operation `{sign}` cannot be applied to type `{me}`")
    } else {
        g.unmet_text(tr, me, others)
    };
    let other = others.first().map_or(me, |other| other);
    crate::fx::operands::beside_operator(g, CompileError::new(tok, msg).with_code(369), tok, tr, me, other)
}

impl G {
    /// The error where type `me` does not implement trait `tr`, see `unmet_text`.
    #[cold]
    pub fn unmet_error(&self, site: Written, tr: TraitId, me: &str, args: &[String]) -> CompileError {
        let of = self.trimmed_path(mkdef(d::TRAIT, tr.bits()));
        let bound = || format!("{me}: {of}{}", listed(args));
        let text = crate::fx::question_mark::message(self, site, tr, me, &bound());
        let unmet = Unmet {
            tr,
            of,
            me: None,
            name: me.into(),
            args: args.to_vec(),
            asked: tr,
            is_formatted: false,
            within: None,
            borrowed: None,
            chain: vec![],
            told: None,
            argument: None,
        };
        let e = CompileError::on(site, text.unwrap_or_else(|| self.unmet_text(tr, me, args)))
            .with_code(277)
            .unmet(unmet);
        crate::placeholders::explain(self, site.raised_at(), tr, e)
    }
}

/// What a type is, as in "no method named `f` found for struct `S`".
#[cold]
pub fn kind_of(g: &G, ty: Ty) -> &'static str {
    if ty.is_local() && !is_ptr(ty) {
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
    match g.tys[ty] {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => adt_kind(&g.adts[a]),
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
        d::TYPE => g.adt(x.ty()).map_or("builtin type", adt_kind),
        d::VARIANT => match g.variants[di(x)].kind {
            Form::Named => "variant",
            Form::Tuple => "tuple variant",
            _ => "unit variant",
        },
        d::ALIAS => "type alias",
        d::FN => kind_of_fn(&g.fns[FnId::of(x)]),
        d::CONST if g.consts[ConstId::of(x)].kind.is_static() => "static",
        d::CONST if if_any(g.consts[ConstId::of(x)].self_ty).is_some() || !g.consts[ConstId::of(x)].home.is_own() => {
            "associated constant"
        }
        d::CONST => "constant",
        d::CTOR if g.adts[AdtId::of(x)].kind == Form::Tuple => "tuple struct constructor",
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
    } else if f.self_ty != Ty::NONE || !f.home.is_own() {
        "associated function"
    } else {
        "function"
    }
}

/// The type, if it is one: a field of a table or of `Fx` may say that there is none.
pub fn if_any(ty: Ty) -> Option<Ty> {
    (ty != Ty::NONE).then_some(ty)
}

/// The error where the item `x` of a type, called `sym`, is named from where it cannot be seen.
#[cold]
pub fn private_item(g: &G, x: Def, sym: u32, tok: u32) -> CompileError {
    let kind = kind_of_def(g, x);
    let error = CompileError::new(tok, format!("{kind} `{}` is private", g.name(sym)));
    if matches!(dk(x), d::CTOR | d::VARIANT) {
        return error.with_code(603);
    }
    let error = error.with_code(624).label(format!("private {kind}"));
    match crate::importable::place_without_value(g, x) {
        Some(place) => error.beside(place.tok, place.extent, format!("private {kind} defined here")),
        None => error,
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
    let around = g.own_consts().map(|i| &g.consts[i]).filter(|c| {
        let mut end = c.tok;
        while !matches!(g.tok(end).kind(), k::SEMI | k::EOF) {
            end += if matches!(g.tok(end).kind(), k::LP | k::LB | k::LC) {
                g.tok(end).payload()
            } else {
                0
            } + 1;
        }
        c.tok != 0 && (c.tok..end).contains(&at)
    });
    match around.max_by_key(|c| c.tok) {
        Some(c) if c.kind.is_static() => "statics",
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
        return CompileError::new(tok, format!("missing generics for {kind} `{name}`"));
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
        if g.tok(q) == k::HASH {
            // An attribute of the parameter.
            q += 1 + g.tok(q + 1).payload();
            continue;
        }
        if g.tok(q) == kw(s::CONST) {
            continue;
        }
        if matches!(g.tok(q).kind(), k::LIFE | k::IDENT) {
            names.push(g.tok_text(g.tok(q)));
        }
        // To the next one, over bounds and defaults.
        let mut depth = 0;
        while q < end && !(depth == 0 && g.tok(q) == k::COMMA) {
            match g.tok(q).kind() {
                k::LT => depth += 1,
                k::GT => depth -= 1,
                k::SHR => depth -= 2,
                k::LP | k::LB | k::LC => q += g.tok(q).payload(),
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
    let needed = params.iter().zip(ends).filter(|(from, to)| {
        let mut q = **from;
        // Not that of an attribute of the next one.
        while q < *to && g.tok(q) != k::EQ {
            q = g.behind_tree(q);
        }
        q >= *to
    });
    (needed.count() as u32, params.len() as u32)
}

/// How many lifetimes the generics at `lt` declare.
#[cold]
pub fn lifetimes(g: &G, lt: u32) -> u32 {
    let from = lt & !GC;
    let begins = |q: u32| matches!(g.tok(q - 1), k::LT | k::COMMA);
    (from + 1..g.skip_angles(from))
        .filter(|q| g.tok(*q).kind() == k::LIFE && begins(*q))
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
    if matches!(t.kind(), k::EOF) {
        return "`<eof>`".into();
    }
    if t.kind() == k::NTO {
        let mut text = String::new();
        g.write_text(q + 1, q + t.payload(), &mut text);
        return format!("`{text}`");
    }
    let text = g.tok_text(g.glued(q, t).is);
    match t.kind() {
        k::KW if t == kw(s::UNDERSCORE) => "reserved identifier `_`".into(),
        k::KW if t.payload() < s::NPRE => format!("keyword `{text}`"),
        k::STR if g.lit(t.payload())[0] == b'/' => "doc comment".into(),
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
        || msg.starts_with("expected token: ")
        || msg.contains(" to ") && msg.contains(", but it ")
        || !["expression", "identifier", "type", "pattern", "item"].contains(&&msg[9..])
            && !msg.ends_with('`')
            && !msg.starts_with("expected one of `");
    if complete || matches!(g.tok(q).kind(), k::NTO | k::NTC) {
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
    let more: &[&str] = match last.kind() {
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
            t if matches!(t.kind(), k::SEMI | k::LC | k::RC | k::EOF) => return false,
            t if matches!(t.kind(), k::RP | k::RB) => q = crate::lint::open(g, q),
            _ => {}
        }
    }
}

/// `<A, B>`, or nothing if there are none.
pub fn listed(args: &[String]) -> String {
    if args.is_empty() {
        String::new()
    } else {
        format!("<{}>", args.join(", "))
    }
}
