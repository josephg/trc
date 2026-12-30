//! What is said of values that an operator, an index or a call cannot take.
use super::*;
use crate::fail::{unless_wrong, Applicability, Edit, Remark};
use crate::marks::Extent;

/// The traits of the operators from `*` on, and of `*=` and those behind it.
pub(super) const SIGNS: [La; 10] =
    [La::MUL, La::DIV, La::REM, La::ADD, La::SUB, La::SHL, La::SHR, La::BITAND, La::BITXOR, La::BITOR];
pub(super) const ASSIGNS: [La; 10] = [
    La::MUL_A,
    La::DIV_A,
    La::REM_A,
    La::ADD_A,
    La::SUB_A,
    La::SHL_A,
    La::SHR_A,
    La::BITAND_A,
    La::BITXOR_A,
    La::BITOR_A,
];

/// A type with this many references around it.
struct Lent {
    times: usize,
    inner: Ty,
}

/// The right operand of an operator that is of another type than the left one: where it begins, and the type that it
/// should have.
#[derive(Clone, Copy)]
pub struct Misfit {
    pub at: u32,
    pub wanted: Ty,
}

#[derive(PartialEq)]
enum Operator {
    OfIntegers,
    OfFloats,
}

impl Fx<'_> {
}

/// `e`, which says that the operator at `sign` does not take values of the types `left` and `right`: with those
/// beside them, and what could be done.
#[cold]
pub fn beside_operator(g: &G, e: CompileError, sign: u32, tr: TraitId, left: &str, right: &str) -> CompileError {
    unless_wrong(|| with_operands(g, e.clone(), sign, tr, left, right)).unwrap_or(e)
}

fn with_operands(g: &G, mut e: CompileError, sign: u32, tr: TraitId, left: &str, right: &str) -> CompileError {
    if sign >= crate::X0 || !crate::spans::ends_operand(g.tok(sign - 1)) {
        return e;
    }
    let start = crate::spans::left_operand(g, sign);
    let level = prec(g.tok(sign).kind());
    let mut end = g.skip_operand(sign + 1);
    while prec(g.tok(end).kind()) > level && g.tok(end).kind() == g.tok(end) {
        end = g.skip_operand(end + 1);
    }
    e = e
        .beside(start, Extent::UpTo(sign), left)
        .beside(sign + 1, Extent::UpTo(end), right);
    let help = |text: &str, way: Vec<Edit>| Remark {
        level: "help",
        text: text.into(),
        ways: vec![way],
        applicability: Applicability::MachineApplicable,
        ..Remark::default()
    };
    let owned = Edit::behind(sign - 1, ".to_owned()");
    if g.tok(sign) == k::PLUS && left == "&str" && right == "&str" {
        return e
            .label("`+` cannot be used to concatenate two `&str` strings")
            .note("string concatenation requires an owned `String` on the left")
            .remark(help("create an owned `String` from a string reference", vec![owned]));
    }
    if g.tok(sign) == k::PLUS && left == "&str" && right == "String" {
        let lent = Edit { from: sign + 1, to: sign + 1, is_behind: false, with: "&".into() };
        return e
            .label("`+` cannot be used to concatenate a `&str` with a `String`")
            .remark(help("create an owned `String` on the left and add a borrow on the right", vec![owned, lent]));
    }
    if let Some(e) = without_reference(g, &e, sign, left, start) {
        return e;
    }
    if left == right {
        if let Some(bound) = crate::helps::restricted_operand(g, sign, tr, left) {
            return e.remark(bound);
        }
    }
    // A type of this program could have the trait.
    let is_own = |a: &&Adt| g.name(a.name) == left && g.mine(a.tok);
    let Some(a) = g.own_adts().map(|i| &g.adts[i]).find(is_own) else {
        return e;
    };
    let of_other = if left == right {
        String::new()
    } else {
        format!("<{right}>")
    };
    with_missing_impl(g, e, tr, a, &of_other)
}

/// `e` with what says that the type `a` of this program could have an impl of `tr`, one for an operator.
#[cold]
pub fn with_missing_impl(g: &G, mut e: CompileError, tr: TraitId, a: &Adt, of_other: &str) -> CompileError {
    let (name, left) = (g.name(g.traits[tr].name), g.name(a.name));
    let derived = match name {
        "PartialEq" => Some("PartialEq"),
        "PartialOrd" => Some("PartialEq, PartialOrd"),
        _ => None,
    };
    let head = crate::attr::head_of(g, a.tok - 1);
    e = e.remark(might_be_missing(a, g, &format!("{name}{of_other}"), left));
    if derived.is_none() {
        e = e.remark(must_be_implemented(g, tr));
    }
    if let Some(derived) = derived {
        let attribute = Edit { from: head, to: head, is_behind: false, with: format!("#[derive({derived})]\n") };
        let text = format!("consider annotating `{left}` with `#[derive({derived})]`");
        let (ways, applicability) = (vec![vec![attribute]], Applicability::MaybeIncorrect);
        e = e.remark(Remark { level: "help", text, ways, applicability, ..Remark::default() });
    }
    e
}

/// `e` with the proposal to go through the reference that `left` is, if a number is behind it.
fn without_reference(g: &G, e: &CompileError, sign: u32, left: &str, start: u32) -> Option<CompileError> {
    let behind = |name: &str| name.strip_prefix("&mut ").or(name.strip_prefix('&')).map(String::from);
    let inner = behind(left)?;
    let number = behind(&inner).unwrap_or_else(|| inner.clone());
    let numbers = [
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f16", "f32", "f64",
        "f128",
    ];
    if !numbers.contains(&&number[..]) {
        return None;
    }
    let sign = g.tok_text(g.tok(sign));
    let text = format!("`{sign}` can be used on `{inner}` if you dereference the left-hand side");
    let ways = vec![vec![Edit::before(start, "*")]];
    let applicability = Applicability::MachineApplicable;
    Some(
        e.clone()
            .remark(Remark { level: "help", text, ways, applicability, ..Remark::default() }),
    )
}

/// `e` says that `a += b` at its token is not possible for a value of the type called `left`.
#[cold]
pub fn beside_assignment(g: &G, e: CompileError, tr: TraitId, left: &str) -> CompileError {
    let with_places = || {
        let start = e.tok;
        let sign = (start..).find(|q| (k::MULEQ..=k::OREQ).contains(&g.tok(*q)))?;
        let text = g.tok_text(g.tok(sign));
        let end = crate::marks::behind(g, sign + 1, Extent::Expr, "");
        let whole = e.clone().unlabelled().marking(Extent::UpTo(end));
        let label = format!("cannot use `{text}` on type `{left}`");
        let marked = whole.beside(start, Extent::UpTo(sign), label);
        if let Some(e) = without_reference(g, &marked, sign, left, start) {
            return Some(e);
        }
        let is_own = |a: &&Adt| g.name(a.name) == left && g.mine(a.tok);
        let own = crate::around::own_adts(g).find(is_own);
        Some(match own {
            Some(own) => {
                let name = g.name(g.traits[tr].name);
                marked
                    .remark(might_be_missing(own, g, name, left))
                    .remark(must_be_implemented(g, tr))
            }
            None => marked,
        })
    };
    let known = (e.tok < crate::X0).then(|| unless_wrong(with_places).flatten()).flatten();
    known.unwrap_or(e)
}

/// The type `a` of this program, called `name`, could have the trait `of`.
fn might_be_missing(a: &Adt, g: &G, of: &str, name: &str) -> Remark {
    let place = crate::fail::Labelled {
        tok: crate::attr::head_of(g, a.tok - 1),
        extent: Extent::NameOfItem,
        label: format!("must implement `{of}`"),
    };
    let text = format!("an implementation of `{of}` might be missing for `{name}`");
    Remark { level: "note", text, places: vec![place], ..Remark::default() }
}

/// Where the trait `tr` is, which the type at hand has not.
fn must_be_implemented(g: &G, tr: TraitId) -> Remark {
    let of = &g.traits[tr];
    let word = (1..of.tok).rev().find(|q| g.tok(*q) == kw(s::TRAIT));
    let place = word.map(|word| crate::fail::Labelled {
        tok: crate::attr::head_of(g, word),
        extent: Extent::Definition,
        label: String::new(),
    });
    let text = format!("the trait `{}` must be implemented", g.name(of.name));
    Remark { level: "note", text, places: place.into_iter().collect(), ..Remark::default() }
}

/// The operators with two operands between these tokens that are in no bracket.
fn signs(g: &G, from: u32, to: u32) -> Vec<u32> {
    let mut found = vec![];
    let mut q = from;
    while q < to {
        // The `<` of a type is none.
        if g.tok(q) == kw(s::AS) {
            q = g.skip_ty(q + 1);
        } else if g.tok(q) == k::PATH && g.tok(q + 1) == k::LT {
            q = g.skip_angles(q + 1);
        }
        let is_sign = crate::wording::operator(g, g.tok(q)).is_some() || matches!(g.tok(q), k::ANDAND | k::OROR);
        if q > from && q < to && is_sign && crate::spans::ends_operand(g.tok(q - 1)) {
            found.push(q);
        }
        q = g.behind_tree(q);
    }
    found
}

/// When something is told of an operation, among what is told of its operands.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Turn {
    /// It is about nothing else than the place where it is.
    Here,
    /// The whole is of another type than wanted.
    Whole,
    /// No impl takes these operands. rustc looks for one only behind what is wrong with the types.
    NoImpl,
}

/// The last operand of the operation that `e` is about, and whether it is told before or behind what is told of that.
#[cold]
pub fn turn(g: &G, e: &CompileError) -> Option<(u32, Turn)> {
    let at = Written::at(e.tok).token()?;
    let is_sign = |q: u32| crate::wording::operator(g, g.tok(q)).is_some() && crate::spans::ends_operand(g.tok(q - 1));
    let more = e.more.as_ref()?;
    // What `assert_eq!` compares is told at its call.
    let is_asserted = || crate::invocation::name_of_call(g, at).is_some_and(|name| name.contains("assert_"));
    if more.unmet.is_some() && at < crate::X0 && is_asserted() {
        return Some((at, Turn::NoImpl));
    }
    if more.unmet.is_some() && is_sign(at) {
        let is_comparison = matches!(g.tok(at), k::EQEQ | k::NE | k::LT | k::GT | k::LE | k::GE);
        let is_literal = matches!(g.tok(at + 1).kind(), k::INT..=k::BSTR);
        return (!(is_comparison && is_literal)).then_some((at + 1, Turn::NoImpl));
    }
    if more.wanted.is_none() {
        return None;
    }
    let end = crate::marks::behind(g, at, Extent::Expr, "");
    let sign = signs(g, at, end).last().copied();
    Some((sign? + 1, Turn::Whole))
}
