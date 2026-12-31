//! Brackets that do not fit in the text of a file: which errors rustc tells of them, and what it writes beside the
//! places, among them the pair that may be the wrong one because its lines begin at different columns. As in
//! `rustc_parse/src/lexer/{tokentrees,diagnostics}.rs` (MIT or Apache-2.0). The lexer has found that there is such an
//! error, there are no tokens then, so the text is looked through once more here.
use crate::fail::InText;
use crate::glob::*;
use crate::load::File;

/// How many brackets without an end are shown.
const SHOWN: usize = 5;

/// A bracket with its place in the text. Of anything else that is a token only the first byte is known.
#[derive(Clone, Copy)]
struct Token {
    byte: u8,
    at: usize,
}

/// The errors for brackets in `file`, the text of which begins at `start`. None if it does not come to its end.
#[cold]
pub fn errors(g: &G, file: &'static File, start: usize) -> Option<CompileError> {
    let tokens = tokens(&g.src[..file.e], start)?;
    let mut reader = Reader {
        text: &g.src[..file.e],
        file,
        open: vec![],
        pairs: vec![],
        empty: vec![],
        chains: vec![],
    };
    let mut errors = reader.read(&tokens).into_iter();
    let mut first = errors.next()?;
    first.more.get_or_insert_default().next = errors.collect();
    Some(first)
}

struct Reader<'a> {
    text: &'a [u8],
    file: &'static File,
    /// The brackets that are open.
    open: Vec<Token>,
    /// Curly brackets that belong together.
    pairs: Vec<(usize, usize)>,
    /// `{}`
    empty: Vec<(usize, usize)>,
    /// `&&` and `||` at the beginning of a block: the condition before it was to go on.
    chains: Vec<usize>,
}

impl Reader<'_> {
    fn read(&mut self, tokens: &[Token]) -> Vec<CompileError> {
        let mut errors = vec![];
        for (i, token) in tokens.iter().enumerate() {
            match token.byte {
                b'(' | b'[' | b'{' => {
                    self.open.push(*token);
                    continue;
                }
                b')' | b']' | b'}' => {}
                _ => continue,
            }
            // Only of the last open bracket it is said that it does not fit.
            let mut is_first = true;
            loop {
                let Some(&last) = self.open.last() else {
                    let is_round = |error: &CompileError| self.closing_of(error) != b'}';
                    let (round, mut errors): (Vec<_>, Vec<_>) = errors.into_iter().partition(is_round);
                    errors.push(self.without_opening(*token, &round));
                    return errors;
                };
                if closing(last.byte) == token.byte {
                    self.open.pop();
                    self.closed(last.at, token.at, &tokens[..=i], tokens);
                    break;
                }
                if is_first {
                    errors.push(self.unlike(last, *token));
                    is_first = false;
                }
                self.open.pop();
                // It may belong to one further out.
                if !self.open.iter().any(|open| closing(open.byte) == token.byte) {
                    break;
                }
            }
        }
        if let Some(last) = self.open.last() {
            errors.push(self.unclosed(last.byte));
        }
        errors
    }

    /// Notes the pair from `start` to `end`. The last of the tokens `read` is its end.
    fn closed(&mut self, start: usize, end: usize, read: &[Token], tokens: &[Token]) {
        if self.text[start] != b'{' {
            return;
        }
        self.pairs.push((start, end));
        let first = tokens.partition_point(|token| token.at <= start);
        if first + 1 == read.len() && !self.text[start..end].contains(&b'\n') {
            self.empty.push((start, end));
        }
        let begins = &self.text[tokens[first].at..];
        if begins.starts_with(b"&&") || begins.starts_with(b"||") {
            self.chains.push(tokens[first].at);
        }
    }

    /// `(}`
    fn unlike(&self, open: Token, close: Token) -> CompileError {
        let text = format!("mismatched closing delimiter: `{}`", close.byte as char);
        let mut marks = vec![primary(close.at, "mismatched closing delimiter")];
        let is_likely =
            |other: &&Token| closing(other.byte) == close.byte && self.margin(other.at) == self.margin(close.at);
        if let Some(other) = self.open.iter().rev().find(is_likely) {
            marks.push(beside(other.at, 1, "closing delimiter possibly meant for this"));
        }
        self.error(open.at, text, "unclosed delimiter", marks)
    }

    /// The closing bracket that `error`, one of `unlike`, is about.
    fn closing_of(&self, error: &CompileError) -> u8 {
        self.text[error.more.as_ref().expect("`unlike` marks the bracket").in_text[0].start]
    }

    /// A closing bracket that nothing opens. `round`: the errors for `)` and `]` before it. They may be what is
    /// wrong, so they are told as a part of this one.
    fn without_opening(&self, close: Token, round: &[CompileError]) -> CompileError {
        let text = format!("unexpected closing delimiter: `{}`", close.byte as char);
        let mut marks = vec![];
        for error in round {
            let of = &error.more.as_ref().unwrap().in_text[0];
            let opening = if self.closing_of(error) == b')' { '(' } else { '[' };
            marks.push(beside(error.at.unwrap().1, 1, "the nearest open delimiter"));
            marks.push(beside(of.start, 0, &format!("missing open `{opening}` for this delimiter")));
        }
        if marks.is_empty() {
            marks = self.suspicious(close.byte == b'}');
        }
        self.error(close.at, text, "unexpected closing delimiter", marks)
    }

    /// The file ends within brackets, `last` is the innermost.
    fn unclosed(&self, last: u8) -> CompileError {
        let shown = self.open.iter().take(SHOWN);
        let mut marks: Vec<InText> = shown.map(|open| beside(open.at, 1, "unclosed delimiter")).collect();
        if self.open.len() >= SHOWN + 2 {
            let more = self.open.len() - SHOWN;
            let text = format!("another {more} unclosed delimiters begin from here");
            marks.push(beside(self.open[SHOWN].at, 1, &text));
        }
        marks.extend(self.suspicious(last == b'{'));
        self.error(self.file.e, "this file contains an unclosed delimiter".into(), "", marks)
    }

    fn error(&self, at: usize, text: String, label: &str, marks: Vec<InText>) -> CompileError {
        let mut error = CompileError::at((self.file, at), text).label(label);
        error.more.get_or_insert_default().in_text = marks;
        error
    }

    /// The pair that may be the wrong one: the innermost whose lines begin at different columns.
    fn suspicious(&self, is_curly: bool) -> Vec<InText> {
        let mut pairs: Vec<((usize, usize), bool)> = self
            .pairs
            .iter()
            .map(|pair| (*pair, self.margin(pair.0) == self.margin(pair.1)))
            .collect();
        pairs.sort_by_key(|(pair, _)| pair.0);
        // One that looks right speaks for all within it.
        for i in 0..pairs.len() {
            let (outer, is_right) = pairs[i];
            for (inner, is_inner_right) in pairs[i + 1..].iter_mut().filter(|_| is_right) {
                *is_inner_right |= contains(outer, *inner);
            }
        }
        let mut marks = vec![];
        if let Some((pair, _)) = pairs.iter().rev().find(|(_, is_right)| !is_right) {
            marks.push(beside(pair.0, 0, "this delimiter might not be properly closed..."));
            marks.push(beside(pair.1, 0, "...as it matches this but it has different indentation"));
            let empty = self.empty.iter().find(|empty| is_curly && contains(*pair, **empty));
            if let Some((start, end)) = empty {
                let text = "block is empty, you might have not meant to close it";
                marks.push(beside(*start, end + 1 - start, text));
            }
        } else if let Some(last) = self.pairs.last().filter(|_| self.open.is_empty()) {
            if !self.empty.contains(last) {
                marks.push(beside(last.0, 1, "this opening brace..."));
                marks.push(beside(last.1, 1, "...matches this closing brace"));
            }
        }
        let text = "you might have meant to continue an if-let chain here";
        marks.extend(self.chains.iter().map(|at| beside(*at, 2, text)));
        marks
    }

    /// How far the line is indented that has `at`.
    fn margin(&self, at: usize) -> usize {
        let line = self.text[..at]
            .iter()
            .rposition(|c| *c == b'\n')
            .map_or(self.file.s, |end| end + 1);
        self.text[line.max(self.file.s)..at]
            .iter()
            .take_while(|c| c.is_ascii_whitespace())
            .count()
    }
}

fn contains(outer: (usize, usize), inner: (usize, usize)) -> bool {
    outer.0 <= inner.0 && inner.1 <= outer.1
}

fn closing(open: u8) -> u8 {
    match open {
        b'(' => b')',
        b'[' => b']',
        _ => b'}',
    }
}

fn primary(at: usize, label: &str) -> InText {
    InText { start: at, end: at + 1, primary: true, label: label.into() }
}

fn beside(at: usize, len: usize, label: &str) -> InText {
    InText { start: at, end: at + len, primary: false, label: label.into() }
}

/// What stands in the text apart from comments. None if a literal or comment has no end.
fn tokens(text: &[u8], start: usize) -> Option<Vec<Token>> {
    let mut tokens = vec![];
    let mut at = start;
    let byte = |at: usize| text.get(at).copied().unwrap_or(0);
    while at < text.len() {
        let next = match (byte(at), byte(at + 1)) {
            (b'/', b'/') => {
                at = find(text, at, b"\n").unwrap_or(text.len());
                continue;
            }
            (b'/', b'*') => {
                at = behind_comment(text, at)?;
                continue;
            }
            (c, _) if c.is_ascii_whitespace() => {
                at += 1;
                continue;
            }
            (b'"', _) => behind_string(text, at)?,
            (b'\'', b'\\') => find(text, at + 3, b"'")? + 1,
            (b'\'', _) => behind_quote(text, at),
            (c, _) if c == b'_' || c >= 0x80 || c.is_ascii_alphanumeric() => {
                let is_part = |c: &u8| *c == b'_' || *c >= 0x80 || c.is_ascii_alphanumeric();
                let end = at + text[at..].iter().take_while(|c| is_part(c)).count();
                let is_raw = matches!(&text[at..end], b"r" | b"br" | b"cr");
                let hashes = text[end..].iter().take_while(|c| **c == b'#').count();
                if is_raw && byte(end + hashes) == b'"' {
                    let close = [&b"\""[..], &vec![b'#'; hashes]].concat();
                    find(text, end + hashes + 1, &close)? + close.len()
                } else {
                    end
                }
            }
            _ => at + 1,
        };
        tokens.push(Token { byte: byte(at), at });
        at = next;
    }
    Some(tokens)
}

fn find(text: &[u8], from: usize, what: &[u8]) -> Option<usize> {
    text.get(from..)?
        .windows(what.len())
        .position(|part| part == what)
        .map(|at| from + at)
}

fn behind_comment(text: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0;
    let mut at = start;
    loop {
        match text.get(at..at + 2)? {
            b"/*" => depth += 1,
            b"*/" => depth -= 1,
            _ => {
                at += 1;
                continue;
            }
        }
        at += 2;
        if depth == 0 {
            return Some(at);
        }
    }
}

fn behind_string(text: &[u8], start: usize) -> Option<usize> {
    let mut at = start + 1;
    loop {
        match text.get(at)? {
            b'"' => return Some(at + 1),
            b'\\' => at += 2,
            _ => at += 1,
        }
    }
}

/// Behind the character `'x'`, or behind the quote of a lifetime.
fn behind_quote(text: &[u8], start: usize) -> usize {
    let rest = &text[start + 1..];
    let len = (1..5).find(|n| rest.get(*n).map_or(true, |c| c & 0xC0 != 0x80)).unwrap_or(1);
    let is_character = rest.get(len) == Some(&b'\'');
    start + 1 + if is_character { len + 1 } else { 0 }
}
