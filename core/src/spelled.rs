//! The text of tokens: as they were written, or as `stringify!` and messages show them.
use crate::{glob::*, lex::*, load::X0, mac::*, side::Origin};
use std::sync::atomic::Ordering::*;

impl G {
    /// Is `x` in a rule the raw string that the text of the comment `t` stands for?
    #[cold]
    pub fn same_doc(&self, x: u32, t: u32) -> bool {
        if x.kind() != k::STR || t.kind() != k::STR {
            return false;
        }
        let (a, b) = (self.lit(x.payload()), self.lit(t.payload()));
        b[0] == b'/' && matches!(a[0], b'r' | b'/') && str_bytes(a, 0) == str_bytes(b, 0)
    }
    /// The token `t` at `q`, as it is compared with that of a pattern: `r#a` is another than `a`.
    #[inline]
    pub fn rawed(&self, t: u32, q: u32) -> u32 {
        if t.kind() == k::IDENT && self.is_raw(q) {
            t | 1 << 31
        } else {
            t
        }
    }
    /// Is the name or lifetime at `q` written with an `r#`?
    pub fn is_raw(&self, q: u32) -> bool {
        let t = norm(self.tok(q));
        let start: &[u8] = match t.kind() {
            k::IDENT => b"r#",
            k::LIFE => b"'r#",
            _ => return false,
        };
        self.syms.raws.load(Relaxed) & crate::lex::raw_bit(t.payload()) != 0 && self.has_raw_sign(q, t, start)
    }
    #[cold]
    fn has_raw_sign(&self, q: u32, t: u32, start: &[u8]) -> bool {
        if q < X0 {
            // A token that is made has the place of another one.
            return norm(self.tok(q)) == t && self.src[self.offset(q)..].starts_with(start);
        }
        let side = self.side_of(q);
        side.is_raw || side.origin.place().is_some_and(|q| self.has_raw_sign(q, t, start))
    }
    /// Is the token at `q` the second half of a `<-` or `...`?
    pub fn is_second_half(&self, q: u32) -> bool {
        matches!(self.tok(q), half::MINUS | half::DOT)
    }
    /// The text of a literal, and what follows it.
    pub fn lit(&self, sym: u32) -> &[u8] {
        let o = *self.syms.names.row(sym as usize) as usize;
        &self.src[o..]
    }
    /// Name `n` as it has to be written.
    pub fn raw(&self, n: u32) -> String {
        if n < NKW {
            format!("r#{}", self.name(n))
        } else {
            self.name(n).into()
        }
    }
    pub fn tok_text(&self, t: u32) -> String {
        match t.kind() {
            k::IDENT | k::MACID if t.payload() < NKW => self.raw(t.payload()),
            k::KW if t.payload() >= s::NPRE => "$crate".into(),
            k::IDENT | k::MACID | k::KW => self.name(t.payload()).into(),
            k::LIFE => format!("'{}", self.name(t.payload())),
            k::INT => t.payload().to_string(),
            k::INTBIG | k::FLOAT => {
                let l = self.lit(t.payload());
                String::from_utf8_lossy(&l[..num_end(l)]).into()
            }
            k::STR | k::BSTR => lit_text(self.lit(t.payload())),
            k::CHAR => format!("{:?}", char::from_u32(t.payload()).unwrap_or('?')),
            k::BYTE => format!("b'{}'", std::ascii::escape_default(t.payload() as u8)),
            k::ODD => match t {
                odd::DOLLAR => "$",
                odd::QUEST => "?",
                odd::LEFT_ARROW => "<-",
                odd::DOT3 => "...",
                _ => "~",
            }
            .into(),
            x => PTEXT.get(x.wrapping_sub(k::LP) as usize).copied().unwrap_or("..").into(),
        }
    }
    /// What `stringify!` makes of the tokens `s..e`.
    pub fn text(&self, s: u32, e: u32) -> String {
        let mut o = String::new();
        self.write_text(s, e, &mut o);
        o
    }
    /// Is the token at `q` followed by a space where it was written? In macros all are.
    pub fn spaced(&self, q: u32) -> bool {
        if self.is_second_half(q + 1) {
            return false;
        }
        let Origin::Place(r) = self.origin(q) else { return true };
        let at = self.offset(r);
        // The tokens of a documentation comment are all where that is.
        if self.src[at] == b'/' && !matches!(self.tok(r), k::SLASH | k::DIVEQ) {
            return true;
        }
        self.src[at + self.raw_len(r)].is_ascii_whitespace()
    }
    /// Is there a sign directly behind the token at `q` where it was written?
    pub fn was_before_sign(&self, q: u32) -> bool {
        if self.spaced(q) {
            return false;
        }
        let Origin::Place(r) = self.origin(q) else { return false };
        let rest = &self.src[self.offset(r) + self.raw_len(r)..];
        b"+-*/%^!&|=<>@.,;:#$~?".contains(&rest[0]) && !rest.starts_with(b"//") && !rest.starts_with(b"/*")
    }
    /// Length of a token in the source.
    pub fn raw_len(&self, q: u32) -> usize {
        self.len_at(self.tok(q), &self.src[self.offset(q)..])
    }
    /// The same, where another token may have been put in the place of the one that the source has.
    #[cold]
    pub fn text_len(&self, q: u32) -> usize {
        let text = &self.src[self.offset(q)..];
        let t = self.tok(q).kind();
        if matches!(t, k::STR | k::BSTR) {
            return crate::lex::lit_end(text);
        }
        let quoted = matches!(t, k::CHAR | k::BYTE);
        match text[0] {
            b'0'..=b'9' => crate::lex::num_end(text),
            b'r' if text.starts_with(b"r#") => 2 + crate::unicode::more(&text[2..]),
            b'\'' if !quoted => 1 + crate::unicode::more(&text[1..]),
            b'_' | b'a'..=b'z' | b'A'..=b'Z' | 128.. if !quoted => crate::unicode::more(text),
            _ => self.raw_len(q),
        }
    }
    /// The same for `t`, which is what `l` starts with.
    pub fn len_at(&self, t: u32, l: &[u8]) -> usize {
        let quoted = |c: u8, mut e: usize| {
            while l[e] != c {
                e += 1 + (l[e] == b'\\') as usize;
            }
            e + 1
        };
        match t.kind() {
            k::IDENT if l.starts_with(b"r#") => 2 + self.name(t.payload()).len(),
            k::LIFE if l.starts_with(b"'r#") => 3 + crate::unicode::more(&l[3..]),
            k::INT => l.iter().position(|c| !c.is_ascii_digit()).unwrap(),
            k::ODD if t == odd::SUFFIX => crate::unicode::more(l),
            k::CHAR => quoted(b'\'', 1),
            k::BYTE => quoted(b'\'', 2),
            _ => self.tok_text(t).len(),
        }
    }
    /// The text of the literal `t`, or what follows it, for a macro. `src`: what starts with it, if that is known; the
    /// number that `INT` is may be written in several ways.
    pub fn lit_at(&self, t: u32, src: Option<&[u8]>) -> String {
        if let (k::INT | k::CHAR | k::BYTE | k::ODD, Some(l)) = (t.kind(), src) {
            return String::from_utf8_lossy(&l[..self.len_at(t, l)]).into();
        }
        // A comment.
        if t.kind() == k::STR && self.lit(t.payload())[0] == b'/' {
            return format!(
                "\"{}\"",
                String::from_utf8_lossy(&str_bytes(self.lit(t.payload()), 0))
                    .chars()
                    .flat_map(|c| c.escape_debug())
                    .collect::<String>()
            );
        }
        self.tok_text(t)
    }
    /// The same for the one at `q`.
    pub fn lit_str(&self, q: u32) -> String {
        let t = self.tok(q);
        let from = self.origin(q).place().filter(|r| self.tok(*r) == t);
        self.lit_at(t, from.map(|r| &self.src[self.offset(r)..]))
    }
    /// Adds to `o` what `stringify!` makes of the tokens `s..e`.
    pub fn write_text(&self, s: u32, e: u32, o: &mut String) {
        let mut q = s;
        while q < e {
            let t = self.tok(q);
            let behind = self.behind_tree(q);
            // Is what comes next written right behind it?
            let is_joint = if t.kind() == k::NTO {
                self.write_text(q + 1, behind - 1, o);
                false
            } else if opens(t) {
                self.write_group(q, o);
                !self.spaced(behind - 1)
            } else {
                self.write_token(q, o);
                self.is_joint(q, e)
            };
            q = behind;
            if q < e && needs_space(t, self.tok(q), is_joint) {
                o.push(' ');
            }
        }
    }
    /// The brackets at `q` with what is in them.
    fn write_group(&self, q: u32, o: &mut String) {
        let bracket = |t: u32| PTEXT[t.kind() as usize - k::LP as usize];
        let (open, close) = (self.tok(q), self.behind_tree(q) - 1);
        let is_spaced = open.kind() == k::LC && close > q + 1 && self.spaced(q);
        let space = if is_spaced { " " } else { "" };
        o.push_str(bracket(open));
        o.push_str(space);
        self.write_text(q + 1, close, o);
        o.push_str(space);
        o.push_str(bracket(self.tok(close)));
    }
    /// The token at `q`, which is no bracket.
    fn write_token(&self, q: u32, o: &mut String) {
        let t = self.tok(q);
        let is_life = t.kind() == k::LIFE;
        // Where it is written, if it is still the same token.
        let from = self.origin(q).place().filter(|r| *r >= X0 || self.tok(*r) == t);
        let text_at = |r: u32| &self.src[self.offset(r)..];
        // `'r#async`: what is a keyword has the `r#` in its symbol, whose text ends in front of the `#`.
        let is_raw_life = is_life && from.is_some_and(|r| text_at(r).starts_with(b"'r#"));
        if self.is_raw(q) && !is_raw_life {
            o.push_str(if is_life { "'r#" } else { "r#" });
            o.push_str(self.name(t.payload()));
            return;
        }
        let as_written = is_raw_life || matches!(t.kind(), k::INT | k::CHAR | k::BYTE) || t == odd::SUFFIX;
        match from.filter(|_| as_written) {
            Some(r) => o.push_str(&String::from_utf8_lossy(&text_at(r)[..self.raw_len(r)])),
            None => o.push_str(&self.tok_text(t)),
        }
    }
    /// Is the token behind the one at `q`, of those up to `e`, written right behind it?
    fn is_joint(&self, q: u32, e: u32) -> bool {
        let from = self.origin(q).place();
        // Two parts of one `>>=`.
        if self.tok(q) == k::GT && q >= X0 && q + 1 < e && from.is_some() && self.origin(q + 1).place() == from {
            return true;
        }
        // What stands behind it may be from elsewhere: `$a == $b`.
        !self.spaced(q)
            && (q < X0
                || q + 1 == e
                || from.is_some_and(|r| self.origin(q + 1) == Origin::Place(r + 1))
                || self.is_second_half(q + 1))
    }
}

/// Does `stringify!` write a space between `t` and `next`? `is_joint`: there is none in the text.
fn needs_space(t: u32, next: u32, is_joint: bool) -> bool {
    let is_word = |t: u32| matches!(t.kind(), k::IDENT..=k::LIFE | k::MACID);
    if is_joint {
        return is_word(t) && is_word(next);
    }
    let is_sign = |t: u32| !is_word(t) && !opens(t);
    let is_name = |t: u32| matches!(t.kind(), k::IDENT | k::MACID);
    let is_tight = t == k::DOT && !is_sign(next)
        || t == odd::DOLLAR && (is_name(next) || next.kind() == k::KW)
        || !is_sign(t) && matches!(next, k::COMMA | k::SEMI | k::DOT)
        || next.kind() == k::LP && (is_name(t) || t == kw(s::FN) || t == kw(s::SELFTY) || t == kw(s::PUB))
        || t == k::HASH && next.kind() == k::LB
        || next == k::BANG && is_name(t);
    !is_tight
}

/// Text of punctuation, from `LP` on.
pub const PTEXT: [&str; 47] = [
    "(", "[", "{", ")", "]", "}", ",", ";", ":", "::", ".", "..", "..=", "->", "=>", "#", "@", "=", "*=", "/=", "%=",
    "+=", "-=", "<<=", ">>=", "&=", "^=", "|=", "*", "/", "%", "+", "-", "<<", ">>", "&", "^", "|", "==", "!=", "<",
    ">", "<=", ">=", "&&", "||", "!",
];
