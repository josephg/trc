//! Patterns: read into a small tree, typed when what they are matched with is known, then written as tests and
//! bindings. The tree stays for the check that all cases are covered.

use crate::check::*;
use crate::code::Const;
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::items::*;
use crate::path::Path0;
use crate::problem::{Missing, Problem, Wrong};
use crate::solve::Tri;
use crate::token::{Kind, Literal, Tok};
use crate::types::{Ty, TyKind, Tys};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lit {
    pub value: u128,
    pub ty: Ty,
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
        sub: u32,
        local: LocalId,
        how: Option<bool>,
    },
    Lit(Lit),
    Str(crate::token::Symbol),
    Range {
        from: Option<Lit>,
        to: Option<Lit>,
        closed: bool,
    },
    Const(ConstId, Tys),
    /// A byte string.
    Bytes(crate::token::Symbol),
    Float(crate::token::Symbol, Ty),
    /// `subs`: a range of `pat_lists`; each knows its field. `named`: `{ .. }`; `rest`: with `..`
    Ctor {
        adt: AdtId,
        variant: u32,
        subs: (u32, u32),
        named: bool,
        rest: bool,
    },
    Tuple {
        subs: (u32, u32),
    },
    Ref {
        mutable: bool,
        sub: u32,
    },
    Slice {
        subs: (u32, u32),
    },
    /// `which`: the local that knows which one fitted, if they bind something or a guard follows.
    Or {
        subs: (u32, u32),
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
    pub field: u32,
}

/// A name that a pattern binds. `here`: in this alternative, not only in another.
#[derive(Clone, Copy)]
struct Bound {
    tok: Tok,
    local: LocalId,
    here: bool,
}

/// The choices of `|` in a pattern with a guard. If the guard fails, the last of them goes on to its next way.
#[derive(Default)]
pub struct Retry {
    choices: Vec<Choice>,
}
struct Choice {
    /// Where a later failure goes.
    label: LabelId,
    which: LocalId,
    /// The ways behind the first.
    ways: Vec<LabelId>,
    /// Where this one goes when it has no way left.
    fail: LabelId,
}

impl<W: Door> Check<'_, '_, W> {
    fn pat_node(&mut self, pat: Pat, tok: u32) -> u32 {
        let tok = self.s.tape.tok(tok).at;
        let ty = self.sol.ty.plain.unit;
        self.s.pats.push(PatNode { pat, tok, ty, derefs: 0, field: NONE });
        self.s.pats.len() as u32 - 1
    }
    fn pat_list(&mut self, subs: &[u32]) -> (u32, u32) {
        self.s.pat_lists.extend_from_slice(subs);
        ((self.s.pat_lists.len() - subs.len()) as u32, subs.len() as u32)
    }
    pub fn subs(&self, (from, len): (u32, u32)) -> Vec<u32> {
        self.s.pat_lists[from as usize..][..len as usize].to_vec()
    }

    /// A pattern with its `|`.
    pub fn read_pattern(&mut self) -> u32 {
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
        let subs = self.pat_list(&all);
        self.pat_node(Pat::Or { subs, which: None }, start)
    }

    fn read_list(&mut self, open: u32) -> (u32, u32) {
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
            self.no_rust(self.at)
        }
        self.jump(close + 1);
        self.pat_list(&all)
    }

    pub fn read_one(&mut self) -> u32 {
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
            Kind::DotDot if !matches!(self.peek_at(1), Kind::Int | Kind::Char | Kind::Byte | Kind::Minus) => {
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
                let comma = self.s.tape.group(start).last_comma > 0;
                let subs = self.read_list(start);
                let only = self.s.pat_lists[subs.0 as usize..].first().copied();
                match only {
                    Some(one) if subs.1 == 1 && !comma && !matches!(self.s.pats[one as usize].pat, Pat::Rest) => one,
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
            Kind::Float => {
                self.next();
                let ty = match *self.sol.door.literal_there(tok.sym) {
                    Literal::Float(Some(of)) => {
                        self.sol.door.solver().prims[crate::types::IntTy::Usize.prim() as usize + 1 + of as usize]
                    }
                    _ => self.sol.ty.float_var(),
                };
                self.pat_node(Pat::Float(tok.sym, ty), start)
            }
            Kind::Str => {
                self.next();
                self.pat_node(Pat::Str(tok.sym), start)
            }
            Kind::Int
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
                    self.pat_lit()
                };
                let closed = match self.peek() {
                    Kind::DotDotEq => true,
                    Kind::DotDot => false,
                    _ => {
                        return match from {
                            Some(lit) => self.pat_node(Pat::Lit(lit), start),
                            None => self.pat_node(Pat::Error, start),
                        }
                    }
                };
                self.next();
                let to = if self.peek().is_literal() || self.peek() == Kind::Minus {
                    self.pat_lit()
                } else {
                    None
                };
                self.pat_node(Pat::Range { from, to, closed }, start)
            }
            Kind::Ref | Kind::Mut => self.pat_bind(),
            Kind::Ident
                if !matches!(
                    self.peek_at(1),
                    Kind::PathSep | Kind::OpenParen | Kind::OpenBrace | Kind::Not | Kind::Lt
                ) && !self.names_ctor(tok.sym) =>
            {
                self.pat_bind()
            }
            Kind::Ident | Kind::SelfType | Kind::Lt | Kind::PathSep | Kind::Crate | Kind::Super | Kind::SelfValue => {
                self.pat_path()
            }
            _ => {
                self.no_rust(start);
                self.next();
                self.pat_node(Pat::Error, start)
            }
        }
    }

    fn pat_bind(&mut self) -> u32 {
        let start = self.at;
        let by_ref = self.eat(Kind::Ref);
        let mutable = self.eat(Kind::Mut);
        let tok = self.tok();
        self.expect(Kind::Ident);
        let sub = if self.eat(Kind::At) { self.read_one() } else { NONE };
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

    /// `ref`, `mut` or `&` below a reference that was not written: allowed before edition 2024, but not known here.
    fn mode_problem(&self) -> Problem {
        if self.sol.door.edition() < 2024 {
            Missing::BindingModeUnderReference.into()
        } else {
            Wrong::Syntax.into()
        }
    }

    fn pat_lit(&mut self) -> Option<Lit> {
        let minus = self.eat(Kind::Minus);
        let tok = self.tok();
        self.next();
        let plain = self.sol.ty.plain;
        Some(match tok.kind {
            Kind::True | Kind::False => Lit { value: (tok.kind == Kind::True).into(), ty: plain.bool },
            Kind::Int | Kind::Char | Kind::Byte => match *self.sol.door.literal_there(tok.sym) {
                Literal::Int(n, ty) => Lit {
                    value: if minus { n.wrapping_neg() } else { n },
                    ty: match ty {
                        Some(int) => self.sol.ty.int(int),
                        None => self.sol.ty.int_var(),
                    },
                },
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

    fn pat_path(&mut self) -> u32 {
        let start = self.at;
        let before = std::mem::replace(&mut self.no_struct, false);
        let path = self.read_path();
        self.no_struct = before;
        let single = self.at == start + 1;
        let subs = match self.peek() {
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
                    let field = self.tok();
                    let sub = if matches!(self.peek_at(1), Kind::Colon) {
                        self.next();
                        self.next();
                        self.read_pattern()
                    } else {
                        self.pat_bind()
                    };
                    // Until the type is known, the field is its name.
                    let name = match self.s.pats[sub as usize].pat {
                        Pat::Bind { tok, .. } if field.kind != Kind::Ident => tok.sym,
                        _ => field.sym,
                    };
                    self.s.pats[sub as usize].field = name.0;
                    all.push(sub);
                    if !self.eat(Kind::Comma) {
                        break;
                    }
                }
                self.jump(close + 1);
                Some((true, self.pat_list(&all), rest))
            }
            _ => None,
        };
        let pat = match path {
            Path0::Def(Def::Variant(adt, variant), _) => Some((adt, variant)),
            Path0::Def(Def::Adt(adt), _) if !self.sol.adt(adt).is_enum => Some((adt, 0)),
            Path0::Def(Def::Const(id), _) if subs.is_none() => return self.pat_node(Pat::Const(id, Tys::NONE), start),
            Path0::Member { self_ty, of, name, .. }
                if subs.is_none()
                    && let Some((id, args)) = self.member_const(self_ty, of, name) =>
            {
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
                let known = matches!(path, Path0::Missing) && self.is_value(start) || !matches!(path, Path0::Missing);
                let code = match (subs, known) {
                    (Some((true, ..)), false) => Wrong::NoSuchStruct,
                    (Some((true, ..)), true) => Wrong::NotAStruct,
                    (_, true) => Wrong::NoPattern,
                    _ => Wrong::NoSuchPattern,
                };
                self.error(code, start);
                None
            }
        };
        let Some((adt, variant)) = pat else {
            // The names in it are bound all the same, to avoid errors that only follow.
            let subs = subs.map_or((0, 0), |s| s.1);
            let all = self.subs(subs);
            let node = self.pat_node(Pat::Tuple { subs }, start);
            for sub in all {
                self.s.pats[sub as usize].field = 0
            }
            self.s.pats[node as usize].derefs = NONE;
            return node;
        };
        let (named, subs, rest) = subs.unwrap_or((false, (0, 0), false));
        let shape = self.sol.adt(adt).variants[variant as usize].shape;
        let alone = !named && subs.1 == 0 && self.s.tape.kind(self.at - 1) != Kind::CloseParen;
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
            let all = self.subs(subs);
            let node = self.pat_node(Pat::Tuple { subs }, start);
            for sub in all {
                self.s.pats[sub as usize].field = 0
            }
            self.s.pats[node as usize].derefs = NONE;
            return node;
        }
        self.pat_node(Pat::Ctor { adt, variant, subs, named, rest }, start)
    }

    fn has_member(&mut self, _: Ty, _: Tok) -> bool {
        false
    }

    // Types.

    /// Gives a pattern its types, makes its variables, and declares their names.
    pub fn type_pattern(&mut self, pat: u32, ty: Ty) {
        let mut bound = Vec::new();
        self.type_pat(pat, ty, None, &mut bound);
        for Bound { tok, local, .. } in bound {
            self.declare(tok, local)
        }
        self.flush();
    }

    /// `mode`: rustc's default binding mode, `Some(mutable)` behind a reference that the pattern does not write.
    fn type_pat(&mut self, n: u32, ty: Ty, mut mode: Option<bool>, bound: &mut Vec<Bound>) {
        let node = self.s.pats[n as usize];
        let mut ty = self.settle_if_open(ty);
        let mut derefs = 0;
        if node.derefs == NONE {
            // A path that means nothing: said before.
            let Pat::Tuple { subs } = node.pat else {
                unreachable!("made so")
            };
            let error = self.sol.ty.error();
            for sub in self.subs(subs) {
                self.type_pat(sub, error, None, bound)
            }
            self.s.pats[n as usize] = PatNode { pat: Pat::Error, derefs: 0, ty: error, ..node };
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
        );
        if peels {
            while let TyKind::Ref { mutable, to } = self.sol.ty.kind(ty) {
                ty = self.settle_if_open(to);
                derefs += 1;
                mode = Some(mutable && mode != Some(false));
            }
        }
        self.s.pats[n as usize].ty = ty;
        self.s.pats[n as usize].derefs = derefs;
        let tok = node.tok;
        match node.pat {
            Pat::Wild | Pat::Rest | Pat::Error => {}
            Pat::Bind { tok: name, by_ref, mutable, sub, .. } => {
                if mode.is_some() && (by_ref.is_some() || mutable) {
                    self.error_at(self.mode_problem(), tok)
                }
                let how = by_ref.or(mode);
                let local_ty = match how {
                    Some(mutable) => self.sol.ty.make_ref(mutable, ty),
                    None => ty,
                };
                let local = match bound.iter_mut().find(|b| (b.tok.sym, b.tok.mark) == (name.sym, name.mark)) {
                    // Another alternative of `|` has made it, or else it is there twice.
                    Some(known) => {
                        let local = known.local;
                        if std::mem::replace(&mut known.here, true) {
                            self.error_at(Wrong::NameTwiceInPattern, tok)
                        }
                        let first = self.s.out.locals[local.index()].ty;
                        if !self.sol.ty.try_unify(first, local_ty) {
                            self.error_at(Wrong::Mismatch, tok)
                        }
                        local
                    }
                    None => {
                        let local = self.new_local(local_ty, Some(name.sym));
                        bound.push(Bound { tok: name, local, here: true });
                        self.fact_bind(name, local_ty);
                        local
                    }
                };
                self.s.pats[n as usize].pat = Pat::Bind { tok: name, by_ref, mutable, sub, local, how };
                if sub != NONE {
                    self.type_pat(sub, ty, mode, bound)
                }
            }
            Pat::Lit(lit) => self.same(lit.ty, ty, tok),
            Pat::Str(_) => self.same(self.sol.ty.plain.str_ref, ty, tok),
            Pat::Float(_, is) => self.same(is, ty, tok),
            Pat::Bytes(sym) => {
                // A slice if that is what it is matched with, else an array.
                let u8_ty = self.sol.ty.int(crate::types::IntTy::U8);
                let is_slice = matches!(self.sol.ty.kind(ty), TyKind::Ref { to, .. }
                    if matches!(self.sol.ty.kind(to), TyKind::Slice(_)));
                let of = if is_slice {
                    self.sol.ty.make(TyKind::Slice(u8_ty))
                } else {
                    let Literal::ByteStr(bytes) = self.sol.door.literal_there(sym) else {
                        unreachable!("lexed so")
                    };
                    self.sol.ty.make_array(u8_ty, bytes.len() as u64)
                };
                let is = self.sol.ty.make_ref(false, of);
                self.same(is, ty, tok);
            }
            Pat::Range { from, to, .. } => {
                for lit in [from, to].into_iter().flatten() {
                    if self.sol.ty.is_int(lit.ty)
                        || self.sol.ty.is_float(lit.ty)
                        || self.sol.ty.kind(lit.ty) == TyKind::Char
                    {
                        self.same(lit.ty, ty, tok)
                    } else {
                        self.error_at(Wrong::RangeOfOthers, tok)
                    }
                }
            }
            Pat::Const(id, args) => {
                let is = self.sol.const_(id).ty;
                let is = self.sol.inst(is, args);
                self.same(is, ty, tok);
            }
            Pat::Ctor { adt, variant, subs, named, rest } => {
                let item = self.sol.adt(adt);
                let args = self.sol.ty.vars_for(&item.generics.kinds);
                let whole = self.sol.ty.make(TyKind::Adt(adt, args));
                let fits = self.sol.ty.try_unify(whole, ty);
                if !fits {
                    self.wrong_type(ty, tok)
                }
                let fields = &item.variants[variant as usize].fields;
                let all = self.subs(subs);
                if named {
                    let mut seen = vec![false; fields.len()];
                    for &sub in &all {
                        let name = self.s.pats[sub as usize].field;
                        let at = fields.iter().position(|f| f.name.0 == name);
                        let field_ty = match at {
                            Some(i) => {
                                if std::mem::replace(&mut seen[i], true) {
                                    self.error_at(Wrong::FieldTwiceInPattern, self.s.pats[sub as usize].tok)
                                }
                                self.s.pats[sub as usize].field = i as u32;
                                self.sol.inst(fields[i].ty, args)
                            }
                            None => {
                                self.error_at(Wrong::NoSuchFieldInPattern, self.s.pats[sub as usize].tok);
                                self.sol.ty.error()
                            }
                        };
                        self.type_pat(sub, field_ty, mode, bound);
                    }
                    // A field that is not there hides that others are missing.
                    let unknown = all.iter().any(|sub| self.s.pats[*sub as usize].field as usize >= fields.len());
                    if !rest && !unknown && seen.contains(&false) {
                        self.error_at(Wrong::PatternLeavesOutField, tok)
                    }
                } else {
                    let places = self.spread(&all, fields.len());
                    let count = all
                        .iter()
                        .filter(|s| !matches!(self.s.pats[**s as usize].pat, Pat::Rest))
                        .count();
                    if places.is_none() && (count > 0 || !fields.is_empty()) {
                        self.error_at(Wrong::PatternCount, tok)
                    }
                    for (i, &sub) in all.iter().enumerate() {
                        let at = places.as_ref().map_or(NONE, |p| p[i]);
                        let field_ty = match fields.get(at as usize) {
                            Some(field) => self.sol.inst(field.ty, args),
                            None => self.sol.ty.error(),
                        };
                        self.s.pats[sub as usize].field = at;
                        self.type_pat(sub, field_ty, mode, bound);
                    }
                }
                self.flush();
            }
            Pat::Tuple { subs } => {
                let all = self.subs(subs);
                if self.sol.ty.is_open(ty) && !all.iter().any(|s| matches!(self.s.pats[*s as usize].pat, Pat::Rest)) {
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
                    let at = places.as_ref().map_or(NONE, |p| p[i]);
                    let part = match &parts {
                        Some(parts) if at != NONE => parts[at as usize],
                        _ => self.sol.ty.error(),
                    };
                    self.s.pats[sub as usize].field = at;
                    self.type_pat(sub, part, mode, bound);
                }
            }
            Pat::Ref { mutable, sub } => {
                if mode.is_some() {
                    self.error_at(self.mode_problem(), tok)
                }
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
            Pat::Slice { subs } => {
                let all = self.subs(subs);
                let rest = all.iter().any(|s| self.is_rest(*s));
                let count = all.len() as u64 - u64::from(rest);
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
            Pat::Or { subs, .. } => {
                let mut first: Option<Vec<(Tok, LocalId)>> = None;
                let from = bound.len();
                for sub in self.subs(subs) {
                    // Each alternative binds the same names; those of the first are found by the others.
                    let mut own: Vec<Bound> = bound[from..].iter().map(|b| Bound { here: false, ..*b }).collect();
                    let had = own.len();
                    self.type_pat(sub, ty, mode, &mut own);
                    let mut names = Vec::new();
                    self.names_of(sub, &mut names);
                    match &first {
                        None => first = Some(names),
                        Some(first) => {
                            let missing: Vec<u32> = first
                                .iter()
                                .filter(|(t, _)| !names.iter().any(|(u, _)| u.sym == t.sym))
                                .map(|_| self.s.pats[sub as usize].tok)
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
                    bound.extend_from_slice(&own[had..]);
                }
            }
        }
    }
    pub fn is_rest(&self, n: u32) -> bool {
        match self.s.pats[n as usize].pat {
            Pat::Rest => true,
            Pat::Bind { sub, .. } if sub != NONE => matches!(self.s.pats[sub as usize].pat, Pat::Rest),
            _ => false,
        }
    }
    /// Which part each pattern of a list is for, when `..` may stand for some.
    fn spread(&self, all: &[u32], count: usize) -> Option<Vec<u32>> {
        match all.iter().position(|s| matches!(self.s.pats[*s as usize].pat, Pat::Rest)) {
            None => (all.len() == count).then(|| (0..count as u32).collect()),
            Some(at) => (all.len() - 1 <= count).then(|| (0..all.len()).map(|i| if i < at { i } else if i == at { NONE as usize } else { i + count - all.len() } as u32).collect()),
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
    pub fn names_of(&self, n: u32, out: &mut Vec<(Tok, LocalId)>) {
        match self.s.pats[n as usize].pat {
            Pat::Bind { tok, sub, local, .. } => {
                out.push((tok, local));
                if sub != NONE {
                    self.names_of(sub, out)
                }
            }
            Pat::Ref { sub, .. } => self.names_of(sub, out),
            // All alternatives have the same.
            Pat::Or { subs, .. } => self.names_of(self.s.pat_lists[subs.0 as usize], out),
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } => {
                for sub in self.subs(subs) {
                    self.names_of(sub, out)
                }
            }
            _ => {}
        }
    }
    pub fn binds(&self, n: u32) -> bool {
        let mut names = Vec::new();
        self.names_of(n, &mut names);
        !names.is_empty()
    }
    /// It has a `ref` that is written, so a temporary that it is matched with lives as long as the variable.
    pub fn binds_by_ref(&self, n: u32) -> bool {
        match self.s.pats[n as usize].pat {
            Pat::Bind { by_ref, sub, .. } => by_ref.is_some() || sub != NONE && self.binds_by_ref(sub),
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } | Pat::Or { subs, .. } => {
                self.subs(subs).into_iter().any(|s| self.binds_by_ref(s))
            }
            _ => false,
        }
    }

    // Tests.

    fn behind(&mut self, n: u32, mut pl: Pl) -> Pl {
        for _ in 0..self.s.pats[n as usize].derefs {
            pl = self.project(pl, Proj::Deref)
        }
        pl
    }
    fn part(&mut self, n: u32, sub: u32, i: usize, subs: &[u32], pl: Pl) -> Pl {
        match self.s.pats[n as usize].pat {
            Pat::Ctor { variant, .. } => {
                self.project(pl, Proj::Field { variant, field: self.s.pats[sub as usize].field })
            }
            Pat::Tuple { .. } => self.project(pl, Proj::Field { variant: 0, field: self.s.pats[sub as usize].field }),
            _ => {
                let rest = subs.iter().position(|s| self.is_rest(*s));
                let behind = (subs.len() - i) as u32;
                self.project(
                    pl,
                    match rest {
                        Some(at) if at == i => Proj::Sub { from: i as u32, to: behind - 1 },
                        Some(at) if at < i => match self.sol.ty.kind(self.s.pats[n as usize].ty) {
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

    /// Goes to `fail` if the pattern does not fit. `variant`: that of the whole, once read.
    pub fn test(
        &mut self,
        n: u32,
        pl: Pl,
        fail: &mut LabelId,
        variant_of: &mut Option<u32>,
        mut retry: Option<&mut Retry>,
    ) {
        let pl = self.behind(n, pl);
        let PatNode { pat, ty, .. } = self.s.pats[n as usize];
        match pat {
            Pat::Wild | Pat::Rest | Pat::Error => {}
            Pat::Bind { sub, .. } => {
                if sub != NONE {
                    self.test(sub, pl, fail, &mut None, retry)
                }
            }
            Pat::Lit(lit) => {
                let value = self.constant(ty, Const::Int(lit.value));
                self.compare(BinOp::Eq, pl, value, ty, *fail);
            }
            Pat::Range { from, to, closed } => {
                if let Some(lit) = from {
                    let value = self.constant(ty, Const::Int(lit.value));
                    self.compare(BinOp::Ge, pl, value, ty, *fail);
                }
                if let Some(lit) = to {
                    let value = self.constant(ty, Const::Int(lit.value));
                    self.compare(if closed { BinOp::Le } else { BinOp::Lt }, pl, value, ty, *fail);
                }
            }
            Pat::Float(sym, _) => {
                let value = self.constant(ty, Const::Float(sym));
                self.compare(BinOp::Eq, pl, value, ty, *fail);
            }
            Pat::Const(id, args) => {
                let value = self.constant(ty, Const::Item(id, args));
                self.compare(BinOp::Eq, pl, value, ty, *fail);
            }
            Pat::Bytes(sym) | Pat::Str(sym) => {
                let str = self.sol.ty.plain.str;
                let args = self.sol.ty.make_list(&[str, str]);
                let of = self.sol.lang.eq;
                let id = self.sol.trait_fn(of, 0);
                let callee = self.new_callee(Callee::Fn { id, args, by: None });
                self.need_trait(of, args, Some(callee));
                let place = self.place_id(pl);
                self.note_use(pl, place, How::Read);
                let value = self.constant(self.sol.ty.plain.str_ref, Const::Str(sym));
                let list = self.list(&[Operand::copy(place), value]);
                let call = self.emit(Op::Call, 0, 2, self.sol.ty.plain.bool, list, callee);
                self.unless(Operand::value(call as usize), *fail);
            }
            Pat::Ctor { adt, variant, subs, .. } => {
                if self.sol.adt(adt).variants.len() > 1 {
                    let u32_ty = self.sol.ty.int(crate::types::IntTy::U32);
                    let is = match *variant_of {
                        Some(is) => is,
                        None => {
                            let place = self.place_id(pl);
                            self.note_use(pl, place, How::Read);
                            self.emit(Op::Variant, 0, 0, u32_ty, place.0, 0)
                        }
                    };
                    if self.s.f.live {
                        *variant_of = Some(is)
                    }
                    let value = self.constant(u32_ty, Const::Int(variant.into()));
                    let fits = self.emit(
                        Op::Bin,
                        BinOp::Eq as u8,
                        0,
                        self.sol.ty.plain.bool,
                        Operand::value(is as usize).bits(),
                        value.bits(),
                    );
                    self.unless(Operand::value(fits as usize), *fail);
                }
                self.test_parts(n, subs, pl, fail, retry);
            }
            Pat::Tuple { subs } => self.test_parts(n, subs, pl, fail, retry),
            Pat::Ref { sub, .. } => {
                let pl = self.project(pl, Proj::Deref);
                self.test(sub, pl, fail, &mut None, retry);
            }
            Pat::Slice { subs } => {
                if let TyKind::Slice(_) = self.sol.ty.kind(ty) {
                    let all = self.subs(subs);
                    let rest = all.iter().any(|s| self.is_rest(*s));
                    let count = all.len() as u64 - u64::from(rest);
                    if count > 0 || !rest {
                        let usize_ty = self.sol.ty.int(crate::types::IntTy::Usize);
                        let place = self.place_id(pl);
                        self.note_use(pl, place, How::Read);
                        let len = self.emit(Op::Len, 0, 0, usize_ty, place.0, 0);
                        let value = self.constant(usize_ty, Const::Int(count.into()));
                        let op = if rest { BinOp::Ge } else { BinOp::Eq };
                        let fits = self.emit(
                            Op::Bin,
                            op as u8,
                            0,
                            self.sol.ty.plain.bool,
                            Operand::value(len as usize).bits(),
                            value.bits(),
                        );
                        self.unless(Operand::value(fits as usize), *fail);
                    }
                }
                self.test_parts(n, subs, pl, fail, retry);
            }
            Pat::Or { subs, .. } => {
                let which = (self.binds(n) || retry.is_some())
                    .then(|| self.new_local(self.sol.ty.int(crate::types::IntTy::Usize), None));
                self.s.pats[n as usize].pat = Pat::Or { subs, which };
                let fits = self.label();
                let all = self.subs(subs);
                let mut labels = Vec::new();
                let live = self.s.f.live;
                // Its state begins here, before the ways part.
                let again = retry.is_some().then(|| self.label());
                for (i, &sub) in all.iter().enumerate() {
                    if retry.is_some() && i > 0 {
                        // The guard comes back here, also if the first way always fits.
                        labels.push(self.loop_head());
                        self.s.f.live = live;
                    }
                    let mut next = if i + 1 == all.len() { *fail } else { self.label() };
                    // The variant is read first, by the first one, so all may use it.
                    self.test(sub, pl, &mut next, variant_of, retry.as_deref_mut());
                    if let Some(which) = which {
                        let ty = self.sol.ty.int(crate::types::IntTy::Usize);
                        let place = self.place_id(Pl::of(which));
                        let value = self.constant(ty, Const::Int(i as u128));
                        self.emit(Op::Store, 0, 0, ty, place.0, value.bits());
                    }
                    self.goto(fits);
                    if i + 1 < all.len() {
                        self.put(next)
                    }
                }
                if let (Some(retry), Some(which), Some(label)) = (retry, which, again) {
                    retry.choices.push(Choice { label, which, ways: labels, fail: *fail });
                    *fail = label;
                }
                self.put(fits);
            }
        }
    }
    fn test_parts(&mut self, n: u32, subs: (u32, u32), pl: Pl, fail: &mut LabelId, mut retry: Option<&mut Retry>) {
        let all = self.subs(subs);
        for (i, &sub) in all.iter().enumerate() {
            if self.is_plain(sub)
                || self.s.pats[sub as usize].field == NONE && !matches!(self.s.pats[n as usize].pat, Pat::Slice { .. })
            {
                continue;
            }
            let pl = self.part(n, sub, i, &all, pl);
            self.test(sub, pl, fail, &mut None, retry.as_deref_mut());
        }
    }
    /// A name or wildcard: there is nothing to test.
    fn is_plain(&self, n: u32) -> bool {
        matches!(self.s.pats[n as usize].pat, Pat::Wild | Pat::Rest | Pat::Error | Pat::Bind { sub: NONE, .. })
    }

    fn compare(&mut self, op: BinOp, pl: Pl, value: Operand, ty: Ty, fail: LabelId) {
        let place = self.place_id(pl);
        self.note_use(pl, place, How::Value(ty));
        let fits = self.emit(Op::Bin, op as u8, 0, self.sol.ty.plain.bool, Operand::copy(place).bits(), value.bits());
        self.unless(Operand::value(fits as usize), fail);
    }
    /// Behind an arm with a guard: where its failures go, the last choice of `|` first.
    pub fn try_again(&mut self, retry: Retry) {
        for Choice { label, which, ways, fail } in retry.choices.into_iter().rev() {
            self.put(label);
            let place = self.place_id(Pl::of(which));
            let cases: Vec<(u128, LabelId)> = ways.iter().enumerate().map(|(i, label)| (i as u128, *label)).collect();
            self.switch(Operand::copy(place), &cases);
            self.goto(fail);
        }
    }

    // Bindings.

    /// Gives the variables of a pattern that fits their values. `guard`: only what the guard may see: copies and
    /// references; for others their names stand for the place. `after`: what `guard` left out.
    pub fn bind(&mut self, n: u32, pl: Pl, when: When) {
        let mut locals = Vec::new();
        self.bind_in(n, pl, when, false, &mut locals);
        if when == When::Guard {
            return;
        }
        for local in locals {
            if self.s.path[local.index()] == NONE && self.sol.drops(self.s.out.locals[local.index()].ty) != Tri::No {
                self.schedule(local, true, NONE)
            }
        }
    }
    fn bind_in(&mut self, n: u32, pl: Pl, when: When, or: bool, locals: &mut Vec<LocalId>) {
        if !matches!(self.s.pats[n as usize].pat, Pat::Bind { .. }) && !self.binds(n) {
            return;
        }
        let pl = self.behind(n, pl);
        let PatNode { pat, ty, .. } = self.s.pats[n as usize];
        match pat {
            Pat::Bind { sub, local, how, .. } => {
                let late = how.is_none() && self.sol.is_copy(ty) != Tri::Yes;
                let val = self.val(ty, Is::Place(pl));
                match when {
                    When::Guard if late => {
                        let val = if or {
                            // Which place it is depends on the alternative, so there is a reference to it.
                            let by_ref = self.borrow(val, Borrow::Shared, NONE);
                            let known = self.s.alias.iter().find(|(l, _)| *l == local).map(|(_, val)| *val);
                            let temp = match known {
                                Some(Val { is: Is::Place(pl), .. }) => pl.local,
                                _ => self.new_local(by_ref.ty, None),
                            };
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
                        let val = match how {
                            None if matches!(
                                self.s.out.projs[..(pl.from + pl.len) as usize].last(),
                                Some(Proj::Sub { .. })
                            ) && pl.len > 0 =>
                            {
                                self.elements_of(pl, ty)
                            }
                            Some(true) => self.borrow(val, Borrow::Mut, NONE),
                            Some(false) => self.borrow(val, Borrow::Shared, NONE),
                            None => val,
                        };
                        self.store_new(local, val);
                        if !locals.contains(&local) {
                            locals.push(local)
                        }
                    }
                }
                if sub != NONE {
                    self.bind_in(sub, pl, when, or, locals)
                }
            }
            Pat::Ref { sub, .. } => {
                let pl = self.project(pl, Proj::Deref);
                self.bind_in(sub, pl, when, or, locals);
            }
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } => {
                let all = self.subs(subs);
                for (i, &sub) in all.iter().enumerate() {
                    if matches!(self.s.pats[sub as usize].pat, Pat::Rest)
                        || self.s.pats[sub as usize].field == NONE && !matches!(pat, Pat::Slice { .. })
                    {
                        continue;
                    }
                    if !self.binds(sub) {
                        continue;
                    }
                    let pl = self.part(n, sub, i, &all, pl);
                    self.bind_in(sub, pl, when, or, locals);
                }
            }
            Pat::Or { subs, which } => {
                let all = self.subs(subs);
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
                    self.bind_in(sub, pl, when, true, locals);
                    self.goto(end);
                }
                self.put(end);
            }
            _ => {}
        }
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
        self.emit(Op::Store, 0, 0, val.ty, place.0, op.bits());
    }

    /// A pattern that has to fit: of `let`, a parameter, or `for`.
    pub fn bind_sure(&mut self, pat: u32, val: Val) {
        self.type_pattern(pat, val.ty);
        let ty = val.ty;
        self.s
            .exhaust
            .push(Exhaust { pats: vec![pat], ty, tok: self.s.pats[pat as usize].tok, wrong: Wrong::CanFail });
        if let Is::Place(pl) = val.is {
            self.bind_or(pat, pl);
        }
    }
    /// Binds; an alternative with bindings has to be found out first, though one is sure to fit.
    pub fn bind_or(&mut self, pat: u32, pl: Pl) {
        if self.has_or(pat) {
            let fail = self.label();
            self.test(pat, pl, &mut { fail }, &mut None, None);
            self.bind(pat, pl, When::All);
            if self.s.f.live {
                let on = self.label();
                self.goto(on);
                self.put(fail);
                self.s.f.live = false;
                self.put(on);
            }
            return;
        }
        self.bind(pat, pl, When::All);
    }
    fn has_or(&self, n: u32) -> bool {
        match self.s.pats[n as usize].pat {
            Pat::Or { .. } => true,
            Pat::Bind { sub, .. } => sub != NONE && self.has_or(sub),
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
    After,
}
