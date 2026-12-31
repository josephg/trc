//! The tokens of the compiler as `core/body` reads them, body by body, and what a literal among them is worth.
use crate::glob::*;
use crate::lex::{self, half, k, odd, s, Token as _};
use crate::side::Context;
use derust_body::token::{Expansion, Kind, Literal, LiteralRead, Mark, Symbol, Toks, NO_MARK};
use derust_body::types::IntTy;
use derust_traits::term::Primitive;
use std::collections::HashMap;

pub fn name(sym: u32) -> Symbol {
    Symbol(sym)
}
pub fn number(n: u32) -> Symbol {
    Symbol::number(n)
}
/// The number of a name.
pub fn old(sym: Symbol) -> Option<u32> {
    sym.name()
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
    /// All tokens in `of`, but for attributes that say nothing to the reader.
    pub fn tokens_for_body(&self, of: &std::ops::Range<u32>, to: &mut Toks) {
        to.reserve(of.len());
        let (mut from, mut q) = (of.start, of.start);
        // All between two places that need a look goes in one piece.
        let copy = |from: u32, q: u32, to: &mut Toks| to.extend((from..q).map(|q| self.tok(q)), from);
        while q < of.end {
            let token = self.tok(q);
            let is_odd = match token.kind() {
                k::HASH | k::FLOAT => true,
                k::DOT2 => self.tok(q + 1) == half::DOT,
                _ => false,
            };
            if !is_odd {
                q += 1;
                continue;
            }
            copy(from, q, to);
            q = match self.behind_attribute(q).filter(|_| self.is_for_lints(q)) {
                Some(behind) => behind,
                None => self.token_for_body(q, of.end, NO_MARK, to),
            };
            from = q
        }
        copy(from, q, to)
    }
    /// The token at `q`: where the next one is. The text goes up to `end`.
    pub fn token_for_body(&self, q: u32, end: u32, mark: Mark, to: &mut Toks) -> u32 {
        let token = self.tok(q);
        match token.kind() {
            k::DOT2 if q + 1 < end && self.tok(q + 1) == half::DOT => {
                to.push(odd::DOT3, q, mark);
                return q + 2;
            }
            // `t.0.1`: two fields for the reader.
            k::FLOAT if to.last_kind() == Some(Kind::Dot) => {
                for (n, part) in self.tok_text(token).split('.').enumerate() {
                    if n > 0 {
                        to.push(k::DOT, q, mark);
                    }
                    if let Ok(n) = part.parse() {
                        to.push(lex::tok(k::INT, n), q, mark);
                    }
                }
            }
            _ => to.push(token, q, mark),
        }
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
                } else {
                    // `...`; and until edition 2018 a trait may say only the type.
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
        let Some(token) = sym.token() else {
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
        let token = sym.token()?;
        let n = token.payload();
        // Files of megabytes may be among them, by `include_bytes!`, and each is looked at several times.
        if matches!(token.kind(), k::STR | k::BSTR) && !lex::is_cstr(self.lit(n)) {
            return Some(LiteralRead::Kept(self.string_of(sym, token)));
        }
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
            k::STR | k::BSTR => Literal::CStr,
            _ => return None,
        }))
    }
    /// What a string or byte string is, whose token this is.
    fn string_of(&self, sym: Symbol, token: u32) -> &Literal {
        self.answers().strings.get(sym, || {
            let bytes = lex::str_bytes(self.lit(token.payload()), 0);
            match token.kind() {
                k::STR => String::from_utf8(bytes).map_or(Literal::Bad, |text| Literal::Str(text.into())),
                _ => Literal::ByteStr(bytes.into()),
            }
        })
    }
    /// The bytes of the string or byte string with this payload, if the reader has looked at it.
    pub fn bytes_read(&self, n: u32) -> Option<&[u8]> {
        let answers = self.has_door().then(|| self.answers())?;
        // Whoever asks has the payload alone, and not which of the two it is.
        let read = [k::STR, k::BSTR].map(|kind| answers.strings.there(&Symbol::literal(lex::tok(kind, n))));
        match read.into_iter().flatten().next()? {
            Literal::Str(text) => Some(text.as_bytes()),
            Literal::ByteStr(bytes) => Some(bytes),
            _ => None,
        }
    }
    /// The object of a text, as today's reader has it: which token it is.
    pub fn text_token(sym: Symbol) -> Option<u32> {
        sym.token().filter(|t| matches!(t.kind(), k::STR | k::BSTR))
    }
}
