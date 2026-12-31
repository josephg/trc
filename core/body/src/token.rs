//! The text of a body or a declaration: tokens of the compiler, as they stand in the source or as macros made them, with
//! the places where they stand. `Tok` and `Kind` are how the reader looks at one; nothing is kept in that form.

use crate::items::ScopeId;
use derust_tokens::{NKW, PRE, Token, is_among, k, odd, s, tok};
use derust_traits::term::Primitive;
use std::ops::Range;

id!(
    /// A name by its number, or a literal: its token, with the top bit set.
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

const LITERAL: u32 = 1 << 31;
/// Bits of a token's payload.
const PAYLOAD: u32 = 26;

impl Symbol {
    /// Of a literal or a lifetime.
    #[inline]
    pub fn literal(token: u32) -> Symbol {
        Symbol(LITERAL | (token.kind() - k::INT) << PAYLOAD | token.payload())
    }
    /// Field `n` of a tuple.
    pub fn number(n: u32) -> Symbol {
        Symbol::literal(tok(k::INT, n))
    }
    /// The token of a literal or a lifetime.
    pub fn token(self) -> Option<u32> {
        let kind = k::INT + (self.0 >> PAYLOAD & 7);
        (self.0 & LITERAL != 0).then(|| tok(kind, self.0 & (1 << PAYLOAD) - 1))
    }
    /// The compiler's number of a name.
    pub fn name(self) -> Option<u32> {
        Some(self.0).filter(|n| n & LITERAL == 0)
    }
    /// What this token spells, if it is a name, a word, a literal or a lifetime.
    #[inline]
    fn of(token: u32) -> Symbol {
        match token.kind() {
            k::IDENT | k::MACID | k::KW => Symbol(token.payload()),
            k::INT..=k::LIFE => Symbol::literal(token),
            _ => Symbol(0),
        }
    }
}

/// What the reader sees of a token.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tok {
    pub kind: Kind,
    pub mark: Mark,
    /// Where it stands: its number among all tokens of the program. What a macro or the compiler made may have that of
    /// the call.
    pub at: u32,
    /// Spelling of names, lifetimes and literals.
    pub sym: Symbol,
}

/// Stands behind the last token.
pub const END: Tok = Tok { kind: Kind::End, mark: NO_MARK, at: 0, sym: Symbol(0) };

/// Tokens that follow each other in the program and that the same expansion wrote.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Run {
    /// Its first one in the text, and in the program.
    from: u32,
    at: u32,
    mark: Mark,
}

/// A row of tokens. Where they stand is kept only once for all that follow each other in the program.
#[derive(Clone, Default, Debug)]
pub struct Toks {
    tokens: Vec<u32>,
    /// The first one begins with the first token.
    runs: Vec<Run>,
}

impl Toks {
    #[inline]
    pub fn len(&self) -> usize {
        self.tokens.len()
    }
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }
    pub fn clear(&mut self) {
        self.truncate(0)
    }
    pub fn reserve(&mut self, more: usize) {
        self.tokens.reserve(more)
    }
    #[inline]
    pub fn push(&mut self, token: u32, at: u32, mark: Mark) {
        let from = self.tokens.len() as u32;
        let goes_on = |run: &Run| run.mark == mark && run.at + (from - run.from) == at;
        if !self.runs.last().is_some_and(goes_on) {
            self.runs.push(Run { from, at, mark })
        }
        self.tokens.push(token)
    }
    /// Tokens of the source, the first of which stands at `at`.
    pub fn extend(&mut self, tokens: impl Iterator<Item = u32>, at: u32) {
        let from = self.tokens.len() as u32;
        self.tokens.extend(tokens);
        let goes_on = |run: &Run| run.mark == NO_MARK && run.at + (from - run.from) == at;
        if self.tokens.len() as u32 > from && !self.runs.last().is_some_and(goes_on) {
            self.runs.push(Run { from, at, mark: NO_MARK })
        }
    }
    /// Those of `other` in this range.
    pub fn extend_from(&mut self, other: &Toks, of: Range<usize>) {
        if of.is_empty() {
            return;
        }
        let new = self.tokens.len() as u32;
        self.tokens.extend_from_slice(&other.tokens[of.clone()]);
        let (from, first) = (of.start as u32, other.run_of(of.start));
        let runs = other.runs[first..].iter().take_while(|run| run.from < of.end as u32);
        self.runs.extend(runs.map(|run| {
            let skipped = from.saturating_sub(run.from);
            Run { from: new + (run.from + skipped - from), at: run.at + skipped, mark: run.mark }
        }));
    }
    pub fn truncate(&mut self, len: usize) {
        self.tokens.truncate(len);
        let runs = self.runs.partition_point(|run| (run.from as usize) < len);
        self.runs.truncate(runs)
    }
    /// All from this one on, which are gone here.
    pub fn split_off(&mut self, from: usize) -> Toks {
        let mut rest = Toks::default();
        rest.extend_from(self, from..self.len());
        self.truncate(from);
        rest
    }
    /// Another token in the place of this one.
    pub fn put(&mut self, at: usize, token: u32) {
        self.tokens[at] = token
    }

    /// The run that this token is in.
    #[inline]
    fn run_of(&self, at: usize) -> usize {
        match self.runs.last() {
            // As in all text without macros.
            Some(last) if last.from as usize <= at => self.runs.len() - 1,
            _ => self.runs.partition_point(|run| run.from as usize <= at) - 1,
        }
    }
    #[inline]
    pub fn token(&self, at: usize) -> Option<u32> {
        self.tokens.get(at).copied()
    }
    /// `Kind::End` behind the last one, as in all that follows.
    #[inline]
    pub fn kind(&self, at: usize) -> Kind {
        self.token(at).map_or(Kind::End, Kind::of)
    }
    #[inline]
    pub fn sym(&self, at: usize) -> Symbol {
        self.token(at).map_or(Symbol(0), Symbol::of)
    }
    #[inline]
    pub fn at(&self, at: usize) -> u32 {
        if at < self.tokens.len() {
            self.runs[self.run_of(at)].place(at)
        } else {
            END.at
        }
    }
    #[inline]
    pub fn tok(&self, at: usize) -> Tok {
        self.get(at).unwrap_or(END)
    }
    #[inline]
    pub fn get(&self, at: usize) -> Option<Tok> {
        let token = self.token(at)?;
        Some(self.runs[self.run_of(at)].tok(at, token))
    }
    pub fn first(&self) -> Option<Tok> {
        self.get(0)
    }
    #[inline]
    pub fn last_kind(&self) -> Option<Kind> {
        self.tokens.last().map(|token| Kind::of(*token))
    }
    pub fn iter(&self) -> impl Iterator<Item = Tok> + '_ {
        self.range(0..self.len())
    }
    pub fn range(&self, of: Range<usize>) -> impl Iterator<Item = Tok> + '_ {
        let mut run = if of.is_empty() { 0 } else { self.run_of(of.start) };
        of.map(move |at| {
            if self.runs.get(run + 1).is_some_and(|next| next.from as usize == at) {
                run += 1
            }
            self.runs[run].tok(at, self.tokens[at])
        })
    }
    pub fn kinds(&self, of: Range<usize>) -> impl Iterator<Item = Kind> + '_ {
        self.tokens[of].iter().map(|token| Kind::of(*token))
    }
}
impl Run {
    #[inline]
    fn tok(&self, at: usize, token: u32) -> Tok {
        Tok { kind: Kind::of(token), mark: self.mark, at: self.place(at), sym: Symbol::of(token) }
    }
    #[inline]
    fn place(&self, at: usize) -> u32 {
        self.at + (at as u32 - self.from)
    }
}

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
    pub toks: Toks,
    /// The patterns of its parameters, each with a `k::EOF` behind it.
    pub params: Toks,
    pub expansions: Vec<Expansion>,
    /// The blocks that have items, by the token `{`, in order: where names in them are looked up.
    pub scopes: Vec<(u32, ScopeId)>,
}
impl Text {
    /// For another text in the same memory.
    pub fn clear(&mut self) {
        let Text { toks, params, expansions, scopes } = self;
        toks.clear();
        params.clear();
        expansions.clear();
        scopes.clear();
    }
}

/// What the reader distinguishes. It has one name for each word and sign.
#[rustfmt::skip]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Kind {
    Ident, Lifetime, Int, Float, Str, ByteStr, Char, Byte,
    /// Invisible brackets around what a macro got as `$x:expr`, unless that is one token.
    OpenNone, CloseNone,
    End,
    /// A word that no item or variable may have, and that begins nothing the reader knows: `abstract`, `do`.
    Reserved,
    /// See `odd::COROUTINE`.
    CoroutineMark,
    /// See `odd::PATTERN`.
    PatternMark,
    As, Break, Const, Continue, Crate, Dyn, Else, Enum, False, Fn, For, If, Impl, In, Let, Loop, Match, Mod, Move, Mut,
    Pub, Ref, Return, SelfValue, SelfType, Static, Struct, Super, Trait, True, Type, Unsafe, Use, Where, While, Async,
    Await, Extern, Yield, Underscore,
    DotDotEq, DotDotDot, ShlEq, ShrEq, DotDot, PathSep, Arrow, FatArrow, AndAnd, OrOr, EqEq, Ne, Le, Ge, PlusEq,
    MinusEq, StarEq, SlashEq, PercentEq, CaretEq, AndEq, OrEq, Shl, Shr, OpenParen, CloseParen, OpenBracket,
    CloseBracket, OpenBrace, CloseBrace, Plus, Minus, Star, Slash, Percent, Caret, Not, And, Or, Eq, Lt, Gt, At, Dot,
    Comma, Semi, Colon, Pound, Question, Dollar,
}

/// `End`: nothing that the reader knows.
#[rustfmt::skip]
const fn sign(kind: u32) -> Kind {
    match kind {
        k::IDENT | k::MACID => Kind::Ident,
        k::INT | k::INTBIG => Kind::Int,
        k::FLOAT => Kind::Float, k::CHAR => Kind::Char, k::BYTE => Kind::Byte, k::STR => Kind::Str,
        k::BSTR => Kind::ByteStr, k::LIFE => Kind::Lifetime,
        k::LP => Kind::OpenParen, k::LB => Kind::OpenBracket, k::LC => Kind::OpenBrace,
        k::RP => Kind::CloseParen, k::RB => Kind::CloseBracket, k::RC => Kind::CloseBrace,
        k::NTO => Kind::OpenNone, k::NTC => Kind::CloseNone,
        k::COMMA => Kind::Comma, k::SEMI => Kind::Semi, k::COLON => Kind::Colon, k::PATH => Kind::PathSep,
        k::DOT => Kind::Dot, k::DOT2 => Kind::DotDot, k::DOT2EQ => Kind::DotDotEq,
        k::ARROW => Kind::Arrow, k::FATARROW => Kind::FatArrow, k::HASH => Kind::Pound, k::AT => Kind::At,
        k::EQ => Kind::Eq, k::MULEQ => Kind::StarEq, k::DIVEQ => Kind::SlashEq, k::REMEQ => Kind::PercentEq,
        k::ADDEQ => Kind::PlusEq, k::SUBEQ => Kind::MinusEq, k::SHLEQ => Kind::ShlEq, k::SHREQ => Kind::ShrEq,
        k::ANDEQ => Kind::AndEq, k::XOREQ => Kind::CaretEq, k::OREQ => Kind::OrEq,
        k::STAR => Kind::Star, k::SLASH => Kind::Slash, k::PCT => Kind::Percent, k::PLUS => Kind::Plus,
        k::MINUS => Kind::Minus, k::SHL => Kind::Shl, k::SHR => Kind::Shr, k::AND => Kind::And,
        k::XOR => Kind::Caret, k::OR => Kind::Or,
        k::EQEQ => Kind::EqEq, k::NE => Kind::Ne, k::LT => Kind::Lt, k::GT => Kind::Gt, k::LE => Kind::Le,
        k::GE => Kind::Ge, k::ANDAND => Kind::AndAnd, k::OROR => Kind::OrOr, k::BANG => Kind::Not,
        _ => Kind::End,
    }
}
#[rustfmt::skip]
const fn word(sym: u32) -> Kind {
    match sym {
        s::AS => Kind::As, s::BREAK => Kind::Break, s::CONST => Kind::Const, s::CONTINUE => Kind::Continue,
        s::CRATE => Kind::Crate, s::DYN => Kind::Dyn, s::ELSE => Kind::Else, s::ENUM => Kind::Enum,
        s::FALSE => Kind::False, s::FN => Kind::Fn, s::FOR => Kind::For, s::IF => Kind::If, s::IMPL => Kind::Impl,
        s::IN => Kind::In, s::LET => Kind::Let, s::LOOP => Kind::Loop, s::MATCH => Kind::Match, s::MOD => Kind::Mod,
        s::MOVE => Kind::Move, s::MUT => Kind::Mut, s::PUB => Kind::Pub, s::REF => Kind::Ref,
        s::RETURN => Kind::Return, s::SELF => Kind::SelfValue, s::SELFTY => Kind::SelfType, s::STATIC => Kind::Static,
        s::STRUCT => Kind::Struct, s::SUPER => Kind::Super, s::TRAIT => Kind::Trait, s::TRUE => Kind::True,
        s::TYPE => Kind::Type, s::UNSAFE => Kind::Unsafe, s::USE => Kind::Use, s::WHERE => Kind::Where,
        s::WHILE => Kind::While, s::ASYNC => Kind::Async, s::AWAIT => Kind::Await, s::YIELD => Kind::Yield,
        s::EXTERN => Kind::Extern, s::UNDERSCORE => Kind::Underscore,
        _ => Kind::Reserved,
    }
}
const SIGNS: [Kind; 64] = {
    let mut all = [Kind::End; 64];
    let mut n = 0;
    while n < 64 {
        all[n as usize] = sign(n);
        n += 1
    }
    all
};
const WORDS: [Kind; 64] = {
    let mut all = [Kind::Reserved; 64];
    let mut n = 0;
    while n < 64 {
        all[n as usize] = word(n);
        n += 1
    }
    all
};

impl Kind {
    #[inline]
    pub fn of(token: u32) -> Kind {
        match token.kind() {
            // `$crate` is a word above all others.
            k::KW => WORDS.get(token.payload() as usize).copied().unwrap_or(Kind::Ident),
            k::ODD => match token {
                odd::QUEST => Kind::Question,
                odd::DOLLAR => Kind::Dollar,
                odd::DOT3 => Kind::DotDotDot,
                odd::COROUTINE => Kind::CoroutineMark,
                odd::PATTERN => Kind::PatternMark,
                _ => Kind::End,
            },
            kind => SIGNS[kind as usize],
        }
    }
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
        use Kind::*;
        matches!(self, Int | Float | Str | ByteStr | Char | Byte | True | False)
    }
}

/// A word that is one in every edition.
pub fn is_keyword(text: &str) -> bool {
    const LATER: u64 = 1 << s::ASYNC | 1 << s::AWAIT | 1 << s::DYN | 1 << s::TRY;
    let word = PRE[..NKW as usize].iter().position(|word| *word == text);
    word.is_some_and(|word| !is_among(tok(k::KW, word as u32), LATER))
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
