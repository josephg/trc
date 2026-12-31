//! Documentation comments: where they may be, and what macros see of them.
use super::literals::lit_end;
use super::{k, key_of, kw, s, tok, Fault, LexErr, Syms, Token};
use std::sync::atomic::{AtomicU32, Ordering::*};

pub(super) const NOTHING: &str = "found a documentation comment that doesn't document anything";
/// The tokens that a documentation comment may follow within braces.
const DOC_AFTER: u64 = 1 << k::EOF | 1 << k::LC | 1 << k::RC | 1 << k::SEMI | 1 << k::COMMA | 1 << k::RB | 1 << k::LT;
#[inline]
pub(super) fn may_follow(kind: u32) -> bool {
    DOC_AFTER >> kind & 1 != 0
}

/// What is before a comment.
pub(super) struct Before<'a> {
    pub src: &'a [u8],
    /// Where the text begins that is read.
    pub begin: usize,
    /// The first `n` are the tokens.
    pub out: &'a [AtomicU32],
    pub n: usize,
    /// The tokens of the brackets that are open.
    pub open: &'a [u32],
}

/// The documentation comment at `st`, whose text ends at `e`: checks that it is where one may be. Within the arguments
/// or the rules of a macro it is an attribute, for which there is room if there is a token per byte and `spare` more.
/// Returns how many tokens it is, or `None` if something must follow that it is about.
#[cold]
#[inline(never)]
pub(super) fn check(
    before: &Before,
    (st, e): (usize, usize),
    spare: Option<usize>,
    syms: &Syms,
) -> Result<Option<usize>, LexErr> {
    let src = before.src;
    if let Some(p) = (st + 3..e).find(|p| src[*p] == b'\r' && src[*p + 1] != b'\n') {
        return Err(LexErr(p, Fault::BareCr("bare CR not allowed in doc-comment")));
    }
    let inner = src[st + 2] == b'!';
    if let Some(spare) = spare {
        if before.n + 8 > st - before.begin + spare {
            return Err(LexErr(st, Fault::TooManyDocs));
        }
        let text = syms.intern(key_of(src, st, e - st) | 1 << 63, st as u32);
        return Ok(Some(before.push_attribute(inner, text)));
    }
    if inner {
        return if before.takes_inner() {
            Ok(Some(0))
        } else {
            Err(LexErr(st, Fault::Syntax("expected outer doc comment")))
        };
    }
    if before.takes_outer() {
        Ok(None)
    } else if before.open.iter().any(|o| before.is_of_macro(*o as usize)) {
        // There it may be behind anything, `$(..)?` for one. Docs say nothing there, so it goes.
        Ok(Some(0))
    } else {
        Err(LexErr(st, Fault::Else(NOTHING)))
    }
}

impl Before<'_> {
    fn token(&self, i: usize) -> u32 {
        if i < self.n {
            self.out[i].load(Relaxed)
        } else {
            0
        }
    }
    /// The kind of the last token.
    fn last(&self) -> u32 {
        self.n.checked_sub(1).map_or(k::EOF, |i| self.token(i).kind())
    }
    /// Writes `#[doc = ".."]` or `#![doc = ".."]` behind the tokens, and says how many that are. `text`: the symbol of
    /// the comment, which stands for its text.
    fn push_attribute(&self, inner: bool, text: u32) -> usize {
        let name = [tok(k::LB, 4), tok(k::IDENT, s::DOC), k::EQ, tok(k::STR, text), k::RB];
        let tokens = [k::HASH].into_iter().chain(inner.then_some(k::BANG)).chain(name);
        let mut written = 0;
        for (place, t) in self.out[self.n..].iter().zip(tokens) {
            place.store(t, Relaxed);
            written += 1;
        }
        written
    }
    /// Is the `{` at `open` that of a type with fields or variants?
    fn is_of_type(&self, open: usize) -> bool {
        (0..open)
            .rev()
            .take_while(|q| !matches!(self.token(*q).kind(), k::SEMI | k::LC | k::RC))
            .any(|q| {
                let t = self.token(q);
                t == kw(s::STRUCT)
                    || t == kw(s::ENUM)
                    || t == tok(k::IDENT, s::UNION) && self.token(q + 1).kind() == k::IDENT
            })
    }
    /// The bracket of the kind `opening` whose partner is token `close`; the first token if there is none.
    fn partner(&self, close: usize, opening: u32) -> usize {
        let is = |q: usize| self.token(q).kind() == opening && q + self.token(q).payload() as usize == close;
        (1..=close).rev().find(|q| is(*q)).unwrap_or(0)
    }
    /// May `//!` be here? At the start, also after other inner attributes.
    fn takes_inner(&self) -> bool {
        let (src, begin, n) = (self.src, self.begin, self.n);
        match self.last() {
            k::EOF => begin < 2 || src[begin - 1] != b'\n' || src[begin - 2] != b'}',
            k::RB => {
                let q = self.partner(n - 1, k::LB);
                q > 1 && self.token(q - 1) == k::BANG && self.token(q - 2) == k::HASH
            }
            k::LC => !self.is_of_type(n - 1),
            _ => false,
        }
    }
    /// May `///` be here?
    fn takes_outer(&self) -> bool {
        let Some(open) = self.open.last().map(|o| *o as usize) else {
            return may_follow(self.last());
        };
        if self.token(open) == k::LC {
            return may_follow(self.last());
        }
        // Fields of a tuple struct or variant, arguments, elements of an array or, but for the first, of a tuple.
        let behind_name = open > 0 && matches!(self.token(open - 1).kind(), k::IDENT | k::RP | k::RB | k::GT);
        let first = self.n - 1 == open && behind_name == (self.token(open).kind() == k::LP);
        (matches!(self.last(), k::COMMA | k::RB) || first) && !self.is_of_parameters(open)
    }
    /// Is the bracket at `open` that of the parameters of a `fn`?
    fn is_of_parameters(&self, open: usize) -> bool {
        let mut depth = 0;
        for q in (0..open).rev() {
            let t = self.token(q);
            match t.kind() {
                k::RP | k::RB => depth += 1,
                k::RC if depth > 0 => depth += 1,
                k::LP | k::LB | k::LC if depth > 0 => depth -= 1,
                k::LP | k::LB | k::LC | k::RC => return false,
                _ if depth == 0 && t == k::SEMI => return false,
                _ if depth == 0 && t == kw(s::FN) => return true,
                _ => {}
            }
        }
        false
    }
    /// Is the bracket at `open` that of `macro NAME { .. }` or `macro NAME(..) { .. }`?
    fn is_of_macro(&self, open: usize) -> bool {
        let q = if open > 0 && self.token(open - 1).kind() == k::RP {
            self.partner(open - 1, k::LP)
        } else {
            open
        };
        q > 1 && self.token(q - 1).kind() == k::IDENT && self.token(q - 2) == kw(s::MACRO)
    }
}

/// Where the token behind the documentation comment at `at` begins, if no other comment is between them.
#[cold]
pub(super) fn behind(src: &[u8], at: usize) -> usize {
    let end = at + lit_end(&src[at..]);
    end + src[end..].iter().position(|c| !c.is_ascii_whitespace()).unwrap_or(0)
}
