//! The tokens of a body and of what macros gave, with an index of the brackets. As in the source, an opening bracket
//! carries the distance to its partner, here that in this text.

use crate::items::ScopeId;
use crate::token::{Expansion, Kind, Mark, Symbol, NO_MARK, Tok, Toks};
use derust_tokens::{Token, k, tok};

#[derive(Clone, Copy, Default, Debug)]
pub struct Group {
    close: u32,
    /// The last `;`, `,` and `=` that stand directly in the group; 0 if there is none.
    pub last_semi: u32,
    pub last_comma: u32,
    pub last_eq: u32,
}

#[derive(Default)]
pub struct Tape {
    pub toks: Toks,
    /// By token: for an opening bracket its place in `groups`.
    group: Vec<u32>,
    groups: Vec<Group>,
    open: Vec<(u32, u32)>,
    outer: Vec<Group>,
    /// Of what was indexed last: what stands in no bracket.
    pub top: Group,
    pub expansions: Vec<Expansion>,
    /// See `Text::scopes`.
    pub scopes: Vec<(u32, ScopeId)>,
    /// The highest number of a name that may be a variable, among all that was indexed.
    pub last_name: usize,
}

impl Tape {
    pub fn clear(&mut self) {
        self.toks.clear();
        self.group.clear();
        self.groups.clear();
        self.expansions.clear();
        self.scopes.clear();
        self.last_name = 0;
    }
    /// Where names are looked up in the block that opens there, if it has items of its own.
    pub fn scope_at(&self, open: u32) -> Option<ScopeId> {
        let n = self.scopes.binary_search_by_key(&open, |scope| scope.0).ok()?;
        Some(self.scopes[n].1)
    }
    /// Where a name with this mark is looked up before it is in the scope that it stands in.
    pub fn scope_of(&self, mark: Mark) -> Option<ScopeId> {
        self.expansions[(mark != NO_MARK).then(|| mark.index() - 1)?].scope
    }
    /// Which names a name with this mark may mean: those with the same mark, then, if the macro is one of this body,
    /// those with the mark of its definition that stand before that, and so on.
    pub fn seen_from(&self, mark: Mark) -> impl Iterator<Item = (Mark, u32)> + '_ {
        std::iter::successors(Some((mark, u32::MAX)), |(mark, before)| {
            let expansion = self.expansions[(*mark != NO_MARK).then(|| mark.index() - 1)?];
            Some((expansion.outer, expansion.defined_at?.min(*before)))
        })
    }

    /// Did the text or a macro write this, and not `Mark::of_place`?
    pub fn has_mark(&self, mark: Mark) -> bool {
        mark.index() <= self.expansions.len()
    }

    /// Where this token stands, see `Tok::at`.
    #[inline]
    pub fn place(&self, at: u32) -> u32 {
        self.toks.at(at as usize)
    }
    #[inline]
    pub fn sym(&self, at: u32) -> Symbol {
        self.toks.sym(at as usize)
    }
    #[inline]
    pub fn kind(&self, at: u32) -> Kind {
        self.toks.kind(at as usize)
    }
    #[inline]
    pub fn tok(&self, at: u32) -> Tok {
        self.toks.tok(at as usize)
    }
    pub fn group(&self, open: u32) -> Group {
        self.groups[self.group[open as usize] as usize]
    }
    /// The bracket that closes the one at `open`. The end of the body if none opens there, as in text that is no Rust:
    /// what is behind it says nothing any more.
    #[inline]
    pub fn close(&self, open: u32) -> u32 {
        match self.toks.token(open as usize) {
            Some(token) if Kind::of(token).is_open() => open + token.payload(),
            _ => self.groups.first().map_or(0, |all| all.close),
        }
    }

    /// Indexes the tokens from `from` on, and puts an end behind them. Brackets are balanced: the tables were filled.
    pub fn index(&mut self, from: usize) {
        self.group.resize(self.toks.len(), 0);
        let mut now = Group::default();
        for i in from..self.toks.len() {
            let kind = self.toks.kind(i);
            match kind {
                Kind::Ident | Kind::SelfValue => self.last_name = self.last_name.max(self.toks.sym(i).index()),
                Kind::Semi => now.last_semi = i as u32,
                Kind::Comma => now.last_comma = i as u32,
                Kind::Eq => now.last_eq = i as u32,
                _ if kind.is_open() => {
                    self.group[i] = self.groups.len() as u32;
                    self.open.push((i as u32, self.groups.len() as u32));
                    self.groups.push(Group::default());
                    self.outer.push(std::mem::take(&mut now));
                }
                _ if kind.is_close() => {
                    if let (Some((open, group)), Some(around)) = (self.open.pop(), self.outer.pop()) {
                        self.groups[group as usize] = Group { close: i as u32, ..now };
                        now = around;
                        let bracket = self.toks.token(open as usize).expect("it was there");
                        self.toks.put(open as usize, tok(bracket.kind(), i as u32 - open));
                    }
                }
                _ => {}
            }
        }
        self.top = now;
        self.open.clear();
        self.outer.clear();
        self.toks.push(k::EOF, 0, NO_MARK);
        self.group.push(0);
    }

    /// Takes the first half of a `||` away.
    pub fn halve(&mut self, at: u32) {
        self.toks.put(at as usize, k::OR);
    }

    pub fn len(&self) -> (usize, usize) {
        (self.toks.len(), self.groups.len())
    }
    /// Forgets what a macro gave, when all of it is read.
    pub fn truncate(&mut self, (toks, groups): (usize, usize)) {
        self.toks.truncate(toks);
        self.group.truncate(toks);
        self.groups.truncate(groups);
    }

    /// Where the expression that starts at `at` ends: at a `,`, `;`, `=>` or closing bracket that is not part of it.
    pub fn find_end(&self, mut at: u32) -> u32 {
        let mut operand = true;
        loop {
            let kind = self.kind(at);
            match kind {
                Kind::Comma | Kind::Semi | Kind::FatArrow | Kind::End => return at,
                _ if kind.is_close() => return at,
                _ if kind.is_open() => {
                    at = self.close(at);
                    operand = false;
                }
                Kind::Or if operand => at = self.closure_params(at),
                Kind::PathSep if matches!(self.kind(at + 1), Kind::Lt | Kind::Shl) => {
                    at = self.angle_end(at + 1) - 1;
                    operand = false;
                }
                Kind::Lt if operand => {
                    at = self.angle_end(at) - 1;
                    operand = false;
                }
                _ => {
                    operand = !(kind.is_literal()
                        || matches!(kind, Kind::Ident | Kind::SelfValue | Kind::SelfType | Kind::Question))
                }
            }
            at += 1;
        }
    }

    /// The second `|` of the parameters of a closure.
    pub fn closure_params(&self, mut at: u32) -> u32 {
        loop {
            at += 1;
            match self.kind(at) {
                Kind::Or | Kind::End => return at,
                k if k.is_open() => at = self.close(at),
                _ => {}
            }
        }
    }

    /// Behind the `>` that belongs to the `<` at `at`.
    pub fn angle_end(&self, mut at: u32) -> u32 {
        let mut depth = 0i32;
        loop {
            match self.kind(at) {
                Kind::Lt => depth += 1,
                Kind::Shl => depth += 2,
                Kind::Gt => depth -= 1,
                Kind::Shr => depth -= 2,
                // One more than belongs to the type: `S<T>= x`.
                Kind::Ge => depth -= 1,
                Kind::ShrEq => depth -= 2,
                Kind::End => return at,
                k if k.is_open() => at = self.close(at),
                _ => {}
            }
            at += 1;
            if depth <= 0 {
                return at;
            }
        }
    }

    /// Behind the type that starts at `at`, as far as brackets and names tell.
    pub fn type_end(&self, mut at: u32) -> u32 {
        // `+` joins bounds, but `x as u8 + 1` is a sum.
        let bounds = matches!(self.kind(at), Kind::Dyn | Kind::Impl);
        // A trait may have its arguments in brackets.
        let mut of_trait = false;
        loop {
            of_trait |= matches!(self.kind(at), Kind::Dyn | Kind::Impl);
            match self.kind(at) {
                Kind::And
                | Kind::AndAnd
                | Kind::Star
                | Kind::Const
                | Kind::Unsafe
                | Kind::Extern
                | Kind::Str
                | Kind::Mut
                | Kind::Lifetime
                | Kind::Dyn
                | Kind::Impl
                | Kind::Fn
                | Kind::For
                | Kind::Not
                | Kind::Arrow
                | Kind::PathSep => at += 1,
                Kind::Plus if bounds => at += 1,
                kind if kind.is_open() => {
                    at = self.close(at) + 1;
                    if self.kind(at) != Kind::Arrow {
                        return at;
                    }
                }
                Kind::Lt | Kind::Shl => at = self.angle_end(at),
                Kind::Ident | Kind::SelfType | Kind::Underscore | Kind::Crate | Kind::Super | Kind::SelfValue => {
                    at += 1;
                    if self.kind(at) == Kind::Not && self.kind(at + 1).is_open() {
                        return self.close(at + 1) + 1;
                    }
                    if matches!(self.kind(at), Kind::Lt | Kind::Shl) {
                        at = self.angle_end(at)
                    } else if of_trait && self.kind(at) == Kind::OpenParen {
                        // `dyn Fn(A) -> B`
                        at = self.close(at) + 1;
                        if self.kind(at) == Kind::Arrow {
                            continue;
                        }
                    }
                    if !matches!(self.kind(at), Kind::PathSep | Kind::Plus) || self.kind(at) == Kind::Plus && !bounds {
                        return at;
                    }
                }
                _ => return at,
            }
        }
    }

    /// The end of the arm's body that starts at `at`: behind a block that nothing follows, or behind the comma.
    pub fn arm_end(&self, at: u32) -> u32 {
        let mut end = match self.block_like_end(at) {
            Some(end) if !matches!(self.kind(end), Kind::Dot | Kind::Question) => end,
            _ => self.find_end(at),
        };
        if self.kind(end) == Kind::Comma {
            end += 1
        }
        end
    }

    /// Behind `if ..{} else ..{}`, `match ..{}`, `{}` and loops, if one of them starts at `at`.
    pub fn block_like_end(&self, mut at: u32) -> Option<u32> {
        if self.kind(at) == Kind::Lifetime && self.kind(at + 1) == Kind::Colon {
            at += 2
        }
        match self.kind(at) {
            Kind::OpenBrace => Some(self.close(at) + 1),
            Kind::Unsafe if self.kind(at + 1) == Kind::OpenBrace => Some(self.close(at + 1) + 1),
            Kind::If => loop {
                let open = self.cond_end(at + 1);
                at = self.close(open) + 1;
                if self.kind(at) != Kind::Else {
                    return Some(at);
                }
                at += 1;
                if self.kind(at) == Kind::OpenBrace {
                    return Some(self.close(at) + 1);
                }
            },
            Kind::Match | Kind::While | Kind::For | Kind::Loop => Some(self.close(self.cond_end(at + 1)) + 1),
            _ => None,
        }
    }

    /// The `{` behind a condition: the first that is not of an expression within the condition.
    fn cond_end(&self, mut at: u32) -> u32 {
        loop {
            match self.kind(at) {
                Kind::OpenBrace | Kind::End => return at,
                Kind::If | Kind::Match | Kind::Loop | Kind::While | Kind::Unsafe => {
                    at = self.block_like_end(at).unwrap_or(at + 1)
                }
                k if k.is_open() => at = self.close(at) + 1,
                _ => at += 1,
            }
        }
    }

    /// Does the statement at `at` assign to a place whose evaluation may write code: `a[i] = `, `*f() += `?
    /// Goes from bracket to bracket over the names and postfix signs, no further.
    pub fn assigns(&self, mut at: u32) -> bool {
        while self.kind(at) == Kind::Star {
            at += 1
        }
        loop {
            match self.kind(at) {
                Kind::Ident
                | Kind::SelfValue
                | Kind::Dot
                | Kind::Int
                | Kind::Question
                | Kind::PathSep
                | Kind::Crate
                | Kind::Super
                | Kind::SelfType => at += 1,
                Kind::OpenParen | Kind::OpenBracket | Kind::OpenNone => at = self.close(at) + 1,
                kind => return assign_op(kind).is_some(),
            }
        }
    }
}

/// `Some(None)` for `=`, `Some(Some(op))` for `op=`.
pub fn assign_op(kind: Kind) -> Option<Option<crate::code::BinOp>> {
    use crate::code::BinOp::*;
    Some(match kind {
        Kind::Eq => None,
        Kind::PlusEq => Some(Add),
        Kind::MinusEq => Some(Sub),
        Kind::StarEq => Some(Mul),
        Kind::SlashEq => Some(Div),
        Kind::PercentEq => Some(Rem),
        Kind::CaretEq => Some(BitXor),
        Kind::AndEq => Some(BitAnd),
        Kind::OrEq => Some(BitOr),
        Kind::ShlEq => Some(Shl),
        Kind::ShrEq => Some(Shr),
        _ => return None,
    })
}
