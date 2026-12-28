//! What rustc proposes to change where an error is: `help: consider changing this to be mutable`, with the new text.
//! The conditions and the words are those of rustc (MIT or Apache-2.0). It is found from the first line of the error
//! and the tokens around its place. Only for errors, and in doubt nothing is proposed.
use crate::around::own_fns;
use crate::attr;
use crate::fail::{unless_wrong, Applicability, Edit, Remark, Unmet};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, odd, s, UNI};
use crate::requires::bounded_name;
use crate::spans;
use crate::wording::{with_names, PARAM};

/// An error, as far as it is known here.
pub struct Wrong<'a> {
    /// Its first line, its place, and what stands beside that.
    pub msg: &'a str,
    pub tok: u32,
    pub label: &'a str,
    pub code: Option<String>,
    /// Of a value of another type: which it should be of.
    pub wanted: Option<&'a str>,
    pub unmet: Option<&'a Unmet>,
}

/// What helps against it.
#[cold]
pub fn proposals(g: &G, wrong: &Wrong) -> Vec<Remark> {
    if wrong.code.is_none() {
        let keyword = unless_wrong(|| crate::keywords::misspelled(g, wrong.msg, wrong.tok)).flatten();
        if keyword.is_some() {
            return keyword.into_iter().collect();
        }
    }
    let found = unless_wrong(|| match (wrong.unmet, wrong.wanted) {
        (Some(Unmet { borrowed: Some(sign), .. }), _) => vec![Remark {
            applicability: Applicability::MaybeIncorrect,
            ..help(
                format!("consider {}borrowing here", if *sign == "&" { "" } else { "mutably " }),
                Edit::before(wrong.tok, *sign),
            )
        }],
        (Some(unmet), _) => derived(g, unmet)
            .or_else(|| restricted(g, wrong.tok, unmet))
            .into_iter()
            .collect(),
        (_, Some(wanted)) => {
            let found = wrong.label.split('`').nth(3).unwrap_or("");
            if (wanted, found) == ("bool", "()") {
                return compared(g, wrong.tok).into_iter().collect();
            }
            if crate::around::of_place(g, wrong.tok).is_some() {
                return vec![];
            }
            let number = crate::numbers::converted(g, wrong.tok, wanted, found);
            number.map_or_else(|| crate::conversions::proposed(g, wrong.tok, wanted, wrong.label), |x| vec![x])
        }
        _ => by_text(g, wrong),
    });
    found.unwrap_or_default()
}

/// The `{` of the fn whose result is the type at `ty`, if it has a body. By the text: a fn with such a result is not
/// kept.
#[cold]
pub fn returning(g: &G, ty: u32) -> Option<u32> {
    if g.tok(ty - 1) != k::ARROW || g.tok(ty - 2) != k::RP {
        return None;
    }
    let mut name = attr::open_of(g, ty - 2) - 1;
    if matches!(g.tok(name), k::GT | k::SHR) {
        name = spans::open_angle(g, name) - 1;
    }
    // Neither a pointer to a fn nor a closure.
    if g.tok(name - 1) != kw(s::FN) {
        return None;
    }
    let mut end = end_of_result(g, ty);
    while !matches!(g.tok(end).kind(), k::LC | k::SEMI | k::EOF) {
        end = g.behind_tree(end);
    }
    (g.tok(end).kind() == k::LC).then_some(end)
}

/// Behind the type at `ty`, which may be replaced by now, as it is wrong.
fn end_of_result(g: &G, ty: u32) -> u32 {
    match odd::wrongs(g.tok(ty)) {
        0 => g.skip_ty(ty),
        count => ty + count,
    }
}

/// What a fn can give in place of the `dyn Trait` at `ty`.
fn without_object(g: &G, ty: u32) -> Option<Vec<Remark>> {
    let of = |text: &str, way: Vec<Edit>| Remark {
        level: "help",
        text: text.into(),
        ways: vec![way],
        applicability: Applicability::MaybeIncorrect,
        ..Remark::default()
    };
    if g.original(ty) != kw(s::DYN) {
        return None;
    }
    let word = Edit { from: ty, to: ty + 1, is_behind: false, with: "impl".into() };
    let mut all = vec![of("consider returning an `impl Trait` instead of a `dyn Trait`", vec![word])];
    let (body, end) = (returning(g, ty)?, end_of_result(g, ty));
    if let Some(values) = unless_wrong(|| returned(g, body)).flatten() {
        let mut way = vec![Edit::before(ty, "Box<"), Edit::behind(end - 1, ">")];
        for value in values {
            way.push(Edit::before(value.start, "Box::new("));
            way.push(Edit::behind(value.end - 1, ")"));
        }
        let text = "alternatively, box the return type, and wrap all of the returned values in `Box::new`";
        all.push(of(text, way));
    }
    Some(all)
}

/// The values that the body at `open` gives: that at its end, and those behind `return`. None if the one at the end has
/// several of its own.
fn returned(g: &G, open: u32) -> Option<Vec<std::ops::Range<u32>>> {
    let close = open + g.tok(open).payload();
    let value = |start: u32| start..g.skip_expr(start);
    let is_value = |q: &u32| g.tok(*q) == kw(s::RETURN) && !matches!(g.tok(q + 1).kind(), k::SEMI | k::RC);
    let mut values: Vec<_> = (open + 1..close).filter(is_value).map(|q| value(q + 1)).collect();
    let mut start = open + 1;
    while start < close {
        let end = g.skip_stmt(start, close);
        if end >= close && g.tok(close - 1) != k::SEMI && g.tok(start) != kw(s::RETURN) {
            if [s::IF, s::MATCH, s::LOOP, s::UNSAFE].map(kw).contains(&g.tok(start)) {
                return None;
            }
            values.push(start..close);
        }
        start = end.max(start + 1);
    }
    Some(values)
}

fn by_text(g: &G, wrong: &Wrong) -> Vec<Remark> {
    let (msg, tok) = (wrong.msg, wrong.tok);
    let name = msg.split('`').nth(1).unwrap_or("");
    let one = |help: Option<Remark>| help.into_iter().collect();
    // `cannot borrow `*a` as mutable, as `a` is not declared as mutable`
    let not_mutable = msg
        .strip_suffix("` is not declared as mutable")
        .and_then(|rest| rest.rsplit_once(", as `"));
    if let Some((_, variable)) = not_mutable {
        return one(mutable(g, tok, variable));
    }
    if msg.starts_with("cannot find ") {
        return crate::importable::proposals(g, msg, tok);
    }
    if msg == "return type cannot be a trait object without pointer indirection" {
        return without_object(g, tok).unwrap_or_default();
    }
    if msg.starts_with("expected identifier, found ") && msg.contains("keyword `") {
        one(raw(g, tok))
    } else if msg.ends_with(" as mutable, as it is not declared as mutable")
        || msg.ends_with(", as it is not declared as mutable")
    {
        one(mutable(g, tok, name))
    } else if msg.starts_with("use of undeclared lifetime name `") {
        lifetimes(g, tok, name)
    } else if msg.starts_with("the parameter type `") && wrong.code.as_deref() == Some("E0310") {
        one(outliving(g, tok, name))
    } else if msg.starts_with("cannot assign twice to immutable variable `") || msg.contains("immutable argument `") {
        let text = "consider making this binding mutable".into();
        one(declared(g, tok, name).map(|variable| help(text, Edit::before(variable, "mut "))))
    } else {
        vec![]
    }
}

fn help(text: String, edit: Edit) -> Remark {
    Remark {
        level: "help",
        text,
        ways: vec![vec![edit]],
        applicability: Applicability::MachineApplicable,
        ..Remark::default()
    }
}
/// The same for what may not be meant.
fn guess(text: String, edit: Edit) -> Remark {
    Remark { applicability: Applicability::MaybeIncorrect, ..help(text, edit) }
}

/// `==` for the `=` of the assignment at `tok`, which stands where a `bool` has to.
fn compared(g: &G, tok: u32) -> Option<Remark> {
    let mut sign = tok;
    while g.tok(sign) != k::EQ {
        if matches!(g.tok(sign).kind(), k::SEMI | k::COMMA | k::LC | k::RC | k::RP | k::EOF) {
            return None;
        }
        // Into the brackets of `(a = b)`.
        sign = if sign == tok && g.tok(tok).kind() == k::LP && g.tok(g.behind_tree(tok)).kind() != k::EQ {
            sign + 1
        } else {
            g.behind_tree(sign)
        };
    }
    Some(help("you might have meant to compare for equality".into(), Edit::behind(sign, "=")))
}

/// `r#match`, if what follows can follow a name.
fn raw(g: &G, tok: u32) -> Option<Remark> {
    let word = g.tok(tok).payload();
    if [s::SELF, s::SELFTY, s::SUPER, s::CRATE].contains(&word) {
        return None;
    }
    let follows = matches!(
        g.tok(tok + 1).kind(),
        k::EQ | k::COLON | k::COMMA | k::SEMI | k::PATH | k::LC | k::LP | k::RC | k::RP
    );
    let text = format!("escape `{}` to use it as an identifier", g.name(word));
    follows.then(|| guess(text, Edit::before(tok, "r#")))
}

/// `mut` for the variable `name`, which is used at `tok`.
fn mutable(g: &G, tok: u32, name: &str) -> Option<Remark> {
    let text = "consider changing this to be mutable".into();
    Some(help(text, Edit::before(declared(g, tok, name)?, "mut ")))
}

/// Where the variable is declared that `name` stands for at `at`, if it can get a `mut` there.
fn declared(g: &G, at: u32, name: &str) -> Option<u32> {
    let is_changed = |q: u32| matches!(g.tok(q - 1), t if t == kw(s::MUT) || t == kw(s::REF) || t == k::AND);
    variable(g, at, name).filter(|q| !is_changed(*q))
}

/// Where the variable is declared that `name` stands for at `at`.
pub fn variable(g: &G, at: u32, name: &str) -> Option<u32> {
    let mut q = at;
    loop {
        q -= 1;
        match g.tok(q) {
            t if t == kw(s::LET) || t == kw(s::FOR) => {
                if let Some(found) = in_pattern(g, q + 1, name) {
                    return Some(found);
                }
            }
            t if t.kind() == k::RP && g.tok(q + 1).kind() != k::RP => {
                let open = attr::open_of(g, q);
                if own_fns(g).any(|f| f.sig == open && f.body() > q && f.body() < at) {
                    return in_pattern(g, open + 1, name);
                }
                q = open;
            }
            t if matches!(t.kind(), k::RP | k::RB | k::RC) => q = attr::open_of(g, q),
            // The pattern of an arm, or the parameters of a closure: they are not looked through.
            t if matches!(t.kind(), k::FATARROW | k::OR | k::OROR | k::EOF) => return None,
            _ => {}
        }
    }
}

/// `name` where it is a variable of the pattern at `from`, or of one in a list of parameters.
fn in_pattern(g: &G, from: u32, name: &str) -> Option<u32> {
    let mut depth = 0;
    let mut q = from;
    let mut in_type = false;
    loop {
        let word = g.tok(q);
        match word.kind() {
            k::LP | k::LB | k::LC => depth += 1,
            k::RP | k::RB | k::RC if depth == 0 => return None,
            k::RP | k::RB | k::RC => depth -= 1,
            k::EQ | k::SEMI | k::EOF => return None,
            k::COLON if depth == 0 => in_type = true,
            k::COMMA if depth == 0 => in_type = false,
            k::IDENT | k::KW if !in_type && g.tok_text(word) == name => {
                let is_field = g.tok(q + 1) == k::COLON && depth > 0;
                return (!is_field).then_some(q);
            }
            _ if word == kw(s::IN) && depth == 0 => return None,
            _ => {}
        }
        q += 1;
    }
}

/// The items around `tok` that could declare the lifetime `name`, from the inside out.
fn lifetimes(g: &G, tok: u32, name: &str) -> Vec<Remark> {
    let mut found = vec![];
    let mut q = tok;
    loop {
        q -= 1;
        let word = g.tok(q);
        match word.kind() {
            k::RP | k::RB | k::RC => {
                q = attr::open_of(g, q);
                continue;
            }
            // A bound or a pointer to a fn could have it for itself.
            k::EOF => return found,
            _ => {}
        }
        let is_bound = word == kw(s::DYN) || word == kw(s::WHERE) || word == kw(s::IMPL) && !begins_item(g, q);
        let is_pointer = word == kw(s::FN) && g.tok(q + 1).kind() != k::IDENT;
        if is_bound || is_pointer {
            return vec![];
        }
        let head = [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::IMPL, s::TYPE];
        let is_head = head.iter().any(|item| word == kw(*item)) || word == UNI && g.tok(q + 1).kind() == k::IDENT;
        if !is_head {
            continue;
        }
        let of_impl = word == kw(s::IMPL);
        let behind = if of_impl { q } else { q + 1 };
        let edit = if g.tok(behind + 1) == k::LT {
            Edit::behind(behind + 1, format!("{name}, "))
        } else {
            Edit::behind(behind, format!("<{name}>"))
        };
        let of_impl_type = word == kw(s::TYPE) && crate::around::opener(g, q) > 0;
        if !of_impl_type {
            found.push(guess(format!("consider introducing lifetime `{name}` here"), edit));
        }
        let is_nested = word == kw(s::FN) || word == kw(s::TYPE);
        let open = crate::around::opener(g, q);
        let is_in_block = g.tok(open).kind() == k::LC;
        if !is_nested || !is_in_block {
            return found;
        }
        // Only what an impl or trait holds sees its lifetimes.
        let words = spans::head_words(g, open);
        if !words.contains(&kw(s::IMPL)) && !words.contains(&kw(s::TRAIT)) || words.contains(&kw(s::FN)) {
            return found;
        }
        q = open;
    }
}

/// Does the `impl` at `q` begin an item?
fn begins_item(g: &G, q: u32) -> bool {
    matches!(g.tok(q - 1).kind(), k::RC | k::LC | k::SEMI | k::RB | k::EOF) || g.tok(q - 1) == kw(s::UNSAFE)
}

/// Traits that can be derived.
const DERIVABLE: [&str; 9] = ["Copy", "Clone", "PartialEq", "PartialOrd", "Eq", "Ord", "Hash", "Debug", "Default"];

/// `#[derive(..)]` for a type of this program all fields of which have the trait.
pub fn derived(g: &G, unmet: &Unmet) -> Option<Remark> {
    let name = g.name(g.traits[unmet.tr].name);
    let me = unmet.me?;
    if !g.in_lib(g.traits[unmet.tr].module) || !DERIVABLE.contains(&name) {
        return None;
    }
    let adt = g.adt(me).filter(|adt| adt.is_written() && mods(me) == 0)?;
    let is_own = g.own_adts().any(|i| g.adts[i].tok == adt.tok);
    if !is_own || g.old_spot(adt.tok).is_some() || !unmet.args.is_empty() || name == "Default" && adt.is_enum() {
        return None;
    }
    let of_fields = g.all_fields(me);
    let holds = |ty: Ty| {
        let args = if g.traits[unmet.tr].np == 1 {
            ty
        } else {
            g.intern_tuple(&[ty, ty])
        };
        !ty.is_local() && !g.hasp(ty) && g.holds(unmet.tr.into(), args, 0)
    };
    if !of_fields.iter().all(|field| holds(field.2)) {
        return None;
    }
    let head = attr::head_of(g, adt.tok);
    let text = format!("consider annotating `{}` with `#[derive({name})]`", unmet.name);
    Some(guess(text, Edit::before(head, format!("#[derive({name})]\n"))))
}

/// How the traits of the library are written with their path that programs use most.
const PATHS: [(&str, &str); 9] = [
    ("marker", "Copy Send Sync Unpin Sized"),
    ("clone", "Clone"),
    ("fmt", "Debug Display Write LowerHex UpperHex Binary Octal Pointer LowerExp UpperExp"),
    ("cmp", "PartialEq Eq PartialOrd Ord"),
    ("hash", "Hash Hasher"),
    ("default", "Default"),
    (
        "ops",
        "Add Sub Mul Div Rem Neg Not Deref DerefMut Index IndexMut AddAssign SubAssign MulAssign \
         DivAssign RemAssign Shl Shr BitAnd BitOr BitXor ShlAssign ShrAssign BitAndAssign BitOrAssign BitXorAssign \
         Fn FnMut FnOnce Drop",
    ),
    ("iter", "Iterator IntoIterator DoubleEndedIterator ExactSizeIterator Extend FromIterator Sum"),
    ("convert", "From Into TryFrom TryInto AsRef AsMut"),
];

/// The trait with its path, `std::clone::Clone`, and its arguments.
fn whole_name(g: &G, unmet: &Unmet) -> Option<String> {
    let of = &g.traits[unmet.tr];
    let name = g.name(of.name);
    let path = if g.in_lib(of.module) {
        let is_there = |list: &str| list.split(' ').any(|one| one == name);
        let module = PATHS.iter().find(|x| is_there(x.1))?.0;
        format!("std::{module}::{name}")
    } else {
        g.item_path(of.module, of.tok, of.name).split_once("::")?.1.to_string()
    };
    Some(if unmet.args.is_empty() {
        path
    } else {
        format!("{path}<{}>", unmet.args.join(", "))
    })
}

/// A bound for the type parameter that does not implement the trait.
fn restricted(g: &G, tok: u32, unmet: &Unmet) -> Option<Remark> {
    let name = with_names(g, &unmet.name, tok);
    if !unmet.name.starts_with(PARAM) || !name.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric()) {
        return None;
    }
    let args = unmet.args.iter().map(|arg| with_names(g, arg, tok)).collect();
    let bound = whole_name(g, &Unmet { args, ..unmet.clone() })?;
    let of = g.name(g.traits[unmet.tr].name);
    if name == "Self" {
        return None;
    }
    restricting(g, tok, &name, &bound, of)
}

/// A bound for the type parameter `name` with the trait of an operator, of whose operands both are of this type.
pub fn restricted_operand(g: &G, tok: u32, tr: TraitId, name: &str) -> Option<Remark> {
    let gives_same = !matches!(g.name(g.traits[tr].name), "PartialEq" | "PartialOrd")
        && !g.name(g.traits[tr].name).ends_with("Assign");
    let args = if gives_same {
        vec![format!("Output = {name}")]
    } else {
        vec![]
    };
    restricted(
        g,
        tok,
        &Unmet {
            tr,
            of: g.name(g.traits[tr].name).into(),
            me: None,
            name: name.into(),
            args,
            asked: tr,
            is_formatted: false,
            within: None,
            borrowed: None,
            chain: vec![],
            told: None,
            argument: None,
        },
    )
}

/// `T: 'static`
fn outliving(g: &G, tok: u32, name: &str) -> Option<Remark> {
    let (edit, _) = with_bound(g, tok, name, "'static")?;
    Some(guess("consider adding an explicit lifetime bound".into(), edit))
}

/// The change that gives the type parameter `name` one more bound, and whether that is its first one.
fn with_bound(g: &G, tok: u32, name: &str, bound: &str) -> Option<(Edit, bool)> {
    let (item, param) = declaring(g, tok, name)?;
    let bounds = all_bounds(g, item, param);
    if let Some(last) = bounds {
        return Some((Edit::behind(last, format!(" + {bound}")), false));
    }
    if let Some(end) = end_of_where(g, item) {
        let with = format!(", {name}: {bound}");
        let edit = if g.tok(end) == k::COMMA {
            Edit { from: end, to: end + 1, is_behind: false, with }
        } else {
            Edit::behind(end, with)
        };
        return Some((edit, false));
    }
    if g.tok(param + 1) == k::EQ {
        let end = end_of_head(g, item);
        return Some((Edit::behind(end - 1, format!(" where {name}: {bound}")), false));
    }
    let edit = if g.tok(param + 1) == k::COLON {
        Edit::behind(param + 1, format!(" {bound}"))
    } else {
        Edit::behind(param, format!(": {bound}"))
    };
    Some((edit, true))
}

/// The proposal to give the type parameter `name` the bound `bound` with trait `of`.
pub fn restricting(g: &G, tok: u32, name: &str, bound: &str, of: &str) -> Option<Remark> {
    let (edit, is_first) = with_bound(g, tok, name, bound)?;
    let further = if is_first { "" } else { "further " };
    Some(help(format!("consider {further}restricting type parameter `{name}` with trait `{of}`"), edit))
}

/// `bounds` behind the `where` of the fn whose name is at `item`, or with one.
pub fn with_where(g: &G, item: u32, bounds: &str) -> Edit {
    let end = end_of_head(g, item);
    let has_where = (item..end).any(|q| g.tok(q) == kw(s::WHERE));
    if !has_where {
        Edit::behind(end - 1, format!(" where {bounds}"))
    } else if g.tok(end - 1) == k::COMMA {
        Edit::behind(end - 1, format!(" {bounds}"))
    } else {
        Edit::behind(end - 1, format!(", {bounds}"))
    }
}

/// How the type parameter `name`, or the trait around if it is `Self`, gets one of `bounds`: what is done then, and the
/// changes for each of them.
pub fn ways_to_bound(g: &G, tok: u32, name: &str, bounds: &[String]) -> Option<(String, Vec<Vec<Edit>>)> {
    let restrict = format!("restrict type parameter `{name}` with");
    if name == "Self" {
        let mut open = crate::around::opener(g, tok);
        let word = loop {
            if g.tok(open).kind() == k::EOF {
                return None;
            }
            let count = spans::head_words(g, open).iter().position(|word| *word == kw(s::TRAIT));
            if g.tok(open).kind() == k::LC && count.is_some() {
                break open - 1 - count? as u32;
            }
            open = crate::around::opener(g, open);
        };
        let mut end = word + 2;
        if g.tok(end) == k::LT {
            end = g.skip_angles(end);
        }
        let has_bounds = g.tok(end) == k::COLON;
        // The bounds go to the `where` or the `{`.
        let last = (end..open).find(|q| g.tok(*q) == kw(s::WHERE)).unwrap_or(open) - 1;
        let (sign, article) = if has_bounds { (" +", "another") } else { (":", "a") };
        let edit = |bound: &String| vec![Edit::behind(last, format!("{sign} {bound}"))];
        return Some((format!("add {article} supertrait for"), bounds.iter().map(edit).collect()));
    }
    if name.starts_with("impl ") {
        let place = crate::around::declared_param(g, tok, name)?;
        let last = g.skip_ty(place.tok) - 1;
        let edit = |bound: &String| vec![Edit::behind(last, format!(" + {bound}"))];
        return Some((restrict, bounds.iter().map(edit).collect()));
    }
    let edits: Option<Vec<_>> = bounds
        .iter()
        .map(|bound| Some(vec![with_bound(g, tok, name, bound)?.0]))
        .collect();
    Some((restrict, edits?))
}

/// Where the type parameter `name` is declared that is in scope at `tok`.
pub fn declaration_of(g: &G, tok: u32, name: &str) -> Option<u32> {
    declaring(g, tok, name).map(|found| found.1)
}

/// The item around `tok` that has this type parameter: the token before the list of its parameters, and the parameter.
fn declaring(g: &G, tok: u32, name: &str) -> Option<(u32, u32)> {
    let mut q = tok;
    loop {
        q -= 1;
        let word = g.tok(q);
        match word.kind() {
            k::RP | k::RB | k::RC => {
                q = attr::open_of(g, q);
                continue;
            }
            k::EOF => return None,
            _ => {}
        }
        let is_item = [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::TYPE]
            .iter()
            .any(|item| word == kw(*item))
            || word == UNI && g.tok(q + 1).kind() == k::IDENT;
        let item = if is_item {
            q + 1
        } else if word == kw(s::IMPL) && begins_item(g, q) {
            q
        } else {
            continue;
        };
        if g.tok(item + 1) != k::LT {
            continue;
        }
        let params = spans::list(g, item + 2, g.skip_angles(item + 1) - 1);
        let is_it = |q: &&u32| g.tok(**q).kind() == k::IDENT && g.name(g.tok(**q).payload()) == name;
        if let Some(param) = params.iter().find(is_it) {
            return Some((item, *param));
        }
    }
}

/// The last token of the last bound that the parameter has in the list or behind `where`.
fn all_bounds(g: &G, item: u32, param: u32) -> Option<u32> {
    let end = end_of_head(g, item);
    let is_bound = |q: &u32| {
        let begins = matches!(g.tok(*q), k::COLON | k::PLUS) && !matches!(g.tok(*q + 1), k::COLON | k::COMMA | k::GT);
        begins && bounded_name(g, *q + 1) == Some(g.tok(param).payload())
    };
    // Of the list, and else of the first line behind `where`.
    let list = g.skip_angles(item + 1);
    let within = |from: u32, to: u32| (from..to).filter(is_bound).last();
    let of_list = within(param, list);
    let sign = of_list.or_else(|| {
        let place = (list..end).find(|q| g.tok(*q) == kw(s::WHERE))?;
        within(place, end)
    })?;
    let is_open = g.tok(sign + 1).kind() == k::LP;
    let behind = if is_open {
        g.behind_tree(sign + 1)
    } else {
        g.skip_ty(sign + 1)
    };
    Some(behind - 1)
}

/// Where the `{` or `;` of the item is.
fn end_of_head(g: &G, item: u32) -> u32 {
    let mut q = item + 1;
    while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
        q = if g.tok(q) == k::LT {
            g.skip_angles(q)
        } else {
            g.behind_tree(q)
        };
    }
    q
}

/// The last token behind `where`, if there is one with something behind it.
fn end_of_where(g: &G, item: u32) -> Option<u32> {
    let end = end_of_head(g, item);
    let word = (item..end).find(|q| g.tok(*q) == kw(s::WHERE))?;
    (word + 1 < end).then_some(end - 1)
}
