//! `-Z core=facts`: what each expression of a body is, a line for each, in the form that tests/facts/driver.rs has for
//! rustc. So a wrong type or callee is found in a program that compiles all the same.
//!
//!     e FILE FROM-TO ADJUSTMENTS TYPE    an expression, and what happens to its value unseen
//!     b FILE FROM TYPE                   a variable where it is named first
//!     c FILE FROM-TO FN(ARGUMENTS)       what a method, an operator or an index calls
//!     k FILE FROM-TO KIND CAPTURES       a closure
use super::declared::shown;
use super::*;
use std::fmt::Write as _;
use derust_body::code as lc;
use derust_body::facts::{Adjust, Facts, Span};
use derust_body::token::{Tok, NO_MARK};

fn letter(adjust: Adjust) -> char {
    match adjust {
        Adjust::Deref => 'D',
        Adjust::Overloaded { mutable: true } => 'O',
        Adjust::Overloaded { mutable: false } => 'o',
        Adjust::Ref => 'R',
        Adjust::RefMut => 'M',
        Adjust::RefTwoPhase => '2',
        Adjust::RawPointer => 'P',
        Adjust::Unsize => 'U',
        Adjust::FnPointer => 'F',
        Adjust::ClosurePointer => 'C',
        Adjust::ConstPointer => 'X',
        Adjust::UnsafePointer => 'u',
        Adjust::Never => 'N',
    }
}
/// Where a token of the source stands: the file, the offset in it and that behind the token.
fn place(g: &G, tok: Tok) -> Option<(&'static str, usize, usize)> {
    // What a macro got as an argument stands where it was written.
    let at = if tok.at < crate::load::X0 { tok.at } else { g.srcpos(tok.at) };
    let cut = g.cut(at).filter(|_| tok.mark == NO_MARK)?;
    let from = g.offset(at) - cut.file.s;
    Some((cut.file.path, from, from + g.text_len(at)))
}
fn places(g: &G, span: &Span) -> Option<String> {
    let ((file, from, _), (_, _, to)) = (place(g, span.first)?, place(g, span.last)?);
    Some(format!("{file} {from}-{to}"))
}
/// The lines of one body.
pub fn lines(g: &G, facts: &Facts, code: &lc::Code) -> String {
    let mut out = String::new();
    for (span, ty, adjusts) in &facts.exprs {
        let Some(at) = places(g, span) else { continue };
        let adjusts: String = adjusts.iter().map(|adjust| letter(*adjust)).collect();
        let adjusts = if adjusts.is_empty() { "-" } else { &adjusts };
        _ = writeln!(out, "e {at} {adjusts} {}", shown(g, *ty));
    }
    for (tok, ty) in &facts.binds {
        if let Some((file, from, _)) = place(g, *tok) {
            _ = writeln!(out, "b {file} {from} {}", shown(g, *ty));
        }
    }
    for (span, id, args) in &facts.calls {
        let Some(at) = places(g, span) else { continue };
        let callee = g.terms.make(Kind::Function(*id), &[]);
        let args: Vec<String> = args.iter().map(|ty| shown(g, *ty)).collect();
        _ = writeln!(out, "c {at} {}({})", shown(g, callee), args.join(", "));
    }
    for (span, id, _) in &facts.closures {
        let Some(at) = places(g, span) else { continue };
        let closure = &code.fns[id.index()];
        let kind = match closure.kind {
            Some(lc::ClosureKind::Fn) => "Fn",
            Some(lc::ClosureKind::FnMut) => "FnMut",
            _ => "FnOnce",
        };
        let mut captures: Vec<String> = closure.captures.iter().map(|capture| captured(g, code, capture)).collect();
        captures.sort();
        _ = writeln!(out, "k {at} {kind} {}", captures.join(" "));
    }
    out
}
fn captured(g: &G, code: &lc::Code, capture: &lc::Capture) -> String {
    let place = code.places[capture.place.index()];
    let by = match capture.by {
        lc::By::Ref => 'I',
        lc::By::Mut => 'M',
        lc::By::Move => 'v',
    };
    let name = code.locals[place.local.index()].name.map_or("?", |name| g.text_for_body(name));
    let mut said = format!("{by}{name}");
    for part in &code.projs[place.from as usize..][..place.len as usize] {
        _ = match part {
            lc::Proj::Deref => write!(said, ".*"),
            lc::Proj::Field { variant, field } => write!(said, ".{variant}:{field}"),
            _ => write!(said, ".?"),
        }
    }
    said
}
