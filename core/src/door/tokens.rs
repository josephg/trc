//! Today's tokens as those of `core/body`, body by body, straight into the list where its reader keeps them. So
//! no text is cut a second time.
//!
//! - `Tok::at` is the number of today's token: it says where something is just as well, and names closures.
//! - A name has today's number. A literal has its token as its number, with the top bit set: what it is worth can be
//!   told from that alone.
use crate::glob::*;
use crate::lex::{self, half, k, odd, s, Token as _};
use crate::side::Context;
use derust_body::token::{Expansion, Kind, Literal, LiteralRead, Mark, Symbol, Tok, NO_MARK};
use derust_body::types::IntTy;
use derust_traits::term::Primitive;
use std::collections::HashMap;

const LITERAL: u32 = 1 << 31;
/// Bits of a token's payload.
const PAYLOAD: u32 = 26;

pub fn name(sym: u32) -> Symbol {
    Symbol(sym)
}
pub fn literal(token: u32) -> Symbol {
    Symbol(LITERAL | (token.kind() - k::INT) << PAYLOAD | token.payload())
}
/// Field `n` of a tuple.
pub fn number(n: u32) -> Symbol {
    literal(lex::tok(k::INT, n))
}
fn token_of(sym: Symbol) -> Option<u32> {
    let kind = k::INT + (sym.0 >> PAYLOAD & 7);
    (sym.0 & LITERAL != 0).then(|| lex::tok(kind, sym.0 & (1 << PAYLOAD) - 1))
}
/// Today's number of a name.
pub fn old(sym: Symbol) -> Option<u32> {
    Some(sym.0).filter(|n| n & LITERAL == 0)
}

/// Other words of today's lexer are names for the reader.
const WORDS: [(u32, Kind); 40] = [
    (s::AS, Kind::As),
    (s::BREAK, Kind::Break),
    (s::CONST, Kind::Const),
    (s::CONTINUE, Kind::Continue),
    (s::CRATE, Kind::Crate),
    (s::DYN, Kind::Dyn),
    (s::ELSE, Kind::Else),
    (s::ENUM, Kind::Enum),
    (s::FALSE, Kind::False),
    (s::FN, Kind::Fn),
    (s::FOR, Kind::For),
    (s::IF, Kind::If),
    (s::IMPL, Kind::Impl),
    (s::IN, Kind::In),
    (s::LET, Kind::Let),
    (s::LOOP, Kind::Loop),
    (s::MATCH, Kind::Match),
    (s::MOD, Kind::Mod),
    (s::MOVE, Kind::Move),
    (s::MUT, Kind::Mut),
    (s::PUB, Kind::Pub),
    (s::REF, Kind::Ref),
    (s::RETURN, Kind::Return),
    (s::SELF, Kind::SelfValue),
    (s::SELFTY, Kind::SelfType),
    (s::STATIC, Kind::Static),
    (s::STRUCT, Kind::Struct),
    (s::SUPER, Kind::Super),
    (s::TRAIT, Kind::Trait),
    (s::TRUE, Kind::True),
    (s::TYPE, Kind::Type),
    (s::UNSAFE, Kind::Unsafe),
    (s::USE, Kind::Use),
    (s::WHERE, Kind::Where),
    (s::WHILE, Kind::While),
    (s::ASYNC, Kind::Async),
    (s::AWAIT, Kind::Await),
    (s::YIELD, Kind::Yield),
    (s::EXTERN, Kind::Extern),
    (s::UNDERSCORE, Kind::Underscore),
];
const SIGNS: [(u32, Kind); 53] = [
    (k::IDENT, Kind::Ident),
    (k::MACID, Kind::Ident),
    (k::INT, Kind::Int),
    (k::INTBIG, Kind::Int),
    (k::FLOAT, Kind::Float),
    (k::CHAR, Kind::Char),
    (k::BYTE, Kind::Byte),
    (k::STR, Kind::Str),
    (k::BSTR, Kind::ByteStr),
    (k::LIFE, Kind::Lifetime),
    (k::LP, Kind::OpenParen),
    (k::LB, Kind::OpenBracket),
    (k::LC, Kind::OpenBrace),
    (k::RP, Kind::CloseParen),
    (k::RB, Kind::CloseBracket),
    (k::RC, Kind::CloseBrace),
    (k::COMMA, Kind::Comma),
    (k::SEMI, Kind::Semi),
    (k::COLON, Kind::Colon),
    (k::PATH, Kind::PathSep),
    (k::DOT, Kind::Dot),
    (k::DOT2, Kind::DotDot),
    (k::DOT2EQ, Kind::DotDotEq),
    (k::ARROW, Kind::Arrow),
    (k::FATARROW, Kind::FatArrow),
    (k::HASH, Kind::Pound),
    (k::AT, Kind::At),
    (k::EQ, Kind::Eq),
    (k::MULEQ, Kind::StarEq),
    (k::DIVEQ, Kind::SlashEq),
    (k::REMEQ, Kind::PercentEq),
    (k::ADDEQ, Kind::PlusEq),
    (k::SUBEQ, Kind::MinusEq),
    (k::SHLEQ, Kind::ShlEq),
    (k::SHREQ, Kind::ShrEq),
    (k::ANDEQ, Kind::AndEq),
    (k::XOREQ, Kind::CaretEq),
    (k::OREQ, Kind::OrEq),
    (k::STAR, Kind::Star),
    (k::SLASH, Kind::Slash),
    (k::PCT, Kind::Percent),
    (k::PLUS, Kind::Plus),
    (k::MINUS, Kind::Minus),
    (k::SHL, Kind::Shl),
    (k::SHR, Kind::Shr),
    (k::AND, Kind::And),
    (k::XOR, Kind::Caret),
    (k::OR, Kind::Or),
    (k::EQEQ, Kind::EqEq),
    (k::NE, Kind::Ne),
    (k::LT, Kind::Lt),
    (k::GT, Kind::Gt),
    (k::LE, Kind::Le),
];
const MORE_SIGNS: [(u32, Kind); 6] = [
    (k::GE, Kind::Ge),
    (k::ANDAND, Kind::AndAnd),
    (k::OROR, Kind::OrOr),
    (k::BANG, Kind::Not),
    (k::NTO, Kind::OpenNone),
    (k::NTC, Kind::CloseNone),
];
const fn table<const N: usize>(mut of: [Kind; 64], list: [(u32, Kind); N]) -> [Kind; 64] {
    let mut n = 0;
    while n < N {
        of[list[n].0 as usize] = list[n].1;
        n += 1;
    }
    of
}
/// `End`: this kind stands for nothing that the reader knows.
const BY_KIND: [Kind; 64] = table(table([Kind::End; 64], SIGNS), MORE_SIGNS);
const BY_WORD: [Kind; 64] = table([Kind::Reserved; 64], WORDS);

fn kind_of(token: u32) -> Kind {
    match token.kind() {
        k::ODD if token == odd::QUEST => Kind::Question,
        k::ODD if token == odd::DOLLAR => Kind::Dollar,
        k::KW => BY_WORD.get(token.payload() as usize).copied().unwrap_or(Kind::Ident),
        kind => BY_KIND[kind as usize],
    }
}

/// The marks of what macros wrote, as a text for the reader has them.
#[derive(Default)]
pub struct Marks(HashMap<Context, Mark>);
impl Marks {
    /// The mark of what stands in `context`. `expansions` are those of the text. `defined_at` is asked once for each
    /// expansion, see `Expansion`.
    pub fn of(
        &mut self,
        g: &G,
        context: Option<Context>,
        expansions: &mut Vec<Expansion>,
        defined_at: &mut dyn FnMut(Context) -> Option<u32>,
    ) -> Mark {
        let Some(context) = context else { return NO_MARK };
        if let Some(mark) = self.0.get(&context) {
            return *mark;
        }
        let outer = self.of(g, g.ctx(context.0), expansions, defined_at);
        expansions.push(Expansion { outer, defined_at: defined_at(context), scope: g.scope_of_macro(context) });
        let mark = Mark(expansions.len() as u32);
        self.0.insert(context, mark);
        mark
    }
}

impl G {
    /// Behind the attribute at `q`, if one is there.
    pub fn behind_attribute(&self, q: u32) -> Option<u32> {
        let open = if self.tok(q + 1).kind() == k::BANG {
            q + 2
        } else {
            q + 1
        };
        let is_one = self.tok(q).kind() == k::HASH && self.tok(open).kind() == k::LB;
        is_one.then(|| open + self.tok(open).payload() + 1)
    }
    /// Behind all attributes that stand at `q`.
    pub fn behind_attributes(&self, mut q: u32) -> u32 {
        while let Some(behind) = self.behind_attribute(q) {
            q = behind;
        }
        q
    }
    /// Does the attribute at `q` say nothing but which lints count, or something for other tools? All others, `cfg`
    /// above all, may change what the body does or be wrong at this place.
    pub fn is_for_lints(&self, q: u32) -> bool {
        self.is_name_for_lints(self.name_of_attribute(q))
    }
    /// Where the name of the attribute at `q` begins, also of `#![..]`.
    fn name_of_attribute(&self, q: u32) -> u32 {
        q + 2 + u32::from(self.tok(q + 1).kind() == k::BANG)
    }
    /// The same for the name of the attribute at `q`.
    fn is_name_for_lints(&self, q: u32) -> bool {
        if self.tok(q).kind() != k::IDENT {
            return false;
        }
        match self.name(self.tok(q).payload()) {
            "allow" | "warn" | "deny" | "expect" | "forbid" | "doc" | "must_use" | "deprecated" => true,
            "rustfmt" | "clippy" | "diagnostic" | "miri" | "rust_analyzer" => true,
            // Of a macro in the body: its name is looked up elsewhere.
            "macro_export" | "macro_use" => true,
            "inline" | "cold" | "optimize" => true,
            // `Asked::flags_of_closure` looks for it.
            "rustc_inherit_overflow_checks" => true,
            // Those that its condition lets through. A `cfg` that cuts something out has done so before this is asked.
            "cfg_attr" => {
                let mut are_all = true;
                crate::itemattrs::each_cfg_attr(self, q, |of, _| {
                    are_all &= self.is_name_for_lints(of) || self.tok(of) == lex::tok(k::IDENT, s::CFG)
                });
                are_all
            }
            _ => false,
        }
    }
    /// Is it `#[coroutine]`?
    pub fn is_coroutine_mark(&self, q: u32) -> bool {
        let name = self.tok(q + 2);
        name.kind() == k::IDENT && self.name(name.payload()) == "coroutine"
    }
    /// Is the attribute at `q` a `cfg`?
    pub fn is_cfg(&self, q: u32) -> bool {
        self.tok(self.name_of_attribute(q)) == lex::tok(k::IDENT, s::CFG)
    }
    /// All tokens in `of`, as they are.
    pub fn tokens_for_body(&self, of: &std::ops::Range<u32>, to: &mut Vec<Tok>) {
        to.reserve(of.len());
        let mut q = of.start;
        while q < of.end {
            q = match self.behind_attribute(q).filter(|_| self.is_for_lints(q)) {
                Some(behind) => behind,
                None => self.token_for_body(q, of.end, to),
            };
        }
    }
    /// The token at `q`: where the next one is. The text goes up to `end`.
    pub fn token_for_body(&self, q: u32, end: u32, to: &mut Vec<Tok>) -> u32 {
        let token = self.tok(q);
        let of = |kind, sym| Tok { kind, mark: NO_MARK, at: q, sym };
        let one = match token.kind() {
            k::DOT2 if q + 1 < end && self.tok(q + 1) == half::DOT => {
                to.push(of(Kind::DotDotDot, Symbol(0)));
                return q + 2;
            }
            // `t.0.1`: two fields for the reader.
            k::FLOAT if to.last().is_some_and(|t| t.kind == Kind::Dot) => {
                for (n, part) in self.tok_text(token).split('.').enumerate() {
                    if n > 0 {
                        to.push(of(Kind::Dot, Symbol(0)));
                    }
                    if let Ok(n) = part.parse() {
                        to.push(of(Kind::Int, number(n)));
                    }
                }
                return q + 1;
            }
            k::IDENT | k::MACID | k::KW => of(kind_of(token), name(token.payload())),
            k::INT..=k::LIFE => of(kind_of(token), literal(token)),
            // Of an attribute, which the reader names as something that it lacks.
            k::HASH => of(Kind::Pound, Symbol(0)),
            _ => of(kind_of(token), Symbol(0)),
        };
        to.push(one);
        q + 1
    }
    /// The token behind the brackets that open at `q`, or behind `q`.
    fn behind(&self, q: u32) -> u32 {
        let token = self.tok(q);
        q + 1
            + if matches!(token.kind(), k::LP | k::LB | k::LC) {
                token.payload()
            } else {
                0
            }
    }
    /// The patterns of the parameters between the `(` at `sig` and its partner: `self` or `mut self`, else all before
    /// the `:`.
    pub fn param_patterns(&self, sig: u32) -> Option<Vec<std::ops::Range<u32>>> {
        let (mut q, end) = (sig + 1, sig + self.tok(sig).payload());
        let mut list = vec![];
        while q < end {
            if self.tok(q) == k::HASH {
                q = match crate::itemattrs::cut_out(self, q, end) {
                    Some(behind) => behind,
                    None => self.behind_attribute(q)?,
                };
                continue;
            }
            let mut at_self = q;
            while matches!(self.tok(at_self), t if t == k::AND || t.kind() == k::LIFE || t == lex::kw(s::MUT)) {
                at_self += 1;
            }
            if self.tok(at_self) == lex::kw(s::SELF) {
                // Of what stands before it only its own `mut` says something of the variable: `mut self`.
                let is_mut = at_self == q + 1 && self.tok(q) == lex::kw(s::MUT);
                list.push(if is_mut { q } else { at_self }..at_self + 1);
                q = at_self + 1;
            } else {
                let from = q;
                let mut depth = 0;
                while q < end && self.tok(q).kind() != k::COLON && (depth > 0 || self.tok(q) != k::COMMA) {
                    match self.tok(q).kind() {
                        k::LT => depth += 1,
                        k::GT => depth -= 1,
                        k::SHR => depth -= 2,
                        _ => {}
                    }
                    q = self.behind(q);
                }
                if q < end && self.tok(q).kind() == k::COLON {
                    list.push(from..q);
                } else if self.tok(from).kind() == k::DOT2 {
                    // `...`
                    return None;
                } else {
                    // Until edition 2018 a trait may say only the type.
                    list.push(from..from);
                }
            }
            let mut depth = 0;
            while q < end && (depth > 0 || self.tok(q).kind() != k::COMMA) {
                match self.tok(q).kind() {
                    k::LT => depth += 1,
                    k::SHL => depth += 2,
                    k::GT => depth -= 1,
                    k::SHR => depth -= 2,
                    _ => {}
                }
                q = self.behind(q);
            }
            q += 1;
        }
        Some(list)
    }
    /// The spelling; of a lifetime without its `'`, but for `'_` and `'static`.
    pub fn text_for_body(&self, sym: Symbol) -> &str {
        let Some(token) = token_of(sym) else {
            return self.name(sym.0);
        };
        match token.kind() {
            k::LIFE if token.payload() == s::UNDERSCORE => "'_",
            k::LIFE if self.name(token.payload()) == "static" => "'static",
            k::LIFE => self.name(token.payload()),
            k::INT => self.answers().numbers.get(token.payload(), || token.payload().to_string()),
            _ => {
                let l = self.lit(token.payload());
                std::str::from_utf8(&l[..lex::num_end(l)]).expect("a number")
            }
        }
    }
    pub fn literal_for_body(&self, sym: Symbol) -> Option<LiteralRead<'_>> {
        let token = token_of(sym)?;
        let n = token.payload();
        Some(LiteralRead::Made(match token.kind() {
            k::INT => Literal::Int(n as u128, None),
            k::INTBIG => {
                let (value, of) = lex::int_lit(self.lit(n), 0)?;
                Literal::Int(
                    value,
                    if of == 0 {
                        None
                    } else {
                        Some(IntTy::from_name(self.name(of))?)
                    },
                )
            }
            k::FLOAT => {
                let (_, of) = lex::float_lit(self.lit(n), 0)?;
                let is = |p: &Primitive| of != 0 && p.name() == self.name(of);
                Literal::Float(Primitive::ALL.into_iter().find(is))
            }
            k::CHAR => Literal::Char(char::from_u32(n)?),
            k::BYTE => Literal::Byte(n as u8),
            k::STR => Literal::Str(String::from_utf8(lex::str_bytes(self.lit(n), 0)).ok()?.into()),
            k::BSTR if lex::is_cstr(self.lit(n)) => Literal::CStr,
            k::BSTR => Literal::ByteStr(lex::str_bytes(self.lit(n), 0).into()),
            _ => return None,
        }))
    }
    /// The object of a text, as today's reader has it: which token it is.
    pub fn text_token(sym: Symbol) -> Option<u32> {
        token_of(sym).filter(|t| matches!(t.kind(), k::STR | k::BSTR))
    }
}
