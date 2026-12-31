//! What may go on with a type, a value or a pattern that has just ended: `rustc` lists all that it has looked for in
//! "expected one of ..", and that depends on how the thing before it ends.
use crate::fail::{Applicability, CompileError, Edit, InText, Labelled, Remark, Why};
use crate::glob::G;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;

/// What ends before the token where something is missing.
#[derive(Clone, Copy, PartialEq)]
pub enum Ended {
    Type,
    /// The bounds of a parameter or an associated type.
    Bounds,
    Value,
    Pattern,
    /// `A`, `A(u8)` or `A = 1` in an `enum`.
    Variant,
    /// A path in a `use`.
    Import,
    /// Something that nothing goes on with.
    Whole,
}

/// Where the path begins whose last token is before `q`.
pub fn path_start(g: &G, q: u32) -> u32 {
    let mut p = q;
    loop {
        p -= 1;
        if matches!(g.tok(p).kind(), k::GT | k::SHR) {
            p = crate::spans::open_angle(g, p);
            if g.tok(p - 1) != k::PATH {
                // `Vec<u8>` without `::`.
                p -= 1;
            }
        }
        if g.tok(p) != k::PATH {
            if g.tok(p - 1) != k::PATH {
                return p;
            }
            p -= 1;
        }
    }
}

fn behind_type(g: &G, q: u32, is_bound: bool) -> Vec<&'static str> {
    let last = g.tok(q - 1);
    if last.kind() == k::RP {
        let before = g.tok(crate::attr::open_of(g, q - 1) - 1);
        return match before.kind() {
            k::IDENT => vec!["`+`", "`->`", "`::`"],
            _ if before == kw(s::FN) => vec!["`->`"],
            _ => vec![],
        };
    }
    let is_name = last.kind() == k::IDENT || last == kw(s::SELFTY);
    if !is_name && !matches!(last.kind(), k::GT | k::SHR) {
        return vec![];
    }
    let start = path_start(g, q);
    let before = g.tok(start - 1);
    let is_result = before == k::ARROW && g.tok(crate::attr::open_of(g, start - 2) - 1) == kw(s::FN);
    let is_object = before == kw(s::DYN) || before == kw(s::IMPL) || before == k::PLUS;
    // `&A + B` and `fn() -> A + B` are no types.
    let is_part = is_result
        || matches!(before.kind(), k::AND | k::ANDAND | k::LIFE)
        || [s::MUT, s::CONST, s::AS].iter().any(|word| before == kw(*word));
    let mut may = vec!["`::`"];
    if !is_bound && !is_object {
        may.push("`!`");
    }
    if !is_part {
        may.push("`+`");
    }
    if is_name {
        may.extend(["`(`", "`<`"]);
    }
    may
}

fn behind_value(g: &G, q: u32) -> Vec<&'static str> {
    let last = g.tok(q - 1);
    let is_name = last.kind() == k::IDENT || last == kw(s::SELF);
    if is_name && g.tok(path_start(g, q) - 1) == kw(s::AS) {
        return [&["`.`", "`?`"], &behind_type(g, q, false)[..]].concat();
    }
    let is_field = is_name && g.tok(q - 2) == k::DOT;
    let mut may = vec!["`.`", "`?`", "an operator"];
    if is_field {
        may.extend(["`(`", "`::`"]);
    } else if is_name || last == k::GT {
        may.extend(["`!`", "`::`", "`{`"]);
    }
    may
}

fn behind_pattern(g: &G, q: u32) -> Vec<&'static str> {
    let last = g.tok(q - 1);
    let mut may = vec!["`if`", "`|`"];
    match last.kind() {
        k::IDENT if g.tok(q - 2) != k::PATH => may.push("`@`"),
        k::INT..=k::BSTR => may.extend(["`...`", "`..=`", "`..`"]),
        _ => {}
    }
    may
}

/// All that `rustc` looks for at `q`: `ends`, or more of what ends there.
pub fn all(g: &G, q: u32, ended: Ended, ends: &[&'static str]) -> Vec<&'static str> {
    let mut may = match ended {
        Ended::Type => behind_type(g, q, false),
        Ended::Bounds => behind_type(g, q, true),
        Ended::Value => behind_value(g, q),
        Ended::Pattern => behind_pattern(g, q),
        Ended::Variant if g.tok(q - 2) == k::EQ => behind_value(g, q),
        Ended::Variant if g.tok(q - 1).kind() == k::IDENT => vec!["`(`", "`=`", "`{`"],
        Ended::Variant => vec!["`=`"],
        Ended::Import if g.tok(q - 1).kind() == k::IDENT && g.tok(q - 2) != kw(s::AS) => vec!["`::`", "`as`"],
        Ended::Import | Ended::Whole => vec![],
    };
    may.extend(ends);
    may.sort_unstable();
    may.dedup();
    may
}

/// `may` as in "expected ..".
pub fn listed(may: &[&str]) -> String {
    match may {
        [] => String::new(),
        [one] => one.to_string(),
        [one, other] => format!("one of {one} or {other}"),
        [others @ .., last] => format!("one of {}, or {last}", others.join(", ")),
    }
}

/// The same beside the place: a long list is only counted there.
pub fn label(may: &[&str]) -> String {
    if may.len() > 6 {
        format!("expected one of {} possible tokens", may.len())
    } else {
        format!("expected {}", listed(may))
    }
}

/// What stands at `q`, for a message.
pub fn found(g: &G, q: u32) -> String {
    let t = g.tok(q);
    if t.kind() == k::EOF {
        return "<eof>".into();
    }
    let (a, b) = (g.offset(q), g.offset(q + 1));
    let text = g.src.get(a..b.max(a)).map(String::from_utf8_lossy).unwrap_or_default();
    let text = text
        .split("//")
        .next()
        .unwrap_or("")
        .split("/*")
        .next()
        .unwrap_or("")
        .trim_end();
    let text: String = text.chars().take(40).collect();
    if t == kw(s::UNDERSCORE) {
        "reserved identifier `_`".into()
    } else if t.kind() == k::KW {
        format!("keyword `{text}`")
    } else {
        format!("`{text}`")
    }
}

/// The error that at `q` is none of `ends`, nor what goes on with the thing that ends there.
#[cold]
pub fn missing(g: &G, q: u32, ended: Ended, ends: &[&'static str]) -> CompileError {
    let may = all(g, q, ended, ends);
    let found = found(g, q);
    // The texts are not together yet. What is found is added when the error is told.
    let found = if found == "``" {
        String::new()
    } else {
        format!(", found {found}")
    };
    let e = CompileError::new(q, format!("expected {}{found}", listed(&may))).because(Why::Syntax);
    if g.place(q - 1).0 != g.place(q).0 {
        e.label("unexpected token").beside(q - 1, Extent::Behind, label(&may))
    } else {
        e.label(label(&may))
    }
}

/// `Some(...)`
#[cold]
pub fn three_dots(q: u32) -> CompileError {
    let edit = Edit { from: q, to: q + 2, is_behind: false, with: "..".into() };
    CompileError::new(q, "unexpected `...`")
        .because(Why::Syntax)
        .label("not a valid pattern")
        .marking(Extent::UpTo(q + 2))
        .remark(Remark {
            level: "help",
            text: "for a rest pattern, use `..` instead of `...`".into(),
            ways: vec![vec![edit]],
            applicability: Applicability::MachineApplicable,
            ..Remark::default()
        })
}

/// `m!()` as an item, whose bracket is at `open`, has no `;`.
#[cold]
pub fn call_without_semicolon(g: &G, open: u32) -> CompileError {
    let close = open + g.tok(open).payload();
    let way = |text: &str, way| Remark { level: "help", text: text.into(), ways: vec![way], ..Remark::default() };
    let change = |at: u32, with: &str| Edit { from: at, to: at + 1, is_behind: false, with: with.into() };
    let msg = "macros that expand to items must be delimited with braces or followed by a semicolon";
    CompileError::new(open, msg)
        .marking(Extent::Group)
        .unlabelled()
        .remark(way("change the delimiters to curly braces", vec![change(open, "{"), change(close, "}")]))
        .remark(way("add a semicolon", vec![Edit::behind(close, ";")]))
}

/// There is no `{` at `q`, but perhaps a statement that ends before `end`, which was meant to be in a block.
#[cold]
pub fn no_block(g: &G, q: u32, end: Option<u32>) -> CompileError {
    let e = CompileError::new(q, "expected `{`").because(Why::Syntax);
    let way = |text: &str, way| Remark { level: "help", text: text.into(), ways: vec![way], ..Remark::default() };
    if g.tok(q).kind() == k::IDENT && g.tok(q + 1).kind() == k::LC {
        let dot = Edit { from: q, to: q, is_behind: true, with: ".".into() };
        return e.remark(way("you might have meant to write a field access", vec![dot]));
    }
    let Some(mut end) = end else { return e };
    let is_known = matches!(g.tok(end).kind(), k::RC) || g.tok(end) == k::SEMI || g.tok(end) == kw(s::ELSE);
    if !is_known {
        return e;
    }
    // On a line of its own it has its `;` with it.
    if g.tok(end) == k::SEMI && g.place(q - 1).0 != g.place(q).0 {
        end += 1;
    }
    let open = Edit { from: q, to: q, is_behind: false, with: "{ ".into() };
    let braces = vec![open, Edit::behind(end - 1, " }")];
    e.remark(way("you might have meant to write this as part of a block", braces))
}

/// `e`, which misses the block at `q` behind the condition of the `if` at `head`.
#[cold]
pub fn of_condition(mut e: CompileError, head: u32, q: u32) -> CompileError {
    let condition = Labelled { tok: head + 1, extent: crate::marks::Extent::UpTo(q), label: String::new() };
    let note = Remark {
        level: "note",
        text: "the `if` expression is missing a block after this condition".into(),
        places: vec![condition],
        ..Remark::default()
    };
    e.more.get_or_insert_default().remarks.insert(0, note);
    e
}

/// Neither `,` nor `|` is at `q`, behind a parameter of a closure.
#[cold]
pub fn after_closure_parameter(g: &G, q: u32, has_type: bool) -> CompileError {
    let e = if has_type {
        missing(g, q, Ended::Type, &["`,`", "`|`"])
    } else if g.tok(q - 1).kind() == k::IDENT {
        missing(g, q, Ended::Whole, &["`,`", "`:`", "`@`", "`|`"])
    } else {
        missing(g, q, Ended::Whole, &["`,`", "`:`", "`|`"])
    };
    e.beside(q - 1, Extent::Behind, "help: missing `,`")
}

/// The closure at `start`, whose body begins at `body` and has no braces, ends before the `;` at `semi`; its statements
/// go on up to `after`.
#[cold]
pub fn open_body(g: &G, start: u32, body: u32, semi: u32, after: u32) -> CompileError {
    let place = |tok, extent, label: &str| Labelled { tok, extent, label: label.into() };
    let note = |text: &str, places| Remark { level: "note", text: text.into(), places, ..Remark::default() };
    let pipe = body - 1;
    let statement = vec![
        place(semi, Extent::Token, "this `;` turns the preceding closure into a statement"),
        place(body, Extent::UpTo(semi), "this expression is a statement because of the trailing semicolon"),
    ];
    let closure = vec![
        place(start, Extent::UpTo(semi), "this is the parsed closure..."),
        place(after, Extent::Token, "...but likely you meant the closure to end here"),
    ];
    let mut e = CompileError::new(pipe, "closure bodies that contain statements must be surrounded by braces")
        .unlabelled()
        .remark(note("statement found outside of a block", statement))
        .remark(note("the closure body may be incorrectly delimited", closure))
        .remark(Remark {
            level: "help",
            text: "try adding braces".into(),
            ways: vec![vec![Edit::behind(pipe, " {"), Edit::before(after, "}")]],
            applicability: Applicability::MaybeIncorrect,
            ..Remark::default()
        });
    let end = g.offset(after);
    let marked = InText { start: end, end: end + 1, primary: true, label: String::new() };
    e.more.get_or_insert_default().in_text.push(marked);
    e
}
