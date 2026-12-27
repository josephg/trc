//! What is said of a call of a macro none of whose rules fits: where the macro is, and what its rules expected there.
use super::*;
use crate::fail::{Labelled, Remark};
use crate::marks::Extent;

/// A step of a rule, by the numbers of both.
#[derive(Clone, Copy)]
pub struct Stuck {
    pub rule: usize,
    pub step: usize,
}

/// What stands at token `at` of the call.
#[cold]
pub fn given(g: &G, at: u32) -> String {
    let t = g.tok(at);
    if t.kind() == k::NTO {
        return format!("`{}` metavariable", g.frag_name(g.tok(at + t.payload()).payload()));
    }
    crate::wording::token(g, at)
}

/// `error` is that of the call of `m`.
#[cold]
pub fn explained(g: &G, error: CompileError, m: &Macro, stuck: Option<Stuck>) -> CompileError {
    let open = g.srcpos(m.open);
    // The text that the compiler itself brings along is not shown.
    let is_shown = g.cut(open).is_some_and(|cut| !cut.file.path.starts_with('<'));
    if !is_shown || !g.own(open) {
        return error;
    }
    let is_new = g.tok(m.open - 2) == kw(s::MACRO);
    let start = m.open - if is_new { 2 } else { 3 };
    // The list of `macro name(..) { .. }` belongs to the head.
    let end = if g.tok(m.open).kind() == k::LP && is_new {
        g.behind_tree(m.open)
    } else {
        m.open
    };
    let error = error.beside(start, Extent::UpTo(end), "when calling this macro");
    let Some(expected) = stuck.and_then(|stuck| guard(|| expected(g, m, stuck)).ok()) else {
        return error;
    };
    // What another macro has read as a whole is no token any more.
    let is_whole = error.msg.ends_with(" metavariable") && expected.text.contains(" match `");
    let error = error.remark(expected);
    if !is_whole {
        return error;
    }
    error
        .note("captured metavariables except for `:tt`, `:ident` and `:lifetime` cannot be compared to other tokens")
        .note(
            "see <https://doc.rust-lang.org/nightly/reference/macros-by-example.html\
             #forwarding-a-matched-fragment> for more information",
        )
        .help("try using `:tt` instead in the macro definition")
}

fn expected(g: &G, m: &Macro, stuck: Stuck) -> Remark {
    let open = nth_rule(g, m.open, stuck.rule);
    let mut steps = vec![];
    steps_of(g, open + 1, open + g.tok(open).payload(), &mut steps);
    let step = steps.get(stuck.step);
    let marked = |tok: u32, end: u32| vec![Labelled { tok, extent: Extent::UpTo(end), label: String::new() }];
    let (what, places) = match step {
        None => ("end of macro".to_string(), vec![]),
        Some(Step::Start) => ("sequence start".into(), vec![]),
        Some(Step::Again) => ("sequence end".into(), vec![]),
        Some(Step::Separator(tok)) => (crate::wording::token(g, *tok), vec![]),
        Some(Step::Token(tok)) => (crate::wording::token(g, *tok), marked(*tok, tok + 1)),
        Some(Step::Fragment(tok)) => {
            let name = |at: u32| g.tok_text(g.tok(at));
            (format!("meta-variable `${}:{}`", name(tok + 1), name(tok + 3)), marked(*tok, tok + 4))
        }
    };
    Remark {
        level: "note",
        text: format!("while trying to match {what}"),
        places,
        ..Remark::default()
    }
}

/// The bracket around the matcher of a rule of the macro whose rules are in the bracket at `open`.
fn nth_rule(g: &G, open: u32, number: usize) -> u32 {
    if g.tok(open).kind() == k::LP {
        // `macro name(..) { .. }`
        return open;
    }
    let mut rule = open + 1;
    for _ in 0..number {
        // `(..) => {..};`
        let separator = g.behind_tree(g.behind_tree(rule) + 1);
        rule = separator + 1;
    }
    rule
}

/// The steps of a matcher as `Def_::matcher` makes them, with their tokens.
enum Step {
    Token(u32),
    Fragment(u32),
    /// Of `$(..),*`: before it, at the separator, and behind that or the last token within.
    Start,
    Separator(u32),
    Again,
}

fn steps_of(g: &G, mut q: u32, end: u32, steps: &mut Vec<Step>) {
    while q < end {
        let t = g.tok(q);
        if t == odd::DOLLAR && g.tok(q + 1).kind() == k::LP {
            let close = q + 1 + g.tok(q + 1).payload();
            steps.push(Step::Start);
            steps_of(g, q + 2, close, steps);
            let has_separator = !matches!(g.tok(close + 1), k::STAR | k::PLUS | odd::QUEST);
            if has_separator {
                steps.push(Step::Separator(close + 1));
            }
            steps.push(Step::Again);
            q = close + 2 + u32::from(has_separator);
        } else if t == odd::DOLLAR && g.tok(q + 1) == kw(s::CRATE) {
            steps.push(Step::Token(q + 1));
            q += 2;
        } else if t == odd::DOLLAR {
            steps.push(Step::Fragment(q));
            q += 4;
        } else if matches!(t.kind(), k::LP | k::LB | k::LC) {
            steps.push(Step::Token(q));
            steps_of(g, q + 1, q + t.payload(), steps);
            q += t.payload();
            steps.push(Step::Token(q));
            q += 1;
        } else {
            steps.push(Step::Token(q));
            q += 1;
        }
    }
}
