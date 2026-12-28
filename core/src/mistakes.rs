//! What rustc says of a token that cannot stand where it does, if that is a mistake it knows: `a++`, `x or y`, a word
//! that is missing before an item. Looked up once the error is certain.
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::spans::{ends_operand, in_body};
use crate::wording::token;

/// The first line and the token for an error at token `q`, of which only `msg` is known: what was expected there.
#[cold]
pub fn known_mistake(g: &G, msg: &str, q: u32) -> Option<(String, u32)> {
    let expected = msg.strip_prefix("expected ").and_then(|what| what.split(", found ").next());
    let is_of_object =
        msg.starts_with("the size for values of type `dyn ") || msg.starts_with("the size for values of type `(dyn ");
    if is_of_object && q > 3 && q < crate::X0 && crate::helps::returning(g, q).is_some() {
        return Some(("return type cannot be a trait object without pointer indirection".into(), q));
    }
    if q > 3 && q != NONE && msg == "argument must be a string literal" && in_format(g, q) {
        return Some(("format argument must be a string literal".into(), q));
    }
    if msg.starts_with("missing generics for ") && q < crate::X0 {
        let mut end = q;
        while g.tok(end + 1) == k::PATH {
            end += 2;
        }
        // `Vec(u8)`
        if g.tok(end).kind() == k::IDENT && g.tok(end + 1).kind() == k::LP {
            return Some(("parenthesized type parameters may only be used with a `Fn` trait".into(), q));
        }
    }
    if q < 3 || q == NONE || expected.is_none() && !msg.starts_with("right curly brace") {
        return None;
    }
    let (word, next, before) = (g.tok(q), g.tok(q + 1), g.tok(q - 1));
    if word == kw(s::ELSE) && before.kind() == k::RC {
        return Some((format!("`{}...else` loops are not supported", loop_before(g, q)?), q));
    }
    let found = match expected? {
        "one of `,` or `)`" if word == k::COLON && before.kind() == k::RP && !in_body(g, q) => {
            ("patterns aren't allowed in methods without bodies", crate::attr::open_of(g, q - 1))
        }
        "expression" => match (word, next) {
            (k::HASH, k::BANG) => ("an inner attribute is not permitted in this context", q),
            (k::PLUS, _) if before == k::PLUS && g.offset(q) != g.offset(q - 1) + 1 => {
                ("leading `+` is not supported", q)
            }
            (k::PLUS, _) if before == k::PLUS && ends_operand(g.tok(q - 2)) => {
                ("Rust has no postfix increment operator", q - 1)
            }
            (k::PLUS, k::PLUS) => ("Rust has no prefix increment operator", q),
            _ if before == k::MINUS && g.tok(q - 2) == k::MINUS && ends_operand(g.tok(q - 3)) => {
                ("Rust has no postfix decrement operator", q - 2)
            }
            _ if word == kw(s::AWAIT) => ("incorrect use of `await`", q),
            _ if word == kw(s::LET) => ("expected expression, found `let` statement", q),
            _ => return None,
        },
        "identifier" if word == kw(s::ASYNC) && before == kw(s::CONST) => {
            ("functions cannot be both `const` and `async`", q - 1)
        }
        "identifier" if word == kw(s::UNDERSCORE) && before == kw(s::MUT) => {
            ("`mut` must be followed by a named binding", q - 1)
        }
        "item" => return no_item(g, q),
        "one of `,` or `}`" if word == crate::lex::half::DOT && before == k::DOT2 => {
            ("expected field pattern, found `...`", q - 1)
        }
        _ if ends_operand(before) && in_body(g, q) => match word {
            k::ARROW => ("`->` is not valid syntax for field accesses and method calls", q),
            _ if word == kw(s::MOVE) && is_word(g, q - 1, "async") => {
                ("`async move` blocks are only allowed in Rust 2018 or later", q - 1)
            }
            _ if word == kw(s::USE) && is_word(g, q - 1, "async") => {
                ("`async use` blocks are only allowed in Rust 2018 or later", q - 1)
            }
            _ if is_word(g, q, "or") => ("`or` is not a logical operator", q),
            _ if is_word(g, q, "and") => ("`and` is not a logical operator", q),
            _ => return None,
        },
        _ => return None,
    };
    Some((found.0.into(), found.1))
}

fn is_word(g: &G, q: u32, word: &str) -> bool {
    g.tok(q).kind() == k::IDENT && g.name(g.tok(q).payload()) == word
}

/// Is `q` in the arguments of a macro that takes a text with `{}`?
fn in_format(g: &G, q: u32) -> bool {
    let mut p = q - 1;
    while !matches!(g.tok(p).kind(), k::LP | k::LB | k::LC) {
        if matches!(g.tok(p).kind(), k::EOF | k::SEMI) || p < 3 {
            return false;
        }
        p = if matches!(g.tok(p).kind(), k::RP | k::RB | k::RC | k::NTC) {
            crate::attr::open_of(g, p)
        } else {
            p
        } - 1;
    }
    let name = if g.tok(p - 1) == k::BANG { p - 2 } else { p - 1 };
    let formats = ["panic", "print", "println", "eprint", "eprintln", "format", "write", "writeln", "todo"];
    matches!(g.tok(name).kind(), k::IDENT | k::MACID) && formats.contains(&g.name(g.tok(name).payload()))
}

/// Which loop ends before the `else` at `q`?
fn loop_before(g: &G, q: u32) -> Option<&'static str> {
    let mut p = crate::attr::open_of(g, q - 1);
    loop {
        p -= 1;
        match g.tok(p) {
            word if word == kw(s::FOR) => return Some("for"),
            word if word == kw(s::WHILE) => return Some("while"),
            word if word == kw(s::LOOP) => return Some("loop"),
            word if matches!(word.kind(), k::SEMI | k::LC | k::RC | k::EOF) => return None,
            word if matches!(word.kind(), k::RP | k::RB | k::NTC) => p = crate::attr::open_of(g, p),
            _ => {}
        }
    }
}

/// No item begins at `q`.
fn no_item(g: &G, mut q: u32) -> Option<(String, u32)> {
    if g.tok(q) == kw(s::PUB) {
        q += 1;
    }
    if g.tok(q).kind() == k::LP && g.tok(q - 1) == kw(s::PUB) {
        return Some(("incorrect visibility restriction".into(), q + 1));
    }
    if g.tok(q) == kw(s::CONST) && g.tok(q + 1).kind() == k::LC {
        return Some(("const block items are experimental".into(), q));
    }
    if g.tok(q).kind() != k::IDENT {
        return None;
    }
    let name = g.name(g.tok(q).payload());
    let keywords = ["fn", "struct", "enum", "static", "const", "mod", "use", "trait", "impl", "type", "pub", "unsafe"];
    if let Some(keyword) = keywords.iter().find(|word| name.eq_ignore_ascii_case(word)) {
        return Some((format!("keyword `{keyword}` is written in the wrong case"), q));
    }
    let public = g.tok(q - 1) == kw(s::PUB);
    if let Some(what) = missing_word(g, q, public) {
        return Some((format!("missing {what}"), q - public as u32));
    }
    let behind = g.tok(q + 1);
    let complete = matches!(behind, k::BANG | k::PATH) || behind.kind() == k::EOF;
    (!complete).then(|| (format!("expected one of `!` or `::`, found {}", token(g, q + 1)), q + 1))
}

/// The word that is missing before the name at `q`, and before what, as what follows tells.
fn missing_word(g: &G, q: u32, public: bool) -> Option<&'static str> {
    let mut p = q + 1;
    let generic = g.tok(p) == k::LT;
    if generic {
        p = g.skip_angles(p);
    }
    let either = "`fn` or `struct` for function or struct definition";
    match g.tok(p).kind() {
        k::LC if g.tok(p + 1).kind() == k::RC => Some("`enum` or `struct` for enum or struct definition"),
        k::LC if (2..4).any(|i| g.tok(p + i) == k::COLON) => Some("`struct` for struct definition"),
        k::LC => Some("`enum` for enum definition"),
        k::LP => {
            let method = (p + 1..p + 4).any(|q| g.tok(q) == kw(s::SELF));
            let behind = g.tok(p + g.tok(p).payload() + 1);
            Some(match behind.kind() {
                k::ARROW | k::LC if method => "`fn` for method definition",
                k::ARROW | k::LC => "`fn` for function definition",
                k::SEMI if public => "`struct` for struct definition",
                _ => either,
            })
        }
        _ if generic => Some(either),
        _ => None,
    }
}

/// What is said of the character at `at` in a file, for an error of the lexer.
#[cold]
pub fn in_text(src: &[u8], mut at: usize, msg: &str) -> (usize, String) {
    let place = at;
    if msg == "unknown character escape" && src[at] == b'\\' {
        at += 1;
    }
    let text = with_character(src, at, msg);
    // Of two brackets that do not fit the first is shown.
    (
        if msg == "mismatched closing bracket" {
            opening(src, at).unwrap_or(place)
        } else {
            at
        },
        text,
    )
}

/// The bracket before the closing one at `end` that has no other, as far as strings do not hide it.
fn opening(src: &[u8], end: usize) -> Option<usize> {
    let mut depth = 0;
    (0..end).rev().find(|at| {
        match src[*at] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' if depth == 0 => return true,
            b'(' | b'[' | b'{' => depth -= 1,
            _ => {}
        }
        false
    })
}

/// Where the character at `at` ends.
pub fn behind_character(src: &[u8], at: usize) -> usize {
    (at + 1..at + 5)
        .find(|n| src.get(*n).is_none_or(|b| b & 0xC0 != 0x80))
        .unwrap_or(at + 1)
}

fn with_character(src: &[u8], at: usize, msg: &str) -> String {
    let first = std::str::from_utf8(&src[at..behind_character(src, at)])
        .ok()
        .and_then(|text| text.chars().next());
    let Some(first) = first else { return msg.into() };
    let shown = if (' '..='~').contains(&first) {
        first.to_string()
    } else {
        first.escape_default().to_string()
    };
    match msg {
        "unknown start of token" | "unexpected character" => format!("unknown start of token: {shown}"),
        "unmatched closing bracket" | "unexpected closing delimiter" => {
            format!("unexpected closing delimiter: `{shown}`")
        }
        "mismatched closing bracket" => format!("mismatched closing delimiter: `{shown}`"),
        "unknown character escape" => {
            let quote = src[..at].iter().rposition(|b| matches!(b, b'"' | b'\'')).unwrap_or(0);
            let kind = if quote > 0 && src[quote - 1] == b'b' {
                "byte"
            } else {
                "character"
            };
            format!("unknown {kind} escape: `{shown}`")
        }
        "unknown literal prefix" => {
            let text = String::from_utf8_lossy(&src[at..src.len().min(at + 64)]);
            let word: String = text.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            format!("prefix `{word}` is unknown")
        }
        "unterminated string" => {
            let kind = if first == 'b' { " byte" } else { "" };
            format!("unterminated double quote{kind} string")
        }
        _ => msg.into(),
    }
}

/// For what in a signature or item the type at `q` is: `_` may not be there.
#[cold]
pub fn item_with(g: &G, q: u32) -> &'static str {
    let mut p = q;
    let (mut result, mut list) = (false, q);
    loop {
        p -= 1;
        let word = g.tok(p);
        match word.kind() {
            k::RP | k::RB | k::RC | k::NTC => p = crate::attr::open_of(g, p),
            k::ARROW => result = true,
            // Out of the parameters of a `Fn(_)` or of the fn itself.
            k::LP => (result, list) = (false, p),
            k::EOF => return "functions",
            _ => {}
        }
        if p < 2 {
            return "functions";
        }
        let inside = |fns: &'static str, method: &'static str| if in_impl(g, p) { method } else { fns };
        match word {
            _ if word == kw(s::FN) && g.tok(p + 1).kind() == k::IDENT => {
                let method = (list + 1..list + 5).any(|q| g.tok(q) == kw(s::SELF));
                return match () {
                    _ if result => "return types",
                    _ if method => "methods",
                    _ => inside("functions", "associated functions"),
                };
            }
            _ if word == kw(s::CONST) && g.tok(p + 1).kind() != k::LC => {
                return inside("constants", "associated constants");
            }
            _ if word == kw(s::STATIC) => return "static variables",
            _ if word == kw(s::STRUCT) => return "structs",
            _ if word == kw(s::ENUM) => return "enums",
            _ if word == kw(s::TYPE) => return inside("type aliases", "associated types"),
            _ if word == kw(s::IMPL) => return "implementations",
            _ if word == kw(s::TRAIT) => return "traits",
            _ => {}
        }
    }
}

/// Is `q` in the brackets of an impl or a trait?
fn in_impl(g: &G, q: u32) -> bool {
    let mut p = q - 1;
    while g.tok(p).kind() != k::LC {
        if p < 2 || matches!(g.tok(p).kind(), k::EOF) {
            return false;
        }
        if matches!(g.tok(p).kind(), k::RP | k::RB | k::RC | k::NTC) {
            p = crate::attr::open_of(g, p);
        }
        p -= 1;
    }
    let head = crate::spans::head_words(g, p);
    head.iter().any(|word| *word == kw(s::IMPL) || *word == kw(s::TRAIT))
}

/// A variable that is in one alternative of the pattern around `q` and not in another, and where that is.
#[cold]
pub fn unbound(g: &G, q: u32) -> Option<(String, u32)> {
    let mut start = q;
    loop {
        let word = g.tok(start - 1);
        match word.kind() {
            k::COMMA | k::SEMI | k::LC | k::LP | k::LB | k::FATARROW | k::EOF => break,
            k::COLON => break,
            k::RC if g.tok(crate::attr::open_of(g, start - 1) - 1) == k::FATARROW => break,
            k::RP | k::RB | k::RC | k::NTC => start = crate::attr::open_of(g, start - 1),
            _ if [s::LET, s::FOR].iter().any(|x| word == kw(*x)) => break,
            _ => start -= 1,
        }
    }
    let mut alternatives: Vec<(u32, Vec<u32>)> = vec![(start, vec![])];
    let (mut p, mut depth) = (start, 0);
    loop {
        let word = g.tok(p);
        match word.kind() {
            k::LP | k::LB | k::LC => depth += 1,
            k::RP | k::RB | k::RC if depth == 0 => break,
            k::RP | k::RB | k::RC => depth -= 1,
            k::OR if depth == 0 => alternatives.push((p + 1, vec![])),
            k::FATARROW | k::EQ | k::SEMI | k::EOF => break,
            k::COMMA if depth == 0 => break,
            k::KW if word == kw(s::IF) || word == kw(s::IN) => break,
            k::IDENT if g.name(word.payload()).starts_with(|c: char| c.is_lowercase() || c == '_') => {
                let field = matches!(g.tok(p + 1).kind(), k::COLON | k::LP | k::LC | k::BANG);
                if !field && g.tok(p + 1) != k::PATH && g.tok(p - 1) != k::PATH {
                    alternatives.last_mut()?.1.push(word.payload());
                }
            }
            _ => {}
        }
        p += 1;
    }
    let mut names: Vec<u32> = alternatives.iter().flat_map(|x| x.1.clone()).collect();
    names.sort_by_key(|name| g.name(*name));
    names
        .iter()
        .filter_map(|name| {
            let without = alternatives.iter().find(|x| !x.1.contains(name))?;
            Some((format!("variable `{}` is not bound in all patterns", g.name(*name)), without.0))
        })
        .min_by_key(|found| found.1)
}

/// Of `Vec(u8)` at `at`, which is said to be wrong, all is marked, and `Vec<u8>` proposed.
#[cold]
pub fn mark_parentheses(g: &G, e: &mut CompileError, at: u32) {
    let mut open = at + 1;
    while g.tok(open) == k::PATH {
        open += if g.tok(open + 1).kind() == k::LP { 1 } else { 2 };
    }
    if g.tok(open).kind() != k::LP || !e.msg.starts_with("missing generics for ") {
        return;
    }
    let close = g.behind_tree(open) - 1;
    let end = if g.tok(close + 1) == k::ARROW {
        crate::fail::unless_wrong(|| g.skip_ty(close + 2)).unwrap_or(close + 1)
    } else {
        close + 1
    };
    let more = e.more.get_or_insert_default();
    more.extent = Some(crate::marks::Extent::UpTo(end));
    if close > open + 1 {
        let bracket =
            |tok: u32, with: &str| crate::fail::Edit { from: tok, to: tok + 1, is_behind: false, with: with.into() };
        more.remarks.push(crate::fail::Remark {
            level: "help",
            text: "use angle brackets instead".into(),
            ways: vec![vec![bracket(open, "<"), bracket(close, ">")]],
            applicability: crate::fail::Applicability::MaybeIncorrect,
            ..crate::fail::Remark::default()
        });
    }
}
