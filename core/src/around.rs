//! Why a value has to be of another type than it is: rustc marks beside it what asks for that type, as the type of a
//! `let` or the result of the fn. That stands in the tokens around the value, so nothing is noted while a body is read.
//! Only for errors.
use crate::attr;
use crate::fail::{unless_wrong, Labelled, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use crate::spans;

/// What `reasons` finds: other places in the same lines, and notes.
#[derive(Default)]
pub struct Reasons {
    pub beside: Vec<Labelled>,
    pub remarks: Vec<Remark>,
    /// How much is marked at the place itself, if that is not what the text says.
    pub extent: Option<Extent>,
}

/// What asks for the type `wanted` of the value at `from`. `label`: what stands beside that.
#[cold]
pub fn reasons(g: &G, from: u32, wanted: &str, label: &str) -> Reasons {
    let mut found = unless_wrong(|| reason(g, from, wanted, label)).unwrap_or_default();
    let parameter = |role: &str| unless_wrong(|| type_parameter(g, from, role, label)).flatten();
    let (expected, other) = (parameter("expected"), parameter("found"));
    if expected.is_some() && other.is_some() {
        found.remarks.extend(of_two_parameters());
    }
    found.beside.extend(expected.into_iter().chain(other));
    found
}

fn marked(tok: u32, extent: Extent, label: impl Into<String>) -> Reasons {
    Reasons {
        beside: vec![Labelled { tok, extent, label: label.into() }],
        ..Reasons::default()
    }
}

fn reason(g: &G, from: u32, wanted: &str, label: &str) -> Reasons {
    if let Some(name) = fn_without_value(g, from) {
        return marked(name, Extent::Token, "implicitly returns `()` as its body has no tail or `return` expression");
    }
    if let Some(reasons) = of_branches(g, from, wanted) {
        return reasons;
    }
    if let Some(reasons) = of_pattern(g, from, wanted) {
        return reasons;
    }
    if let Some(reasons) = of_places(g, from, wanted).or_else(|| of_place(g, from)) {
        return reasons;
    }
    let of_operator = |sign: u32| {
        let left = spans::operand_start(g, sign);
        marked(left, Extent::Operand, format!("expected because this is `{wanted}`"))
    };
    let compares = |sign: u32| {
        matches!(g.tok(sign), k::EQEQ..=k::GE | k::ANDAND | k::OROR) && spans::ends_operand(g.tok(sign - 1))
    };
    if compares(from - 1) {
        return of_operator(from - 1);
    }
    if let Some(result) = type_of_result(g, from) {
        return marked(result, Extent::Type, format!("expected `{wanted}` because of return type"));
    }
    let value = Value::around(g, from);
    let before = value.from - 1;
    match g.tok(before) {
        k::EQ => match type_given(g, before) {
            Some((ty, None)) => marked(ty, Extent::Type, "expected due to this"),
            Some((ty, Some(kind))) => marked(ty, Extent::Type, format!("expected because of the type of the {kind}")),
            None => of_assignment(g, before),
        },
        // Of `+` rustc looks for an impl for these operands.
        _ if compares(before) => of_operator(before),
        _ => argument_of_call(g, &value, label).unwrap_or_default(),
    }
}

/// The value at `from` is one of a `match` or an `else`, and only the values before it say that it has to be a
/// `wanted`.
fn of_branches(g: &G, from: u32, wanted: &str) -> Option<Reasons> {
    // Of a branch with a block it is the last value in there. One that leaves has no type.
    let value_of = |start: u32| {
        let value = if g.tok(start).kind() == k::LC {
            crate::fx::opaque::last_value(g, start)
        } else {
            start
        };
        let word = g.tok(value);
        let leaves = [s::RETURN, s::BREAK, s::CONTINUE].iter().any(|x| word == kw(*x))
            || word.kind() == k::MACID
                && matches!(g.name(word.payload()), "panic" | "todo" | "unimplemented" | "unreachable")
            || word.kind() == k::RC;
        let is_given_up = g.tok(start).kind() == k::LC && g.tok(start + g.tok(start).payload() - 1) == k::SEMI;
        (!leaves && !is_given_up).then_some(value)
    };
    let said = |tok: u32, label: String| Labelled { tok, extent: Extent::Expr, label };
    if spans::is_free_arm(g, from) {
        let arrow = if g.tok(from - 1).kind() == k::LC {
            from - 2
        } else {
            from - 1
        };
        let open = opener(g, arrow);
        let mut before = vec![];
        let mut q = open + 1;
        while q < arrow {
            if g.tok(q) == k::FATARROW {
                before.extend(value_of(q + 1));
            }
            q = g.behind_tree(q);
        }
        let start = open - 1 - spans::head_words(g, open).iter().position(|word| *word == kw(s::MATCH))? as u32;
        let label = "`match` arms have incompatible types".into();
        let mut beside = vec![Labelled { tok: start, extent: Extent::UpTo(open), label }];
        if before.len() > 4 {
            let label = format!("this and all prior arms are found to be of type `{wanted}`");
            beside.push(said(*before.last()?, label));
        } else {
            let label = format!("this is found to be of type `{wanted}`");
            beside.extend(before.iter().map(|value| said(*value, label.clone())));
        }
        return Some(Reasons { beside, ..Reasons::default() });
    }
    if spans::is_free_else(g, from) {
        let otherwise = if g.tok(from - 1) == kw(s::ELSE) {
            from - 1
        } else {
            opener(g, from) - 1
        };
        if g.tok(otherwise) != kw(s::ELSE) {
            return None;
        }
        let before = value_of(attr::open_of(g, otherwise - 1))?;
        return Some(Reasons {
            beside: vec![said(before, "expected because of this".into())],
            ..Reasons::default()
        });
    }
    None
}

/// The type behind `->` of the closure whose body begins at `open`.
fn result_of_closure(g: &G, open: u32) -> Option<u32> {
    let start = opener(g, open);
    let arrow = (start + 1..open).rev().find(|q| g.tok(*q) == k::ARROW)?;
    let is_closure = matches!(g.tok(arrow - 1), k::OR | k::OROR);
    (is_closure && unless_wrong(|| g.skip_ty(arrow + 1))? == open).then_some(arrow + 1)
}

/// What is said of the place whose `=` is at `sign`. A variable has its type from where it is declared.
fn of_assignment(g: &G, sign: u32) -> Reasons {
    let Some(start) = attr::assignment(g, sign) else {
        return Reasons::default();
    };
    if start + 1 != sign || g.tok(start).kind() != k::IDENT {
        return marked(start, Extent::UpTo(sign), OF_BINDING);
    }
    let name = g.name(g.tok(start).payload());
    crate::helps::variable(g, start, name).map_or(Reasons::default(), |variable| of_variable(g, variable))
}

const OF_BINDING: &str = "expected due to the type of this binding";

/// What tells the type of the variable that is declared at `variable`.
fn of_variable(g: &G, variable: u32) -> Reasons {
    let pattern = variable - u32::from(g.tok(variable - 1) == kw(s::MUT));
    let behind = variable + 1;
    let is_parameter = matches!(g.tok(pattern - 1).kind(), k::LP | k::COMMA) && g.tok(behind) == k::COLON;
    let (at, extent, what) = match g.tok(behind) {
        k::COLON if is_parameter => (behind + 1, Extent::Type, "parameter type"),
        k::COLON if g.tok(pattern - 1) == kw(s::LET) => (behind + 1, Extent::Type, "type"),
        k::EQ if g.tok(pattern - 1) == kw(s::LET) => (behind + 1, Extent::Expr, "value"),
        _ => return marked(pattern, Extent::UpTo(behind), OF_BINDING),
    };
    let mut reasons = marked(at, extent, format!("expected due to this {what}"));
    let is_apart = g.place(pattern).0 != g.place(at).0 || g.tok(at).kind() == k::MACID;
    if is_apart {
        reasons
            .beside
            .push(Labelled { tok: pattern, extent: Extent::UpTo(behind), label: OF_BINDING.into() });
    }
    reasons
}

/// What is said of the tuple or array at `open`, whose parts the assignment gives values.
fn of_places(g: &G, open: u32, wanted: &str) -> Option<Reasons> {
    let behind = g.behind_tree(open);
    if !matches!(g.tok(open).kind(), k::LP | k::LB) || attr::assignment(g, behind) != Some(open) {
        return None;
    }
    let mut reasons = marked(behind + 1, Extent::Scrutinee, format!("this expression has type `{wanted}`"));
    reasons.extent = Some(Extent::Group);
    Some(reasons)
}

/// The same for `from`, a variable in `(a, b) = ..`.
pub fn of_place(g: &G, from: u32) -> Option<Reasons> {
    if g.tok(from).kind() != k::IDENT || !matches!(g.tok(from + 1).kind(), k::COMMA | k::RP | k::RB) {
        return None;
    }
    let mut open = from;
    while matches!(g.tok(open - 1).kind(), k::LP | k::LB | k::COMMA) {
        open = opener(g, open);
        if g.tok(g.behind_tree(open)) == k::EQ {
            let variable = crate::helps::variable(g, open, g.name(g.tok(from).payload()))?;
            let pattern = variable - u32::from(g.tok(variable - 1) == kw(s::MUT));
            return Some(marked(pattern, Extent::UpTo(variable + 1), OF_BINDING));
        }
    }
    None
}

/// Does all of a pattern begin at `from`, behind a `let`, `for` or `|`, or as that of an arm?
pub fn begins_pattern(g: &G, from: u32) -> bool {
    let mut q = from - 1;
    loop {
        match g.tok(q) {
            t if t == kw(s::LET) || t == kw(s::FOR) => return true,
            // Behind another arm, or the first.
            t if matches!(t.kind(), k::COMMA | k::RC | k::LC) => {
                let open = if t.kind() == k::LC { q } else { opener(g, q) };
                return g.tok(open).kind() == k::LC && spans::head_words(g, open).contains(&kw(s::MATCH));
            }
            t if matches!(t.kind(), k::RP | k::RB) => q = attr::open_of(g, q) - 1,
            t if matches!(t.kind(), k::LP | k::LB | k::SEMI | k::FATARROW | k::EQ | k::EOF) => return false,
            _ => q -= 1,
        }
    }
}

/// What is said of the pattern at `from`, which is no part of another: of a part nobody knows the type of the whole.
fn of_pattern(g: &G, from: u32, wanted: &str) -> Option<Reasons> {
    if !begins_pattern(g, from) {
        return None;
    }
    let behind = g.skip_alts(from);
    let mut reasons = if g.tok(behind) == k::COLON {
        marked(behind + 1, Extent::Type, "expected due to this")
    } else {
        let value = spans::matched_value(g, from).filter(|value| *value != from)?;
        let of_loop = g.tok(behind) == kw(s::IN);
        let label = if of_loop {
            format!("this is an iterator with items of type `{wanted}`")
        } else {
            format!("this expression has type `{wanted}`")
        };
        marked(value, Extent::Scrutinee, label)
    };
    reasons.extent = Some(Extent::Pattern);
    Some(reasons)
}

/// The name of the fn whose result type is at `at`: an error there says that its body ends without a value.
fn fn_without_value(g: &G, at: u32) -> Option<u32> {
    if g.tok(at - 1) != k::ARROW || g.tok(at - 2).kind() != k::RP {
        return None;
    }
    let sig = attr::open_of(g, at - 2);
    own_fns(g).find(|f| f.sig == sig && f.has_body()).and_then(|f| name_of(g, f))
}

pub fn own_fns(g: &G) -> impl Iterator<Item = &Func> {
    g.own_fns().map(|i| &g.fns[i])
}

/// The structs, enums and unions of this program that are written in it.
pub fn own_adts(g: &G) -> impl Iterator<Item = &Adt> {
    g.own_adts().map(|i| &g.adts[i]).filter(|a| a.tok != 0)
}

/// Those of the fns with a body, and the tokens of that.
fn own_bodies(g: &G) -> impl Iterator<Item = (&Func, std::ops::Range<u32>)> {
    own_fns(g)
        .filter(|f| f.has_body())
        .map(|f| (f, f.body()..g.behind_tree(f.body())))
}

/// The innermost fn in whose body `tok` is, by its number.
pub fn fn_id_around(g: &G, tok: u32) -> Option<FnId> {
    let around = fn_around(g, tok)?;
    g.own_fns().find(|f| std::ptr::eq(&g.fns[*f], around))
}

/// The innermost fn in whose body `tok` is.
pub fn fn_around(g: &G, tok: u32) -> Option<&Func> {
    let around = own_bodies(g).filter(|(_, body)| body.contains(&tok));
    around.max_by_key(|(_, body)| body.start).map(|(f, _)| f)
}

/// The token with the name of a fn, if that is written.
pub fn name_of(g: &G, f: &Func) -> Option<u32> {
    Some(g.fn_word(f)? + 1)
}

/// Where the type parameter `name` or the argument `impl Trait` of that name is declared that is in scope at `tok`.
pub fn declared_param(g: &G, tok: u32, name: &str) -> Option<Labelled> {
    if tok >= crate::X0 {
        return None;
    }
    if !name.starts_with("impl ") {
        let tok = crate::helps::declaration_of(g, tok, name)?;
        return Some(Labelled { tok, extent: Extent::Token, label: String::new() });
    }
    let f = fn_around(g, tok)?;
    let types = (0..f.nparams).map(|i| spans::sig_type(g, f.sig, i));
    let mut own = types.filter(|q| g.tok(*q) == kw(s::IMPL));
    let is_it = |q: &u32| crate::requires::as_written(g, *q, g.skip_ty(*q)).replace('+', " + ") == name;
    let found = own.clone().find(is_it).or_else(|| own.next())?;
    Some(Labelled { tok: found, extent: Extent::Type, label: String::new() })
}

/// Where the type parameter is declared that the label says was expected, or found.
fn type_parameter(g: &G, at: u32, role: &str, label: &str) -> Option<Labelled> {
    let (_, name) = label.split_once(&format!("{role} type parameter `"))?;
    let name = name.split('`').next()?;
    let around = own_fns(g)
        .filter(|f| f.has_body() && (f.sig..f.body() + g.tok(f.body()).payload()).contains(&at))
        .max_by_key(|f| f.body())?;
    let lists = [around.gt, around.igt].map(|list| list & !GC);
    let declared = lists.into_iter().filter(|list| *list != 0).find_map(|list| {
        let params = spans::list(g, list + 1, g.skip_angles(list) - 1);
        params
            .into_iter()
            .find(|q| g.tok(*q).kind() == k::IDENT && g.name(g.tok(*q).payload()) == name)
    })?;
    let of_two = label.matches("type parameter `").count() == 2;
    let label = format!("{role} {}type parameter", if of_two { "" } else { "this " });
    Some(Labelled { tok: declared, extent: Extent::Token, label })
}

/// What is said of a value that has a type parameter as its type and should have another one.
fn of_two_parameters() -> Vec<Remark> {
    let texts = [
        "a type parameter was expected, but a different one was found; you might be missing a type parameter or trait \
         bound",
        "for more information, visit https://doc.rust-lang.org/book/ch10-02-traits.html#traits-as-parameters",
    ];
    let note = |text: &str| Remark { level: "note", text: text.into(), ..Remark::default() };
    texts.into_iter().map(note).collect()
}

/// The argument `value` of the call at `open`, which begins at `start`, decides on the type of what that gives.
/// `label`: "expected `A`, found `B`" of the argument.
fn result_by_argument(g: &G, start: u32, open: u32, value: &Value, label: &str) -> Option<Remark> {
    let Called::Item(def) = *g.lenient.called.lock().unwrap().get(&open)? else {
        return None;
    };
    let position = spans::list(g, open + 1, value.to).len() - 1;
    let generic = |ty: Ty| match g.tys[(ty & BASE) as usize] {
        Tk::Param(i) if mods(ty) == 0 => Some(i),
        _ => None,
    };
    let (text, what, name) = match dk(def) {
        d::FN => {
            let f = &g.fns[FnId::of(def)];
            // rustc looks only at paths that are known without a type.
            let is_method = g.tok(open - 1).kind() == k::IDENT && g.tok(open - 2) == k::DOT;
            if !f.has_no_type() && !is_method {
                return None;
            }
            let params = g.tylist.slice(f.params as usize, f.nparams as usize);
            let param = generic(*params.get(position + f.has_self as usize)?)?;
            if !g.occurs(f.ret, param) {
                return None;
            }
            ("return type of this call is", "return type", f.name)
        }
        d::VARIANT => {
            let variant = &g.variants[di(def)];
            generic(g.fields[variant.fields as usize + position].ty)?;
            ("type constructed contains", "type", variant.name)
        }
        _ => {
            let adt = &g.adts[AdtId::of(def)];
            generic(g.fields[adt.fields as usize + position].ty)?;
            ("type constructed contains", "type", adt.name)
        }
    };
    let found = label.split_once(", found ")?.1;
    let is_name = found.starts_with('`') || matches!(found, "integer" | "floating-point number");
    let found = Some(crate::fx::arguments::full_name(g, value.from, found)).filter(|_| is_name)?;
    let influences = format!("this argument influences the {what} of `{}`", g.name(name));
    let call = Labelled { tok: start, extent: Extent::UpTo(g.behind_tree(open)), label: String::new() };
    let argument = Labelled { tok: value.from, extent: Extent::UpTo(value.to), label: influences };
    let text = format!("the {text} `{found}` due to the type of the argument passed");
    Some(Remark { level: "help", text, places: vec![call, argument], ..Remark::default() })
}

/// The call that `value` is an argument of, and where what it calls is defined, if that is known by its name.
fn argument_of_call(g: &G, value: &Value, label: &str) -> Option<Reasons> {
    let open = around_argument(g, value)?;
    let mut name = open - 1;
    if matches!(g.tok(name), k::GT | k::SHR) {
        name = spans::open_angle(g, name) - 2;
    }
    if g.tok(name).kind() != k::IDENT {
        return None;
    }
    let is_method = g.tok(name - 1) == k::DOT;
    let start = if is_method {
        name
    } else {
        spans::primary_start(g, name + 1)
    };
    let position = spans::list(g, open + 1, value.to).len() - 1;
    let callee = Callee::known(g, open).or_else(|| Callee::named(g, name, is_method))?;
    let extent = if is_method { Extent::Token } else { Extent::Path };
    let mut reasons = marked(
        start,
        extent,
        format!("arguments to this {} are incorrect", callee.kind.trim_start_matches("associated ")),
    );
    let whole = spans::primary_start(g, name + 1);
    reasons
        .remarks
        .extend(unless_wrong(|| result_by_argument(g, whole, open, value, label)).unwrap_or_default());
    // What a macro of the library has made has no place that could be shown.
    let is_made = !g.own(callee.name) && g.srcpos(callee.name) != callee.name;
    if callee.name != 0 && !is_made {
        reasons.remarks.push(callee.argument_defined_here(g, position));
    }
    Some(reasons)
}

/// The bracket that `q` is in.
pub fn opener(g: &G, mut q: u32) -> u32 {
    loop {
        q = match g.tok(q - 1).kind() {
            k::RP | k::RB | k::RC => attr::open_of(g, q - 1),
            k::LP | k::LB | k::LC | k::EOF => return q - 1,
            _ => q - 1,
        };
    }
}

/// The `(` before the arguments of which `value` is one.
pub fn around_argument(g: &G, value: &Value) -> Option<u32> {
    let mut q = value.from - 1;
    while g.tok(q).kind() != k::LP {
        q = match g.tok(q).kind() {
            k::RP | k::RB | k::RC => attr::open_of(g, q) - 1,
            k::LB | k::LC | k::EOF | k::SEMI => return None,
            _ => q - 1,
        };
    }
    let is_whole =
        matches!(g.tok(value.from - 1).kind(), k::LP | k::COMMA) && matches!(g.tok(value.to), k::COMMA | k::RP);
    is_whole.then_some(q)
}

/// What a call was found to be of when the body was read.
#[derive(Clone, Copy)]
pub enum Called {
    /// A fn, or a struct or variant with its fields in parentheses.
    Item(Def),
    /// A closure, and where that begins.
    Closure { start: u32 },
}

/// The fn that is called at `open`, if the body was read again.
pub fn called_fn(g: &G, open: u32) -> Option<&Func> {
    match *g.lenient.called.lock().unwrap().get(&open)? {
        Called::Item(def) if dk(def) == d::FN => Some(&g.fns[FnId::of(def)]),
        _ => None,
    }
}

/// What is called.
pub struct Callee {
    kind: &'static str,
    /// The same where it is defined.
    kind_defined: &'static str,
    /// Its name there, or 0 if the text is not known.
    name: u32,
    /// The `(` of its parameters.
    params: Option<u32>,
}

impl Callee {
    /// What the call at `open` is of, if its name tells that and it is defined in this program.
    pub fn of_call(g: &G, open: u32) -> Option<Callee> {
        if let Some(known) = Callee::known(g, open) {
            return Some(known);
        }
        let mut name = open - 1;
        if matches!(g.tok(name), k::GT | k::SHR) {
            name = spans::open_angle(g, name) - 2;
        }
        let is_name = g.tok(name).kind() == k::IDENT;
        let callee = is_name.then(|| Callee::named(g, name, g.tok(name - 1) == k::DOT)).flatten();
        callee.filter(|callee| callee.name != 0)
    }
    /// The same for what is said of one argument.
    fn argument_defined_here(&self, g: &G, position: usize) -> Remark {
        let first = if g.tok(self.name) == kw(s::MOVE) {
            self.name + 1
        } else {
            self.name
        };
        if self.kind_defined != "closure" || g.tok(first) != k::OR {
            return self.defined_here(g, &[position]);
        }
        let behind = crate::marks::behind(g, self.name, Extent::Closure, "");
        let params = spans::list(g, first + 1, behind - 1);
        let place = |tok: &u32| Labelled { tok: *tok, extent: Extent::Parameter, label: String::new() };
        let text = "closure parameter defined here".into();
        Remark {
            level: "note",
            text,
            places: params.get(position).map(place).into_iter().collect(),
            ..Remark::default()
        }
    }
    /// Where that is defined, with the `marked` ones of its parameters, not counting `self`.
    pub fn defined_here(&self, g: &G, marked: &[usize]) -> Remark {
        let is_closure = self.kind_defined == "closure";
        let extent = if is_closure { Extent::Closure } else { Extent::Token };
        let mut places = vec![Labelled { tok: self.name, extent, label: String::new() }];
        if self.kind != "function" && self.params.is_some() {
            // The impl or trait that it belongs to.
            let mut head = opener(g, self.name) - 1;
            while !matches!(g.tok(head - 1).kind(), k::RC | k::LC | k::SEMI | k::RB | k::EOF) {
                head -= 1;
            }
            places.push(Labelled { tok: head, extent: Extent::Line, label: String::new() });
        }
        if let Some(params) = self.params.filter(|params| g.own(*params)) {
            let list = spans::list(g, params + 1, params + g.tok(params).payload());
            let of_self = (self.kind == "method") as usize;
            let place = |tok: &u32| Labelled { tok: *tok, extent: Extent::Parameter, label: String::new() };
            places.extend(marked.iter().filter_map(|i| list.get(i + of_self)).map(place));
        }
        let text = format!("{} defined here", self.kind_defined);
        Remark { level: "note", text, places, ..Remark::default() }
    }
    /// What was called at `open` when the body was read.
    fn known(g: &G, open: u32) -> Option<Callee> {
        let def = match *g.lenient.called.lock().unwrap().get(&open)? {
            Called::Item(def) => def,
            Called::Closure { start } => {
                return Some(Callee { kind: "function", kind_defined: "closure", name: start, params: None });
            }
        };
        match dk(def) {
            d::FN => Callee::of_fn(g, &g.fns[FnId::of(def)]),
            d::VARIANT => {
                let variant = &g.variants[di(def)];
                let of = &g.adts[variant.adt];
                let name = attr::variant_at(g, of, di(def) as u32 - of.variants);
                Some(Callee { kind: "enum variant", kind_defined: "tuple variant", name, params: None })
            }
            _ => Callee::of_struct(g, &g.adts[AdtId::of(def)]),
        }
    }
    fn of_fn(g: &G, f: &Func) -> Option<Callee> {
        let kind = if f.has_self {
            "method"
        } else if !f.has_no_type() || !f.home.is_own() {
            "associated function"
        } else {
            "function"
        };
        Some(Callee { kind, kind_defined: kind, name: name_of(g, f)?, params: Some(f.sig) })
    }
    fn of_struct(g: &G, adt: &Adt) -> Option<Callee> {
        let word = (1..adt.tok).rev().find(|q| g.tok(*q) == kw(s::STRUCT))?;
        Some(Callee { kind: "struct", kind_defined: "tuple struct", name: word + 1, params: None })
    }
    /// What the name at `name` stands for in a call. None in doubt: there may be several.
    fn named(g: &G, name: u32, is_method: bool) -> Option<Callee> {
        let symbol = g.tok(name).payload();
        let of_library = |kind| Some(Callee { kind, kind_defined: kind, name: 0, params: None });
        if matches!(g.name(symbol), "Some" | "Ok" | "Err") {
            return of_library("enum variant");
        }
        let mut fns = own_fns(g).filter(|f| f.name == symbol && g.fn_word(f).is_some());
        if let Some(f) = fns.next() {
            if fns.next().is_some() {
                return if is_method { of_library("method") } else { None };
            }
            return Callee::of_fn(g, f);
        }
        if is_method {
            return of_library("method");
        }
        let mut structs = own_adts(g).filter(|a| a.name == symbol && !a.is_enum());
        if let Some(adt) = structs.next().filter(|_| structs.next().is_none()) {
            return Callee::of_struct(g, adt);
        }
        let mut variants = own_adts(g).filter(|a| a.is_enum()).flat_map(|a| {
            let named = move |i: &u32| g.variants[(a.variants + i) as usize].name == symbol;
            (0..a.nvariants).filter(named).map(move |i| attr::variant_at(g, a, i))
        });
        let name = variants.next().filter(|_| variants.next().is_none())?;
        Some(Callee { kind: "enum variant", kind_defined: "tuple variant", name, params: None })
    }
}

/// An expression.
pub struct Value {
    from: u32,
    /// The token behind it.
    to: u32,
}

impl Value {
    /// The value at `from`, or the blocks around it that end with it.
    pub fn around(g: &G, from: u32) -> Value {
        let mut value = Value { from, to: crate::marks::behind(g, from, Extent::Expr, "") };
        while g.tok(value.to).kind() == k::RC {
            let open = attr::open_of(g, value.to);
            let word = g.tok(open - 1);
            let begins = matches!(word.kind(), k::EQ | k::LC | k::RC | k::SEMI | k::FATARROW | k::LP | k::COMMA);
            let is_value = word == kw(s::UNSAFE) || begins;
            if !is_value {
                break;
            }
            value.from = if word == kw(s::UNSAFE) { open - 1 } else { open };
            value.to += 1;
        }
        value
    }
}

/// The type behind the `->` of the fn or closure around, if the value at `from` is what that gives: behind `return`, as
/// its tail, or in a branch of that.
fn type_of_result(g: &G, from: u32) -> Option<u32> {
    let result_of = |f: &Func| {
        let arrow = f.sig + g.tok(f.sig).payload() + 1;
        (g.tok(arrow) == k::ARROW).then_some(arrow + 1)
    };
    let (mut from, mut to) = (from, crate::marks::behind(g, from, Extent::Expr, ""));
    loop {
        if g.tok(from - 1) == kw(s::RETURN) {
            return result_of(fn_around(g, from)?);
        }
        if g.tok(from - 1) == k::FATARROW {
            (from, to) = crate::recover::match_of_arm(g, from)?;
            continue;
        }
        if g.tok(to).kind() != k::RC {
            return None;
        }
        let open = attr::open_of(g, to);
        if let Some(f) = own_fns(g).find(|f| f.body() == open) {
            return result_of(f);
        }
        if let Some(result) = result_of_closure(g, open) {
            return Some(result);
        }
        let word = g.tok(open - 1);
        if word == kw(s::UNSAFE) {
            (from, to) = (open - 1, to + 1);
        } else if matches!(word.kind(), k::EQ | k::LC | k::RC | k::SEMI | k::FATARROW | k::LP | k::COMMA) {
            (from, to) = (open, to + 1);
        } else {
            from = start_of_if(g, open)?;
            to = g.skip_expr(from);
        }
    }
}

/// The first `if` of the chain with the block at `open`.
fn start_of_if(g: &G, mut open: u32) -> Option<u32> {
    loop {
        if g.tok(open - 1) != kw(s::ELSE) {
            let words = spans::head_words(g, open);
            let start = open - 1 - words.iter().position(|word| *word == kw(s::IF))? as u32;
            if g.tok(start - 1) != kw(s::ELSE) {
                return Some(start);
            }
            open = start;
        }
        // The block before the `else`, if this is none of a `let`.
        if g.tok(open - 2).kind() != k::RC {
            return None;
        }
        open = attr::open_of(g, open - 2);
    }
}

/// The type before the `=` at `sign` of a `let`, constant or static, and what that is if it is an item.
fn type_given(g: &G, sign: u32) -> Option<(u32, Option<&'static str>)> {
    let mut colon = None;
    let mut q = sign - 1;
    loop {
        match g.tok(q) {
            k::COLON => colon = Some(q + 1),
            t if t == kw(s::LET) => return Some((colon?, None)),
            t if t == kw(s::CONST) && g.tok(q - 1) != k::STAR => return Some((colon?, Some("constant"))),
            t if t == kw(s::STATIC) => return Some((colon?, Some("static"))),
            t if matches!(t.kind(), k::RP | k::RB | k::RC) => q = attr::open_of(g, q),
            t if matches!(t.kind(), k::SEMI | k::LC | k::LP | k::LB | k::EOF) => return None,
            _ => {}
        }
        q -= 1;
    }
}
