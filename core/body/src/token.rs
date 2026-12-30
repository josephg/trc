//! Tokens. They are plain: nothing here says where a bracket ends or what a name means.

use crate::items::ScopeId;
use derust_traits::term::Primitive;
use rustc_hash::FxHashMap;

id!(
    /// A spelling. Equal spellings have equal numbers.
    Symbol,
    /// The expansion of a macro that wrote a token, by its place in `Text::expansions`, plus one; 0 is the source.
    Mark,
);

pub const NO_MARK: Mark = Mark(0);

impl Mark {
    /// Of the name that stands for a place on the left of `(a, b.c) = ..`, by its number: nothing in the text can mean
    /// it.
    pub fn of_place(number: usize) -> Mark {
        Mark(u32::MAX - number as u32)
    }
}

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

/// Stands behind the last token.
pub const END: Tok = Tok { kind: Kind::End, mark: NO_MARK, at: 0, sym: Symbol(0) };

/// The expansion of a macro. What it wrote itself, and did not get, names no variables and labels of others.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Expansion {
    /// Who wrote the macro's definition.
    pub outer: Mark,
    /// Of a macro that the body defines: how many tokens of the body stand before that. It sees the variables and
    /// labels that are there.
    pub defined_at: Option<u32>,
    /// A `macro` wrote it, or something in it: names of items are first looked up in this scope, where that stands.
    pub scope: Option<ScopeId>,
}
/// The tokens of a body whose macros are expanded.
#[derive(Clone, Default, Debug)]
pub struct Text {
    pub toks: Vec<Tok>,
    /// The patterns of its parameters, each with a `Kind::End` behind it.
    pub params: Vec<Tok>,
    pub expansions: Vec<Expansion>,
    /// The blocks that have items, by the token `{`, in order: where names in them are looked up.
    pub scopes: Vec<(u32, ScopeId)>,
}

macro_rules! kinds {
    (words: $($word:ident $text:literal)*; signs: $($sign:ident $spelling:literal)*;) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum Kind {
            Ident, Lifetime, Int, Float, Str, ByteStr, CStr, Char, Byte,
            /// Invisible brackets around what a macro got as `$x:expr`, unless that is one token.
            OpenNone, CloseNone,
            End,
            /// A word that no item or variable may have, and that begins nothing the reader knows: `abstract`, `do`.
            Reserved,
            /// `#[coroutine]`, the only attribute that says what an expression is.
            CoroutineMark,
            /// Before the brackets of a pattern type: `(u32 is 1..)`.
            PatternMark,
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
        While "while" Async "async" Await "await" Extern "extern" Yield "yield" Underscore "_";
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
    /// A path, or a type in brackets before one.
    pub fn begins_path(self) -> bool {
        use Kind::*;
        matches!(self, Ident | SelfType | Lt | Shl | PathSep | Crate | Super | SelfValue)
    }
    pub fn is_literal(self) -> bool {
        matches!(
            self,
            Kind::Int
                | Kind::Float
                | Kind::Str
                | Kind::ByteStr
                | Kind::CStr
                | Kind::Char
                | Kind::Byte
                | Kind::True
                | Kind::False
        )
    }
    /// The spelling of a word or sign.
    pub fn text(self) -> Option<&'static str> {
        WORDS.iter().chain(SIGNS).find(|(_, kind)| *kind == self).map(|(text, _)| *text)
    }
}

/// A word that is one in every edition.
pub fn is_keyword(text: &str) -> bool {
    const KEPT: &str = "abstract become box do final macro override priv typeof unsized virtual";
    let of_later_editions = matches!(text, "async" | "await" | "dyn");
    !of_later_editions && (WORDS.iter().any(|(word, _)| *word == text) || KEPT.split(' ').any(|word| word == text))
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Literal {
    /// `5`, `0xffu8`: value, and the type written behind it.
    Int(u128, Option<crate::types::IntTy>),
    /// The type written behind it.
    Float(Option<Primitive>),
    ByteStr(Box<[u8]>),
    CStr,
    Str(Box<str>),
    Char(char),
    Byte(u8),
    /// The text can't be a literal, as in `0b12` or `1u7`.
    Bad,
}

/// A literal as a door gives it: kept there, or worked out from the token just now.
pub enum LiteralRead<'w> {
    Kept(&'w Literal),
    Made(Literal),
}
impl std::ops::Deref for LiteralRead<'_> {
    type Target = Literal;
    fn deref(&self) -> &Literal {
        match self {
            LiteralRead::Kept(literal) => literal,
            LiteralRead::Made(literal) => literal,
        }
    }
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
    pub fn literal_of(&self, sym: Symbol) -> Option<&Literal> {
        self.literals.get(&sym)
    }
    pub fn intern(&mut self, text: &str) -> Symbol {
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
    let word = |b: u8| b == b'_' || b.is_ascii_alphanumeric() || !b.is_ascii();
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
                        while !text.is_char_boundary(i) {
                            i += 1
                        }
                    } else {
                        return err("comment without end");
                    }
                    if depth == 0 {
                        break;
                    }
                }
                continue;
            }
            b'r' if text[i..].starts_with("r#") && bytes.get(i + 2).is_some_and(|b| word(*b)) => {
                // A name that is a word of the language elsewhere.
                i += 2;
                let from = i;
                while i < bytes.len() && word(bytes[i]) {
                    i += 1
                }
                out.push(Tok {
                    kind: Kind::Ident,
                    mark: NO_MARK,
                    at: base + start as u32,
                    sym: symbols.intern(&text[from..i]),
                });
                continue;
            }
            b'r' | b'b' | b'c' if let Some((kind, value, len)) = string(&text[i..]) => {
                i += len;
                let sym = symbols.intern(&text[start..i]);
                symbols.literals.insert(
                    sym,
                    match kind {
                        Kind::Str => Literal::Str(value.into()),
                        Kind::ByteStr => Literal::ByteStr(value.chars().map(|c| c as u8).collect()),
                        _ => Literal::CStr,
                    },
                );
                kind
            }
            b'"' => {
                let (value, len) = quoted(&text[i..], '"').ok_or((base + start as u32, "bad string".to_string()))?;
                i += len;
                let sym = symbols.intern(&text[start..i]);
                symbols.literals.insert(sym, Literal::Str(value.into()));
                Kind::Str
            }
            b'b' if bytes.get(i + 1) == Some(&b'\'') => {
                let Some((value, len)) = quoted(&text[i + 1..], '\'') else {
                    return err("bad byte");
                };
                i += len + 1;
                let Some(byte) = value.chars().next().and_then(|c| u8::try_from(c as u32).ok()) else {
                    return err("bad byte");
                };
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
                    i += if text[i..].starts_with("'r#") { 3 } else { 1 };
                    while i < bytes.len() && word(bytes[i]) {
                        i += 1
                    }
                    Kind::Lifetime
                }
            },
            b'0'..=b'9' => {
                let decimal =
                    !(text[i..].starts_with("0x") || text[i..].starts_with("0b") || text[i..].starts_with("0o"));
                let digits = |mut i: usize| {
                    while i < bytes.len() && word(bytes[i]) {
                        i += 1
                    }
                    i
                };
                // `t.0.1` is not a float
                let after_dot = out.last().is_some_and(|t| t.kind == Kind::Dot);
                i = digits(i);
                let mut float = false;
                if decimal && !after_dot {
                    if bytes.get(i) == Some(&b'.')
                        && !bytes
                            .get(i + 1)
                            .is_some_and(|b| *b == b'.' || *b == b'_' || b.is_ascii_alphabetic())
                    {
                        float = true;
                        i = digits(i + 1);
                    }
                    let exponent = text[start..i].contains(['e', 'E']);
                    if exponent && matches!(bytes[i - 1], b'e' | b'E') && matches!(bytes.get(i), Some(b'-' | b'+')) {
                        i = digits(i + 1)
                    }
                    float |= exponent && !text[start..i].contains("size") || text[start..i].contains('f');
                }
                let sym = symbols.intern(&text[start..i]);
                if float {
                    let of = Primitive::ALL
                        .into_iter()
                        .find(|p| p.is_float() && text[start..i].ends_with(p.name()));
                    symbols.literals.insert(sym, Literal::Float(of));
                    Kind::Float
                } else {
                    let Some(value) = integer(&text[start..i]) else {
                        return err("not an integer");
                    };
                    symbols.literals.insert(sym, value);
                    Kind::Int
                }
            }
            b if word(b) => {
                while i < bytes.len() && word(bytes[i]) {
                    i += 1
                }
                let name = &text[start..i];
                WORDS
                    .iter()
                    .find(|(text, _)| *text == name)
                    .map_or(Kind::Ident, |(_, kind)| *kind)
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
        let sym = if spelled {
            symbols.intern(&text[start..i])
        } else {
            empty
        };
        out.push(Tok { kind, mark: NO_MARK, at: base + start as u32, sym });
    }
    Ok(())
}

/// Kind, value and length of a raw string, or one of bytes or for C.
fn string(text: &str) -> Option<(Kind, String, usize)> {
    let kind = match text.as_bytes()[0] {
        b'b' => Kind::ByteStr,
        b'c' => Kind::CStr,
        _ => Kind::Str,
    };
    let rest = if kind == Kind::Str { text } else { &text[1..] };
    if let Some(raw) = rest.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        let inner = raw[hashes..].strip_prefix('"')?;
        let end = inner.find(&format!("\"{}", "#".repeat(hashes)))?;
        return Some((kind, inner[..end].into(), text.len() - inner.len() + end + 1 + hashes));
    }
    if kind == Kind::Str || !rest.starts_with('"') {
        return None;
    }
    let (value, len) = quoted(rest, '"')?;
    Some((kind, value, len + 1))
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
    Some(Literal::Int(u128::from_str_radix(&digits[..end], radix).ok()?, ty))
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
                    value.push(char::from(u8::from_str_radix(&digits, 16).ok()?));
                }
                'u' => {
                    let digits: String = chars
                        .by_ref()
                        .map(|(_, c)| c)
                        .take_while(|c| *c != '}')
                        .filter(|c| *c != '{')
                        .collect();
                    value.push(char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?);
                }
                '\n' => while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {},
                c => value.push(c),
            },
            _ => value.push(c),
        }
        if quote == '\'' && value.chars().count() > 1 {
            return None;
        }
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
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// Offset just behind a token.
pub fn end_of(tok: Tok, symbols: &Symbols) -> u32 {
    tok.at + tok.kind.text().map_or_else(|| symbols.text(tok.sym).len(), str::len) as u32
}
