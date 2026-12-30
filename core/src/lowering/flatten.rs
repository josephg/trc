//! `format_args!("a {} {}", 1, format_args!("b{x}"))` is `format_args!("a 1 b{x}")`: a program sees it by what
//! `Arguments::as_str` gives, and by what is in a panic. rustc: `flatten_format_args` and `inline_literals`.
use super::unfold::Unfolder;
use derust_body::token::{Kind, Literal, Tok};
use derust_body::types::IntTy;
use std::ops::Range;

/// A `format_args!` in the text of the body, by its tokens.
pub(super) struct Format {
    pub whole: Range<usize>,
    pub args: Vec<Range<usize>>,
}

/// A piece of a text in which arguments are named by numbers alone.
#[derive(Clone)]
enum Piece {
    /// As it is written, so with `{{`.
    Text(String),
    /// `how`: from the `:` on.
    Arg { of: usize, how: String },
}
fn pieces(text: &str) -> Vec<Piece> {
    let mut out = vec![];
    let mut rest = text;
    let mut from = 0;
    while let Some(at) = rest[from..].find(['{', '}']).map(|n| n + from) {
        if rest[at + 1..].starts_with(&rest[at..at + 1]) {
            from = at + 2;
            continue;
        }
        let digits = rest[at + 1..].bytes().take_while(u8::is_ascii_digit).count();
        let after = at + 1 + digits;
        // A `}` may be what a place is filled up with.
        let fill = rest[after..].strip_prefix(':').and_then(|how| {
            let mut chars = how.chars();
            let fill = chars.next()?;
            matches!(chars.next(), Some('<' | '^' | '>')).then_some(1 + fill.len_utf8())
        });
        let look = after + fill.unwrap_or(0);
        let end = look + rest[look..].find('}').expect("it was parsed before");
        out.push(Piece::Text(rest[..at].to_string()));
        let of = rest[at + 1..after].parse().expect("all have a number");
        out.push(Piece::Arg { of, how: rest[after..end].to_string() });
        rest = &rest[end + 1..];
        from = 0;
    }
    out.push(Piece::Text(rest.to_string()));
    out
}
/// The arguments that give a width or a precision in `how` are known by other numbers from now on.
fn renumber(how: &str, by: &dyn Fn(usize) -> usize) -> String {
    let mut out = String::new();
    for part in how.split_inclusive('$') {
        let Some(front) = part.strip_suffix('$') else {
            out += part;
            break;
        };
        let mut digits = front.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        // Before a number the zero is a flag.
        if front.len() - digits > 1 && front[digits..].starts_with('0') {
            digits += 1;
        }
        out += &front[..digits];
        match front[digits..].parse() {
            Ok(n) => out += &by(n).to_string(),
            // It is what a place is filled up with.
            Err(_) => out += &front[digits..],
        }
        out.push('$');
    }
    out
}
fn counts(how: &str, of: usize) -> bool {
    let found = std::cell::Cell::new(false);
    renumber(how, &|n| {
        found.set(found.get() || n == of);
        n
    });
    found.get()
}

fn largest(of: IntTy, word: u32) -> u128 {
    let name = of.name();
    let bits = name[1..].parse().unwrap_or(word * 8);
    u128::MAX >> (128 - bits + u32::from(name.starts_with('i')))
}

impl Unfolder<'_, '_> {
    /// `args`: those of a `format_args!` with this text, whose tokens are the last ones. What of them is known now
    /// goes into the text, which comes back if that is so.
    pub(super) fn flattened(&self, text: &str, args: &mut Vec<Range<usize>>) -> Option<String> {
        // A look at the first tokens tells of most that there is nothing to do.
        if args.iter().all(|arg| self.stands_for(arg.clone()).is_none()) {
            return None;
        }
        let mut pieces = pieces(text);
        let mut left: Vec<Option<Range<usize>>> = args.iter().cloned().map(Some).collect();
        let mut n = 0;
        while n < pieces.len() {
            let Piece::Arg { of, how } = &pieces[n] else {
                n += 1;
                continue;
            };
            let (of, is_debug, is_plain) = (*of, how.ends_with('?'), matches!(&how[..], "" | ":"));
            let shows = is_debug
                || how
                    .trim_start_matches(':')
                    .chars()
                    .last()
                    .is_none_or(|c| !c.is_ascii_alphabetic());
            let known = left[of].clone().and_then(|arg| self.stands_for(arg));
            match known {
                Some(Known::Text(text)) if is_plain => {
                    pieces[n] = Piece::Text(text);
                    let is_used = pieces.iter().any(|piece| match piece {
                        Piece::Arg { of: other, how } => *other == of || counts(how, of),
                        Piece::Text(_) => false,
                    });
                    if !is_used {
                        left[of] = None;
                    }
                }
                Some(Known::Format(at)) if shows => {
                    let is_shared = pieces.iter().enumerate().any(|(m, piece)| match piece {
                        Piece::Arg { of: other, how } => m != n && *other == of || counts(how, of),
                        Piece::Text(_) => false,
                    });
                    if is_shared {
                        n += 1;
                        continue;
                    }
                    let Format { whole, args } = &self.formats[at];
                    let inner = self.text_at(whole.start + 3).unwrap_or_default();
                    let (first, count) = (of, args.len());
                    let inner = self::pieces(&inner).into_iter().map(|piece| match piece {
                        Piece::Arg { of, how } => Piece::Arg { of: of + first, how: renumber(&how, &|n| n + first) },
                        text => text,
                    });
                    let moved = |n: usize| if n > first { n + count - 1 } else { n };
                    let inner: Vec<Piece> = inner.collect();
                    for piece in &mut pieces {
                        if let Piece::Arg { of, how } = piece {
                            (*of, *how) = (moved(*of), renumber(how, &moved));
                        }
                    }
                    left.splice(of..of + 1, args.iter().cloned().map(Some));
                    pieces.splice(n..n + 1, inner);
                    // What came in has been looked at.
                    continue;
                }
                _ => {}
            }
            n += 1;
        }
        let number = |n: usize| left[..n].iter().flatten().count();
        let mut text = String::new();
        for piece in pieces {
            match piece {
                Piece::Text(part) => text += &part,
                Piece::Arg { of, how } => {
                    text += &format!("{{{}{}}}", number(of), renumber(&how, &number));
                }
            }
        }
        *args = left.into_iter().flatten().collect();
        Some(text)
    }
    fn text_at(&self, at: usize) -> Option<String> {
        match &*self.g.literal_for_body(self.text.toks[at].sym)? {
            Literal::Str(text) => Some(text.to_string()),
            _ => None,
        }
    }
    /// What an argument stands for, without parentheses and `&`.
    fn stands_for(&self, arg: Range<usize>) -> Option<Known> {
        let toks = &self.text.toks;
        let Range { mut start, mut end } = arg;
        while start < end {
            match toks[start].kind {
                Kind::OpenNone | Kind::OpenParen => end -= 1,
                Kind::And | Kind::AndAnd => {
                    if toks.get(start + 1).is_some_and(|tok| tok.kind == Kind::Mut) {
                        start += 1;
                    }
                }
                _ => break,
            }
            start += 1;
        }
        if start >= end {
            return None;
        }
        let Tok { kind, sym, .. } = toks[start];
        match kind {
            Kind::Str if end == start + 1 => {
                Some(Known::Text(self.text_at(start)?.replace('{', "{{").replace('}', "}}")))
            }
            Kind::Int if end == start + 1 => match *self.g.literal_for_body(sym)? {
                Literal::Int(value, of) => {
                    let most = match of {
                        None => i32::MAX as u128,
                        Some(of) => largest(of, self.g.pw),
                    };
                    (value <= most).then(|| Known::Text(value.to_string()))
                }
                _ => None,
            },
            Kind::Ident => {
                let at = self.formats.iter().rposition(|format| format.whole == (start..end))?;
                Some(Known::Format(at))
            }
            _ => None,
        }
    }
}
/// Of an argument.
enum Known {
    /// With `{{` for `{`.
    Text(String),
    /// By its place in `Unfolder::formats`.
    Format(usize),
}
