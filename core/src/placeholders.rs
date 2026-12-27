//! Which placeholder of a text like that of `println` is for a value that cannot be formatted.
use crate::fail::InText;
use crate::glob::*;
use crate::lex::{k, str_bytes};

/// `{name:>5?}` in such a text.
struct Placeholder {
    /// From which character to which, with the braces.
    from: usize,
    to: usize,
    /// The number of the argument, or its name.
    of: Result<usize, String>,
    /// Index in `KINDS`.
    kind: usize,
}

/// The placeholders of a text without errors.
fn placeholders(text: &[char]) -> Vec<Placeholder> {
    let mut found = vec![];
    let (mut at, mut next) = (0, 0);
    while at < text.len() {
        if text[at] != '{' {
            at += 1;
            continue;
        }
        if text.get(at + 1) == Some(&'{') {
            at += 2;
            continue;
        }
        let Some(len) = text[at..].iter().position(|c| *c == '}') else {
            break;
        };
        let inner: String = text[at + 1..at + len].iter().collect();
        let (name, format) = inner.split_once(':').unwrap_or((&inner, ""));
        let (name, format) = (name.trim(), format.trim_end());
        // The precision is an argument of its own, which comes first.
        next += format.contains(".*") as usize;
        let of = match name.parse() {
            Ok(number) => Ok(number),
            Err(_) if name.is_empty() => {
                next += 1;
                Ok(next - 1)
            }
            Err(_) => Err(name.to_string()),
        };
        let kind = ["?", "x", "X", "o", "b", "e", "E", "p"]
            .iter()
            .position(|end| format.ends_with(end));
        found.push(Placeholder { from: at, to: at + len + 1, of, kind: kind.map_or(0, |kind| kind + 1) });
        at += len + 1;
    }
    found
}

/// The text that the argument at `q` of a macro is for, and which one it is.
fn text_for(g: &G, q: u32) -> Option<(u32, usize, Option<String>)> {
    let mut open = q - 1;
    while !crate::mac::opens(g.tok(open)) {
        open = match g.tok(open) & 63 {
            k::RP | k::RB | k::RC | k::NTC => crate::attr::open_of(g, open) - 1,
            k::SEMI | k::EOF | k::GAP => return None,
            _ => open - 1,
        };
    }
    let is_macro = g.tok(open - 1) == k::BANG || g.tok(open - 1) & 63 == k::MACID;
    if !is_macro {
        return None;
    }
    let starts = crate::spans::list(g, open + 1, open + (g.tok(open) >> 6));
    let name = (g.tok(q - 1) == k::EQ).then(|| g.name(g.tok(q - 2) >> 6).to_string());
    let start = if name.is_some() { q - 2 } else { q };
    let this = starts.iter().position(|x| *x == start)?;
    let is_text = |x: &u32| g.tok(*x) & 63 == k::STR && matches!(g.tok(*x + 1), k::COMMA);
    let text = starts[..this].iter().position(is_text)?;
    Some((starts[text], this - text - 1, name))
}

/// `e`, which says that the value at `tok` does not implement trait `tr`, and the placeholder that asks for it.
#[cold]
pub fn explain(g: &G, tok: u32, tr: u32, mut e: CompileError) -> CompileError {
    let Some(kind) = crate::fx::fmtc::KINDS.iter().position(|lang| g.lang[*lang as usize] == tr) else {
        return e;
    };
    if tok == 0 || tok == NONE {
        return e;
    }
    let source = g.srcpos(tok);
    let is_inline = g.tok(source) & 63 == k::STR && g.tok(tok) & 63 == k::IDENT;
    let found = if is_inline {
        Some((source, usize::MAX, Some(g.name(g.tok(tok) >> 6).to_string())))
    } else {
        guard(|| text_for(g, source)).ok().flatten()
    };
    let Some((text, index, name)) = found else { return e };
    let value = String::from_utf8_lossy(&str_bytes(g.lit(g.tok(text) >> 6), 0)).to_string();
    let value: Vec<char> = value.chars().collect();
    let is_this = |x: &&Placeholder| {
        x.kind == kind
            && match &x.of {
                Ok(number) => *number == index,
                Err(other) => Some(other) == name.as_ref(),
            }
    };
    let all = placeholders(&value);
    let Some(this) = all.iter().find(is_this) else { return e };
    let (Some((file, start)), Some((_, last))) = (g.within_string(text, this.from), g.within_string(text, this.to - 1))
    else {
        return e;
    };
    let more = e.more.as_mut().unwrap();
    if let Some(unmet) = &mut more.unmet {
        unmet.is_formatted = true;
    }
    let label = if is_inline {
        String::new()
    } else {
        "required by this formatting parameter".into()
    };
    more.in_text.push(InText { start, end: last + 1, primary: is_inline, label });
    if is_inline {
        e.at = Some((file, start));
    }
    e
}
