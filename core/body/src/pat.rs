//! Patterns: read into a small tree, typed when what they are matched with is known, then written as tests and
//! bindings. The tree stays for the check that all cases are covered.

use crate::check::*;
use crate::code::open::{Const, Inst};
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::items::*;
use crate::lints::Number;
use crate::path::Path0;
use crate::problem::{Missing, Wrong};
use crate::solve::Tri;
use crate::token::{Kind, Literal, Mark, Symbol, Tok};
use crate::types::{Ty, TyKind, Tys};
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lit {
    pub value: u128,
    pub ty: Ty,
}

/// Where a range begins or ends.
#[derive(Clone, Copy, Debug)]
pub enum End {
    Lit(Lit),
    Float { text: Symbol, is_negative: bool, ty: Ty },
    Const(ConstId, Tys),
}

#[derive(Clone, Copy, Debug)]
pub enum Pat {
    Wild,
    /// `..` in a list.
    Rest,
    Error,
    Bind {
        tok: Tok,
        by_ref: Option<bool>,
        mutable: bool,
        sub: Option<PatId>,
        local: LocalId,
        how: Option<bool>,
    },
    Lit(Lit),
    Str(Symbol),
    Range {
        from: Option<End>,
        to: Option<End>,
        closed: bool,
    },
    Const(ConstId, Tys),
    /// A byte string.
    Bytes(Symbol),
    Float(Symbol, Ty),
    /// `subs`: a range of `pat_lists`; each knows its field. `named`: `{ .. }`; `rest`: with `..`
    Ctor {
        adt: AdtId,
        variant: u32,
        /// The type arguments that were written with it.
        args: Option<Tys>,
        subs: PatList,
        named: bool,
        rest: bool,
    },
    Tuple {
        subs: PatList,
    },
    Ref {
        mutable: bool,
        sub: PatId,
    },
    Slice {
        subs: PatList,
    },
    /// `which`: the local that knows which one fitted, if they bind something or a guard follows.
    Or {
        subs: PatList,
        which: Option<LocalId>,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct PatNode {
    pub pat: Pat,
    pub tok: u32,
    /// Of what it is matched with, behind `derefs` references that the pattern does not write.
    pub ty: Ty,
    pub derefs: u32,
    /// A path that means nothing: what stands in it is only bound.
    broken: bool,
    pub field: PatField,
}

id_or_none!(PatId);

/// Patterns within another, as a range of `Pats::lists`.
#[derive(Clone, Copy, Default, Debug)]
pub struct PatList {
    from: u32,
    len: u32,
}

/// What a pattern belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PatOf {
    /// A `let` without `else`: it tells how long an array is that is not known yet.
    Let,
    /// `(a, b) = ..`: the same, and it does not look behind references.
    Assign,
    Other,
}

/// Which field of the pattern around it a pattern is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PatField {
    /// It has none: a `..`, or there are too many patterns.
    None,
    /// `S { name: .. }`, until the type is known, and later if there is no such field.
    /// The token is the name.
    Named(Tok),
    At(u32),
}

/// All patterns of a body.
#[derive(Default)]
pub struct Pats {
    nodes: Vec<PatNode>,
    lists: Vec<PatId>,
}

impl Pats {
    pub fn all(&self) -> impl Iterator<Item = PatId> + use<> {
        (0..self.nodes.len()).map(PatId::new)
    }
}
impl std::ops::Index<PatId> for Pats {
    type Output = PatNode;
    fn index(&self, id: PatId) -> &PatNode {
        &self.nodes[id.index()]
    }
}
impl std::ops::IndexMut<PatId> for Pats {
    fn index_mut(&mut self, id: PatId) -> &mut PatNode {
        &mut self.nodes[id.index()]
    }
}

impl Pats {
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.lists.clear();
    }
    pub fn list(&self, PatList { from, len }: PatList) -> &[PatId] {
        &self.lists[from as usize..][..len as usize]
    }
    fn add_list(&mut self, subs: &[PatId]) -> PatList {
        self.lists.extend_from_slice(subs);
        PatList { from: (self.lists.len() - subs.len()) as u32, len: subs.len() as u32 }
    }
}

/// A name that a pattern binds. `here`: in this alternative, not only in another.
#[derive(Clone, Copy)]
struct Bound {
    tok: Tok,
    local: LocalId,
    here: bool,
    /// Its `ref` and `mut`, as they are written.
    by: (Option<bool>, bool),
}

fn is_range(sign: Kind) -> bool {
    matches!(sign, Kind::DotDot | Kind::DotDotEq | Kind::DotDotDot)
}

impl<W: Door> Check<'_, '_, W> {
    fn pat_node(&mut self, pat: Pat, tok: u32) -> PatId {
        let tok = self.s.tape.place(tok);
        let ty = self.sol.ty.plain.unit;
        self.s
            .pats
            .nodes
            .push(PatNode { pat, tok, ty, derefs: 0, broken: false, field: PatField::None });
        PatId::new(self.s.pats.nodes.len() - 1)
    }
    pub fn subs(&self, list: PatList) -> Vec<PatId> {
        self.s.pats.list(list).to_vec()
    }

    /// A pattern with its `|`.
    pub fn read_pattern(&mut self) -> PatId {
        let start = self.at;
        self.eat(Kind::Or);
        let first = self.read_one();
        if self.peek() != Kind::Or {
            return first;
        }
        let mut all = vec![first];
        while self.eat(Kind::Or) {
            all.push(self.read_one())
        }
        let subs = self.s.pats.add_list(&all);
        self.pat_node(Pat::Or { subs, which: None }, start)
    }

    fn read_list(&mut self, open: u32) -> PatList {
        let close = self.s.tape.close(open);
        self.jump(open + 1);
        let mut all = Vec::new();
        while self.at < close {
            all.push(self.read_pattern());
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        if self.at != close {
            match self.peek() {
                Kind::If => self.error(Missing::GuardPattern, self.at),
                _ => self.no_rust(self.at),
            }
        }
        self.jump(close + 1);
        // The syntax allows it, but nothing says how many each stands for.
        if all.iter().filter(|pat| self.is_rest(**pat)).count() > 1 {
            self.error(Wrong::PatternCount, open)
        }
        self.s.pats.add_list(&all)
    }
    /// Two parameters may not have one name.
    pub fn names_differ(&mut self, params: &[PatId]) {
        let mut names: Vec<(Tok, LocalId)> = Vec::new();
        for &param in params {
            for name in self.pattern_names(param) {
                if names.iter().any(|(tok, _)| (tok.sym, tok.mark) == (name.0.sym, name.0.mark)) {
                    self.error_at(Wrong::NameTwiceInPattern, name.0.at)
                }
                names.push(name)
            }
        }
    }

    pub fn read_one(&mut self) -> PatId {
        let start = self.at;
        let tok = self.tok();
        match tok.kind {
            Kind::OpenNone => {
                self.next();
                let pat = self.read_pattern();
                self.expect(Kind::CloseNone);
                pat
            }
            Kind::Underscore => {
                self.next();
                self.pat_node(Pat::Wild, start)
            }
            Kind::DotDot
                if !matches!(self.peek_at(1), Kind::Int | Kind::Float | Kind::Char | Kind::Byte | Kind::Minus)
                    && !self.peek_at(1).begins_path() =>
            {
                self.next();
                self.pat_node(Pat::Rest, start)
            }
            Kind::And | Kind::AndAnd => {
                self.next();
                let mutable = self.eat(Kind::Mut);
                let sub = self.read_one();
                let one = self.pat_node(Pat::Ref { mutable, sub }, start);
                if tok.kind == Kind::And {
                    return one;
                }
                self.pat_node(Pat::Ref { mutable: false, sub: one }, start)
            }
            Kind::OpenParen => {
                // `(x,)`; there may be commas within `P::<A, B>` too.
                let comma = self.s.tape.kind(self.s.tape.close(start) - 1) == Kind::Comma;
                let subs = self.read_list(start);
                let only = self.s.pats.list(subs).first().copied();
                match only {
                    Some(one) if subs.len == 1 && !comma && !matches!(self.s.pats[one].pat, Pat::Rest) => one,
                    _ => self.pat_node(Pat::Tuple { subs }, start),
                }
            }
            Kind::OpenBracket => {
                let subs = self.read_list(start);
                self.pat_node(Pat::Slice { subs }, start)
            }
            Kind::ByteStr => {
                self.next();
                self.pat_node(Pat::Bytes(tok.sym), start)
            }
            Kind::Float if !is_range(self.peek_at(1)) => {
                self.next();
                let ty = match *self.sol.door.literal_there(tok.sym) {
                    Literal::Float(Some(of)) => self.sol.door.global().primitive(of),
                    _ => self.sol.ty.float_var(),
                };
                self.pat_node(Pat::Float(tok.sym, ty), start)
            }
            Kind::Str => {
                self.next();
                self.pat_node(Pat::Str(tok.sym), start)
            }
            Kind::Int
            | Kind::Float
            | Kind::Char
            | Kind::Byte
            | Kind::True
            | Kind::False
            | Kind::Minus
            | Kind::DotDot
            | Kind::DotDotEq => {
                let from = if matches!(tok.kind, Kind::DotDot | Kind::DotDotEq) {
                    None
                } else {
                    self.pat_end()
                };
                match from {
                    _ if matches!(self.peek(), Kind::DotDot | Kind::DotDotEq | Kind::DotDotDot) => {
                        self.pat_range(from, start)
                    }
                    Some(End::Lit(lit)) => self.pat_node(Pat::Lit(lit), start),
                    // `-1.0` alone is a range of one.
                    Some(end) => self.pat_node(Pat::Range { from: Some(end), to: Some(end), closed: true }, start),
                    None => self.pat_node(Pat::Error, start),
                }
            }
            Kind::Mut if self.peek_at(1) == Kind::Ref => {
                self.error(Missing::MutRefPattern, start);
                self.next();
                self.pat_bind()
            }
            Kind::Not => {
                self.error(Missing::NeverPattern, start);
                self.next();
                self.pat_node(Pat::Error, start)
            }
            Kind::Ref | Kind::Mut => self.pat_bind(),
            Kind::Ident
                if !matches!(
                    self.peek_at(1),
                    Kind::PathSep
                        | Kind::OpenParen
                        | Kind::OpenBrace
                        | Kind::Not
                        | Kind::Lt
                        | Kind::DotDot
                        | Kind::DotDotEq
                        | Kind::DotDotDot
                ) && !self.names_ctor(tok) =>
            {
                self.pat_bind()
            }
            Kind::Ident | Kind::PathSep | Kind::Crate if self.at_macro() => {
                self.error(Missing::Macro, start);
                while self.peek() != Kind::Not {
                    self.next()
                }
                self.jump(self.s.tape.close(self.at + 1) + 1);
                self.pat_node(Pat::Error, start)
            }
            kind if kind.begins_path() => {
                let pat = self.pat_path();
                if !is_range(self.peek()) {
                    return pat;
                }
                let from = self.end_of(pat);
                self.pat_range(from, start)
            }
            _ => {
                self.no_rust(start);
                self.next();
                self.pat_node(Pat::Error, start)
            }
        }
    }

    /// Passes over the upper end of a range that is not read yet.
    /// The rest of a range that begins with `from`. The cursor is at its sign.
    fn pat_range(&mut self, from: Option<End>, start: u32) -> PatId {
        let closed = match self.peek() {
            Kind::DotDotEq => true,
            Kind::DotDot => false,
            // Until edition 2021 `0...9` was `0..=9`.
            Kind::DotDotDot if from.is_some() => {
                if self.sol.door.edition_at(self.place_of(self.at)) >= 2021 {
                    self.error(Wrong::Syntax, self.at)
                }
                true
            }
            _ => return self.pat_node(Pat::Error, start),
        };
        self.next();
        let to = if self.peek().is_literal() || self.peek() == Kind::Minus {
            self.pat_end()
        } else if self.peek().begins_path() {
            let pat = self.pat_path();
            self.end_of(pat)
        } else {
            if closed {
                self.error(Wrong::Syntax, self.at - 1)
            }
            None
        };
        self.pat_node(Pat::Range { from, to, closed }, start)
    }
    /// What this pattern, a path, names as an end of a range.
    fn end_of(&mut self, path: PatId) -> Option<End> {
        let PatNode { pat, tok, .. } = self.s.pats[path];
        match pat {
            Pat::Const(id, args) => return Some(End::Const(id, args)),
            Pat::Error => {}
            _ => self.error_at(Wrong::RangeOfOthers, tok),
        }
        None
    }

    fn pat_bind(&mut self) -> PatId {
        let start = self.at;
        let by_ref = self.eat(Kind::Ref);
        let mutable = self.eat(Kind::Mut);
        let tok = self.tok();
        if (by_ref || mutable) && tok.kind == Kind::Ident && self.names_ctor(tok) {
            self.error(Wrong::BindsLikeStatic, self.at)
        }
        self.expect(Kind::Ident);
        let sub = if self.eat(Kind::At) {
            Some(self.read_one())
        } else {
            None
        };
        let by_ref = by_ref.then_some(mutable);
        self.pat_node(
            Pat::Bind {
                tok,
                by_ref,
                mutable: mutable && by_ref.is_none(),
                sub,
                local: LocalId(0),
                how: None,
            },
            start,
        )
    }

    /// `ref`, `mut` or `&` at `tok`, where a pattern around it has gone behind a reference by itself. Since edition
    /// 2024 that is an error, before the mode began anew there. A body of another crate was checked by that one, and
    /// here nobody knows any more which edition the macros have that wrote it.
    fn begins_anew(&mut self, mode: Option<bool>, tok: u32) {
        if mode.is_some() && self.sol.door.is_of_this_crate(self.scope_id()) && self.sol.door.edition_at(tok) >= 2024 {
            self.error_at(Wrong::BindingMode, tok)
        }
    }

    // What a value is taken apart by on the left of `=`.

    /// `_` or `..`
    pub fn pattern_word(&mut self, rest: bool, at: u32) -> PatId {
        self.pat_node(if rest { Pat::Rest } else { Pat::Wild }, at)
    }
    /// A name for a place. `number`: how many places there are before it.
    pub fn pattern_place(&mut self, number: usize, at: u32) -> PatId {
        // The mark alone tells it from others: at `at` there may be something without a spelling.
        let tok = Tok { sym: Symbol(0), mark: Mark::of_place(number), ..self.s.tape.tok(at) };
        self.pat_node(Pat::Bind { tok, by_ref: None, mutable: false, sub: None, local: LocalId(0), how: None }, at)
    }
    pub fn pattern_items(&mut self, is_tuple: bool, all: &[PatId], at: u32) -> PatId {
        let subs = self.s.pats.add_list(all);
        self.pat_node(
            if is_tuple {
                Pat::Tuple { subs }
            } else {
                Pat::Slice { subs }
            },
            at,
        )
    }
    /// A path, with what stands behind it in parentheses.
    pub fn pattern_ctor(&mut self, path: Path0, subs: Option<&[PatId]>, at: u32) -> PatId {
        let subs = subs.map(|all| (false, self.s.pats.add_list(all), false));
        self.pat_of_path(path, subs, at, false)
    }
    pub fn pattern_struct(&mut self, path: Path0, fields: &[(Tok, PatId)], rest: bool, at: u32) -> PatId {
        for (name, sub) in fields {
            self.s.pats[*sub].field = PatField::Named(*name)
        }
        let all: Vec<_> = fields.iter().map(|field| field.1).collect();
        let subs = self.s.pats.add_list(&all);
        self.pat_of_path(path, Some((true, subs, rest)), at, false)
    }

    /// A literal where a range begins or ends.
    fn pat_end(&mut self) -> Option<End> {
        let is_negative = self.peek() == Kind::Minus;
        if self.peek_at(is_negative.into()) != Kind::Float {
            return self.pat_lit().map(End::Lit);
        }
        self.jump(self.at + u32::from(is_negative));
        let text = self.s.tape.sym(self.at);
        self.next();
        let ty = match *self.sol.door.literal_there(text) {
            Literal::Float(Some(of)) => self.sol.door.global().primitive(of),
            _ => self.sol.ty.float_var(),
        };
        Some(End::Float { text, is_negative, ty })
    }

    fn pat_lit(&mut self) -> Option<Lit> {
        let minus = self.eat(Kind::Minus);
        let tok = self.tok();
        self.next();
        let plain = self.sol.ty.plain;
        Some(match tok.kind {
            Kind::True | Kind::False => Lit { value: (tok.kind == Kind::True).into(), ty: plain.bool },
            Kind::Int | Kind::Char | Kind::Byte => match *self.sol.door.literal_there(tok.sym) {
                Literal::Int(n, ty) => {
                    let ty = match ty {
                        Some(int) => self.sol.ty.int(int),
                        None => self.sol.ty.int_var(),
                    };
                    self.note_number(ty, Number::Int(n), minus, tok.at);
                    if minus {
                        let args = self.sol.ty.make_list(&[ty]);
                        let goal = self.sol.goal(self.sol.lang.neg, args);
                        self.sol.register(goal, self.at - 1, None);
                    }
                    Lit { value: if minus { n.wrapping_neg() } else { n }, ty }
                }
                Literal::Char(c) => Lit { value: c.into(), ty: plain.char },
                Literal::Byte(b) => Lit { value: b.into(), ty: self.sol.ty.int(crate::types::IntTy::U8) },
                _ => return None,
            },
            _ => {
                self.no_rust(self.at - 1);
                return None;
            }
        })
    }

    fn pat_path(&mut self) -> PatId {
        let start = self.at;
        let before = std::mem::replace(&mut self.no_struct, false);
        let path = self.read_path();
        self.no_struct = before;
        let single = self.at == start + 1;
        let written = match self.peek() {
            Kind::OpenParen => Some((false, self.read_list(self.at), false)),
            Kind::OpenBrace => {
                let close = self.s.tape.close(self.at);
                self.next();
                let mut all = Vec::new();
                let mut rest = false;
                while self.at < close {
                    if self.eat(Kind::DotDot) {
                        rest = true;
                        break;
                    }
                    // Until the type is known, the field is its name.
                    let (name, sub) = if matches!(self.peek_at(1), Kind::Colon) {
                        let field = self.tok();
                        self.next();
                        self.next();
                        (field, self.read_pattern())
                    } else if self.peek() == Kind::Ident && self.names_ctor(self.tok()) {
                        (self.tok(), self.pat_path())
                    } else {
                        let sub = self.pat_bind();
                        let Pat::Bind { tok, .. } = self.s.pats[sub].pat else {
                            unreachable!("made so")
                        };
                        (tok, sub)
                    };
                    self.s.pats[sub].field = PatField::Named(name);
                    all.push(sub);
                    if !self.eat(Kind::Comma) {
                        break;
                    }
                }
                if self.at != close {
                    self.no_rust(self.at)
                }
                self.jump(close + 1);
                Some((true, self.s.pats.add_list(&all), rest))
            }
            _ => None,
        };
        self.pat_of_path(path, written, start, single)
    }

    /// `subs`: what stands behind the path, `(named, subs, rest)`.
    fn pat_of_path(&mut self, path: Path0, subs: Option<(bool, PatList, bool)>, start: u32, single: bool) -> PatId {
        let pat = match path {
            Path0::Def(Def::Variant(adt, variant), args) => Some((adt, variant, args)),
            Path0::Def(Def::Adt(adt), args) if !self.sol.adt(adt).is_enum => Some((adt, 0, args)),
            Path0::Def(Def::Const(id), _) if self.sol.const_(id).is_static => {
                // Neither a name of its own nor a pattern.
                self.error(
                    if single {
                        Wrong::BindsLikeStatic
                    } else {
                        Wrong::NoPattern
                    },
                    start,
                );
                None
            }
            Path0::Def(Def::ConstParam(_), _) => {
                self.error(Wrong::ConstParamAsPattern, start);
                None
            }
            Path0::Def(Def::Const(id), _) if subs.is_none() => return self.pat_node(Pat::Const(id, Tys::NONE), start),
            Path0::Member { self_ty, of, name, .. }
                if subs.is_none()
                    && let Some((id, args)) = self.member_const(self_ty, of, name) =>
            {
                // `T::A` by a bound of `T`: only the impl says what it is.
                if matches!(self.sol.ty.kind(self_ty), TyKind::Param(_))
                    && let Container::Trait(of) = self.sol.const_(id).container
                    && self.sol.bounds_on(self_ty).iter().any(|bound| bound.0 == of)
                {
                    self.error(Wrong::GenericPattern, start)
                }
                return self.pat_node(Pat::Const(id, args), start)
            }
            Path0::Def(Def::Fn(_), _) => {
                self.error(Wrong::NoPattern, start);
                None
            }
            Path0::Error => None,
            Path0::Member { self_ty, name, .. } => {
                // A function is no pattern, whatever it gives.
                let is_fn = subs.is_some() && self.has_member(self_ty, name);
                self.error(if is_fn { Wrong::FnAsPattern } else { Wrong::NoSuchMember }, start);
                None
            }
            path => {
                let is_missing = matches!(path, Path0::Missing);
                let known = !is_missing || self.is_value(start) || self.s.unnamed.why == Wrong::NotAValue;
                let code = match (subs, known) {
                    (Some((true, ..)), false) => Wrong::NoSuchStruct,
                    (Some((true, ..)), true) => Wrong::NotAStruct,
                    (_, true) => Wrong::NoPattern,
                    _ => Wrong::NoSuchPattern,
                };
                self.error_of_unnamed(code, start);
                None
            }
        };
        let Some((adt, variant, args)) = pat else {
            // The names in it are bound all the same, to avoid errors that only follow.
            let subs = subs.map_or(PatList::default(), |s| s.1);
            let node = self.pat_node(Pat::Tuple { subs }, start);
            self.s.pats[node].broken = true;
            return node;
        };
        let alone = subs.is_none();
        let (named, subs, rest) = subs.unwrap_or((false, PatList::default(), false));
        let shape = self.sol.adt(adt).variants[variant as usize].shape;
        let wrong = match shape {
            Shape::Tuple if alone && single => Some(Wrong::BindsLikeStatic),
            Shape::Tuple if alone => Some(Wrong::NoPattern),
            Shape::Named if alone => Some(Wrong::NoTupleStruct),
            Shape::Unit if !named && !alone => Some(Wrong::NoPattern),
            Shape::Named if !named => Some(Wrong::TupleForNamed),
            _ => None,
        };
        if wrong == Some(Wrong::BindsLikeStatic) {
            // It binds all the same.
            self.error(Wrong::BindsLikeStatic, start);
            self.jump(start);
            return self.pat_bind();
        }
        if let Some(wrong) = wrong {
            self.error(wrong, start);
            let node = self.pat_node(Pat::Tuple { subs }, start);
            self.s.pats[node].broken = true;
            return node;
        }
        let args = args.of_type.or_else(|| args.own.map(|own| self.args_of_adt(own, adt)));
        self.pat_node(Pat::Ctor { adt, variant, args, subs, named, rest }, start)
    }

    fn has_member(&mut self, _: Ty, _: Tok) -> bool {
        false
    }

    // Types.

    /// Gives a pattern its types, makes its variables, and declares their names.
    pub fn type_pattern(&mut self, pat: PatId, ty: Ty, of: PatOf) {
        let mut bound = Vec::new();
        self.pat_of = of;
        // `..` stands for others in a list.
        if matches!(self.s.pats[pat].pat, Pat::Rest) {
            self.error_at(Wrong::Syntax, self.s.pats[pat].tok)
        }
        self.type_pat(pat, ty, None, &mut bound);
        for Bound { tok, local, .. } in bound {
            self.declare(tok, local)
        }
        self.flush();
    }

    /// `mode`: rustc's default binding mode, `Some(mutable)` behind a reference that the pattern does not write.
    fn type_pat(&mut self, n: PatId, ty: Ty, mut mode: Option<bool>, bound: &mut Vec<Bound>) {
        let node = self.s.pats[n];
        let mut ty = self.settle_if_open(ty);
        let mut derefs = 0;
        if node.broken {
            // A path that means nothing: said before.
            let Pat::Tuple { subs } = node.pat else {
                unreachable!("made so")
            };
            let error = self.sol.ty.error();
            for sub in self.subs(subs) {
                self.type_pat(sub, error, None, bound)
            }
            self.s.pats[n] = PatNode { pat: Pat::Error, broken: false, ty: error, ..node };
            return;
        }
        let peels = !matches!(
            node.pat,
            Pat::Wild
                | Pat::Rest
                | Pat::Error
                | Pat::Bind { .. }
                | Pat::Ref { .. }
                | Pat::Or { .. }
                | Pat::Str(_)
                | Pat::Bytes(_)
                // Its own type may be a reference.
                | Pat::Const(..)
        );
        if peels && self.pat_of != PatOf::Assign {
            while let TyKind::Ref { mutable, to } = self.sol.ty.kind(ty) {
                ty = self.settle_if_open(to);
                derefs += 1;
                mode = Some(mutable && mode != Some(false));
            }
        }
        self.s.pats[n].ty = ty;
        self.s.pats[n].derefs = derefs;
        let tok = node.tok;
        match node.pat {
            Pat::Wild | Pat::Rest | Pat::Error => {}
            Pat::Bind { .. } => self.type_bind(n, ty, mode, bound),
            Pat::Lit(lit) => self.same(lit.ty, ty, tok),
            Pat::Str(_) => self.same(self.sol.ty.plain.str_ref, ty, tok),
            Pat::Float(_, is) => self.same(is, ty, tok),
            Pat::Bytes(sym) => self.type_bytes(sym, tok, ty),
            Pat::Range { from, to, .. } => self.type_range(from, to, tok, ty),
            Pat::Const(id, args) => {
                let is = self.sol.const_(id).ty.erased;
                let is = self.sol.inst(is, args);
                self.same(is, ty, tok);
            }
            Pat::Ctor { .. } => self.type_ctor(n, ty, mode, bound),
            Pat::Tuple { subs } => self.type_tuple(subs, tok, ty, mode, bound),
            Pat::Ref { mutable, sub } => self.type_ref(mutable, sub, tok, ty, mode, bound),
            Pat::Slice { subs } => self.type_slice(subs, tok, ty, mode, bound),
            Pat::Or { subs, .. } => self.type_or(subs, tok, ty, mode, bound),
        }
    }
    fn type_bind(&mut self, n: PatId, ty: Ty, mode: Option<bool>, bound: &mut Vec<Bound>) {
        let PatNode { pat: Pat::Bind { tok: name, by_ref, mutable, sub, .. }, tok, .. } = self.s.pats[n] else {
            unreachable!("only for these")
        };
        let mode = if by_ref.is_some() || mutable {
            self.begins_anew(mode, tok);
            None
        } else {
            mode
        };
        if by_ref.is_none() && !mutable && sub.is_none() {
            self.note_name(ty, name)
        }
        let how = by_ref.or(mode);
        let local_ty = match how {
            Some(mutable) => self.sol.ty.make_ref(mutable, ty),
            None => ty,
        };
        if self.s.tape.has_mark(name.mark) {
            self.fact_bind(name, local_ty)
        }
        let local = match bound.iter_mut().find(|b| (b.tok.sym, b.tok.mark) == (name.sym, name.mark)) {
            // Another alternative of `|` has made it, or else it is there twice.
            Some(known) => {
                let local = known.local;
                if std::mem::replace(&mut known.here, true) {
                    self.error_at(Wrong::NameTwiceInPattern, tok)
                } else if known.by != (by_ref, mutable) {
                    self.error_at(Wrong::BoundInAnotherWay, tok)
                }
                let first = self.s.out.locals[local.index()].ty;
                if !self.sol.ty.try_unify(first, local_ty) {
                    self.error_at(Wrong::Mismatch, tok)
                }
                local
            }
            None => {
                let local = self.new_local(local_ty, Some(name.sym));
                let of = &mut self.s.out.locals[local.index()];
                (of.mutable, of.at) = (mutable, name.at);
                bound.push(Bound { tok: name, local, here: true, by: (by_ref, mutable) });
                local
            }
        };
        self.s.pats[n].pat = Pat::Bind { tok: name, by_ref, mutable, sub, local, how };
        if let Some(sub) = sub {
            self.type_pat(sub, ty, mode, bound)
        }
    }

    fn type_bytes(&mut self, sym: Symbol, tok: u32, ty: Ty) {
        // A slice if that is what it is matched with, else an array.
        let u8_ty = self.sol.ty.int(crate::types::IntTy::U8);
        let is_slice = matches!(self.sol.ty.kind(ty), TyKind::Ref { to, .. }
                    if matches!(self.sol.ty.kind(to), TyKind::Slice(_)));
        let of = if is_slice {
            self.sol.ty.make(TyKind::Slice(u8_ty))
        } else {
            let literal = self.sol.door.literal_there(sym);
            let Literal::ByteStr(bytes) = &*literal else {
                unreachable!("lexed so")
            };
            self.sol.ty.make_array(u8_ty, bytes.len() as u64)
        };
        let is = self.sol.ty.make_ref(false, of);
        self.same(is, ty, tok);
    }

    fn type_range(&mut self, from: Option<End>, to: Option<End>, tok: u32, ty: Ty) {
        for end in [from, to].into_iter().flatten() {
            let is = match end {
                End::Lit(lit) => lit.ty,
                End::Float { ty, .. } => ty,
                End::Const(id, args) => {
                    let is = self.sol.const_(id).ty.erased;
                    let is = self.sol.inst(is, args);
                    let is = self.sol.ty.shallow(is);
                    // `Zero::ZERO..=1`: what is matched says whose constant that is.
                    if self.sol.ty.is_open(is) {
                        self.same(is, ty, tok);
                    }
                    self.sol.ty.shallow(is)
                }
            };
            if self.sol.ty.is_int(is) || self.sol.ty.is_float(is) || self.sol.ty.kind(is) == TyKind::Char {
                self.same(is, ty, tok)
            } else {
                self.error_at(Wrong::RangeOfOthers, tok)
            }
        }
    }

    fn type_ctor(&mut self, n: PatId, ty: Ty, mode: Option<bool>, bound: &mut Vec<Bound>) {
        let PatNode { pat: Pat::Ctor { adt, variant, args, subs, named, rest }, tok, .. } = self.s.pats[n] else {
            unreachable!("only for these")
        };
        let item = self.sol.adt(adt);
        let args = args.unwrap_or_else(|| self.sol.ty.vars_for(&item.generics.kinds));
        let whole = self.sol.ty.make(TyKind::Adt(adt, args));
        // Types that differ in the lifetimes of a `for` alone are the borrow checker's business, as in rustc.
        let fits = self.sol.ty.try_unify(whole, ty) || self.sol.are_same_but_for_lifetimes(whole, ty);
        if !fits {
            self.wrong_type(ty, tok)
        }
        let fields = &item.variants[variant as usize].fields;
        let all = self.subs(subs);
        let of = &item.variants[variant as usize];
        let is_open = self.sol.door.is_open(of.is_open);
        if named && is_open && !rest || !named && !self.may_construct(of, self.at) {
            self.error_at(
                if is_open {
                    Wrong::MayGetMore
                } else {
                    Wrong::PrivateField
                },
                tok,
            )
        }
        if item.is_union {
            // Whatever looks at the field reads it.
            for &sub in &all {
                let is_read = !matches!(self.s.pats[sub].pat, Pat::Wild | Pat::Or { .. } | Pat::Rest | Pat::Error);
                if is_read && !self.in_unsafe {
                    self.error_at(Wrong::NeedsUnsafe, self.s.pats[sub].tok)
                }
                if is_read {
                    self.s.lints.needs_unsafe()
                }
            }
            if rest {
                self.error_at(Wrong::RestOfUnion, tok)
            }
        }
        if named {
            let seen = self.type_named(&all, fields, args, mode, bound);
            // A field that is not there hides that others are missing.
            let unknown = all.iter().any(|sub| !matches!(self.s.pats[*sub].field, PatField::At(_)));
            // Of a union one field is read, which is as much as there is.
            let is_whole = if item.is_union {
                all.len() == 1
            } else {
                rest || !seen.contains(&false)
            };
            if !is_whole && !unknown {
                self.error_at(Wrong::PatternLeavesOutField, tok)
            }
        } else {
            self.type_places(&all, fields, args, tok, mode, bound)
        }
        self.flush();
    }
    /// `{ name: pattern }`. Gives which fields are there.
    fn type_named(
        &mut self,
        all: &[PatId],
        fields: &[Field],
        args: Tys,
        mode: Option<bool>,
        bound: &mut Vec<Bound>,
    ) -> Vec<bool> {
        let mut seen = vec![false; fields.len()];
        for &sub in all {
            let name = self.s.pats[sub].field;
            let at = fields
                .iter()
                .position(|f| matches!(name, PatField::Named(name) if name.sym == f.name));
            let field_ty = match at {
                Some(i) => {
                    if std::mem::replace(&mut seen[i], true) {
                        self.error_at(Wrong::FieldTwiceInPattern, self.s.pats[sub].tok)
                    }
                    let from = match name {
                        PatField::Named(name) => self.s.tape.scope_of(name.mark),
                        PatField::None | PatField::At(_) => None,
                    };
                    if !self.sol.door.is_visible_from(from, fields[i].within) {
                        self.error_at(Wrong::PrivateField, self.s.pats[sub].tok)
                    }
                    self.s.pats[sub].field = PatField::At(i as u32);
                    self.sol.inst(fields[i].ty.erased, args)
                }
                None => {
                    self.error_at(Wrong::NoSuchFieldInPattern, self.s.pats[sub].tok);
                    self.sol.ty.error()
                }
            };
            self.type_pat(sub, field_ty, mode, bound);
        }
        seen
    }
    /// `(pattern, pattern)`
    fn type_places(
        &mut self,
        all: &[PatId],
        fields: &[Field],
        args: Tys,
        tok: u32,
        mode: Option<bool>,
        bound: &mut Vec<Bound>,
    ) {
        let places = self.spread(all, fields.len());
        let count = all.iter().filter(|s| !matches!(self.s.pats[**s].pat, Pat::Rest)).count();
        if places.is_none() && (count > 0 || !fields.is_empty()) {
            self.error_at(Wrong::PatternCount, tok)
        }
        for (i, &sub) in all.iter().enumerate() {
            let at = places.as_ref().map_or(PatField::None, |p| p[i]);
            let field_ty = match at {
                PatField::At(at) => self.sol.inst(fields[at as usize].ty.erased, args),
                _ => self.sol.ty.error(),
            };
            self.s.pats[sub].field = at;
            self.type_pat(sub, field_ty, mode, bound);
        }
    }

    fn type_tuple(&mut self, subs: PatList, tok: u32, ty: Ty, mode: Option<bool>, bound: &mut Vec<Bound>) {
        let all = self.subs(subs);
        if self.sol.ty.is_open(ty) && !all.iter().any(|s| matches!(self.s.pats[*s].pat, Pat::Rest)) {
            let parts: Vec<Ty> = all.iter().map(|_| self.sol.ty.var()).collect();
            let tuple = self.sol.ty.make_tuple(&parts);
            self.sol.ty.unify(ty, tuple);
        }
        let parts = match self.sol.ty.kind(ty) {
            TyKind::Tuple(tys) => Some(self.sol.ty.list(tys).to_vec()),
            _ => None,
        };
        let places = parts.as_ref().and_then(|parts| self.spread(&all, parts.len()));
        if places.is_none() {
            self.wrong_type(ty, tok)
        }
        for (i, sub) in all.into_iter().enumerate() {
            let at = places.as_ref().map_or(PatField::None, |p| p[i]);
            let part = match (&parts, at) {
                (Some(parts), PatField::At(at)) => parts[at as usize],
                _ => self.sol.ty.error(),
            };
            self.s.pats[sub].field = at;
            self.type_pat(sub, part, mode, bound);
        }
    }

    fn type_ref(&mut self, mutable: bool, sub: PatId, tok: u32, ty: Ty, mode: Option<bool>, bound: &mut Vec<Bound>) {
        self.begins_anew(mode, tok);
        if self.sol.ty.is_open(ty) {
            let to = self.sol.ty.var();
            let is = self.sol.ty.make_ref(mutable, to);
            self.sol.ty.unify(ty, is);
        }
        let to = match self.sol.ty.kind(ty) {
            TyKind::Ref { mutable: is, to } if is == mutable => to,
            _ => {
                self.wrong_type(ty, tok);
                self.sol.ty.error()
            }
        };
        self.type_pat(sub, to, None, bound);
    }

    fn type_slice(&mut self, subs: PatList, tok: u32, ty: Ty, mode: Option<bool>, bound: &mut Vec<Bound>) {
        let all = self.subs(subs);
        let rest = all.iter().any(|s| self.is_rest(*s));
        let count = all.len() as u64 - u64::from(rest);
        if self.pat_of != PatOf::Other && !rest && self.sol.ty.is_open(ty) {
            let of = self.sol.ty.var();
            let array = self.sol.ty.make_array(of, count);
            self.sol.ty.unify(ty, array);
        }
        let (of, len) = match self.sol.ty.kind(ty) {
            TyKind::Array(of, len) => (of, Some(len)),
            TyKind::Slice(of) => (of, None),
            TyKind::Error => (self.sol.ty.error(), None),
            _ => {
                self.error_at(
                    if self.sol.ty.is_open(ty) {
                        Wrong::TypeNotKnown
                    } else {
                        Wrong::SliceOfOthers
                    },
                    tok,
                );
                (self.sol.ty.error(), None)
            }
        };
        if let Some(len) = len
            && !rest
            && matches!(self.sol.ty.kind(len), TyKind::Var(_))
        {
            let is = self.sol.ty.length(count);
            self.sol.ty.unify(len, is);
        }
        // `[u8; N]`
        if let Some(len) = len
            && matches!(self.sol.ty.kind(len), TyKind::Param(_))
        {
            self.error_at(if rest { Wrong::SliceOfUnknownLen } else { Wrong::Mismatch }, tok)
        }
        let len = len.map(|len| self.sol.ty.len_of(len).unwrap_or(count));
        if let Some(len) = len
            && (count > len || !rest && count < len)
        {
            self.error_at(if rest { Wrong::SliceTooShort } else { Wrong::SliceCount }, tok)
        }
        for sub in all {
            let part = if self.is_rest(sub) {
                match len {
                    Some(len) => self.sol.ty.make_array(of, len.saturating_sub(count)),
                    None => self.sol.ty.make(TyKind::Slice(of)),
                }
            } else {
                of
            };
            self.type_pat(sub, part, mode, bound);
        }
    }

    fn type_or(&mut self, subs: PatList, tok: u32, ty: Ty, mode: Option<bool>, bound: &mut Vec<Bound>) {
        let mut first: Option<Vec<(Tok, LocalId)>> = None;
        // What stands before this pattern, or in another alternative of one around it, is known to all alternatives.
        // Each binds the same names, so those that one has made are found by the next.
        let before: Vec<bool> = bound.iter().map(|name| name.here).collect();
        let mut found = before.clone();
        for sub in self.subs(subs) {
            for (i, name) in bound.iter_mut().enumerate() {
                name.here = before.get(i).is_some_and(|here| *here)
            }
            self.type_pat(sub, ty, mode, bound);
            for (found, name) in found.iter_mut().zip(&*bound) {
                *found |= name.here
            }
            let mut names = Vec::new();
            self.names_of(sub, &mut names);
            match &first {
                None => first = Some(names),
                Some(first) => {
                    let missing: Vec<u32> = first
                        .iter()
                        .filter(|(t, _)| !names.iter().any(|(u, _)| u.sym == t.sym))
                        .map(|_| self.s.pats[sub].tok)
                        .chain(
                            names
                                .iter()
                                .filter(|(t, _)| !first.iter().any(|(u, _)| u.sym == t.sym))
                                .map(|_| tok),
                        )
                        .collect();
                    for at in missing {
                        self.error_at(Wrong::NotInAllAlternatives, at)
                    }
                }
            }
        }
        for (i, name) in bound.iter_mut().enumerate() {
            name.here = found.get(i).is_none_or(|here| *here)
        }
    }

    pub fn is_rest(&self, n: PatId) -> bool {
        match self.s.pats[n].pat {
            Pat::Rest => true,
            Pat::Bind { sub: Some(sub), .. } => matches!(self.s.pats[sub].pat, Pat::Rest),
            _ => false,
        }
    }
    /// Which part each pattern of a list is for, when `..` may stand for some.
    fn spread(&self, all: &[PatId], count: usize) -> Option<Vec<PatField>> {
        let at = |i: usize| PatField::At(i as u32);
        match all.iter().position(|s| matches!(self.s.pats[*s].pat, Pat::Rest)) {
            None => (all.len() == count).then(|| (0..count).map(at).collect()),
            Some(rest) => (all.len() - 1 <= count).then(|| {
                let place = |i: usize| match i.cmp(&rest) {
                    Ordering::Less => at(i),
                    Ordering::Equal => PatField::None,
                    Ordering::Greater => at(i + count - all.len()),
                };
                (0..all.len()).map(place).collect()
            }),
        }
    }
    fn same(&mut self, is: Ty, ty: Ty, tok: u32) {
        if !self.sol.ty.try_unify(is, ty) {
            self.error_at(Wrong::Mismatch, tok)
        }
    }
    fn wrong_type(&mut self, ty: Ty, tok: u32) {
        if !self.sol.ty.has_error(ty) {
            self.error_at(Wrong::Mismatch, tok)
        }
    }
    pub fn names_of(&self, n: PatId, out: &mut Vec<(Tok, LocalId)>) {
        match self.s.pats[n].pat {
            Pat::Bind { tok, sub, local, .. } => {
                out.push((tok, local));
                if let Some(sub) = sub {
                    self.names_of(sub, out)
                }
            }
            Pat::Ref { sub, .. } => self.names_of(sub, out),
            // All alternatives have the same.
            Pat::Or { subs, .. } => self.names_of(self.s.pats.list(subs)[0], out),
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } => {
                for sub in self.s.pats.list(subs) {
                    self.names_of(*sub, out)
                }
            }
            _ => {}
        }
    }
    pub fn binds(&self, n: PatId) -> bool {
        match self.s.pats[n].pat {
            Pat::Bind { .. } => true,
            Pat::Ref { sub, .. } => self.binds(sub),
            // All alternatives have the same.
            Pat::Or { subs, .. } => self.binds(self.s.pats.list(subs)[0]),
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } => {
                self.s.pats.list(subs).iter().any(|sub| self.binds(*sub))
            }
            _ => false,
        }
    }
    /// It has a `ref` that is written, so a temporary that it is matched with lives as long as the variable.
    pub fn binds_by_ref(&self, n: PatId) -> bool {
        match self.s.pats[n].pat {
            Pat::Bind { by_ref, sub, .. } => by_ref.is_some() || sub.is_some_and(|sub| self.binds_by_ref(sub)),
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } | Pat::Or { subs, .. } => {
                self.s.pats.list(subs).iter().any(|s| self.binds_by_ref(*s))
            }
            _ => false,
        }
    }

    /// Is what it is matched with surely read? rustc: `is_guaranteed_to_constitute_read_for_never`.
    pub fn surely_reads(&self, n: PatId) -> bool {
        match self.s.pats[n].pat {
            Pat::Wild => false,
            Pat::Or { subs, .. } => self.s.pats.list(subs).iter().all(|s| self.surely_reads(*s)),
            _ => true,
        }
    }

    // Tests.

    fn behind(&mut self, n: PatId, mut pl: Pl) -> Pl {
        for _ in 0..self.s.pats[n].derefs {
            pl = self.project(pl, Proj::Deref)
        }
        pl
    }
    fn field_part(&mut self, pl: Pl, variant: u32, sub: PatId) -> Pl {
        let PatField::At(field) = self.s.pats[sub].field else {
            // There is no such field, which was told: no code comes of this body.
            assert!(!self.s.errors.is_empty(), "a pattern of a valid body has a part without a field");
            return pl;
        };
        self.project(pl, Proj::Field { variant, field })
    }
    fn part(&mut self, n: PatId, sub: PatId, i: usize, (count, rest): (usize, Option<usize>), pl: Pl) -> Pl {
        match self.s.pats[n].pat {
            Pat::Ctor { variant, .. } => self.field_part(pl, variant, sub),
            Pat::Tuple { .. } => self.field_part(pl, 0, sub),
            _ => {
                let behind = (count - i) as u32;
                self.project(
                    pl,
                    match rest {
                        Some(at) if at == i => Proj::Sub { from: i as u32, to: behind - 1 },
                        Some(at) if at < i => match self.sol.ty.kind(self.s.pats[n].ty) {
                            TyKind::Array(_, len) => Proj::At {
                                index: self.sol.ty.len_of(len).unwrap_or(0) as u32 - behind,
                                from_end: false,
                            },
                            _ => Proj::At { index: behind, from_end: true },
                        },
                        _ => Proj::At { index: i as u32, from_end: false },
                    },
                )
            }
        }
    }

    /// Goes to `fail` if the pattern does not fit. `variant`: that of the whole, once read. `row`: the only
    /// alternatives that are tested; empty: all.
    pub fn test(&mut self, n: PatId, pl: Pl, fail: LabelId, variant_of: &mut Option<Operand>, row: &[(PatId, u32)]) {
        let pl = self.behind(n, pl);
        let PatNode { pat, ty, .. } = self.s.pats[n];
        match pat {
            Pat::Wild | Pat::Rest | Pat::Error => {}
            Pat::Bind { sub, .. } => {
                if let Some(sub) = sub {
                    self.test(sub, pl, fail, &mut None, row)
                }
            }
            Pat::Lit(lit) => {
                let value = self.constant(ty, Const::Int(lit.value));
                self.compare(BinOp::Eq, pl, value, ty, fail);
            }
            Pat::Range { from, to, closed } => {
                if let Some(end) = from {
                    let value = self.value_of_end(end, ty);
                    self.compare(BinOp::Ge, pl, value, ty, fail);
                }
                if let Some(end) = to {
                    let value = self.value_of_end(end, ty);
                    self.compare(if closed { BinOp::Le } else { BinOp::Lt }, pl, value, ty, fail);
                }
            }
            Pat::Float(sym, _) => {
                let value = self.constant(ty, Const::Float(sym));
                self.compare(BinOp::Eq, pl, value, ty, fail);
            }
            Pat::Const(id, args) => {
                let value = self.constant_item(ty, id, args);
                match self.sol.ty.kind(ty) {
                    TyKind::Ptr { .. } | TyKind::FnPtr(_) => self.compare(BinOp::Eq, pl, value, ty, fail),
                    _ if self.is_scalar(ty) => self.compare(BinOp::Eq, pl, value, ty, fail),
                    _ => self.test_equal(ty, pl, value, fail),
                }
            }
            Pat::Bytes(sym) if let Some(of) = self.array_behind(ty) => self.test_bytes(sym, of, pl, fail),
            Pat::Bytes(sym) => self.test_slice_of_bytes(sym, ty, pl, fail),
            Pat::Str(sym) => self.test_text(sym, pl, fail),
            Pat::Ctor { adt, variant, subs, .. } => {
                self.test_variant(adt, variant, pl, fail, variant_of);
                self.test_parts(n, subs, pl, fail, row)
            }
            Pat::Tuple { subs } => self.test_parts(n, subs, pl, fail, row),
            Pat::Ref { sub, .. } => {
                let pl = self.project(pl, Proj::Deref);
                self.test(sub, pl, fail, &mut None, row);
            }
            Pat::Slice { subs } => self.test_slice(n, subs, pl, fail, row),
            Pat::Or { subs, .. } => self.test_or(n, subs, pl, fail, variant_of, row),
        }
    }
    fn value_of_end(&mut self, end: End, ty: Ty) -> Operand {
        match end {
            End::Lit(lit) => self.constant(ty, Const::Int(lit.value)),
            End::Float { text, is_negative, .. } => {
                let value = self.constant(ty, Const::Float(text));
                if is_negative {
                    self.emit_un(false, ty, value)
                } else {
                    value
                }
            }
            End::Const(id, args) => self.constant_item(ty, id, args),
        }
    }
    /// The type of the elements, if this is a reference to an array.
    fn array_behind(&self, ty: Ty) -> Option<Ty> {
        let TyKind::Ref { to, .. } = self.sol.ty.kind(ty) else {
            return None;
        };
        match self.sol.ty.kind(to) {
            TyKind::Array(of, _) => Some(of),
            _ => None,
        }
    }
    /// `b"ab"` for a reference to an array is `&[b'a', b'b']`.
    fn test_bytes(&mut self, sym: Symbol, of: Ty, pl: Pl, fail: LabelId) {
        let literal = self.sol.door.literal_there(sym);
        let Literal::ByteStr(bytes) = &*literal else {
            unreachable!("lexed so")
        };
        let array = self.project(pl, Proj::Deref);
        for (i, byte) in bytes.iter().enumerate() {
            let part = self.project(array, Proj::At { index: i as u32, from_end: false });
            let value = self.constant(of, Const::Int((*byte).into()));
            self.compare(BinOp::Eq, part, value, of, fail);
        }
    }
    fn test_slice_of_bytes(&mut self, sym: Symbol, slice_ref: Ty, pl: Pl, fail: LabelId) {
        let place = self.place_id(pl);
        self.note_use(pl, place, How::Read);
        let literal = self.sol.door.literal_there(sym);
        let Literal::ByteStr(bytes) = &*literal else {
            unreachable!("lexed so")
        };
        let u8_ty = self.sol.ty.int(crate::types::IntTy::U8);
        let array = self.sol.ty.make_array(u8_ty, bytes.len() as u64);
        let array = self.sol.ty.make_ref(false, array);
        let View::Const(of) = self.constant(array, Const::Str(sym)).view() else {
            unreachable!("a constant is one")
        };
        let value = self.constant(slice_ref, Const::Coerce { coercion: Coercion::Unsize, of });
        let slice = self.sol.ty.make(TyKind::Slice(u8_ty));
        self.call_eq(slice, [Operand::copy(place), value], fail);
    }
    fn test_text(&mut self, sym: Symbol, pl: Pl, fail: LabelId) {
        let place = self.place_id(pl);
        self.note_use(pl, place, How::Read);
        let value = self.constant(self.sol.ty.plain.str_ref, Const::Str(sym));
        self.call_eq(self.sol.ty.plain.str, [Operand::copy(place), value], fail);
    }
    /// By `PartialEq`: a constant in a pattern has a type that derives it. A reference is looked behind, as in rustc.
    fn test_equal(&mut self, ty: Ty, pl: Pl, value: Operand, fail: LabelId) {
        if let TyKind::Ref { to, .. } = self.sol.ty.kind(ty)
            && !matches!(self.sol.ty.kind(to), TyKind::Ref { .. })
        {
            let place = self.place_id(pl);
            self.note_use(pl, place, How::Read);
            return self.call_eq(to, [Operand::copy(place), value], fail);
        }
        let View::Const(value) = value.view() else {
            unreachable!("a constant is one")
        };
        let to = self.sol.ty.make_ref(false, ty);
        let place = self.place_id(pl);
        self.note_use(pl, place, How::Read);
        let left = Operand::result(self.emit_borrow(Borrow::Shared, to, place));
        let right = self.constant(to, Const::Ref(value));
        self.call_eq(ty, [left, right], fail);
    }
    /// `sides`: references to two values of this type.
    fn call_eq(&mut self, ty: Ty, sides: [Operand; 2], fail: LabelId) {
        let args = self.sol.ty.make_list(&[ty, ty]);
        let of = self.sol.lang.eq;
        let id = self.sol.trait_fn(of, 0);
        let callee = self.new_callee(Callee::Fn { id, args, by: None });
        self.need_trait(of, args, Some(callee));
        let list = self.list(&sides);
        let call = self.emit_call(self.sol.ty.plain.bool, callee, list, 2);
        if let Some(call) = call {
            self.s.f.code.insts[call.index()].flags = Inst::OF_PATTERN
        }
        self.unless(Operand::result(call), fail);
    }

    /// Tests which variant it is, if there are several.
    fn test_variant(&mut self, adt: AdtId, variant: u32, pl: Pl, fail: LabelId, variant_of: &mut Option<Operand>) {
        let of = self.sol.adt(adt);
        if of.variants.len() < 2 {
            if of.is_non_exhaustive {
                let place = self.place_id(pl);
                self.note_use(pl, place, How::Read);
            }
            return;
        }
        let u32_ty = self.sol.ty.int(crate::types::IntTy::U32);
        let is = match *variant_of {
            Some(is) => is,
            None => {
                let place = self.place_id(pl);
                self.note_use(pl, place, How::Read);
                self.emit_variant(place)
            }
        };
        if self.s.f.live {
            *variant_of = Some(is)
        }
        let value = self.constant(u32_ty, Const::Int(variant.into()));
        let fits = self.emit_bin(BinOp::Eq, self.sol.ty.plain.bool, is, value);
        self.unless(fits, fail);
    }

    fn test_slice(&mut self, n: PatId, subs: PatList, pl: Pl, fail: LabelId, row: &[(PatId, u32)]) {
        let ty = self.s.pats[n].ty;
        if let TyKind::Slice(_) = self.sol.ty.kind(ty) {
            let all = self.subs(subs);
            let rest = all.iter().any(|s| self.is_rest(*s));
            let count = all.len() as u64 - u64::from(rest);
            if count > 0 || !rest {
                let usize_ty = self.sol.ty.int(crate::types::IntTy::Usize);
                let place = self.place_id(pl);
                self.note_use(pl, place, How::Read);
                let len = self.emit_len(place);
                let value = self.constant(usize_ty, Const::Int(count.into()));
                let op = if rest { BinOp::Ge } else { BinOp::Eq };
                let fits = self.emit_bin(op, self.sol.ty.plain.bool, len, value);
                self.unless(fits, fail);
            }
        }
        self.test_parts(n, subs, pl, fail, row);
    }

    /// One alternative after the other; the variant is read by the first. In a `row`, only its own.
    fn test_or(
        &mut self,
        n: PatId,
        subs: PatList,
        pl: Pl,
        fail: LabelId,
        variant_of: &mut Option<Operand>,
        row: &[(PatId, u32)],
    ) {
        let which = match self.s.pats[n].pat {
            Pat::Or { which: Some(which), .. } => Some(which),
            _ => self
                .binds(n)
                .then(|| self.new_local(self.sol.ty.int(crate::types::IntTy::Usize), None)),
        };
        self.s.pats[n].pat = Pat::Or { subs, which };
        if let Some(which) = which {
            self.begin_life(which, None)
        }
        let all = self.subs(subs);
        if let Some((_, i)) = row.iter().find(|(of, _)| *of == n) {
            self.test(all[*i as usize], pl, fail, variant_of, row);
            self.store_choice(which, *i as usize);
            return;
        }
        let fits = self.label();
        for (i, &sub) in all.iter().enumerate() {
            let next = if i + 1 == all.len() { fail } else { self.label() };
            // The variant is read first, by the first one, so all may use it.
            self.test(sub, pl, next, variant_of, row);
            self.store_choice(which, i);
            self.goto(fits);
            if i + 1 < all.len() {
                self.put(next)
            }
        }
        self.put(fits);
    }
    fn store_choice(&mut self, which: Option<LocalId>, i: usize) {
        if let Some(which) = which {
            let ty = self.sol.ty.int(crate::types::IntTy::Usize);
            let place = self.place_id(Pl::of(which));
            let value = self.constant(ty, Const::Int(i as u128));
            self.emit_store(ty, place, value);
        }
    }

    fn test_parts(&mut self, n: PatId, subs: PatList, pl: Pl, fail: LabelId, row: &[(PatId, u32)]) {
        let all = self.subs(subs);
        let rest = all.iter().position(|sub| self.is_rest(*sub));
        for (i, &sub) in all.iter().enumerate() {
            if self.is_plain(sub)
                || self.s.pats[sub].field == PatField::None && !matches!(self.s.pats[n].pat, Pat::Slice { .. })
            {
                continue;
            }
            let pl = self.part(n, sub, i, (all.len(), rest), pl);
            self.test(sub, pl, fail, &mut None, row);
        }
    }
    /// A name or wildcard: there is nothing to test.
    fn is_plain(&self, n: PatId) -> bool {
        matches!(self.s.pats[n].pat, Pat::Wild | Pat::Rest | Pat::Error | Pat::Bind { sub: None, .. })
    }

    fn compare(&mut self, op: BinOp, pl: Pl, value: Operand, ty: Ty, fail: LabelId) {
        let place = self.place_id(pl);
        self.note_use(pl, place, How::Value(ty));
        let ty = self.sol.ty.plain.bool;
        let (a, b) = (Operand::copy(place).bits(), value.bits());
        let fits = self.emit_value(Inst { flags: op as u8, n: Inst::BY_PATTERN, a, b, ..Inst::of(Op::Bin, ty) });
        self.unless(fits, fail);
    }
    // Bindings.

    /// Gives the variables of a pattern that fits their values. `guard`: only what the guard may see: copies and
    /// references; for others their names stand for the place. `after`: what `guard` left out.
    pub fn bind(&mut self, n: PatId, pl: Pl, when: When) {
        self.bind_row(n, pl, when, &[])
    }
    /// The same if it is known which alternatives it is, as in `test`.
    pub fn bind_row(&mut self, n: PatId, pl: Pl, when: When, row: &[(PatId, u32)]) {
        let mut locals = Vec::new();
        self.bind_in(n, pl, when, when == When::Guards, row, &mut locals);
        for local in &locals {
            self.begin_life(*local, None)
        }
        if matches!(when, When::Guard | When::Guards) {
            return;
        }
        for local in locals {
            if self.s.path[local.index()].is_none() && self.sol.drops(self.s.out.locals[local.index()].ty) != Tri::No {
                self.schedule(local, true, None)
            }
        }
    }
    fn bind_in(&mut self, n: PatId, pl: Pl, when: When, or: bool, row: &[(PatId, u32)], locals: &mut Vec<LocalId>) {
        if !matches!(self.s.pats[n].pat, Pat::Bind { .. }) && !self.binds(n) {
            return;
        }
        let pl = self.behind(n, pl);
        let PatNode { pat, ty, .. } = self.s.pats[n];
        match pat {
            Pat::Bind { sub, local, how, .. } => {
                // rustc: what is within goes first, so that `a @ B { b, .. }` may copy `b` and then move the whole.
                let first = locals.len();
                if let Some(sub) = sub {
                    self.bind_in(sub, pl, when, or, row, locals)
                }
                let late = how.is_none() && self.sol.is_copy(ty) != Tri::Yes;
                let val = self.val(ty, Is::Place(pl));
                match when {
                    When::Guard | When::Guards if late => {
                        let val = if or {
                            // Which place it is depends on the alternative, so there is a reference to it.
                            let by_ref = self.borrow(val, Borrow::Shared, None);
                            let known = self.s.alias.iter().find(|(l, _)| *l == local).map(|(_, val)| *val);
                            let temp = match known {
                                Some(Val { is: Is::Place(pl), .. }) => pl.local,
                                _ => self.new_local(by_ref.ty, None),
                            };
                            self.begin_life(temp, None);
                            self.store_new(temp, by_ref);
                            let behind = self.project(Pl::of(temp), Proj::Deref);
                            self.val(ty, Is::Place(behind))
                        } else {
                            val
                        };
                        self.s.alias.retain(|(l, _)| *l != local);
                        self.s.alias.push((local, val));
                    }
                    When::After if !late => {}
                    _ => {
                        // What is named there is the variable of the pattern, not a value.
                        let known = self.s.out.spots.len();
                        let val = match how {
                            None if matches!(
                                self.s.out.projs[..(pl.from + pl.len) as usize].last(),
                                Some(Proj::Sub { .. })
                            ) && pl.len > 0 =>
                            {
                                self.elements_of(pl, ty)
                            }
                            Some(true) => self.borrow(val, Borrow::Mut, None),
                            Some(false) => self.borrow(val, Borrow::Shared, None),
                            None => val,
                        };
                        self.store_new(local, val);
                        self.bound_at(known, n);
                        if !locals.contains(&local) {
                            locals.insert(first, local)
                        }
                    }
                }
            }
            Pat::Ref { sub, .. } => {
                let pl = self.project(pl, Proj::Deref);
                self.bind_in(sub, pl, when, or, row, locals);
            }
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } => {
                let all = self.subs(subs);
                let rest = all.iter().position(|sub| self.is_rest(*sub));
                for (i, &sub) in all.iter().enumerate() {
                    if matches!(self.s.pats[sub].pat, Pat::Rest)
                        || self.s.pats[sub].field == PatField::None && !matches!(pat, Pat::Slice { .. })
                    {
                        continue;
                    }
                    if !self.binds(sub) {
                        continue;
                    }
                    let pl = self.part(n, sub, i, (all.len(), rest), pl);
                    self.bind_in(sub, pl, when, or, row, locals);
                }
            }
            Pat::Or { subs, which } => {
                let all = self.subs(subs);
                if let Some((_, i)) = row.iter().find(|(of, _)| *of == n) {
                    return self.bind_in(all[*i as usize], pl, when, true, row, locals);
                }
                let Some(which) = which else { return };
                let end = self.label();
                let labels: Vec<LabelId> = all.iter().map(|_| self.label()).collect();
                let place = self.place_id(Pl::of(which));
                let cases: Vec<(u128, LabelId)> = labels
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(i, label)| (i as u128, *label))
                    .collect();
                self.switch(Operand::copy(place), &cases);
                self.goto(labels[0]);
                for (sub, label) in all.into_iter().zip(labels) {
                    self.put(label);
                    self.bind_in(sub, pl, when, true, row, locals);
                    self.goto(end);
                }
                self.put(end);
            }
            _ => {}
        }
    }
    /// The places told since then are used by this pattern.
    fn bound_at(&mut self, since: usize, n: PatId) {
        let tok = self.s.pats[n].tok;
        self.s.out.spots[since..].iter_mut().for_each(|spot| spot.1 = tok)
    }
    /// `rest @ ..` of an array, by value: its elements one by one, as no place has just them.
    fn elements_of(&mut self, pl: Pl, ty: Ty) -> Val {
        let TyKind::Array(of, len) = self.sol.ty.kind(ty) else {
            return self.val(ty, Is::Place(pl));
        };
        let Some(Proj::Sub { from, .. }) = self.s.out.projs[..(pl.from + pl.len) as usize].last().copied() else {
            unreachable!("seen")
        };
        let whole = Pl { len: pl.len - 1, ..pl };
        let len = self.sol.ty.len_of(len).unwrap_or(0) as u32;
        for i in 0..len {
            let part = self.project(whole, Proj::At { index: from + i, from_end: false });
            let part = self.val(of, Is::Place(part));
            self.hold(part);
        }
        self.make(ty, 0, len)
    }
    /// The first value of a variable or temporary.
    pub fn store_new(&mut self, local: LocalId, val: Val) {
        let op = self.use_val(val);
        let place = self.place_id(Pl::of(local));
        self.emit_store(val.ty, place, op);
    }

    /// A pattern that has to fit: of `let`, a parameter, or `for`.
    pub fn bind_sure(&mut self, pat: PatId, val: Val, of: PatOf) {
        self.type_pattern(pat, val.ty, of);
        let ty = val.ty;
        let is_there = self.is_there(&val);
        self.s.exhaust.push(Exhaust {
            pats: vec![pat],
            arms: Vec::new(),
            ty,
            is_there,
            tok: self.s.pats[pat].tok,
            wrong: Wrong::CanFail,
        });
        if let Is::Place(pl) = val.is {
            self.bind_or(pat, pl);
        }
    }
    /// Binds; an alternative with bindings has to be found out first, though one is sure to fit.
    pub fn bind_or(&mut self, pat: PatId, pl: Pl) {
        if self.has_or(pat) {
            // Made before anything is moved, so that what comes behind it knows what was.
            let on = self.label();
            let fail = self.label();
            self.test(pat, pl, fail, &mut None, &[]);
            self.bind(pat, pl, When::All);
            if self.s.f.live {
                self.goto(on);
                self.put(fail);
                self.emit_unreachable();
                self.s.f.live = false;
                self.put(on);
            }
            return;
        }
        self.bind(pat, pl, When::All);
    }
    fn has_or(&self, n: PatId) -> bool {
        match self.s.pats[n].pat {
            Pat::Or { .. } => true,
            Pat::Bind { sub, .. } => sub.is_some_and(|sub| self.has_or(sub)),
            Pat::Ref { sub, .. } => self.has_or(sub),
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } => {
                self.subs(subs).into_iter().any(|s| self.has_or(s))
            }
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum When {
    All,
    Guard,
    /// The same, for a guard that runs for several choices: it finds each value by a reference.
    Guards,
    After,
}
