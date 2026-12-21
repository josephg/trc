//! Source text -> token vector.
use crate::types::IntTy;
use crate::util::{bail, Interner, Res, Symbol};

macro_rules! tokens {
    (keywords { $($kw:ident = $ks:literal,)* } reserved { $($rs:literal)* } puncts { $($p:ident = $ps:literal,)* }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum T { Eof, Ident, Lifetime, Int, Char, Byte, Str, ByteStr, Reserved, $($kw,)* $($p,)* }
        /// Interned first, so that a symbol below `KEYWORDS.len()` is a keyword.
        const KEYWORDS: &[(&str, T)] = &[$(($ks, T::$kw),)* $(($rs, T::Reserved),)*];
        pub fn describe(t: T) -> &'static str {
            match t {
                T::Eof => "end of file", T::Ident => "identifier", T::Lifetime => "lifetime", T::Int => "integer",
                T::Char => "char literal", T::Byte => "byte literal", T::Str => "string", T::ByteStr => "byte string",
                T::Reserved => "reserved word", $(T::$kw => $ks,)* $(T::$p => $ps,)*
            }
        }
    };
}
tokens! {
    keywords {
        SelfLower = "self", SelfUpper = "Self", Crate = "crate", Super = "super",
        As = "as", Break = "break", Const = "const", Continue = "continue", Else = "else", Enum = "enum",
        Extern = "extern", False = "false", Fn = "fn", For = "for", If = "if", Impl = "impl", In = "in",
        Let = "let", Loop = "loop", Match = "match", Mod = "mod", Move = "move", Mut = "mut", Pub = "pub",
        Ref = "ref", Return = "return", Static = "static", Struct = "struct", Trait = "trait", True = "true",
        Type = "type", Unsafe = "unsafe", Use = "use", Where = "where", While = "while",
    }
    reserved { "async" "await" "dyn" "abstract" "become" "box" "do" "final" "macro" "override" "priv" "try"
               "typeof" "unsized" "virtual" "yield" }
    puncts {
        ShlEq = "<<=", ShrEq = ">>=", DotDotEq = "..=", AndAnd = "&&", OrOr = "||", EqEq = "==", Ne = "!=",
        Le = "<=", Ge = ">=", PlusEq = "+=", MinusEq = "-=", StarEq = "*=", SlashEq = "/=", PercentEq = "%=",
        CaretEq = "^=", AndEq = "&=", OrEq = "|=", Shl = "<<", Shr = ">>", Arrow = "->", FatArrow = "=>",
        ColonColon = "::", DotDot = "..", Plus = "+", Minus = "-", Star = "*", Slash = "/", Percent = "%",
        Caret = "^", And = "&", Or = "|", Not = "!", Eq = "=", Lt = "<", Gt = ">", At = "@", Dot = ".",
        Comma = ",", Semi = ";", Colon = ":", Hash = "#", LParen = "(", RParen = ")", LBracket = "[",
        RBracket = "]", LBrace = "{", RBrace = "}", Underscore = "_",
    }
}

/// Well-known symbols: the first entries of the keyword list.
pub mod sym {
    use crate::util::Symbol;
    pub const SELF: Symbol = Symbol(0);
    pub const SELF_TY: Symbol = Symbol(1);
    pub const CRATE: Symbol = Symbol(2);
    pub const SUPER: Symbol = Symbol(3);
}

#[derive(Clone, Copy)]
pub struct Token {
    pub kind: T,
    pub suffix: Option<IntTy>,
    pub pos: u32,
    /// Symbol, char value, or index into `Lexed::ints` / `Lexed::strs`.
    pub val: u32,
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub ints: Vec<u64>,
    pub strs: Vec<Vec<u8>>,
}

pub fn intern_keywords(names: &mut Interner) {
    for (s, _) in KEYWORDS {
        names.intern(s);
    }
}

struct Lexer<'a, 'n> {
    text: &'a str,
    src: &'a [u8],
    i: usize,
    names: &'n mut Interner<'a>,
    out: Lexed,
}

pub fn lex<'a>(text: &'a str, names: &mut Interner<'a>) -> Res<Lexed> {
    let out = Lexed { tokens: Vec::with_capacity(text.len() / 4), ints: Vec::new(), strs: Vec::new() };
    let mut lx = Lexer { text, src: text.as_bytes(), i: 0, names, out };
    lx.run()?;
    Ok(lx.out)
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}
fn is_ident_char(c: u8) -> bool {
    const TABLE: [bool; 256] = {
        let mut t = [false; 256];
        let mut c = 0;
        while c < 256 {
            t[c] = (c as u8).is_ascii_alphanumeric() || c as u8 == b'_';
            c += 1;
        }
        t
    };
    TABLE[c as usize]
}

impl<'a> Lexer<'a, '_> {
    fn at(&self, k: usize) -> u8 {
        self.src.get(self.i + k).copied().unwrap_or(0)
    }
    /// How many of the next bytes satisfy `f`.
    fn run_length(&self, f: impl Fn(u8) -> bool) -> usize {
        let rest = &self.src[self.i..];
        rest.iter().position(|&c| !f(c)).unwrap_or(rest.len())
    }
    fn push(&mut self, kind: T, pos: usize, val: u32) {
        self.out.tokens.push(Token { kind, suffix: None, pos: pos as u32, val });
    }

    fn run(&mut self) -> Res<()> {
        loop {
            let c = self.at(0);
            let start = self.i;
            match c {
                b' ' | b'\n' | b'\t' | b'\r' => {
                    self.i += self.run_length(|c| matches!(c, b' ' | b'\n' | b'\t' | b'\r'));
                }
                b'/' if self.at(1) == b'/' => {
                    self.i += self.run_length(|c| c != b'\n');
                }
                b'/' if self.at(1) == b'*' => self.block_comment()?,
                b'b' if self.at(1) == b'\'' => {
                    self.i += 2;
                    let v = self.char_body(true, start)?;
                    self.push(T::Byte, start, v);
                }
                b'b' if self.at(1) == b'"' => {
                    self.i += 1;
                    self.string(true, start)?;
                }
                b'"' => self.string(false, start)?,
                b'0'..=b'9' => self.number(start)?,
                b'\'' => self.quote(start)?,
                _ if is_ident_start(c) => {
                    let s = self.ident();
                    if s.0 < KEYWORDS.len() as u32 {
                        self.push(KEYWORDS[s.0 as usize].1, start, s.0);
                    } else if self.i - start == 1 && c == b'_' {
                        self.push(T::Underscore, start, 0);
                    } else {
                        self.push(T::Ident, start, s.0);
                    }
                }
                _ => {
                    if self.i >= self.src.len() {
                        self.push(T::Eof, start, 0);
                        return Ok(());
                    }
                    let (kind, len) = self.punct()?;
                    self.i += len;
                    self.push(kind, start, 0);
                }
            }
        }
    }

    fn ident(&mut self) -> Symbol {
        let start = self.i;
        self.i += self.run_length(is_ident_char);
        self.names.intern(&self.text[start..self.i])
    }

    fn block_comment(&mut self) -> Res<()> {
        let start = self.i;
        let mut depth = 0;
        loop {
            match (self.at(0), self.at(1)) {
                (b'/', b'*') => {
                    depth += 1;
                    self.i += 2;
                }
                (b'*', b'/') => {
                    depth -= 1;
                    self.i += 2;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                _ if self.i >= self.src.len() => bail!(start as u32, "unterminated block comment"),
                _ => self.i += 1,
            }
        }
    }

    fn number(&mut self, start: usize) -> Res<()> {
        let radix = match (self.at(0), self.at(1)) {
            (b'0', b'x') => 16,
            (b'0', b'o') => 8,
            (b'0', b'b') => 2,
            _ => 10,
        };
        if radix != 10 {
            self.i += 2;
        }
        let (mut value, mut digits) = (0u64, 0);
        loop {
            let c = self.at(0);
            if c != b'_' {
                let Some(d) = (c as char).to_digit(radix) else { break };
                digits += 1;
                value = match value.checked_mul(radix as u64).and_then(|v| v.checked_add(d as u64)) {
                    Some(v) => v,
                    None => bail!(start as u32, "integer literal is too large"),
                };
            }
            self.i += 1;
        }
        if digits == 0 {
            bail!(start as u32, "integer literal has no digits");
        }
        let mut suffix = None;
        if is_ident_start(self.at(0)) || self.at(0).is_ascii_digit() {
            let s = self.i;
            while is_ident_char(self.at(0)) {
                self.i += 1;
            }
            suffix = IntTy::from_name(&self.text[s..self.i]);
            if suffix.is_none() {
                bail!(start as u32, "invalid integer suffix `{}`", &self.text[s..self.i]);
            }
        }
        let val = self.out.ints.len() as u32;
        self.out.ints.push(value);
        self.out.tokens.push(Token { kind: T::Int, suffix, pos: start as u32, val });
        Ok(())
    }

    /// A char literal or a lifetime.
    fn quote(&mut self, start: usize) -> Res<()> {
        if is_ident_start(self.at(1)) && self.at(2) != b'\'' {
            self.i += 1;
            let s = self.ident();
            self.push(T::Lifetime, start, s.0);
            return Ok(());
        }
        self.i += 1;
        let v = self.char_body(false, start)?;
        self.push(T::Char, start, v);
        Ok(())
    }

    /// The rest of a char or byte literal, after the opening quote.
    fn char_body(&mut self, byte: bool, start: usize) -> Res<u32> {
        let v = match self.at(0) {
            b'\\' => self.escape(byte)?,
            b'\'' | b'\n' | b'\r' | b'\t' | 0 => bail!(start as u32, "malformed char literal"),
            c if byte && c >= 0x80 => bail!(start as u32, "non-ASCII byte literal"),
            _ => {
                let c = self.text[self.i..].chars().next().unwrap();
                self.i += c.len_utf8();
                c as u32
            }
        };
        if self.at(0) != b'\'' {
            bail!(start as u32, "unterminated char literal");
        }
        self.i += 1;
        Ok(v)
    }

    fn string(&mut self, byte: bool, start: usize) -> Res<()> {
        self.i += 1;
        let mut buf = Vec::new();
        loop {
            match self.at(0) {
                b'"' => break,
                b'\\' => {
                    let v = self.escape(byte)?;
                    if byte {
                        buf.push(v as u8);
                    } else {
                        let c = char::from_u32(v).unwrap();
                        buf.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                    }
                }
                _ if self.i >= self.src.len() => bail!(start as u32, "unterminated string"),
                b'\r' if self.at(1) == b'\n' => self.i += 1, // rustc normalises CRLF
                c if byte && c >= 0x80 => bail!(start as u32, "non-ASCII byte string"),
                c => {
                    buf.push(c);
                    self.i += 1;
                }
            }
        }
        self.i += 1;
        let val = self.out.strs.len() as u32;
        self.out.strs.push(buf);
        self.push(if byte { T::ByteStr } else { T::Str }, start, val);
        Ok(())
    }

    fn escape(&mut self, byte: bool) -> Res<u32> {
        let pos = self.i as u32;
        let c = self.at(1);
        self.i += 2;
        Ok(match c {
            b'n' => 10,
            b'r' => 13,
            b't' => 9,
            b'\\' => 92,
            b'0' => 0,
            b'\'' => 39,
            b'"' => 34,
            b'x' => {
                let hex = |c: u8| (c as char).to_digit(16);
                let (Some(h), Some(l)) = (hex(self.at(0)), hex(self.at(1))) else { bail!(pos, "bad \\x escape") };
                self.i += 2;
                if !byte && h > 7 {
                    bail!(pos, "\\x escape out of range");
                }
                h * 16 + l
            }
            b'u' if !byte && self.at(0) == b'{' => {
                self.i += 1;
                let (mut v, mut n) = (0, 0);
                while self.at(0) != b'}' {
                    if self.at(0) != b'_' {
                        let Some(d) = (self.at(0) as char).to_digit(16) else { bail!(pos, "bad \\u escape") };
                        n += 1;
                        if n > 6 {
                            bail!(pos, "\\u escape too long");
                        }
                        v = v * 16 + d;
                    }
                    self.i += 1;
                }
                self.i += 1;
                if n == 0 || char::from_u32(v).is_none() {
                    bail!(pos, "invalid \\u escape");
                }
                v
            }
            _ => bail!(pos, "unknown escape"),
        })
    }

    fn punct(&self) -> Res<(T, usize)> {
        let (a, b, c) = (self.at(0), self.at(1), self.at(2));
        // `x=` forms share a shape: operator, or operator followed by `=`.
        let eq = |plain: T, with_eq: T| if b == b'=' { (with_eq, 2) } else { (plain, 1) };
        Ok(match a {
            b'<' if b == b'<' => if c == b'=' { (T::ShlEq, 3) } else { (T::Shl, 2) },
            b'>' if b == b'>' => if c == b'=' { (T::ShrEq, 3) } else { (T::Shr, 2) },
            b'.' if b == b'.' => if c == b'=' { (T::DotDotEq, 3) } else { (T::DotDot, 2) },
            b'&' if b == b'&' => (T::AndAnd, 2),
            b'|' if b == b'|' => (T::OrOr, 2),
            b'-' if b == b'>' => (T::Arrow, 2),
            b'=' if b == b'>' => (T::FatArrow, 2),
            b':' if b == b':' => (T::ColonColon, 2),
            b'<' => eq(T::Lt, T::Le),
            b'>' => eq(T::Gt, T::Ge),
            b'=' => eq(T::Eq, T::EqEq),
            b'!' => eq(T::Not, T::Ne),
            b'+' => eq(T::Plus, T::PlusEq),
            b'-' => eq(T::Minus, T::MinusEq),
            b'*' => eq(T::Star, T::StarEq),
            b'/' => eq(T::Slash, T::SlashEq),
            b'%' => eq(T::Percent, T::PercentEq),
            b'^' => eq(T::Caret, T::CaretEq),
            b'&' => eq(T::And, T::AndEq),
            b'|' => eq(T::Or, T::OrEq),
            b'.' => (T::Dot, 1),
            b'@' => (T::At, 1),
            b',' => (T::Comma, 1),
            b';' => (T::Semi, 1),
            b':' => (T::Colon, 1),
            b'#' => (T::Hash, 1),
            b'(' => (T::LParen, 1),
            b')' => (T::RParen, 1),
            b'[' => (T::LBracket, 1),
            b']' => (T::RBracket, 1),
            b'{' => (T::LBrace, 1),
            b'}' => (T::RBrace, 1),
            _ => bail!(self.i as u32, "unexpected character `{}`", self.text[self.i..].chars().next().unwrap_or('?')),
        })
    }
}
