//! Tokens. They are plain: nothing here says where a bracket ends or what a name means.

use rustc_hash::FxHashMap;
use std::ops::Range;

id!(
    /// A spelling. Equal spellings have equal numbers.
    Symbol,
    /// The expansion of a macro that wrote a token; 0 is the source itself.
    Mark,
);

pub const NO_MARK: Mark = Mark(0);

/// 16 bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tok {
    pub kind: Kind,
    pub mark: Mark,
    /// Byte offset in the text of the program.
    pub at: u32,
    /// Spelling of names, lifetimes and literals. For a literal, `Symbols::literal` gives the value.
    pub sym: Symbol,
}

macro_rules! kinds {
    (words: $($word:ident $text:literal)*; signs: $($sign:ident $spelling:literal)*;) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum Kind {
            Ident, Lifetime, Int, Str, Char, Byte,
            /// Invisible brackets around what a macro got as `$x:expr`, unless that is one token.
            OpenNone, CloseNone,
            End,
            $($word,)* $($sign,)*
        }
        const WORDS: &[(&str, Kind)] = &[$(($text, Kind::$word)),*];
        /// Longest first.
        const SIGNS: &[(&str, Kind)] = &[$(($spelling, Kind::$sign)),*];
    };
}

kinds! {
    words:
        As "as" Break "break" Const "const" Continue "continue" Crate "crate" Dyn "dyn" Else "else" Enum "enum"
        False "false" Fn "fn" For "for" If "if" Impl "impl" In "in" Let "let" Loop "loop" Match "match" Mod "mod"
        Move "move" Mut "mut" Pub "pub" Ref "ref" Return "return" SelfValue "self" SelfType "Self" Static "static"
        Struct "struct" Super "super" Trait "trait" True "true" Type "type" Unsafe "unsafe" Use "use" Where "where"
        While "while" Async "async" Await "await" Extern "extern" Underscore "_";
    signs:
        DotDotEq "..=" DotDotDot "..." ShlEq "<<=" ShrEq ">>="
        DotDot ".." PathSep "::" Arrow "->" FatArrow "=>" AndAnd "&&" OrOr "||" EqEq "==" Ne "!=" Le "<=" Ge ">="
        PlusEq "+=" MinusEq "-=" StarEq "*=" SlashEq "/=" PercentEq "%=" CaretEq "^=" AndEq "&=" OrEq "|="
        Shl "<<" Shr ">>"
        OpenParen "(" CloseParen ")" OpenBracket "[" CloseBracket "]" OpenBrace "{" CloseBrace "}"
        Plus "+" Minus "-" Star "*" Slash "/" Percent "%" Caret "^" Not "!" And "&" Or "|" Eq "=" Lt "<" Gt ">"
        At "@" Dot "." Comma "," Semi ";" Colon ":" Pound "#" Question "?" Dollar "$";
}

impl Kind {
    pub fn is_open(self) -> bool {
        matches!(self, Kind::OpenParen | Kind::OpenBracket | Kind::OpenBrace | Kind::OpenNone)
    }
    pub fn is_close(self) -> bool {
        matches!(self, Kind::CloseParen | Kind::CloseBracket | Kind::CloseBrace | Kind::CloseNone)
    }
    pub fn is_literal(self) -> bool {
        matches!(self, Kind::Int | Kind::Str | Kind::Char | Kind::Byte | Kind::True | Kind::False)
    }
    /// The spelling of a word or sign.
    pub fn text(self) -> Option<&'static str> {
        WORDS.iter().chain(SIGNS).find(|(_, kind)| *kind == self).map(|(text, _)| *text)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Literal {
    /// `5`, `0xffu8`: value, and the type written behind it.
    Int(u64, Option<crate::types::IntTy>),
    Str(Box<str>),
    Char(char),
    Byte(u8),
}

/// All spellings of a program.
#[derive(Default)]
pub struct Symbols {
    texts: Vec<Box<str>>,
    numbers: FxHashMap<Box<str>, Symbol>,
    literals: FxHashMap<Symbol, Literal>,
}

impl Symbols {
    pub fn text(&self, sym: Symbol) -> &str {
        &self.texts[sym.index()]
    }
    /// `None`: this spelling is nowhere in the program.
    pub fn find(&self, text: &str) -> Option<Symbol> {
        self.numbers.get(text).copied()
    }
    pub fn literal(&self, sym: Symbol) -> &Literal {
        &self.literals[&sym]
    }
    pub(crate) fn intern(&mut self, text: &str) -> Symbol {
        if let Some(&sym) = self.numbers.get(text) {
            return sym;
        }
        let sym = Symbol::new(self.texts.len());
        self.texts.push(text.into());
        self.numbers.insert(text.into(), sym);
        sym
    }
}

/// Cuts `text` into tokens; offsets count from `base`. `Err` has the offset and what is wrong there.
pub fn lex(text: &str, base: u32, symbols: &mut Symbols, out: &mut Vec<Tok>) -> Result<(), (u32, String)> {
    let bytes = text.as_bytes();
    let empty = symbols.intern("");
    let word = |b: u8| b == b'_' || b.is_ascii_alphanumeric();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let err = |what: &str| Err((base + start as u32, what.to_string()));
        let kind = match bytes[i] {
            b if b.is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i += text[i..].find('\n').unwrap_or(text.len() - i);
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let mut depth = 0;
                loop {
                    if text[i..].starts_with("/*") {
                        (depth, i) = (depth + 1, i + 2);
                    } else if text[i..].starts_with("*/") {
                        (depth, i) = (depth - 1, i + 2);
                    } else if i < bytes.len() {
                        i += 1;
                        while !text.is_char_boundary(i) { i += 1 }
                    } else {
                        return err("comment without end");
                    }
                    if depth == 0 { break }
                }
                continue;
            }
            b'r' | b'b' if raw_string(&text[i..]).is_some() => return err("raw and byte strings are left out"),
            b'"' => {
                let (value, len) = quoted(&text[i..], '"').ok_or((base + start as u32, "bad string".to_string()))?;
                i += len;
                let sym = symbols.intern(&text[start..i]);
                symbols.literals.insert(sym, Literal::Str(value.into()));
                Kind::Str
            }
            b'b' if bytes.get(i + 1) == Some(&b'\'') => {
                let Some((value, len)) = quoted(&text[i + 1..], '\'') else { return err("bad byte") };
                i += len + 1;
                let Some(byte) = value.chars().next().and_then(|c| u8::try_from(c as u32).ok()) else { return err("bad byte") };
                let sym = symbols.intern(&text[start..i]);
                symbols.literals.insert(sym, Literal::Byte(byte));
                Kind::Byte
            }
            b'\'' => match quoted(&text[i..], '\'').filter(|(value, _)| value.chars().count() == 1) {
                Some((value, len)) => {
                    i += len;
                    let sym = symbols.intern(&text[start..i]);
                    symbols.literals.insert(sym, Literal::Char(value.chars().next().unwrap()));
                    Kind::Char
                }
                None => {
                    i += 1;
                    while i < bytes.len() && word(bytes[i]) { i += 1 }
                    Kind::Lifetime
                }
            },
            b'0'..=b'9' => {
                while i < bytes.len() && word(bytes[i]) { i += 1 }
                if bytes.get(i) == Some(&b'.') && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
                    // `t.0.1` is not a float
                    if out.last().is_none_or(|t| t.kind != Kind::Dot) { return err("floats are left out") }
                }
                let Some(value) = integer(&text[start..i]) else { return err("not an integer of 64 bits") };
                let sym = symbols.intern(&text[start..i]);
                symbols.literals.insert(sym, value);
                Kind::Int
            }
            b if word(b) => {
                while i < bytes.len() && word(bytes[i]) { i += 1 }
                let name = &text[start..i];
                WORDS.iter().find(|(text, _)| *text == name).map_or(Kind::Ident, |(_, kind)| *kind)
            }
            _ => match SIGNS.iter().find(|(sign, _)| text[i..].starts_with(sign)) {
                Some((sign, kind)) => {
                    i += sign.len();
                    *kind
                }
                None => return err("unknown character"),
            },
        };
        let spelled = word(bytes[start]) || matches!(bytes[start], b'"' | b'\'');
        let sym = if spelled { symbols.intern(&text[start..i]) } else { empty };
        out.push(Tok { kind, mark: NO_MARK, at: base + start as u32, sym });
    }
    Ok(())
}

fn raw_string(text: &str) -> Option<()> {
    let rest = text.strip_prefix('b').unwrap_or(text);
    let raw = rest.strip_prefix('r').map(|r| r.trim_start_matches('#'));
    (raw.is_some_and(|r| r.starts_with('"')) || (rest.len() < text.len() && rest.starts_with('"'))).then_some(())
}

fn integer(text: &str) -> Option<Literal> {
    let text = text.replace('_', "");
    let (radix, digits) = match text.get(..2) {
        Some("0x") => (16, &text[2..]),
        Some("0b") => (2, &text[2..]),
        Some("0o") => (8, &text[2..]),
        _ => (10, &text[..]),
    };
    let end = digits.find(|c: char| !c.is_digit(radix)).unwrap_or(digits.len());
    let ty = match &digits[end..] {
        "" => None,
        name => Some(crate::types::IntTy::from_name(name)?),
    };
    Some(Literal::Int(u64::from_str_radix(&digits[..end], radix).ok()?, ty))
}

/// Value and length of a quoted text at the start of `text`.
fn quoted(text: &str, quote: char) -> Option<(String, usize)> {
    let mut value = String::new();
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            _ if c == quote => return Some((value, at + 1)),
            '\\' => match chars.next()?.1 {
                'n' => value.push('\n'),
                't' => value.push('\t'),
                'r' => value.push('\r'),
                '0' => value.push('\0'),
                'x' => {
                    let digits: String = [chars.next()?.1, chars.next()?.1].iter().collect();
                    value.push(u8::from_str_radix(&digits, 16).ok()? as char);
                }
                'u' => {
                    let digits: String = chars.by_ref().map(|(_, c)| c).take_while(|c| *c != '}').filter(|c| *c != '{').collect();
                    value.push(char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?);
                }
                '\n' => while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {},
                c => value.push(c),
            },
            _ => value.push(c),
        }
        if quote == '\'' && value.chars().count() > 1 { return None }
    }
    None
}

/// Index of the bracket that closes the one at `open`. `None` if there is none.
/// For filling the tables and for macros; a lab that needs it often will want something better.
pub fn closing(toks: &[Tok], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, tok) in toks.iter().enumerate().skip(open) {
        if tok.kind.is_open() {
            depth += 1;
        } else if tok.kind.is_close() {
            depth = depth.checked_sub(1)?;
            if depth == 0 { return Some(i) }
        }
    }
    None
}

/// Offset just behind a token.
pub fn end_of(tok: Tok, symbols: &Symbols) -> u32 {
    tok.at + tok.kind.text().map_or_else(|| symbols.text(tok.sym).len(), str::len) as u32
}

/// The text of a program: the library, then the case.
pub struct Source {
    pub text: String,
    pub case_from: u32,
    lines: Vec<u32>,
}

impl Source {
    pub(crate) fn new(library: &str, case: &str) -> Self {
        let text = format!("{library}{case}");
        let case_from = library.len() as u32;
        let lines = std::iter::once(case_from)
            .chain(case.match_indices('\n').map(|(i, _)| case_from + i as u32 + 1))
            .collect();
        Source { text, case_from, lines }
    }
    /// Line and column in the case, from 1, columns in characters as rustc counts them.
    pub fn line_col(&self, at: u32) -> (u32, u32) {
        let line = self.lines.partition_point(|&start| start <= at).max(1);
        let column = self.text[self.lines[line - 1] as usize..].char_indices().take_while(|(i, _)| self.lines[line - 1] + (*i as u32) < at).count();
        (line as u32, column as u32 + 1)
    }
    pub fn span(&self, range: &Range<u32>) -> String {
        let ((l0, c0), (l1, c1)) = (self.line_col(range.start), self.line_col(range.end));
        format!("{l0}:{c0}-{l1}:{c1}")
    }
}
