//! What is said of values that an operator, an index or a call cannot take.
use super::*;
use crate::marks::Extent;



/// The right operand of an operator that is of another type than the left one: where it begins, and the type that it
/// should have.
#[derive(Clone, Copy)]
pub struct Misfit {
    pub at: u32,
    pub wanted: Ty,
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
