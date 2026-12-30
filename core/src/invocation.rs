//! Where a macro was called whose definition has the place of an error, and which one that is: as
//! `render_multispan_macro_backtrace` of rustc (MIT or Apache-2.0). Only for errors.
use crate::around::opener;
use crate::fail::Labelled;
use crate::glob::*;
use crate::lex::k;
use crate::lex::Token;
use crate::marks::Extent;

/// What is shown beside the token `at` of a macro's definition. `call`: the outermost macro that was called.
#[cold]
pub fn beside(g: &G, at: u32, call: u32) -> Vec<Labelled> {
    // Without a definition around it, `at` is an argument of the call.
    let (Some(name), Some(definition)) = (name_of_call(g, call), definition_around(g, at)) else {
        return vec![];
    };
    let mut start = call;
    while g.tok(start - 1) == k::PATH && matches!(g.tok(start - 2).kind(), k::IDENT | k::KW) {
        start -= 2;
    }
    let own_name = g.tok_text(g.tok(definition + 2));
    let is_same_line = g.place(definition).0 == g.place(at).0;
    // The line with the name says enough, unless another macro called this one.
    let (extent, label) = if is_same_line || own_name == name {
        (Extent::Line, String::new())
    } else {
        let outer = format!("which comes from the expansion of the macro `{name}`");
        (Extent::Item, format!("this error originates in the macro `{own_name}` {outer}"))
    };
    vec![
        Labelled { tok: start, extent: Extent::Call, label: "in this macro invocation".into() },
        Labelled { tok: definition, extent, label },
    ]
}

/// The call of a macro that `tok` begins, or else the innermost one that has it in its arguments; `tok` if there is
/// none.
pub fn call_around(g: &G, tok: u32) -> u32 {
    let mut open = tok;
    while name_of_call(g, tok).is_none() {
        open = opener(g, open);
        if open == 0 || matches!(g.tok(open).kind(), k::EOF) {
            return tok;
        }
        let is_name = |q: u32| matches!(g.tok(q).kind(), k::IDENT | k::MACID | k::KW);
        if g.tok(open - 1) == k::BANG && is_name(open - 2) {
            return open - 2;
        }
    }
    tok
}

/// Is `at` in the definition of the macro that is called at `call`?
pub fn is_written_in(g: &G, at: u32, call: u32) -> bool {
    let name = definition_around(g, at).map(|definition| g.tok_text(g.tok(definition + 2)).to_string());
    name.is_some() && name == name_of_call(g, call)
}

/// The name before the `!` of the call at `call`.
pub fn name_of_call(g: &G, call: u32) -> Option<String> {
    let mut q = call;
    while g.tok(q + 1) == k::PATH {
        q += 2;
    }
    (g.tok(q + 1) == k::BANG).then(|| g.tok_text(g.tok(q)).to_string())
}

/// The `macro_rules` around `at`.
fn definition_around(g: &G, at: u32) -> Option<u32> {
    let mut open = opener(g, at);
    while !matches!(g.tok(open).kind(), k::EOF) {
        if g.tok(open - 2) == k::BANG && g.tok_text(g.tok(open - 3)) == "macro_rules" {
            return Some(open - 3);
        }
        open = opener(g, open);
    }
    None
}
