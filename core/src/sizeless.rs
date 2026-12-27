//! What is said of a type without a size, by the role that it or its value has where it stands: rustc marks and
//! proposes something else for a variable, a field, a parameter or a static. The words are those of
//! `note_obligation_cause_code` of rustc (MIT or Apache-2.0). Only for errors.
use crate::fail::{unless_wrong, Applicability, Edit, Labelled, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use crate::spans;

const FIRST_LINE: &str = "the size for values of type `";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Struct,
    Enum,
    Union,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Role {
    /// The variable whose name or pattern is at `pattern`, with the first token of its type if that is written.
    Variable {
        pattern: u32,
        ty: Option<u32>,
    },
    /// The type at `ty` of a parameter of a fn.
    Parameter {
        ty: u32,
    },
    Result,
    Field {
        ty: u32,
        of: Kind,
    },
    /// That whose first word is at `head` and whose type is at `ty`.
    Static {
        head: u32,
        ty: u32,
    },
    Constant,
    /// `*a`, whose `*` is at `star`.
    Deref {
        star: u32,
    },
}

/// Is `msg` the first line of an error about a type without a size?
fn is_it(msg: &str) -> bool {
    msg.starts_with(FIRST_LINE) && msg.ends_with("cannot be known at compilation time")
}

/// The token to mark for such an error at `q`.
#[cold]
pub fn place(g: &G, msg: &str, q: u32) -> u32 {
    if !is_it(msg) {
        return q;
    }
    match role(g, q) {
        Some(Role::Variable { pattern, .. }) => pattern,
        Some(Role::Static { head, .. }) => head,
        Some(Role::Deref { star }) => star,
        _ => q,
    }
}

/// How far the mark goes that begins at `place`.
#[cold]
pub fn extent(g: &G, msg: &str, place: u32) -> Option<Extent> {
    if !is_it(msg) {
        return None;
    }
    match role(g, place)? {
        Role::Variable { .. } => Some(Extent::Pattern),
        Role::Static { ty, .. } => Some(Extent::UpTo(spans::end_of_type(g, ty))),
        Role::Deref { .. } => Some(Extent::Operand),
        _ => None,
    }
}

/// The role of what is marked at `q`, or was before `place` chose what is. None too if the text around it is wrong.
fn role(g: &G, q: u32) -> Option<Role> {
    unless_wrong(|| role_by_text(g, q)).flatten()
}

fn role_by_text(g: &G, q: u32) -> Option<Role> {
    if q < 3 || q >= crate::X0 {
        return None;
    }
    let before = g.tok(q - 1);
    if g.tok(q) == kw(s::STATIC) || g.tok(q) == kw(s::PUB) {
        return of_static(g, q);
    }
    if before == kw(s::LET) || before == kw(s::MUT) && g.tok(q - 2) == kw(s::LET) {
        return Some(of_let(g, q));
    }
    if let Some(pattern) = variable_of_value(g, q) {
        return Some(of_let(g, pattern));
    }
    if g.tok(q) == k::STAR && !spans::ends_operand(before) {
        return Some(Role::Deref { star: q });
    }
    if before == k::STAR && !spans::ends_operand(g.tok(q - 2)) && spans::in_body(g, q) {
        return Some(Role::Deref { star: q - 1 });
    }
    if before == k::ARROW {
        return Some(Role::Result);
    }
    of_type(g, q)
}

/// The pattern of the `let` whose first value is all that begins with `*` at `q` or before it, or ends with the bracket
/// there.
fn variable_of_value(g: &G, q: u32) -> Option<u32> {
    let start = if matches!(g.tok(q).kind(), k::RB | k::RP) {
        spans::primary_start(g, q + 1)
    } else if g.tok(q) == k::STAR {
        q
    } else if g.tok(q - 1) == k::STAR {
        q - 1
    } else {
        return None;
    };
    let is_first = g.tok(start - 1) == k::EQ && g.tok(g.skip_expr(start)).kind() == k::SEMI;
    let word = (start.saturating_sub(64)..start)
        .rev()
        .take_while(|q| !matches!(g.tok(*q).kind(), k::SEMI | k::LC | k::RC | k::EOF))
        .find(|q| g.tok(*q) == kw(s::LET))?;
    is_first.then_some(word + 1)
}

fn of_static(g: &G, head: u32) -> Option<Role> {
    let mut word = head;
    while g.tok(word) == kw(s::PUB) || g.tok(word).kind() == k::LP {
        word = g.behind_tree(word);
    }
    if g.tok(word) != kw(s::STATIC) {
        return None;
    }
    let name = word + 1 + u32::from(g.tok(word + 1) == kw(s::MUT));
    (g.tok(name + 1) == k::COLON).then_some(Role::Static { head, ty: name + 2 })
}

/// Of the variable whose pattern is at `pattern`, behind `let`.
fn of_let(g: &G, pattern: u32) -> Role {
    let end = g.skip_alts(pattern);
    Role::Variable { pattern, ty: (g.tok(end) == k::COLON).then_some(end + 1) }
}

/// Of the type at `q`, by what is before it.
fn of_type(g: &G, q: u32) -> Option<Role> {
    let is_named = g.tok(q - 1) == k::COLON;
    if is_named {
        let name = q - 2;
        let is_mutable = g.tok(name - 1) == kw(s::MUT);
        let word = name - 1 - u32::from(is_mutable);
        if g.tok(word) == kw(s::LET) {
            return Some(Role::Variable { pattern: name, ty: Some(q) });
        }
        if g.tok(word) == kw(s::STATIC) {
            return Some(Role::Static { head: crate::attr::head_of(g, word), ty: q });
        }
        if g.tok(word) == kw(s::CONST) {
            return Some(Role::Constant);
        }
    }
    let open = crate::around::opener(g, q);
    let kind = |open: u32| {
        let words = spans::head_words(g, open);
        let kinds = [(s::STRUCT, Kind::Struct), (s::ENUM, Kind::Enum), (s::UNION, Kind::Union)];
        let found = kinds.iter().find(|(word, _)| words.contains(&kw(*word)));
        found.map(|(_, kind)| *kind)
    };
    let of_variant = |open: u32| {
        let around = crate::around::opener(g, open);
        (g.tok(around).kind() == k::LC && kind(around) == Some(Kind::Enum)).then_some(Kind::Enum)
    };
    if is_named && g.tok(open).kind() == k::LC {
        // `struct A { a: T }`, or `B { a: T }` in an enum.
        let of = of_variant(open).or_else(|| kind(open))?;
        return Some(Role::Field { ty: q, of });
    }
    if g.tok(open).kind() != k::LP {
        return None;
    }
    if is_named {
        let is_fn = g.tok(spans::generics_of(g, open) - 2) == kw(s::FN) || g.tok(open - 2) == kw(s::FN);
        return is_fn.then_some(Role::Parameter { ty: q });
    }
    let is_first = matches!(g.tok(q - 1).kind(), k::LP | k::COMMA) || g.tok(q - 1) == kw(s::PUB);
    let of = of_variant(open).or_else(|| kind(open)).filter(|_| is_first)?;
    Some(Role::Field { ty: q, of })
}

fn note(text: &str) -> Remark {
    Remark { level: "note", text: text.into(), ..Remark::default() }
}

fn help(text: &str, edits: Vec<Edit>) -> Remark {
    let ways = if edits.is_empty() { vec![] } else { vec![edits] };
    Remark {
        level: "help",
        text: text.into(),
        ways,
        applicability: Applicability::MachineApplicable,
        ..Remark::default()
    }
}

/// How far the field goes that begins at `at`, in a struct or enum of this program.
#[cold]
pub fn extent_of_field(g: &G, at: u32) -> Option<Extent> {
    let adts = g
        .own_adts()
        .map(|i| &g.adts[i])
        .filter(|adt| adt.is_written() && g.own(adt.tok));
    let mut fields = adts.flat_map(|adt| written_fields(g, adt));
    fields.find(|field| field.tok == at).map(|field| field.extent)
}

/// Where the fields of the struct or enum `adt` of this program are written, in their order.
#[cold]
pub fn written_fields(g: &G, adt: &Adt) -> Vec<Labelled> {
    let Some(open) = body_of(g, adt) else { return vec![] };
    let close = open + g.tok(open).payload();
    let fields_in = |open: u32| {
        let close = open + g.tok(open).payload();
        let starts = spans::list(g, open + 1, close);
        let ends: Vec<u32> = starts
            .iter()
            .skip(1)
            .map(|next| next - 1)
            .chain([end_of_list(g, close)])
            .collect();
        let field = |start: u32, end: u32| Labelled {
            tok: behind_attributes(g, start),
            extent: Extent::UpTo(end),
            label: String::new(),
        };
        starts
            .into_iter()
            .zip(ends)
            .map(|(start, end)| field(start, end))
            .collect::<Vec<_>>()
    };
    if !adt.is_enum() {
        return fields_in(open);
    }
    let lists = spans::list(g, open + 1, close)
        .into_iter()
        .map(|variant| behind_attributes(g, variant) + 1);
    let has_fields = |q: &u32| matches!(g.tok(*q).kind(), k::LP | k::LC);
    lists.filter(has_fields).flat_map(fields_in).collect()
}

/// The `{` or `(` of the fields or variants of `adt`.
fn body_of(g: &G, adt: &Adt) -> Option<u32> {
    let mut open = crate::attr::name_at(g, adt) + 1;
    if g.tok(open) == k::LT {
        open = g.skip_angles(open);
    }
    while !matches!(g.tok(open).kind(), k::LC | k::LP) {
        if matches!(g.tok(open).kind(), k::SEMI | k::EOF) {
            return None;
        }
        open = g.behind_tree(open);
    }
    Some(open)
}

/// The end of the last element of the list that ends at `close`: there may be a comma behind it.
fn end_of_list(g: &G, close: u32) -> u32 {
    close - u32::from(g.tok(close - 1) == k::COMMA)
}

fn behind_attributes(g: &G, mut start: u32) -> u32 {
    while g.tok(start) == k::HASH {
        start = g.behind_tree(start + 1);
    }
    start
}

/// The last field of struct `adt` of this program, as what a type without a size is needed for.
#[cold]
pub fn last_field(g: &G, adt: &Adt) -> Option<Labelled> {
    if !g.own(adt.tok) || adt.is_enum() {
        return None;
    }
    let last = written_fields(g, adt).pop()?;
    Some(Labelled { label: "required by this field".into(), ..last })
}

/// What rustc says below an error with the first line `msg` whose mark begins at `place`. `is_said`: it says itself
/// for what the trait `Sized` is not implemented.
#[cold]
pub fn remarks(g: &G, msg: &str, place: u32, is_said: bool) -> Vec<Remark> {
    let name = msg.strip_prefix(FIRST_LINE).and_then(|rest| rest.split('`').next());
    let Some(name) = name.filter(|_| is_it(msg)) else {
        return vec![];
    };
    let mut remarks = vec![];
    let is_param = crate::around::declared_param(g, place, name).is_some();
    if !is_said && !is_param && !name.starts_with('<') && name != "Self" {
        remarks.push(help(&format!("the trait `Sized` is not implemented for `{name}`"), vec![]));
    }
    let Some(role) = role(g, place) else { return remarks };
    match role {
        Role::Variable { ty: Some(ty), .. } => {
            remarks.push(help("consider borrowing here", vec![Edit::before(ty, "&")]));
            remarks.push(note("all local variables must have a statically known size"));
        }
        Role::Variable { pattern, ty: None } => {
            remarks.extend(unless_wrong(|| of_first_value(g, pattern)).flatten());
            remarks.push(note("all local variables must have a statically known size"));
        }
        Role::Parameter { ty } => {
            remarks.extend(of_parameter(g, ty));
            if crate::UNSTABLE.load(std::sync::atomic::Ordering::Relaxed) {
                remarks.push(help("unsized fn params are gated as an unstable feature", vec![]));
            }
        }
        Role::Result => remarks.push(note("the return type of a function must have a statically known size")),
        Role::Field { ty, of } => {
            remarks.push(note(match of {
                Kind::Struct => "only the last field of a struct may have a dynamically sized type",
                Kind::Union => "no field of a union may have a dynamically sized type",
                Kind::Enum => "no field of an enum variant may have a dynamically sized type",
            }));
            remarks.push(help("change the field's type to have a statically known size", vec![]));
            remarks.push(help("borrowed types always have a statically known size", vec![Edit::before(ty, "&")]));
            let boxed = vec![Edit::before(ty, "Box<"), Edit::behind(spans::end_of_type(g, ty) - 1, ">")];
            let text = "the `Box` type always has a statically known size and allocates its contents in the heap";
            remarks.push(help(text, boxed));
        }
        Role::Static { .. } | Role::Constant => {
            remarks.push(note("statics and constants must have a statically known size"))
        }
        Role::Deref { star } => remarks.extend(without_deref(g, star)),
    }
    remarks
}

/// Of a variable without a type, by the value that it gets.
fn of_first_value(g: &G, pattern: u32) -> Option<Remark> {
    let sign = g.skip_alts(pattern);
    let value = sign + 1;
    if g.tok(sign) != k::EQ {
        return None;
    }
    if g.tok(value) == k::STAR {
        return without_deref(g, value);
    }
    let last = g.skip_expr(value) - 1;
    let is_indexed = g.tok(last).kind() == k::RB && spans::ends_operand(g.tok(crate::attr::open_of(g, last) - 1));
    is_indexed.then(|| help("consider borrowing here", vec![Edit::before(value, "&")]))
}

fn without_deref(g: &G, star: u32) -> Option<Remark> {
    if g.tok(star + 1).kind() == k::STR {
        return None;
    }
    let text = "references are always `Sized`, even if they point to unsized data; consider not dereferencing the \
                expression";
    let edit = Edit { from: star, to: star + 1, is_behind: false, with: String::new() };
    Some(Remark { applicability: Applicability::MaybeIncorrect, ..help(text, vec![edit]) })
}

fn of_parameter(g: &G, ty: u32) -> Vec<Remark> {
    let borrowed = "function arguments must have a statically known size, borrowed types always have a known size";
    let first = g.tok(ty);
    if first == kw(s::DYN) {
        let end = spans::end_of_type(g, ty);
        let mut remarks = vec![];
        let is_free = spans::item_around(g, ty).is_none_or(|item| item == s::MOD || item == s::FN);
        if is_free {
            let edit = Edit { from: ty, to: ty + 1, is_behind: false, with: "impl".into() };
            let text = "you can use `impl Trait` as the argument type";
            remarks.push(Remark { applicability: Applicability::MaybeIncorrect, ..help(text, vec![edit]) });
        }
        let is_sum = (ty..end).any(|q| g.tok(q) == k::PLUS);
        let edits = if is_sum {
            vec![Edit::before(ty, "&("), Edit::behind(end - 1, ")")]
        } else {
            vec![Edit::before(ty, "&")]
        };
        remarks.push(help(borrowed, edits));
        return remarks;
    }
    let text = match first.kind() {
        k::LB => "function arguments must have a statically known size, borrowed slices always have a known size",
        // The first token of a type that is wrong is replaced.
        k::IDENT | k::PATH | k::KW | k::ODD => borrowed,
        _ => return vec![],
    };
    vec![help(text, vec![Edit::before(ty, "&")])]
}
