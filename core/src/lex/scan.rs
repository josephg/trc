//! Cuts a text into tokens.
//!
//! What a token is made of is spread over three: `Lexer` is what stays the same, `State` what is seldom looked at, and
//! `Cursor` what each token needs. The last one is handed on by value, to what is called for few tokens and gives it
//! back: so it stays in registers.
use super::blocks::{block, classify, starts_name, word};
use super::docs::{self, NOTHING};
use super::literals::{fraction, number, quoted, skip_raw, skip_str, ONE};
use super::names::{forced, named, prefix, raw_name, suffix, wide, wide_name};
use super::{half, k, key_of, kw, odd, s, tok, LexErr, Loose, Syms, Token, NKW, PREFIX, Fault};
use crate::unicode;
use std::sync::atomic::{AtomicU32, Ordering::*};

/// Punctuation that needs no look at anything else, by its first byte.
#[derive(Clone, Copy)]
#[repr(align(4))] // so its place in the table is found by a shift
struct Punct {
    /// The kind of the token, or 0.
    alone: u8,
    /// If a `=` follows, or 0.
    with_equals: u8,
    /// If the same byte follows, or 0.
    doubled: u8,
}
/// Without `!` and `#`.
#[rustfmt::skip]
static PUNCT: [Punct; 128] = {
    let mut t = [Punct { alone: 0, with_equals: 0, doubled: 0 }; 128];
    macro_rules! p {
        ($c:literal, $a:expr, $e:expr, $d:expr) => {
            t[$c as usize] = Punct { alone: $a as u8, with_equals: $e as u8, doubled: $d as u8 }
        };
    }
    p!(b',', k::COMMA, 0, 0);
    p!(b';', k::SEMI, 0, 0);
    p!(b'@', k::AT, 0, 0);
    p!(b'=', k::EQ, k::EQEQ, 0);
    p!(b'+', k::PLUS, k::ADDEQ, 0);
    p!(b'*', k::STAR, k::MULEQ, 0);
    p!(b'%', k::PCT, k::REMEQ, 0);
    p!(b'^', k::XOR, k::XOREQ, 0);
    p!(b'&', k::AND, k::ANDEQ, k::ANDAND);
    p!(b'|', k::OR, k::OREQ, k::OROR);
    p!(b'-', k::MINUS, k::SUBEQ, 0);
    p!(b'<', k::LT, k::LE, k::SHL);
    p!(b'>', k::GT, k::GE, k::SHR);
    p!(b':', k::COLON, 0, k::PATH);
    p!(b'.', k::DOT, 0, k::DOT2);
    t
};

/// The `name!` of a macro that is called.
#[derive(Clone, Copy)]
struct Called {
    /// How many brackets were open there.
    depth: usize,
    /// The number of the token `!`.
    bang: u32,
}
impl Called {
    /// Are its brackets among those that are `open`, given by their tokens? They are right behind the `!`, or behind
    /// one name as in `macro_rules! name {`.
    fn is_open(self, open: &[u32]) -> bool {
        // What is open at this depth was opened behind the `!`, by this call or by something later.
        open.get(self.depth).is_some_and(|bracket| bracket - self.bang < 3)
    }
}

/// The last documentation comment that must be about something.
struct LastDoc {
    /// The number of the token behind it; none has this one if there was no comment.
    next: usize,
    at: usize,
}

/// `POS`: `State::pos` is there; `AT`: `places` is, where the place of each token is to go.
#[derive(Clone, Copy)]
pub(super) struct Lexer<'a, const POS: bool, const AT: bool> {
    pub src: &'a [u8],
    pub begin: usize,
    pub end: usize,
    pub out: &'a [AtomicU32],
    pub syms: &'a Syms,
    pub places: &'a [AtomicU32],
    /// See `Syms::strict`.
    strict: bool,
    /// See `note_block`.
    marks: &'a [AtomicU32],
}

struct State<'a> {
    /// Where each token begins.
    pos: Option<&'a mut Vec<u32>>,
    loose: Option<&'a mut Loose>,
    /// The tokens of the brackets that are open.
    open: Vec<u32>,
    /// The outermost `name!` that something open belongs to.
    called: Option<Called>,
    doc: LastDoc,
}
impl State<'_> {
    fn in_macro(&self) -> bool {
        self.called.is_some_and(|called| called.is_open(&self.open))
    }
}

/// How far the text is read: `n` tokens, and the block of 64 bytes at `base` with a bit for each byte.
#[derive(Clone, Copy)]
struct Cursor {
    n: usize,
    base: usize,
    /// Which bytes may be in names.
    words: u64,
    /// Where tokens begin that are still to be read: a run of `words`, or any other byte that is no white space.
    starts: u64,
    newlines: u64,
    /// The end of the last token or comment that may be longer than a byte.
    tail: usize,
}

/// Cuts a text into tokens: see `lex`.
pub(super) fn scan<const POS: bool, const AT: bool>(
    src: &[u8],
    (begin, end): (usize, usize),
    out: &[AtomicU32],
    syms: &Syms,
    pos: Option<&mut Vec<u32>>,
    places: &[AtomicU32],
    loose: Option<&mut Loose>,
) -> Result<usize, LexErr> {
    let strict = loose.as_ref().and_then(|l| l.strict).unwrap_or(syms.strict);
    let marks = if POS { &[][..] } else { syms.blocks };
    let lexer = Lexer::<POS, AT> { src, begin, end, out, syms, places, strict, marks };
    let doc = LastDoc { next: usize::MAX, at: 0 };
    lexer.run(State { pos, loose, open: Vec::with_capacity(64), called: None, doc })
}

impl<const POS: bool, const AT: bool> Lexer<'_, POS, AT> {
    fn run(self, mut state: State) -> Result<usize, LexErr> {
        let (src, state) = (self.src, &mut state);
        let mut cur = Cursor { n: 0, base: self.begin, words: 0, starts: 0, newlines: 0, tail: self.begin };
        self.load(&mut cur, self.begin, 0);
        loop {
            while cur.starts == 0 {
                cur.base += 64;
                if cur.base >= self.end {
                    return self.finish(state, cur);
                }
                self.load(&mut cur, 0, 0);
            }
            let off = cur.starts.trailing_zeros() as usize;
            let st = cur.base + off;
            let c = src[st];
            cur.starts &= cur.starts - 1;
            if cur.words >> off & 1 != 0 {
                self.word(state, &mut cur, st, c)?;
                continue;
            }
            let next = src[st + 1];
            match c {
                b'(' => self.open(state, &mut cur, st, k::LP),
                b')' => self.close(state, &mut cur, st, k::RP, k::LP)?,
                b'{' => self.open(state, &mut cur, st, k::LC),
                b'}' => self.close(state, &mut cur, st, k::RC, k::LC)?,
                b'[' => self.open(state, &mut cur, st, k::LB),
                b']' => self.close(state, &mut cur, st, k::RB, k::LB)?,
                b'/' if next == b'/' => self.line_comment(state, &mut cur, st)?,
                b'/' if next == b'*' => cur = self.block_comment(state, cur, st)?,
                b'/' if next == b'=' => self.push_two(state, &mut cur, k::DIVEQ, st),
                b'/' => self.push(state, &mut cur, k::SLASH, st),
                b'"' => self.string(state, &mut cur, st)?,
                b'\'' => cur = self.quote(state, cur, st, next)?,
                128.. => cur = self.wide(state, cur, st)?,
                b'!' => self.bang(state, &mut cur, st, next),
                b'#' => cur = self.hash(state, cur, st, next)?,
                _ => self.punctuation(state, &mut cur, st, c, next)?,
            }
        }
    }

    /// Token `i`, which is there.
    #[inline(always)]
    fn token(&self, i: usize) -> u32 {
        self.out[i].load(Relaxed)
    }
    #[inline(always)]
    fn push(&self, state: &mut State, cur: &mut Cursor, t: u32, at: usize) {
        self.out[cur.n].store(t, Relaxed);
        if POS {
            if let Some(v) = &mut state.pos {
                v.push(at as u32)
            }
        }
        if AT {
            self.places[cur.n].store(at as u32, Relaxed);
        }
        cur.n += 1;
    }
    /// One of two bytes, of which only the first is read.
    #[inline(always)]
    fn push_two(&self, state: &mut State, cur: &mut Cursor, kind: u32, at: usize) {
        self.push(state, cur, kind, at);
        self.go_on(cur, at + 2);
    }
    /// Takes the last token back.
    fn pop(&self, state: &mut State, cur: &mut Cursor) {
        cur.n -= 1;
        if POS {
            if let Some(v) = &mut state.pos {
                v.pop();
            }
        }
    }
    /// Notes for `G::offset` how many tokens are before the block at `base`, but for the first one, and above that
    /// where in it the next can start. Blocks within comments and literals have 0. Two stretches of source never have
    /// the same word. `from`: the first place that still counts, before which `more` tokens end that are not there yet.
    #[inline(always)]
    fn note_block(&self, cur: &Cursor, from: usize, more: usize) {
        if !self.marks.is_empty() && cur.base != self.begin && cur.base < self.end {
            let within = from.max(cur.base) - cur.base;
            self.marks[cur.base >> 6].store((cur.n + more) as u32 | (within << 26) as u32, Relaxed);
        }
    }
    /// Reads the block at `base`. `from`, `more`: as in `note_block`.
    #[inline(always)]
    fn load(&self, cur: &mut Cursor, from: usize, more: usize) {
        let base = cur.base;
        let (words, blanks, newlines) = classify(block(self.src, base));
        let goes_on = base > self.begin && word(self.src[base - 1]);
        cur.words = words;
        cur.newlines = newlines;
        cur.starts = !blanks & !(words & (words << 1 | goes_on as u64));
        self.note_block(cur, from, more);
        if from > base {
            cur.starts &= !0 << (from - base);
        }
        if self.end < base + 64 {
            cur.starts &= if self.end > base { !(!0 << (self.end - base)) } else { 0 };
        }
    }
    /// Goes on at `to`, which may lie blocks ahead.
    #[inline(always)]
    fn seek(&self, cur: &mut Cursor, to: usize, more: usize) {
        if to - cur.base < 64 {
            cur.starts &= !0 << (to - cur.base);
        } else {
            cur.base += (to - cur.base) & !63;
            self.load(cur, to, more);
        }
    }
    /// The same behind a token that ends at `end`.
    #[inline(always)]
    fn go_on(&self, cur: &mut Cursor, end: usize) {
        cur.tail = end;
        self.seek(cur, end, 0);
    }

    /// An identifier, a keyword or a number: the run ends at the next clear bit.
    #[inline(always)]
    fn word(&self, state: &mut State, cur: &mut Cursor, st: usize, c: u8) -> Result<(), LexErr> {
        let (src, off) = (self.src, st - cur.base);
        let mut len = (!(cur.words >> off)).trailing_zeros() as usize;
        let leaves_block = off + len >= 64;
        if leaves_block {
            len += src[st + len..].iter().take_while(|c| word(**c)).count();
            self.seek(cur, st + len, 1);
        }
        let e = st + len;
        cur.tail = e;
        if c > b'9' {
            if c == b'b' && len == 1 && matches!(src[e], b'"' | b'\'') {
                *cur = self.bytes(state, *cur, st)?;
                return Ok(());
            }
            let sym = self.syms.intern(key_of(src, st, len), st as u32);
            self.push(state, cur, tok(k::IDENT + (sym < NKW) as u32, sym), st);
            return Ok(());
        }
        let digits = src[st..e].iter().take_while(|c| c.is_ascii_digit());
        let (count, v) =
            digits.fold((0, 0u64), |(count, v), c| (count + 1, v.wrapping_mul(10).wrapping_add((c - b'0') as u64)));
        if count == len && len < 8 && (c != b'0' || len == 1) && !self.has_fraction(st, e) {
            self.push(state, cur, tok(k::INT, v as u32), st);
        } else {
            *cur = self.long_number(state, *cur, st, e, leaves_block)?;
        }
        Ok(())
    }
    /// Does the number `st..e` go on behind a dot? In a macro, `$x.0.$f()` is of the fields `0` and `$f`: the `0.` is
    /// no number.
    #[inline(always)]
    fn has_fraction(&self, st: usize, e: usize) -> bool {
        let src = self.src;
        let is_field = || src[e + 1] == b'$' && st > 1 && src[st - 1] == b'.' && src[st - 2] != b'.';
        src[e] == b'.' && fraction(src, e) && !is_field()
    }
    /// A number that is written otherwise than with a few digits. The run of letters and digits ends at `e`, which can
    /// be within the number; `leaves_block`: that is in another block than its start.
    fn long_number(
        &self,
        state: &mut State,
        mut cur: Cursor,
        st: usize,
        e: usize,
        leaves_block: bool,
    ) -> Result<Cursor, LexErr> {
        let (end, kind) = number(self.src, st)?;
        let sym = self.syms.intern(key_of(self.src, st, end - st), st as u32);
        self.push(state, &mut cur, tok(kind, sym), st);
        if leaves_block && !self.marks.is_empty() {
            self.marks[cur.base >> 6].store(0, Relaxed);
        }
        if end != e {
            self.go_on(&mut cur, end);
        }
        if leaves_block {
            self.note_block(&cur, end, 0);
        }
        Ok(cur)
    }

    #[inline(always)]
    fn open(&self, state: &mut State, cur: &mut Cursor, st: usize, kind: u32) {
        state.open.push(cur.n as u32);
        self.push(state, cur, kind, st);
    }
    /// A bracket that must close one of the kind `opening`, which gets the distance to it.
    #[inline(always)]
    fn close(&self, state: &mut State, cur: &mut Cursor, st: usize, closing: u32, opening: u32) -> Result<(), LexErr> {
        let Some(o) = state.open.pop() else {
            *cur = self.close_loose(state, *cur, st, closing)?;
            return Ok(());
        };
        if self.token(o as usize) != opening {
            return Err(self.wrong_partner(state, o, st));
        }
        if state.doc.next == cur.n {
            return Err(LexErr(state.doc.at, Fault::Else(NOTHING)));
        }
        self.out[o as usize].store(tok(opening, cur.n as u32 - o), Relaxed);
        self.push(state, cur, closing, st);
        Ok(())
    }
    /// Nothing is open here: a `}` may close what another chunk opens.
    #[cold]
    #[inline(never)]
    fn close_loose(&self, state: &mut State, mut cur: Cursor, st: usize, closing: u32) -> Result<Cursor, LexErr> {
        let Some(loose) = state.loose.as_mut().filter(|_| closing == k::RC) else {
            return Err(LexErr(st, Fault::Unmatched));
        };
        if state.doc.next == cur.n {
            return Err(LexErr(state.doc.at, Fault::Else(NOTHING)));
        }
        loose.close.push(cur.n as u32);
        self.push(state, &mut cur, closing, st);
        Ok(cur)
    }
    /// The bracket at `st` cannot close the innermost one, which is token `last`.
    #[cold]
    #[inline(never)]
    fn wrong_partner(&self, state: &State, last: u32, st: usize) -> LexErr {
        let open = state.open.iter().chain([&last]);
        let kinds = open.map(|o| self.token(*o as usize).kind()).collect();
        wrong_bracket(self.src, st, self.end, kinds)
    }

    #[inline(always)]
    fn line_comment(&self, state: &mut State, cur: &mut Cursor, st: usize) -> Result<(), LexErr> {
        let src = self.src;
        let is_doc = src[st + 2] == b'/' && src[st + 3] != b'/' || src[st + 2] == b'!';
        // To the next newline.
        let newlines = cur.newlines & !0 << (st - cur.base);
        if newlines != 0 {
            cur.tail = cur.base + newlines.trailing_zeros() as usize;
            cur.starts &= !0 << newlines.trailing_zeros();
        } else {
            self.behind_line(cur);
        }
        if is_doc {
            let before_newline = src[cur.tail] == b'\n' && src[cur.tail - 1] == b'\r';
            cur.n += self.documentation(state, cur.n, st, cur.tail - before_newline as usize)?;
            self.note_block(cur, cur.tail, 0);
        }
        Ok(())
    }
    /// Goes to the first newline behind this block.
    #[inline(always)]
    fn behind_line(&self, cur: &mut Cursor) {
        loop {
            cur.base += 64;
            if cur.base >= self.end {
                (cur.tail, cur.starts) = (self.end, 0);
                return;
            }
            let (_, _, newlines) = classify(block(self.src, cur.base));
            if newlines != 0 {
                cur.tail = cur.base + newlines.trailing_zeros() as usize;
                return self.load(cur, cur.tail, 0);
            }
        }
    }
    /// There may be others in it.
    fn block_comment(&self, state: &mut State, mut cur: Cursor, st: usize) -> Result<Cursor, LexErr> {
        let src = self.src;
        let (mut depth, mut p) = (1, st + 2);
        while depth > 0 {
            if p >= self.end {
                return Err(LexErr(st, Fault::Else("unterminated block comment")));
            }
            match (src[p], src[p + 1]) {
                (b'*', b'/') => {
                    depth -= 1;
                    p += 2;
                }
                (b'/', b'*') => {
                    depth += 1;
                    p += 2;
                }
                _ => p += 1,
            }
        }
        if src[st + 2] == b'!' || src[st + 2] == b'*' && !matches!(src[st + 3], b'*' | b'/') {
            cur.n += self.documentation(state, cur.n, st, p - 2)?;
        }
        self.go_on(&mut cur, p);
        Ok(cur)
    }
    /// The documentation comment at `st`, whose text ends at `e`, behind `n` tokens. For macros it is an attribute:
    /// returns how many tokens that has.
    #[inline(always)]
    fn documentation(&self, state: &mut State, n: usize, st: usize, e: usize) -> Result<usize, LexErr> {
        let all = state.loose.as_ref().is_some_and(|l| l.docs);
        // Never if this comes right behind another one that is about something.
        let inside = all || state.in_macro();
        let in_braces = || state.open.last().is_none_or(|o| self.token(*o as usize) == k::LC);
        let may_follow = || n == 0 || docs::may_follow(self.token(n - 1).kind());
        // Mostly: behind another one, or before an item, a field or a statement. A CR in it: see `load::cut::text`.
        let usual = self.src[st + 2] != b'!'
            && (state.doc.next == n || !inside && in_braces() && may_follow())
            && !(POS && self.src[st..e].contains(&b'\r'));
        let made = if usual {
            None
        } else {
            let spare = if all {
                usize::MAX / 2
            } else if POS {
                128
            } else {
                0
            };
            let before = docs::Before { src: self.src, begin: self.begin, out: self.out, n, open: &state.open };
            docs::check(&before, (st, e), inside.then_some(spare), self.syms)?
        };
        let Some(made) = made else {
            self.check_last_doc(state, n)?;
            state.doc = LastDoc { next: n, at: st };
            return Ok(0);
        };
        if POS {
            if let Some(v) = &mut state.pos {
                v.extend((0..made).map(|_| st as u32));
            }
        }
        if AT {
            self.places[n..n + made]
                .iter()
                .for_each(|place| place.store(st as u32, Relaxed));
        }
        Ok(made)
    }
    /// A `;` alone is nothing that a comment can be about. Looked at late, as there are many of them.
    #[inline(always)]
    fn check_last_doc(&self, state: &State, n: usize) -> Result<(), LexErr> {
        if state.doc.next >= n {
            return Ok(());
        }
        match self.token(state.doc.next) {
            k::SEMI => Err(LexErr(state.doc.at, Fault::Else(NOTHING))),
            t if t == kw(s::ELSE) => {
                let at = docs::behind(self.src, state.doc.at);
                Err(LexErr(at, Fault::Syntax("expected expression, found keyword `else`")))
            }
            _ => Ok(()),
        }
    }

    /// The name right before the quote or `#` at `st`, if it is not the suffix of another literal.
    #[inline(always)]
    fn name_before(&self, n: usize, st: usize) -> Option<usize> {
        if st == self.begin || !word(self.src[st - 1]) || n > 0 && self.token(n - 1) == odd::SUFFIX {
            return None;
        }
        let behind_suffix = n > 2 && self.token(n - 3) == odd::SUFFIX && self.token(n - 2) == k::HASH;
        prefix(self.src, self.begin, st, behind_suffix)
    }
    /// Goes on behind a literal that ends at `e`, which may have a suffix.
    #[inline(always)]
    fn behind_literal(&self, state: &mut State, cur: &mut Cursor, mut e: usize) -> Result<(), LexErr> {
        if starts_name(self.src[e]) || self.src[e] > 127 {
            let end = suffix(self.src, e)?;
            if end > e {
                self.push(state, cur, odd::SUFFIX, e);
            }
            e = end;
        }
        self.go_on(cur, e);
        Ok(())
    }
    /// The symbol for the text `s..e` of a string literal.
    #[inline(always)]
    fn intern_string(&self, s: usize, e: usize) -> u32 {
        self.syms.intern(key_of(self.src, s, e - s) | 1 << 63, s as u32)
    }
    /// `b".."` or `b'.'`
    fn bytes(&self, state: &mut State, mut cur: Cursor, st: usize) -> Result<Cursor, LexErr> {
        let (t, e) = if self.src[st + 1] == b'"' {
            let e = skip_str(self.src, st, st + 1, self.end)?;
            (tok(k::BSTR, self.intern_string(st, e)), e)
        } else {
            let (v, e) = quoted(self.src, st, st + 1)?;
            (tok(k::BYTE, v), e)
        };
        self.push(state, &mut cur, t, st);
        self.behind_literal(state, &mut cur, e)?;
        Ok(cur)
    }
    /// A string whose quote is at `st`. What tells its kind stands before it, and was taken for a name.
    #[inline(always)]
    fn string(&self, state: &mut State, cur: &mut Cursor, st: usize) -> Result<(), LexErr> {
        let src = self.src;
        let (mut s, mut raw) = (st, false);
        if let Some(name) = self.name_before(cur.n, st) {
            let is_kind = match &src[name..st] {
                b"c" => self.strict,
                b"r" | b"br" => true,
                b"cr" => self.strict,
                _ => false,
            };
            if is_kind {
                (s, raw) = (name, src[st - 1] == b'r');
            } else if self.strict {
                return Err(LexErr(name, Fault::Else(PREFIX)));
            }
        }
        let e = if raw {
            skip_raw(src, s, st, self.end)?
        } else {
            skip_str(src, s, st, self.end)?
        };
        if s != st {
            self.pop(state, cur);
        }
        let kind = if s == st || src[s] == b'r' { k::STR } else { k::BSTR };
        self.push(state, cur, tok(kind, self.intern_string(s, e)), s);
        self.behind_literal(state, cur, e)
    }
    /// The character or the lifetime at `st`; `next`: the byte behind the quote.
    fn quote(&self, state: &mut State, mut cur: Cursor, st: usize, next: u8) -> Result<Cursor, LexErr> {
        let (src, p) = (self.src, st + 1);
        if self.strict {
            if let Some(name) = self.name_before(cur.n, st) {
                return Err(LexErr(name, Fault::Else(PREFIX)));
            }
        }
        let (sym, e) = if starts_name(next) && src[st + 2] != b'\'' {
            self.lifetime(st)?
        } else if next > 127 && named(src, p) && src[p + unicode::first(&src[p..]).map_or(0, |c| c.1)] != b'\'' {
            let (sym, e) = wide_name(src, p, self.syms);
            if src[e] == b'\'' {
                return Err(LexErr(st, Fault::Else(ONE)));
            }
            if src[e] == b'#' && self.strict {
                return Err(LexErr(st, Fault::Else(PREFIX)));
            }
            (sym, e)
        } else {
            let (v, e) = quoted(src, st, st)?;
            self.push(state, &mut cur, tok(k::CHAR, v), st);
            self.behind_literal(state, &mut cur, e)?;
            return Ok(cur);
        };
        self.push(state, &mut cur, tok(k::LIFE, sym), st);
        self.go_on(&mut cur, e);
        Ok(cur)
    }
    /// The name and the end of the lifetime at `st`, which begins with an ASCII letter.
    fn lifetime(&self, st: usize) -> Result<(u32, usize), LexErr> {
        let (src, p) = (self.src, st + 1);
        let e = p + src[p..].iter().take_while(|c| word(**c)).count();
        let own_name = |e: usize| self.syms.intern(key_of(src, p, e - p), p as u32);
        match src[e] {
            b'\'' => Err(LexErr(st, Fault::Else(ONE))),
            b'#' if self.strict => {
                if &src[p..e] != b"r" || !named(src, e + 1) {
                    return Err(LexErr(st, Fault::Else(PREFIX)));
                }
                let (sym, end) = raw_name(src, e + 1, self.syms)?;
                if src[end] == b'\'' {
                    return Err(LexErr(st, Fault::Else(ONE)));
                }
                // `'r#loop` is another than `'loop`, which nothing may be called.
                let reserved = sym < NKW && sym != s::STATIC || self.syms.e24 && sym == s::GEN;
                Ok((if reserved { own_name(end) } else { sym }, end))
            }
            // The name goes on, see `wide`.
            128.. => Ok((0, e)),
            _ => Ok((own_name(e), e)),
        }
    }
    /// A character that is not ASCII: white space, or part of a name.
    fn wide(&self, state: &mut State, mut cur: Cursor, st: usize) -> Result<Cursor, LexErr> {
        let (kind, sym, s, e) = wide(self.src, self.begin, st, self.syms, self.strict)?;
        if kind != k::EOF {
            if s < st {
                self.pop(state, &mut cur);
            }
            self.push(state, &mut cur, tok(kind, sym), if kind == k::LIFE { s - 1 } else { s });
        }
        self.go_on(&mut cur, e);
        Ok(cur)
    }

    #[inline(always)]
    fn bang(&self, state: &mut State, cur: &mut Cursor, st: usize, next: u8) {
        if next == b'=' {
            return self.push_two(state, cur, k::NE, st);
        }
        if cur.n > 0 && self.token(cur.n - 1).kind() == k::IDENT {
            self.note_macro(state, cur.n);
        }
        self.push(state, cur, k::BANG, st);
    }
    /// Notes that the last token, a name, is directly before the `!` that will be token `n`.
    #[cold]
    #[inline(never)]
    fn note_macro(&self, state: &mut State, n: usize) {
        if !state.in_macro() {
            state.called = Some(Called { depth: state.open.len(), bang: n as u32 });
        }
        let (syms, place) = (self.syms, &self.out[n - 1]);
        let name = place.load(Relaxed).payload();
        place.store(tok(k::MACID, name), Relaxed);
        let inside = state.loose.is_some() || !state.open.is_empty();
        if inside && name == s::MACRO_RULES {
            syms.rules.store(true, Relaxed);
            syms.spots.lock().unwrap().push(std::ptr::from_ref(place).addr());
        }
        if inside && name == s::INCLUDE {
            syms.includes.store(true, Relaxed);
        }
        if !syms.macs.load(Relaxed) {
            syms.macs.store(true, Relaxed);
        }
    }
    #[inline(always)]
    fn hash(&self, state: &mut State, mut cur: Cursor, st: usize, next: u8) -> Result<Cursor, LexErr> {
        if st > self.begin && word(self.src[st - 1]) {
            if let Some(name) = self.name_before(cur.n, st) {
                return self.name_with_hash(state, cur, name, st);
            }
        }
        if state.doc.next == cur.n && next == b'!' {
            return Err(LexErr(st, Fault::Else("an inner attribute is not permitted following an outer doc comment")));
        }
        self.push(state, &mut cur, k::HASH, st);
        Ok(cur)
    }
    /// A raw name or string, or a keyword as `k#name`: the name `s..st`, which is the last token, is no name.
    #[cold]
    fn name_with_hash(&self, state: &mut State, mut cur: Cursor, s: usize, st: usize) -> Result<Cursor, LexErr> {
        let src = self.src;
        match &src[s..st] {
            b"r" if named(src, st + 1) => {
                let (sym, e) = raw_name(src, st + 1, self.syms)?;
                self.pop(state, &mut cur);
                self.push(state, &mut cur, tok(k::IDENT, sym), s);
                self.go_on(&mut cur, e);
            }
            kind @ (b"r" | b"br" | b"cr") if kind != b"cr" || self.strict => {
                let e = skip_raw(src, s, st, self.end)?;
                self.pop(state, &mut cur);
                let kind = if kind == b"r" { k::STR } else { k::BSTR };
                self.push(state, &mut cur, tok(kind, self.intern_string(s, e)), s);
                self.behind_literal(state, &mut cur, e)?;
                return Ok(cur);
            }
            b"k" if self.strict && named(src, st + 1) => {
                let (t, e) = forced(src, st + 1, self.syms)?;
                self.pop(state, &mut cur);
                if t.kind() == k::HASH {
                    self.push(state, &mut cur, tok(k::IDENT, s::BUILTIN), s);
                    self.push(state, &mut cur, k::HASH, s);
                    self.push(state, &mut cur, tok(k::IDENT, t.payload()), s);
                } else {
                    self.push(state, &mut cur, t, s);
                }
                self.go_on(&mut cur, e);
            }
            _ if self.strict => return Err(LexErr(s, Fault::Else(PREFIX))),
            _ => {
                self.push(state, &mut cur, k::HASH, st);
                self.go_on(&mut cur, st + 1);
            }
        }
        Ok(cur)
    }
    #[inline(always)]
    fn punctuation(&self, state: &mut State, cur: &mut Cursor, st: usize, c: u8, next: u8) -> Result<(), LexErr> {
        let kinds = PUNCT[c as usize];
        if kinds.alone == 0 {
            self.push(state, cur, only_in_macros(c, st)?, st);
        } else if next == b'=' && kinds.with_equals != 0 {
            self.push_two(state, cur, kinds.with_equals as u32, st);
        } else if next == c && kinds.doubled != 0 {
            match (c, self.src[st + 2]) {
                (b'<' | b'>' | b'.', b'=') => {
                    let kind = match c {
                        b'<' => k::SHLEQ,
                        b'>' => k::SHREQ,
                        _ => k::DOT2EQ,
                    };
                    self.push(state, cur, kind, st);
                    self.go_on(cur, st + 3);
                }
                (b'.', b'.') => {
                    self.push(state, cur, k::DOT2, st);
                    self.push(state, cur, half::DOT, st + 2);
                    self.go_on(cur, st + 3);
                }
                _ => self.push_two(state, cur, kinds.doubled as u32, st),
            }
        } else if next == b'>' && c == b'-' {
            self.push_two(state, cur, k::ARROW, st);
        } else if next == b'>' && c == b'=' {
            self.push_two(state, cur, k::FATARROW, st);
        } else if next == b'-' && c == b'<' {
            self.push(state, cur, k::LT, st);
            self.push(state, cur, half::MINUS, st + 1);
            self.go_on(cur, st + 2);
        } else {
            self.push(state, cur, kinds.alone as u32, st);
        }
        Ok(())
    }

    #[inline(never)]
    fn finish(&self, state: &mut State, cur: Cursor) -> Result<usize, LexErr> {
        let n = cur.n;
        if state.doc.next == n {
            return Err(LexErr(state.doc.at, Fault::Else(NOTHING)));
        }
        self.check_last_doc(state, n)?;
        if cur.tail > self.end {
            return Err(LexErr(self.end, Fault::Else("token straddles chunk")));
        }
        if let Some(l) = &mut state.loose {
            l.open = std::mem::take(&mut state.open);
        } else if let Some(&o) = state.open.last() {
            let at = state.pos.as_ref().map_or(self.end, |v| v[o as usize] as usize);
            return Err(LexErr(at, Fault::Unclosed));
        }
        self.out[n].store(k::EOF, Relaxed);
        if AT {
            self.places[n].store(self.end as u32, Relaxed);
        }
        Ok(n)
    }
}

/// The token for a character that only macros use.
#[cold]
#[inline(never)]
fn only_in_macros(c: u8, st: usize) -> Result<u32, LexErr> {
    Ok(match c {
        b'$' => odd::DOLLAR,
        b'?' => odd::QUEST,
        b'~' => odd::TILDE,
        _ => return Err(LexErr(st, Fault::Syntax("unexpected character"))),
    })
}

/// The bracket at `st` does not close the last one of `open`. Which one is named is decided as rustc does: one that
/// closes another bracket further out is left for that, any other is passed over; if one is left over at the end, the
/// mistake is told there.
#[cold]
fn wrong_bracket(src: &[u8], st: usize, end: usize, mut open: Vec<u32>) -> LexErr {
    let mut p = st;
    while p < end {
        let closes = match src[p] {
            b')' => k::LP,
            b'}' => k::LC,
            b']' => k::LB,
            _ => 0,
        };
        match src[p] {
            b'(' => open.push(k::LP),
            b'{' => open.push(k::LC),
            b'[' => open.push(k::LB),
            b'/' if src[p + 1] == b'/' => {
                while p + 1 < end && src[p + 1] != b'\n' {
                    p += 1;
                }
            }
            b'"' => match skip_str(src, p, p, end) {
                Ok(q) => p = q - 1,
                Err(_) => break,
            },
            b'\'' if src[p + 1] == b'\\' => p += 3,
            b'\'' if src[p + 2] == b'\'' => p += 2,
            _ if closes != 0 => loop {
                match open.pop() {
                    None => return LexErr(p, Fault::Unexpected),
                    Some(o) if o != closes && open.contains(&closes) => {}
                    _ => break,
                }
            },
            _ => {}
        }
        p += 1;
    }
    LexErr(st, Fault::Mismatched)
}
