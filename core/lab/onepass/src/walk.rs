//! The pass itself: one walk over the tokens, which reads, types and writes at the same moment.
//! What an expression means is in `sem.rs`; here is only the grammar, and where the order of rustc is not that of the text.

use crate::check::*;
use crate::emit::*;
use crate::flow::{Cond, Match, Struct};
use crate::index::assign_op;
use crate::path::Path0;
use crate::sem::{Assigned, Call};
use crate::solve::Tri;
use common::code::*;
use common::code::Const;
use common::token::{Kind, Tok};
use common::types::{Ty, TyKind};
use common::world::*;

/// How tight operators bind.
pub mod prec {
    pub const ASSIGN: u8 = 0;
    pub const RANGE: u8 = 1;
    pub const OR: u8 = 2;
    pub const AND: u8 = 3;
    pub const AS: u8 = 11;
    pub const UNARY: u8 = 12;
}

/// What the surroundings of an expression say of it.
#[derive(Clone, Copy)]
pub struct Cx {
    pub want: Want,
    /// Operators that bind less tight than this belong to the surroundings.
    pub min: u8,
    /// The scope to which temporaries live that `&` in it makes: that of the block, for `let x = &..`.
    pub extend: u32,
    /// The same for a temporary that the value itself becomes.
    pub hold: u32,
}
impl Cx {
    pub const NONE: Cx = Cx { want: Want::None, min: 0, extend: NONE, hold: NONE };
    pub fn want(want: Want) -> Cx { Cx { want, ..Cx::NONE } }
}

pub fn binary_op(kind: Kind) -> Option<(BinOp, u8)> {
    use BinOp::*;
    Some(match kind {
        Kind::EqEq => (Eq, 4), Kind::Ne => (Ne, 4), Kind::Lt => (Lt, 4), Kind::Le => (Le, 4), Kind::Gt => (Gt, 4), Kind::Ge => (Ge, 4),
        Kind::Or => (BitOr, 5), Kind::Caret => (BitXor, 6), Kind::And => (BitAnd, 7), Kind::Shl => (Shl, 8), Kind::Shr => (Shr, 8),
        Kind::Plus => (Add, 9), Kind::Minus => (Sub, 9), Kind::Star => (Mul, 10), Kind::Slash => (Div, 10), Kind::Percent => (Rem, 10),
        _ => return None,
    })
}

impl Check<'_, '_> {
    /// The whole value of a function, a constant or a closure, from the cursor on.
    pub fn read_whole(&mut self, want: Want) -> Val {
        if self.tree { return self.tree_expr(Cx::want(want)) }
        self.statement_like(Cx::want(want))
    }
    pub fn at_end_of_value(&self) -> bool { self.s.f.id != 0 || self.peek() == Kind::End }

    /// An expression where an assignment may stand: it is made ready for the pieces of code to be put in another order.
    pub fn statement_like(&mut self, cx: Cx) -> Val {
        if let Some(eq) = self.takes_apart() { return self.take_apart(eq) }
        if self.s.tape.assigns(self.at) {
            self.flush_waits();
            self.end_label();
        }
        self.expr(cx)
    }
    /// The same for an expression that is all of its scope.
    pub fn own_statement(&mut self, cx: Cx) -> Val {
        self.own_at = self.at;
        let val = self.statement_like(cx);
        self.own_at = NONE;
        val
    }

    /// `(a, b) = ..`: where the `=` is.
    fn takes_apart(&mut self) -> Option<u32> {
        let end = match self.peek() {
            Kind::OpenParen | Kind::OpenBracket => self.s.tape.close(self.at) + 1,
            Kind::Underscore => self.at + 1,
            Kind::Ident | Kind::SelfType => {
                let mut at = self.at;
                while matches!(self.s.tape.kind(at), Kind::Ident | Kind::SelfType | Kind::PathSep) { at += 1 }
                if !matches!(self.s.tape.kind(at), Kind::OpenParen | Kind::OpenBrace) { return None }
                let end = self.s.tape.close(at) + 1;
                // `f(x) = ` is a mistake, but `S(x) = ` is none.
                if self.s.tape.kind(end) != Kind::Eq || !self.is_ctor(self.at, at) { return None }
                end
            }
            _ => return None,
        };
        (self.s.tape.kind(end) == Kind::Eq).then_some(end)
    }
    /// Is the path `from..to` a struct or variant?
    pub fn is_ctor(&mut self, from: u32, to: u32) -> bool {
        let first = self.s.tape.tok(from);
        if from + 1 < to { return matches!(self.item_named(Space::Types, first.sym), Some(Def::Adt(_) | Def::Module(_))) || first.kind == Kind::SelfType }
        self.local_named(first).is_none() && matches!(self.item_named(Space::Types, first.sym), Some(Def::Adt(_))) || matches!(self.item_named(Space::Values, first.sym), Some(Def::Variant(..)))
    }
    /// The struct or variant at the cursor, for a value of type `ty`: its variant, and the types of its fields.
    pub fn ctor_given(&mut self, ty: Ty) -> Option<(AdtId, u32, Vec<Ty>)> {
        let start = self.at;
        let path = self.inside(|this| this.read_path());
        let Path0::Def(def, args) = path else { return None };
        let (adt, variant) = match def { Def::Adt(adt) => (adt, 0), Def::Variant(adt, n) => (adt, n), _ => return None };
        let (whole, tys) = self.struct_type(adt, args.of_type, Want::None);
        if !self.sol.ty.try_unify(whole, ty) {
            self.error(308, start);
            return None;
        }
        let fields = &self.sol.adt(adt).variants[variant as usize].fields;
        let parts = fields.iter().map(|f| self.sol.inst(f.ty, tys)).collect();
        self.flush();
        Some((adt, variant, parts))
    }
    /// The right side is read first, then the places on the left get their parts.
    fn take_apart(&mut self, eq: u32) -> Val {
        let start = self.at;
        // BACK: `(a, b) = ..`: the right side is read first.
        self.jump(eq + 1);
        let rhs = self.expr(Cx::NONE);
        let end = self.at;
        self.jumps += 2;
        let pl = self.place(rhs, NONE);
        self.jump(start);
        self.give_part(Val { is: Is::Place(pl), ..rhs });
        if self.at != eq { self.error(0, self.at) }
        self.jump(end);
        let unit = self.unit_val();
        self.done(unit, start)
    }
    fn give_part(&mut self, val: Val) {
        let start = self.at;
        let Is::Place(pl) = val.is else { unreachable!("it is a place") };
        let ty = self.settle_if_open(val.ty);
        match self.peek() {
            Kind::Underscore => self.next(),
            Kind::Ident | Kind::SelfType if self.takes_apart_here() => {
                let Some((adt, variant, parts)) = self.ctor_given(ty) else { return self.skip_operand() };
                let open = self.at;
                let close = self.s.tape.close(open);
                let named = self.peek() == Kind::OpenBrace;
                let count = if named { 0 } else { self.count_args(open, close) as usize };
                self.next();
                let mut i = 0;
                let mut rest = None;
                while self.at < close {
                    if self.peek() == Kind::DotDot && matches!(self.peek_at(1), Kind::Comma | Kind::CloseParen | Kind::CloseBrace) {
                        rest = Some(i);
                        self.next();
                    } else {
                        let n = if named { self.field_given(adt, variant) } else { Some(if rest.is_some() { (i + parts.len()).saturating_sub(count) } else { i }) };
                        match n.filter(|n| *n < parts.len()) {
                            Some(n) => {
                                let part = self.project(pl, Proj::Field { variant, field: n as u32 });
                                let part = self.val(parts[n], Is::Place(part));
                                self.give_part(part);
                            }
                            None => {
                                if !named { self.error(23, start) }
                                self.skip_operand();
                            }
                        }
                    }
                    i += 1;
                    if !self.eat(Kind::Comma) { break }
                }
                if !named && rest.is_none() && i < parts.len() { self.error(23, start) }
                self.close(close);
            }
            open @ (Kind::OpenParen | Kind::OpenBracket) => {
                let group = self.s.tape.group(start);
                self.next();
                if open == Kind::OpenParen && group.last_comma == 0 && self.at < group.close {
                    self.give_part(val);
                    return self.close(group.close);
                }
                let mut count = 0;
                let mut rest = None;
                let mut at = self.at;
                while at < group.close {
                    if self.s.tape.kind(at) == Kind::DotDot { rest = Some(count) }
                    count += 1;
                    at = self.s.tape.find_end(at) + 1;
                }
                let is_tuple = open == Kind::OpenParen;
                let Some(parts) = self.parts_given(ty, is_tuple, count, rest.is_some()) else {
                    self.mismatch(Val { first: start, ..val });
                    return self.jump(group.close + 1);
                };
                for i in 0..count {
                    if rest == Some(i) { self.next() } else {
                        let part = self.part_given(pl, &parts, is_tuple, i, count, rest);
                        self.give_part(part);
                    }
                    if !self.eat(Kind::Comma) { break }
                }
                self.close(group.close);
            }
            _ => {
                let lhs = self.expr(Cx { min: prec::RANGE, ..Cx::NONE });
                self.give_place(lhs, Val { ty, ..val }, start);
            }
        }
    }

    /// The name of a field and its `:`; `S { a }` is `S { a: a }`.
    pub fn field_given(&mut self, adt: AdtId, variant: u32) -> Option<usize> {
        let name = self.tok();
        let n = self.sol.adt(adt).variants[variant as usize].fields.iter().position(|f| f.name == name.sym);
        if n.is_none() { self.error(26, self.at) }
        if self.peek_at(1) == Kind::Colon {
            self.next();
            self.next();
        }
        n
    }
    fn takes_apart_here(&mut self) -> bool {
        let mut at = self.at;
        while matches!(self.s.tape.kind(at), Kind::Ident | Kind::SelfType | Kind::PathSep) { at += 1 }
        matches!(self.s.tape.kind(at), Kind::OpenParen | Kind::OpenBrace) && self.is_ctor(self.at, at)
    }
    fn skip_operand(&mut self) { self.jump(self.s.tape.find_end(self.at)) }

    /// The types of what a tuple or array is taken apart into; `None` if it does not fit.
    pub fn parts_given(&self, ty: Ty, is_tuple: bool, count: usize, rest: bool) -> Option<Vec<Ty>> {
        let parts = match self.sol.ty.kind(ty) {
            TyKind::Tuple(tys) if is_tuple => self.sol.ty.list(tys).to_vec(),
            TyKind::Array(of, len) if !is_tuple => vec![of; len as usize],
            _ => Vec::new(),
        };
        (parts.len() == count || rest && parts.len() + 1 >= count).then_some(parts)
    }
    pub fn part_given(&mut self, pl: Pl, parts: &[Ty], is_tuple: bool, i: usize, count: usize, rest: Option<usize>) -> Val {
        let n = if rest.is_some_and(|rest| i > rest) { i + parts.len() - count } else { i };
        let proj = if is_tuple { Proj::Field { variant: 0, field: n as u32 } } else { Proj::At { index: n as u32, from_end: false } };
        let part = self.project(pl, proj);
        self.val(parts[n], Is::Place(part))
    }
    /// A place on the left gets its part.
    pub fn give_place(&mut self, lhs: Val, val: Val, start: u32) {
        if !self.is_place(&lhs) { return self.error(70, start) }
        let to = self.place(lhs, NONE);
        self.for_writing(to.over);
        let val = self.fit(Val { first: start, ..val }, lhs.ty, false);
        let mut op = self.use_val(val);
        if matches!(op.view(), View::Move(_)) { op = Operand::value(self.emit(Op::Use, 0, 0, val.ty, op.bits(), 0) as usize) }
        let place = self.place_id(to);
        self.note_use(to, place, How::Mut);
        self.drop_old(to, place, lhs.ty);
        self.emit(Op::Store, 0, 0, lhs.ty, place.0, op.bits());
        self.now_full(to, lhs.ty);
        let unit = self.unit_val();
        self.done(unit, start);
    }

    /// Does the operand that ends before `at` belong to a longer expression? Then what is wanted is not for it.
    fn goes_on(&self, at: u32, min: u8) -> bool {
        match self.s.tape.kind(at) {
            Kind::Dot | Kind::Question | Kind::OpenParen | Kind::OpenBracket => true,
            Kind::As => prec::AS >= min,
            Kind::AndAnd => prec::AND >= min,
            Kind::OrOr => prec::OR >= min,
            Kind::DotDot | Kind::DotDotEq => prec::RANGE >= min,
            kind => binary_op(kind).is_some_and(|(_, p)| p >= min) || min == 0 && assign_op(kind).is_some(),
        }
    }
    /// What is wanted of an operand that ends before `at` (remedy A).
    fn want_at(&mut self, cx: Cx, at: u32) -> Want {
        match self.s.tape.kind(at) {
            Kind::As if prec::AS >= cx.min => {
                // BACK: one token of the type is looked at twice.
                // The type is read ahead; it is read again as part of the cast, as nothing else is known of it here.
                if !matches!(self.s.tape.kind(at + 1), Kind::Ident) { return Want::None }
                let name = self.s.tape.tok(at + 1);
                match common::types::IntTy::from_name(self.world.text(name.sym)) {
                    Some(int) => Want::Cast(self.sol.ty.int(int)),
                    None if self.world.text(name.sym) == "char" => Want::Cast(self.sol.ty.plain.char),
                    None => Want::None,
                }
            }
            Kind::AndAnd | Kind::OrOr if self.goes_on(at, cx.min) => Want::Is(self.sol.ty.plain.bool),
            Kind::DotDot | Kind::DotDotEq if self.goes_on(at, cx.min) => match self.wanted(cx.want).map(|ty| self.sol.ty.kind(ty)) {
                Some(TyKind::Adt(_, args)) if args.len == 1 => Want::Is(self.sol.ty.item(args, 0)),
                _ => Want::None,
            },
            _ if self.goes_on(at, cx.min) => Want::None,
            _ => cx.want,
        }
    }

    pub fn expr(&mut self, cx: Cx) -> Val {
        let start = self.at;
        let begin = self.position();
        let sched = self.s.f.sched.len();
        let lhs = self.prefix(cx);
        self.infix(lhs, cx, start, begin, sched)
    }

    /// Operators behind an operand, from `start` on, as long as they bind tight enough. A loop, however long.
    fn infix(&mut self, mut lhs: Val, cx: Cx, start: u32, begin: (u32, u32), sched: usize) -> Val {
        loop {
            let kind = self.peek();
            let sign = self.at;
            if let Some((op, p)) = binary_op(kind) {
                if p < cx.min { return lhs }
                self.next();
                let b = self.binary(op, lhs, sign);
                let want = self.want_right(&b, self.peek() == Kind::Int);
                let rhs = self.expr(Cx { want, min: p + 1, extend: NONE, hold: NONE });
                lhs = self.binary_done(b, rhs);
                lhs = self.done(lhs, start);
                continue;
            }
            match kind {
                Kind::As => {
                    if prec::AS < cx.min { return lhs }
                    self.next();
                    let to = self.read_ty();
                    let val = self.cast(lhs, to, sign);
                    lhs = self.done(val, start);
                }
                Kind::AndAnd | Kind::OrOr => {
                    let and = kind == Kind::AndAnd;
                    let p = if and { prec::AND } else { prec::OR };
                    // `a && let ..` belongs to the condition that this is in.
                    if p < cx.min || self.peek_at(1) == Kind::Let { return lhs }
                    self.next();
                    lhs = self.logic(lhs, and, sched, |this| {
                        let bool = this.sol.ty.plain.bool;
                        this.own_at = this.at;
                        this.expr(Cx { want: Want::Is(bool), min: p + 1, extend: NONE, hold: NONE })
                    });
                    lhs = self.done(lhs, start);
                }
                Kind::DotDot | Kind::DotDotEq => {
                    if prec::RANGE < cx.min { return lhs }
                    self.next();
                    let ty = lhs.ty;
                    let from = self.range_from(lhs);
                    let to = if self.starts_expr() { Some(self.expr(Cx { want: Want::Is(ty), min: prec::RANGE + 1, extend: NONE, hold: NONE })) } else { None };
                    lhs = self.range(Some(from), to, kind == Kind::DotDotEq, start);
                    lhs = self.done(lhs, start);
                }
                _ => {
                    let Some(op) = assign_op(kind) else { return lhs };
                    if cx.min > prec::ASSIGN { return lhs }
                    self.next();
                    let (to, want) = self.assign(lhs, op, begin, sign);
                    let rhs = self.expr(Cx::want(want));
                    self.assign_all(to, rhs, start);
                    let unit = self.unit_val();
                    return self.done(unit, start);
                }
            }
        }
    }
    fn assign_all(&mut self, to: Assigned, rhs: Val, start: u32) {
        self.assign_done(to, rhs, start);
    }
    pub fn starts_expr(&self) -> bool {
        match self.peek() {
            Kind::OpenBrace => !self.no_struct,
            kind => !(kind.is_close() || matches!(kind, Kind::Comma | Kind::Semi | Kind::FatArrow | Kind::End | Kind::Eq | Kind::Dot)),
        }
    }

    /// `lhs && rhs`, `lhs || rhs`.
    pub fn logic(&mut self, lhs: Val, and: bool, sched: usize, rhs: impl FnOnce(&mut Self) -> Val) -> Val {
        let bool = self.sol.ty.plain.bool;
        let lhs = self.fit(lhs, bool, false);
        let mut op = self.use_val(lhs);
        if self.s.f.sched.len() > sched {
            if let View::Copy(_) = op.view() { op = Operand::value(self.emit(Op::Use, 0, 0, bool, op.bits(), 0) as usize) }
            // The temporaries of the left side end with it.
            self.drop_since(sched);
        }
        let local = self.new_local(bool, None);
        let place = self.place_id(Pl::of(local));
        let end = self.label();
        if and {
            let no = self.constant(bool, Const::Int(0));
            self.emit(Op::Store, 0, 0, bool, place.0, no.bits());
            self.unless(op, end);
        } else {
            let on = self.label();
            self.unless(op, on);
            let yes = self.constant(bool, Const::Int(1));
            self.emit(Op::Store, 0, 0, bool, place.0, yes.bits());
            self.goto(end);
            self.put(on);
        }
        let diverges = self.s.f.diverges;
        self.open_scope();
        let rhs = rhs(self);
        let rhs = self.fit(rhs, bool, false);
        let op = self.use_val(rhs);
        self.emit(Op::Store, 0, 0, bool, place.0, op.bits());
        self.close_scope();
        self.s.f.diverges = diverges;
        self.put(end);
        self.val(bool, Is::Op(Operand::copy(place)))
    }

    fn prefix(&mut self, cx: Cx) -> Val {
        let start = self.at;
        match self.peek() {
            Kind::Minus | Kind::Not => {
                let not = self.peek() == Kind::Not;
                self.next();
                let val = self.prefix(Cx { extend: NONE, hold: NONE, ..cx });
                let val = self.negate(val, not, start);
                self.done(val, start)
            }
            Kind::Star => {
                self.next();
                let val = self.prefix(Cx { want: Want::None, min: prec::UNARY, extend: NONE, hold: cx.hold });
                let val = self.deref_of(val, start, cx.hold);
                self.done(val, start)
            }
            Kind::And | Kind::AndAnd => {
                let double = self.peek() == Kind::AndAnd;
                self.next();
                let mutable = self.eat(Kind::Mut);
                let mut want = Want::None;
                if !double && let Some(ty) = self.wanted(cx.want) && let TyKind::Ref { to, .. } = self.sol.ty.kind(ty) {
                    let to = self.sol.ty.shallow(to);
                    // An unsized type is what a place may have, but no value.
                    want = if matches!(self.peek(), Kind::Ident | Kind::SelfValue | Kind::Star) { Want::Is(to) } else { self.hint(to) };
                }
                let val = self.prefix(Cx { want, min: cx.min.max(prec::RANGE), extend: cx.extend, hold: cx.extend });
                self.addr_of(val, mutable, double, cx.extend, start)
            }
            Kind::DotDot | Kind::DotDotEq => {
                let closed = self.peek() == Kind::DotDotEq;
                self.next();
                let to = if self.starts_expr() { Some(self.expr(Cx { want: Want::None, min: prec::RANGE + 1, extend: NONE, hold: NONE })) } else { None };
                let val = self.range(None, to, closed, start);
                self.done(val, start)
            }
            _ => {
                let own = self.own_at == start;
                let val = self.primary(cx);
                self.postfix(val, cx, start, own)
            }
        }
    }
    /// `&val`, `&mut val`, `&&val`.
    pub fn addr_of(&mut self, val: Val, mutable: bool, double: bool, extend: u32, start: u32) -> Val {
        let one = self.borrow(val, if mutable { Borrow::Mut } else { Borrow::Shared }, extend);
        let one = self.done(one, start);
        if !double { return one }
        // Its text begins with the second half of the `&&`.
        if let Some(facts) = &mut self.facts && let Some(entry) = facts.exprs.get_mut(one.fact as usize) { entry.0.first.at += 1 }
        let two = self.borrow(one, Borrow::Shared, extend);
        self.done(two, start)
    }

    fn postfix(&mut self, mut val: Val, cx: Cx, start: u32, own: bool) -> Val {
        loop {
            match self.peek() {
                Kind::Question => {
                    self.next();
                    val = self.question(val);
                    // In rustc's words, the value itself and the `match` that gives it.
                    self.done(val, start);
                    val = self.done(val, start);
                }
                Kind::OpenBracket => {
                    let open = self.at;
                    let close = self.s.tape.close(open);
                    let base = self.index(val, cx.hold);
                    self.next();
                    let index = self.inside(|this| this.expr(Cx::NONE));
                    self.close(close);
                    val = self.index_done(base, index, cx.hold);
                    val = self.done(val, start);
                }
                Kind::OpenParen => {
                    let open = self.at;
                    let close = self.s.tape.close(open);
                    let count = self.count_args(open, close);
                    let mut call = self.call_value(val, count, close);
                    call.own = own && !self.goes_on(close + 1, cx.min);
                    self.args(&mut call, open, close);
                    val = self.call_done(call);
                    val = self.done(val, start);
                }
                Kind::Dot => {
                    let name_at = self.at + 1;
                    let name = self.s.tape.tok(name_at);
                    self.next();
                    self.next();
                    let is_call = name.kind == Kind::Ident && (self.peek() == Kind::OpenParen || self.peek() == Kind::PathSep);
                    if !is_call {
                        val = self.field(val, name, name_at, cx.hold);
                        val = self.done(val, start);
                        continue;
                    }
                    let args = if self.peek() == Kind::PathSep { self.with_types(|p| p.generic_args(&[])) } else { Vec::new() };
                    let open = self.at;
                    let close = self.s.tape.close(open);
                    let want = self.want_at(cx, close + 1);
                    val.first = start;
                    let whole = own && !self.goes_on(close + 1, cx.min);
                    match self.call_method(val, name, &args, want, name_at, close, whole) {
                        Some(mut call) => {
                            self.args(&mut call, open, close);
                            val = self.call_done(call);
                        }
                        None => {
                            self.args_of_nothing(open, close);
                            val = self.error_val();
                        }
                    }
                    val = self.done(val, start);
                }
                _ => return val,
            }
        }
    }

    /// Within brackets a struct literal may stand again.
    pub fn inside<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.no_struct, false);
        let value = read(self);
        self.no_struct = before;
        value
    }
    pub fn close(&mut self, close: u32) {
        if self.at != close { self.error(0, self.at) }
        self.jump(close + 1);
    }

    fn count_args(&self, open: u32, close: u32) -> u32 {
        let mut at = open + 1;
        let mut count = 0;
        while at < close {
            count += 1;
            at = self.s.tape.find_end(at) + 1;
        }
        count
    }
    fn args_of_nothing(&mut self, open: u32, close: u32) {
        self.jump(open + 1);
        self.inside(|this| while this.at < close {
            let val = this.expr(Cx::NONE);
            this.use_val(val);
            if !this.eat(Kind::Comma) { break }
        });
        self.close(close);
    }

    fn at_closure(&self, at: u32) -> bool {
        match self.s.tape.kind(at) {
            Kind::Or | Kind::OrOr | Kind::Move => true,
            Kind::OpenNone | Kind::OpenParen => self.at_closure(at + 1) && self.s.tape.find_end(at + 1) == self.s.tape.close(at),
            _ => false,
        }
    }

    /// The arguments of a call. A closure is read after the arguments that are none, as in rustc: they may tell its
    /// types (remedy B).
    pub fn args(&mut self, call: &mut Call, open: u32, close: u32) {
        self.jump(open + 1);
        let last_comma = self.s.tape.group(open).last_comma;
        let mut later = Vec::new();
        let mut settled = false;
        self.inside(|this| {
            let mut n = 0;
            while this.at < close {
                if this.at_closure(this.at) {
                    let more = last_comma > this.at && {
                        let end = this.s.tape.find_end(this.at);
                        end < close && end + 1 < close && this.any_but_closures(end + 1, close)
                    };
                    if more {
                        let (closure, val) = this.reserve_closure();
                        this.hold(val);
                        call.given += 1;
                        later.push((n, this.at, closure));
                        // BACK: a closure is passed over, and read when the other arguments have told its types.
                        let end = this.s.tape.find_end(this.at);
                        this.jumps += 1;
                        this.skipped += end - this.at;
                        this.jump(end);
                    } else {
                        if !settled { this.sol.settle() }
                        settled = true;
                        let want = this.arg_want(call, n);
                        let val = this.expr(Cx::want(want));
                        this.arg(call, n, val);
                    }
                } else {
                    let extend = if matches!(call.to, crate::sem::To::Make { .. }) { this.extending } else { NONE };
                    let want = this.arg_want(call, n);
                    let val = this.expr(Cx { want, extend, ..Cx::NONE });
                    this.arg(call, n, val);
                }
                n += 1;
                if !this.eat(Kind::Comma) { break }
            }
        });
        if !later.is_empty() { self.sol.settle() }
        let base = self.s.f.waits.len() - call.given as usize;
        let end = self.at;
        for (n, at, closure) in later {
            self.jump(at);
            let want = self.arg_want(call, n);
            let val = self.inside(|this| this.postponed_closure(closure, want));
            self.late_closure(call, n, base + n as usize, val);
        }
        self.jump(end);
        self.close(close);
    }
    /// A closure that was read after other arguments: its operand waits in `slot` since before them.
    pub fn late_closure(&mut self, call: &mut Call, n: u32, slot: usize, val: Val) {
        let before = val.ty;
        let op = self.s.f.waits[slot].op;
        let val = self.arg_fit(call, n, Val { is: Is::Op(op), ..val });
        if self.sol.ty.shallow(val.ty) != self.sol.ty.shallow(before) && let Is::Op(op) = val.is {
            // BACK: the operand of a closure that was read late waits below others.
            self.s.f.waits[slot].op = op;
            self.s.f.waits[slot].ty = val.ty;
        }
    }
    fn any_but_closures(&self, mut at: u32, close: u32) -> bool {
        while at < close {
            if !self.at_closure(at) { return true }
            at = self.s.tape.find_end(at) + 1;
        }
        false
    }

    pub fn primary(&mut self, cx: Cx) -> Val {
        let start = self.at;
        let tok = self.tok();
        match tok.kind {
            kind if kind.is_literal() => {
                let want = self.want_at(cx, start + 1);
                self.next();
                let val = self.literal(tok, want);
                self.done(val, start)
            }
            Kind::OpenNone => {
                let close = self.s.tape.close(start);
                let want = self.want_at(cx, close + 1);
                self.next();
                if self.own_at == start && !self.goes_on(close + 1, cx.min) { self.own_at = self.at }
                let val = self.expr(Cx { want, min: 0, ..cx });
                self.close(close);
                Val { first: start, last: close, ..val }
            }
            Kind::OpenParen => {
                let group = self.s.tape.group(start);
                let want = self.want_at(cx, group.close + 1);
                self.next();
                if self.at == group.close {
                    self.next();
                    let val = self.unit_val();
                    return self.done(val, start);
                }
                // A tuple has a comma of its own: not one of `::<..>` or of a closure.
                let is_tuple = group.last_comma > 0 && self.s.tape.kind(self.s.tape.find_end(self.at)) == Kind::Comma;
                let own = self.own_at == start && !self.goes_on(group.close + 1, cx.min);
                if !is_tuple {
                    if own { self.own_at = self.at }
                    let val = self.inside(|this| if group.last_eq > 0 { this.statement_like(Cx { want, min: 0, ..cx }) } else { this.expr(Cx { want, min: 0, ..cx }) });
                    self.close(group.close);
                    return self.wider(val, start, group.close);
                }
                let wants = match self.wanted(want).map(|ty| self.sol.ty.kind(ty)) { Some(TyKind::Tuple(tys)) => Some(tys), _ => None };
                let mut tys = Vec::new();
                self.inside(|this| while this.at < group.close {
                    let want = wants.filter(|w| (tys.len() as u32) < w.len).map(|w| this.sol.ty.item(w, tys.len() as u32));
                    let hint = want.map_or(Want::None, |ty| this.hint(ty));
                    let val = this.expr(Cx { want: hint, extend: cx.extend, ..Cx::NONE });
                    let val = match want { Some(ty) => this.fit(val, ty, false), None => val };
                    tys.push(val.ty);
                    this.hold_for(val, own);
                    if !this.eat(Kind::Comma) { break }
                });
                self.close(group.close);
                let ty = self.sol.ty.make_tuple(&tys);
                let val = self.make(ty, 0, tys.len() as u32);
                self.done(val, start)
            }
            Kind::OpenBracket => self.array(cx),
            Kind::OpenBrace => {
                let close = self.s.tape.close(start);
                let want = self.want_at(cx, close + 1);
                let val = self.block(want, cx.extend);
                Val { first: start, last: close, ..val }
            }
            Kind::If => self.if_(cx),
            Kind::Match => self.match_(cx),
            Kind::Loop | Kind::While | Kind::For => self.loop_(cx, None),
            Kind::Lifetime if self.peek_at(1) == Kind::Colon => {
                self.next();
                self.next();
                self.loop_(cx, Some(tok.sym))
            }
            Kind::Return => {
                self.next();
                let want = self.s.f.ret.map_or(Want::None, |ty| self.hint(ty));
                let val = if self.starts_expr() { Some(self.expr(Cx::want(want))) } else { None };
                self.return_(val, start);
                self.never(start)
            }
            Kind::Break => self.break_(),
            Kind::Continue => {
                self.next();
                let name = (self.peek() == Kind::Lifetime).then(|| self.tok());
                if name.is_some() { self.next() }
                self.continue_(name.map(|t| t.sym), start);
                self.never(start)
            }
            Kind::Or | Kind::OrOr | Kind::Move => self.closure(cx),
            Kind::Ident if self.peek_at(1) == Kind::Not && self.peek_at(2).is_open() => {
                let close = self.s.tape.close(start + 2);
                let want = self.want_at(cx, close + 1);
                let Some(back) = self.enter_macro() else { return self.error_val() };
                let before = self.src;
                if self.own_at == start && !self.goes_on(close + 1, cx.min) { self.own_at = self.at }
                let val = self.inside(|this| if this.tree { this.tree_expr(Cx { want, min: 0, ..cx }) } else { this.expr(Cx { want, min: 0, ..cx }) });
                self.src = before;
                if self.peek() == Kind::Semi { self.next() }
                if self.peek() != Kind::End { self.error(0, self.at) }
                self.leave_macro(back);
                Val { first: start, last: close, ..val }
            }
            Kind::SelfValue => {
                self.next();
                match self.local_named(tok) {
                    Some(local) => {
                        let val = Val { place: true, ..self.local_val(local) };
                        self.done(val, start)
                    }
                    None => {
                        self.error(424, start);
                        self.error_val()
                    }
                }
            }
            Kind::PathSep => {
                // `::name` is a crate, and there are none.
                self.error(425, start);
                while self.peek() == Kind::PathSep {
                    self.next();
                    if matches!(self.peek(), Kind::Lt | Kind::Shl) { self.jump(self.s.tape.angle_end(self.at)) } else { self.next() }
                }
                if self.peek() == Kind::OpenParen {
                    let open = self.at;
                    self.args_of_nothing(open, self.s.tape.close(open));
                }
                self.error_val()
            }
            Kind::Ident | Kind::SelfType | Kind::Lt | Kind::Shl => {
                let path = self.read_path();
                if self.peek() == Kind::OpenBrace && !self.no_struct && self.is_struct_literal() { return self.struct_(path, cx, start) }
                if self.peek() == Kind::OpenParen && !matches!(path, Path0::Local(_) | Path0::Missing | Path0::Error | Path0::Def(Def::Const(_), _)) {
                    let open = self.at;
                    let close = self.s.tape.close(open);
                    let want = self.want_at(cx, close + 1);
                    let end = open - 1;
                    let wrong = self.s.errors.len();
                    match self.path_fn(&path, end) {
                        Some((id, args)) => {
                            let mut call = self.call_fn(id, args, want, start, (start, close));
                            call.own = self.own_at == start && !self.goes_on(close + 1, cx.min);
                            let before = std::mem::replace(&mut self.extending, cx.extend);
                            self.args(&mut call, open, close);
                            self.extending = before;
                            let val = self.call_done(call);
                            return self.done(val, start);
                        }
                        None => {
                            if self.s.errors.len() == wrong && !matches!(path, Path0::Member { .. }) { self.error(618, start) }
                            self.args_of_nothing(open, close);
                            return self.error_val();
                        }
                    }
                }
                let val = self.path_val(path, start);
                self.done(val, start)
            }
            _ => {
                self.error(0, start);
                if !tok.kind.is_close() && tok.kind != Kind::End { self.next() }
                self.error_val()
            }
        }
    }
    /// Is there a value of this name, where something else is looked for?
    pub fn is_value(&mut self, at: u32) -> bool {
        let tok = self.s.tape.tok(at);
        self.local_named(tok).is_some() || self.item_named(Space::Values, tok.sym).is_some()
    }
    pub fn never(&mut self, start: u32) -> Val {
        let ty = self.sol.ty.plain.never;
        let val = self.val(ty, Is::Op(Operand::value(DEAD as usize)));
        self.done(val, start)
    }
    /// `{` behind a path: a struct literal, not a block. Seen from the first two tokens.
    pub fn is_struct_literal(&self) -> bool {
        matches!((self.peek_at(1), self.peek_at(2)), (Kind::CloseBrace, _) | (Kind::Ident | Kind::Int, Kind::Colon | Kind::Comma | Kind::CloseBrace) | (Kind::DotDot, _))
    }

    fn array(&mut self, cx: Cx) -> Val {
        let start = self.at;
        let group = self.s.tape.group(start);
        let want = self.want_at(cx, group.close + 1);
        let of = self.any_wanted(want).and_then(|ty| match self.sol.ty.kind(ty) { TyKind::Array(of, _) | TyKind::Slice(of) => Some(of), _ => None });
        self.next();
        if group.last_semi > 0 {
            let of = match want { Want::Is(_) => of, _ => None };
            let hint = of.map_or(Want::None, |ty| self.hint(ty));
            let val = self.inside(|this| this.expr(Cx::want(hint)));
            let val = match of { Some(ty) => self.fit(val, ty, false), None => val };
            self.expect(Kind::Semi);
            let count = self.array_len();
            self.next();
            self.close(group.close);
            let val = self.repeat(val, count);
            return self.done(val, start);
        }
        let mut list = self.elements(of);
        list.own = self.own_at == start && !self.goes_on(group.close + 1, cx.min);
        self.inside(|this| while this.at < group.close {
            let hint = list.want(this);
            let begin = this.position();
            let val = this.expr(Cx { want: hint, extend: cx.extend, ..Cx::NONE });
            this.element(&mut list, val, begin);
            if !this.eat(Kind::Comma) { break }
        });
        self.close(group.close);
        let val = self.elements_done(list);
        self.done(val, start)
    }

    /// The length in `[x; 3]`, at the cursor.
    pub fn array_len(&mut self) -> u64 {
        match self.tok() {
            tok if tok.kind == Kind::Int => match *self.world.symbols.literal(tok.sym) { common::token::Literal::Int(n, _) => n, _ => 0 },
            tok => {
                self.error(if tok.kind.is_literal() { 308 } else { 0 }, self.at);
                0
            }
        }
    }

    /// The struct or variant that a literal is of.
    pub fn struct_of(&mut self, path: Path0, want: Want, start: u32) -> Option<Struct> {
        let found = match path {
            Path0::Def(Def::Adt(adt), args) if !self.world.adt(adt).is_enum => Some((adt, 0, args)),
            Path0::Def(Def::Variant(adt, n), args) => Some((adt, n, args)),
            Path0::Error => None,
            Path0::Missing => {
                let known = self.is_value(start);
                self.error(if known { 574 } else { 422 }, start);
                None
            }
            _ => {
                self.error(574, start);
                None
            }
        };
        found.map(|(adt, variant, args)| {
            let of_type = args.of_type.or_else(|| (!args.own.is_empty()).then(|| self.sol.ty.make_list(&args.own)));
            self.struct_begin(adt, variant, of_type, want)
        })
    }
    /// `S { name }`
    pub fn field_by_name(&mut self, name: Tok, at: u32) -> Val {
        let val = match self.local_named(name) { Some(local) => self.local_val(local), None => self.path_val(Path0::Missing, at) };
        self.done(val, at)
    }
    fn struct_(&mut self, path: Path0, cx: Cx, start: u32) -> Val {
        let open = self.at;
        let close = self.s.tape.close(open);
        let want = self.want_at(cx, close + 1);
        let own = self.own_at == start && !self.goes_on(close + 1, cx.min);
        let mut s = self.struct_of(path, want, start);
        self.next();
        let mut base = None;
        self.inside(|this| while this.at < close {
            if this.eat(Kind::DotDot) {
                let want = s.as_ref().map_or(Want::None, |s| Want::Is(s.ty));
                let val = this.expr(Cx::want(want));
                if let Some(s) = &s { base = Some(this.fit(val, s.ty, false)) }
                break;
            }
            let name_at = this.at;
            let name = this.tok();
            this.next();
            let field = s.as_mut().and_then(|s| this.struct_field(s, name, name_at));
            let want = field.map_or(Want::None, |ty| this.hint(ty));
            let val = if this.eat(Kind::Colon) { this.expr(Cx { want, extend: cx.extend, ..Cx::NONE }) } else { this.field_by_name(name, name_at) };
            match field { Some(ty) => { let val = this.fit(val, ty, false); this.hold_for(val, own) } None => { this.use_val(val); } }
            if !this.eat(Kind::Comma) { break }
        });
        self.close(close);
        let val = match s { Some(s) => self.struct_end(s, base, start), None => self.error_val() };
        self.done(val, start)
    }

    fn closure(&mut self, cx: Cx) -> Val {
        let start = self.at;
        let (id, val) = self.reserve_closure();
        let end = self.closure_at(id, cx.want);
        let val = Val { ty: end.ty, ..val };
        self.done(val, start)
    }
    fn postponed_closure(&mut self, id: u32, want: Want) -> Val {
        let start = self.at;
        let mut depth = 0;
        while matches!(self.peek(), Kind::OpenNone | Kind::OpenParen) {
            self.next();
            depth += 1;
        }
        let val = self.closure_at(id, want);
        for _ in 0..depth { self.next() }
        self.done(val, start)
    }
    /// Reads a closure whose instruction is there.
    fn closure_at(&mut self, id: u32, want: Want) -> Val {
        let first = self.at;
        let is_move = self.eat(Kind::Move);
        let mut params = Vec::new();
        self.begin_closure(id, is_move, want);
        let mut tys = Vec::new();
        if !self.eat(Kind::OrOr) {
            self.next();
            while self.peek() != Kind::Or && self.peek() != Kind::End {
                params.push(self.read_one_param());
                tys.push(if self.eat(Kind::Colon) { Some(self.read_ty()) } else { None });
                if !self.eat(Kind::Comma) { break }
            }
            self.expect(Kind::Or);
        }
        let ret = if self.eat(Kind::Arrow) { Some(self.read_ty()) } else { None };
        let want = self.closure_params(id, &params, &tys, ret);
        let val = self.own_statement(Cx::want(want));
        let val = self.end_closure(id, val);
        self.closure_fact(id, first);
        val
    }
    fn read_one_param(&mut self) -> u32 {
        // No `|` here: it ends the parameters.
        self.read_param_pattern()
    }

    // Blocks.

    /// `{ .. }`, with the brackets.
    pub fn block(&mut self, want: Want, extend: u32) -> Val {
        let open = self.at;
        let close = self.s.tape.close(open);
        let names = self.names_len();
        let scopes = self.s.scopes.len();
        if self.is_own(open) {
            self.sol.ask(Question::BlockScope(self.body, open));
            if let Some(scope) = self.world.block_scope(self.body, open) { self.s.scopes.push((scope, names)) }
        }
        let diverges = std::mem::replace(&mut self.s.f.diverges, false);
        self.open_scope();
        self.next();
        let mark = self.s.f.sched.len();
        let tail = self.inside(|this| this.statements(close, this.s.tape.group(open).last_semi, true, want, extend));
        let val = self.block_value(tail, want, mark, open);
        self.close_scope();
        self.close(close);
        self.forget_names(names);
        self.s.scopes.truncate(scopes);
        self.s.f.diverges |= diverges;
        val
    }
    /// The value of a block, taken out of what is dropped when it ends.
    pub fn block_value(&mut self, tail: Option<Val>, want: Want, mark: usize, open: u32) -> Val {
        match tail {
            Some(val) => {
                let op = self.use_val(val);
                let op = match op.view() {
                    View::Move(_) | View::Copy(_) if self.s.f.sched.len() > mark => Operand::value(self.emit(Op::Use, 0, 0, val.ty, op.bits(), 0) as usize),
                    _ => op,
                };
                Val { is: Is::Op(op), ..val }
            }
            None if self.s.f.diverges => self.val(self.sol.ty.plain.never, Is::Op(Operand::value(DEAD as usize))),
            None => {
                let val = self.unit_val();
                let val = Val { first: open, last: open, ..val };
                if let Some(ty) = self.wanted(want) && self.coerce_to(val, ty, false).is_none() {
                    self.mismatch(val);
                    return Val { ty, ..self.error_val() };
                }
                val
            }
        }
    }

    /// Statements up to `close`. `last_semi`: the last `;` among them. `tail`: the last may be the value.
    fn statements(&mut self, close: u32, last_semi: u32, tail: bool, want: Want, extend: u32) -> Option<Val> {
        while self.at < close {
            if self.eat(Kind::Semi) { continue }
            while self.peek() == Kind::Pound { self.jump(self.s.tape.close(self.at + 1) + 1) }
            let start = self.at;
            if self.skip_item(close) { continue }
            if self.peek() == Kind::Let {
                self.let_();
                continue;
            }
            if self.tree && !(self.peek() == Kind::Ident && self.peek_at(1) == Kind::Not && self.peek_at(2).is_open()) {
                match self.tree_statement(close, tail, want, extend) {
                    Some(val) => return Some(val),
                    None => continue,
                }
            }
            // Is it the value of the block? (remedy A)
            let mut is_tail = tail && start > last_semi;
            let mut ends = None;
            if self.peek() == Kind::Ident && self.peek_at(1) == Kind::Not && self.peek_at(2).is_open() {
                let end = self.s.tape.close(start + 2) + 1;
                let braces = self.peek_at(2) == Kind::OpenBrace;
                let next = self.s.tape.kind(end);
                if end == close || next == Kind::Semi || braces && !matches!(next, Kind::Dot | Kind::Question) {
                    // Its text counts as statements of this block.
                    let last = tail && end == close;
                    let Some((back, size, semi)) = self.enter_macro_here() else { continue };
                    let before = self.src;
                    let end = self.s.tape.toks.len() as u32 - 1;
                    let val = self.statements(end, semi, last, want, extend);
                    self.src = before;
                    self.leave_macro((back, size));
                    if last { return val.map(|val| Val { first: start, last: close - 1, ..val }) }
                    continue;
                }
            } else if let Some(end) = self.s.tape.block_like_end(start) && !matches!(self.s.tape.kind(end), Kind::Dot | Kind::Question) {
                is_tail &= end == close;
                ends = Some(end);
            }
            if self.tree {
                match self.tree_statement(close, tail, want, extend) {
                    Some(val) => return Some(val),
                    None => continue,
                }
            }
            if is_tail {
                self.open_scope();
                let val = self.own_statement(Cx { want, extend, ..Cx::NONE });
                let val = self.tail_value(val, want, start);
                if self.at != close { self.error(0, self.at); self.jump(close) }
                return Some(val);
            }
            self.open_scope();
            let unit = self.sol.ty.plain.unit;
            let val = match ends {
                // `{..} - 1` is two statements, but `{..}.f()` is one.
                Some(end) => self.primary(Cx::want(if self.s.tape.kind(end) == Kind::Semi { Want::None } else { Want::Is(unit) })),
                None => self.statement_like(Cx::NONE),
            };
            if ends.is_some() && self.peek() != Kind::Semi { self.fit(val, unit, false); } else { self.discard(val) }
            self.close_scope();
            if self.at < close && ends.is_none() && self.peek() != Kind::Semi { self.skip_statement(close) }
        }
        None
    }
    /// It does not end where it should: goes on behind the next `;`, or at the end.
    pub fn skip_statement(&mut self, close: u32) {
        self.error(0, self.at);
        while self.at < close && self.peek() != Kind::Semi {
            let to = if self.peek().is_open() { self.s.tape.close(self.at) + 1 } else { self.at + 1 };
            self.jump(to);
        }
    }
    /// The value of a block, whose temporaries end before the variables of the block. Their scope is closed here.
    pub fn tail_value(&mut self, val: Val, want: Want, start: u32) -> Val {
        // It is coerced here, not where the block ends.
        let val = match want {
            Want::Is(ty) => self.fit(val, ty, false),
            _ if self.sol.ty.kind(val.ty) == TyKind::Never => {
                let any = self.sol.ty.var();
                self.fit(val, any, false)
            }
            _ => val,
        };
        // What is done to the block's value later is not done to this expression.
        let val = Val { fact: NONE, ..val };
        let mark = self.s.f.marks.last().copied().unwrap_or(0) as usize;
        let val = self.block_value(Some(val), want, mark.min(self.block_mark()), start);
        self.close_scope();
        val
    }
    /// What was scheduled when the block around the innermost scope began.
    fn block_mark(&self) -> usize { self.s.f.marks.iter().rev().nth(1).copied().unwrap_or(0) as usize }

    /// The value of a statement: nothing takes it.
    pub fn discard(&mut self, val: Val) {
        if !self.s.f.live { return }
        if let Is::Op(op) = val.is && !matches!(op.view(), View::Move(_)) && self.sol.drops(val.ty) == Tri::No { return }
        if let Is::Place(pl) = val.is && self.sol.is_copy(val.ty) == Tri::Yes {
            let place = self.place_id(pl);
            self.note_use(pl, place, How::Value(val.ty));
            return;
        }
        if matches!(val.is, Is::Behind(_)) { return }
        let op = self.use_val(val);
        self.place(Val { is: Is::Op(op), ..val }, NONE);
    }

    fn enter_macro_here(&mut self) -> Option<(u32, (usize, usize), u32)> {
        let (back, size) = self.enter_macro()?;
        Some((back, size, self.s.tape.top.last_semi))
    }

    /// Items are in the tables: goes behind one, if one starts here.
    pub fn skip_item(&mut self, close: u32) -> bool {
        let kind = self.peek();
        if kind == Kind::Ident && self.peek_at(1) == Kind::Not && self.world.text(self.tok().sym) == "macro_rules" {
            self.jump(self.s.tape.close(self.at + 3) + 1);
            return true;
        }
        if !common::macros::starts_item(kind) { return false }
        let to_semi = matches!(kind, Kind::Const | Kind::Use | Kind::Type);
        let mut at = self.at;
        while at < close {
            match self.s.tape.kind(at) {
                Kind::Semi => {
                    at += 1;
                    break;
                }
                Kind::OpenBrace if !to_semi => {
                    at = self.s.tape.close(at) + 1;
                    break;
                }
                kind if kind.is_open() => at = self.s.tape.close(at) + 1,
                _ => at += 1,
            }
        }
        self.jump(at);
        true
    }

    fn let_(&mut self) {
        self.next();
        let pat = self.read_pattern();
        let declared = if self.eat(Kind::Colon) { Some(self.read_ty()) } else { None };
        if !self.eat(Kind::Eq) {
            self.let_nothing(pat, declared);
            return;
        }
        let block = self.scope();
        self.open_scope();
        let hold = if self.binds_by_ref(pat) { block } else { NONE };
        let want = declared.map_or(Want::None, |ty| self.hint(ty));
        let cx = Cx { want, min: 0, extend: block, hold };
        let val = if self.tree { self.tree_expr(cx) } else { self.expr(cx) };
        let has_else = self.peek() == Kind::Else;
        let val = match declared { Some(ty) if hold == NONE => self.fit(val, ty, false), Some(ty) => { self.sol.ty.try_unify(ty, val.ty); val } None => val };
        if !has_else {
            self.let_value(pat, val, hold);
            return;
        }
        let l = self.let_test(pat, val, hold);
        self.next();
        let diverges = std::mem::replace(&mut self.s.f.diverges, false);
        let start = self.at;
        let never = self.sol.ty.plain.never;
        let val = self.block(Want::Is(never), NONE);
        self.s.f.diverges = diverges;
        if !self.sol.ty.try_unify(val.ty, self.sol.ty.plain.never) { self.mismatch(Val { first: start, ..val }) }
        self.let_bind(l);
    }

    // Branches.

    /// The value of arms, and what is wanted of each. rustc: `adjust_for_branches`.
    pub fn arms(&mut self, want: Want) -> (Merge, Want) {
        let want = match self.wanted(want) { Some(ty) => Want::Is(ty), None => Want::None };
        let to = match want { Want::Is(ty) => ty, _ => self.sol.ty.var() };
        (self.merge(to), want)
    }

    fn if_(&mut self, cx: Cx) -> Val {
        let start = self.at;
        let want = if matches!(cx.want, Want::Is(_)) {
            let end = self.s.tape.block_like_end(start).unwrap_or(start);
            self.want_at(cx, end)
        } else { cx.want };
        let (mut m, want) = self.arms(want);
        let mut diverges = Vec::new();
        let outer = self.s.f.diverges;
        let mut starts = Vec::new();
        loop {
            if self.at != start { starts.push(self.at) }
            self.next();
            let mut c = self.open_cond();
            self.s.f.diverges = false;
            self.read_cond(&mut c);
            let cond_diverges = std::mem::replace(&mut self.s.f.diverges, false);
            let val = self.block(want, cx.extend);
            self.merge_value(&mut m, val);
            diverges.push((cond_diverges, self.s.f.diverges));
            self.close_cond(c, m.end);
            self.s.f.diverges = false;
            if !self.eat(Kind::Else) {
                self.no_else(&mut m, start);
                break;
            }
            if self.peek() == Kind::If { continue }
            let val = self.block(want, cx.extend);
            self.merge_value(&mut m, val);
            break;
        }
        let mut all = self.s.f.diverges;
        for (cond, then) in diverges.into_iter().rev() { all = cond || then && all }
        let val = self.merge_done(m);
        for start in starts { self.done(val, start); }
        self.s.f.diverges = outer || all;
        self.done(val, start)
    }

    /// A condition: `a && let P = b && c`.
    fn read_cond(&mut self, c: &mut Cond) {
        let before = std::mem::replace(&mut self.no_struct, true);
        let start = self.at;
        let mut chain = false;
        loop {
            if self.eat(Kind::Let) {
                let pat = self.inside(|this| this.read_pattern());
                self.expect(Kind::Eq);
                let cx = Cx { want: Want::None, min: prec::AND + 1, extend: NONE, hold: NONE };
                let val = self.expr(cx);
                self.cond_let(c, pat, val);
            } else {
                self.open_scope();
                let bool = self.sol.ty.plain.bool;
                // Up to a `&& let`, if there is one.
                let val = self.own_statement(Cx::want(Want::Is(bool)));
                self.cond_bool(c, val);
            }
            if chain { self.cond_fact(start) }
            chain = true;
            if !self.eat(Kind::AndAnd) { break }
        }
        self.no_struct = before;
    }
    /// `a && let P = b` up to here is an expression, too.
    pub fn cond_fact(&mut self, start: u32) {
        let diverges = self.s.f.diverges;
        let val = self.val(self.sol.ty.plain.bool, Is::Op(Operand::value(DEAD as usize)));
        self.done(val, start);
        self.s.f.diverges = diverges;
    }

    fn match_(&mut self, cx: Cx) -> Val {
        let start = self.at;
        self.next();
        let before = std::mem::replace(&mut self.no_struct, true);
        let scrut = self.expr(Cx::NONE);
        self.no_struct = before;
        let open = self.at;
        let close = self.s.tape.close(open);
        let want = self.want_at(cx, close + 1);
        self.next();
        let Some(mut m) = self.match_begin(scrut, want, self.at == close) else {
            self.close(close);
            let val = self.never(start);
            return Val { first: start, last: close, ..val };
        };
        self.inside(|this| {
            if this.sol.ty.has_open(m.ty) {
                // What is matched is not fully known: all patterns come first (remedy B).
                // BACK: all patterns are read before all arms, if they may tell the type of what is matched.
                let mut arms = Vec::new();
                let first = this.at;
                while this.at < close {
                    let names = this.names_len();
                    let pat = this.read_pattern();
                    this.arm_pattern(&mut m, pat);
                    this.forget_names(names);
                    let behind = this.at;
                    let arrow = this.s.tape.find_end(this.at);
                    let end = this.s.tape.arm_end(arrow + 1);
                    arms.push((pat, behind));
                    this.skipped += end - behind;
                    this.jumps += 1;
                    this.jump(end);
                }
                this.jump(first);
                this.jumps += 1;
                for (pat, behind) in arms {
                    let names = this.names_len();
                    this.jump(behind);
                    this.declare_names(pat);
                    this.arm(&mut m, pat, cx.extend);
                    this.forget_names(names);
                }
                return;
            }
            while this.at < close {
                let names = this.names_len();
                let pat = this.read_pattern();
                this.arm_pattern(&mut m, pat);
                this.arm(&mut m, pat, cx.extend);
                this.forget_names(names);
            }
        });
        self.close(close);
        let val = self.match_done(m);
        self.done(val, start)
    }
    /// The guard and body of an arm.
    fn arm(&mut self, m: &mut Match, pat: u32, extend: u32) {
        let mut a = self.arm_begin(m, pat, self.peek() == Kind::If);
        if self.eat(Kind::If) {
            self.guard_begin(&mut a);
            let bool = self.sol.ty.plain.bool;
            self.own_at = self.at;
            let val = self.expr(Cx::want(Want::Is(bool)));
            self.guard_end(&mut a, val);
        }
        self.expect(Kind::FatArrow);
        self.arm_body(m, &mut a);
        let start = self.at;
        let is_block = matches!(self.s.tape.block_like_end(start), Some(end) if !matches!(self.s.tape.kind(end), Kind::Dot | Kind::Question));
        let cx = Cx { want: m.want, extend, ..Cx::NONE };
        let val = if is_block { self.primary(cx) } else { self.statement_like(cx) };
        self.arm_end(m, a, val);
        if !self.eat(Kind::Comma) && !is_block && !self.peek().is_close() { self.error(0, self.at) }
    }

    fn loop_(&mut self, cx: Cx, name: Option<common::token::Symbol>) -> Val {
        let start = self.at;
        let first = if name.is_some() { start - 2 } else { start };
        let kind = self.peek();
        let outer = self.s.f.diverges;
        let val = match kind {
            Kind::Loop => {
                let close = self.s.tape.close(start + 1);
                let want = self.want_at(cx, close + 1);
                self.next();
                self.begin_loop(name, Some(want));
                self.loop_body(self.at);
                self.end_loop(outer)
            }
            Kind::While => {
                self.next();
                self.begin_loop(name, None);
                let mut c = self.open_cond();
                self.read_cond(&mut c);
                self.loop_body(self.at);
                self.end_while(c, outer)
            }
            Kind::For => {
                self.next();
                let pat = self.read_pattern();
                self.expect(Kind::In);
                let before = std::mem::replace(&mut self.no_struct, true);
                let val = self.expr(Cx::NONE);
                self.no_struct = before;
                let names = self.names_len();
                self.begin_for(name, pat, val);
                self.loop_body(self.at);
                self.forget_names(names);
                self.end_for(outer)
            }
            // `'a: { .. }`
            _ => {
                let close = self.s.tape.close(start);
                let want = self.want_at(cx, close + 1);
                self.begin_labeled(name, want);
                let val = self.block(want, NONE);
                self.end_labeled(val, outer)
            }
        };
        if self.sol.ty.kind(val.ty) == TyKind::Never { self.s.f.diverges = true }
        Val { first, last: self.at - 1, ..val }
    }

    /// The block of a loop, at `block`.
    pub fn loop_body(&mut self, block: u32) {
        self.jump(block);
        let unit = self.sol.ty.plain.unit;
        let val = self.block(Want::Is(unit), NONE);
        self.fit(val, unit, false);
    }

    fn break_(&mut self) -> Val {
        let start = self.at;
        self.next();
        let name = (self.peek() == Kind::Lifetime && self.peek_at(1) != Kind::Colon).then(|| self.tok().sym);
        if name.is_some() { self.next() }
        let target = self.break_target(name, start);
        let val = if self.starts_expr() {
            let want = target.map_or(Want::None, |n| self.break_want(n));
            Some(self.expr(Cx::want(want)))
        } else { None };
        self.break_to(target, val, start);
        self.never(start)
    }

    /// `val?`: a branch, and a way out with the error, converted.
    pub fn question(&mut self, val: Val) -> Val {
        let ty = self.settle_if_open(val.ty);
        if self.sol.ty.has_error(ty) { return self.error_val() }
        let lang = &self.world.lang;
        let at = self.at - 1;
        let (is_option, args) = match self.sol.ty.kind(ty) {
            TyKind::Adt(adt, args) if adt == lang.option => (true, args),
            TyKind::Adt(adt, args) if adt == lang.result => (false, args),
            _ => {
                self.error(if self.sol.ty.is_open(ty) { 282 } else { 277 }, if self.sol.ty.is_open(ty) { val.first } else { at });
                return self.error_val();
            }
        };
        let of = self.sol.ty.item(args, 0);
        // What is returned is made from the error, whatever is wanted of the function's result.
        let ret = self.s.f.ret.map(|ty| self.settle_if_open(ty));
        let Some(ret) = ret else { return self.error_val() };
        let to = match self.sol.ty.kind(ret) {
            TyKind::Adt(adt, args) if adt == (if is_option { lang.option } else { lang.result }) => Some(args),
            TyKind::Error => None,
            _ if self.sol.ty.is_open(ret) => {
                // A closure's result: it is told by what it returns.
                let vars = self.sol.ty.var_list(if is_option { 1 } else { 2 });
                let is = self.sol.ty.make(TyKind::Adt(if is_option { lang.option } else { lang.result }, vars));
                self.sol.ty.unify(ret, is);
                Some(vars)
            }
            _ => {
                self.error(277, at);
                None
            }
        };
        let pl = self.place(Val { ty, ..val }, NONE);
        let place = self.place_id(pl);
        self.note_use(pl, place, How::Read);
        let u32_ty = self.sol.ty.int(common::types::IntTy::U32);
        let bool = self.sol.ty.plain.bool;
        let good = u32::from(is_option);
        let variant = self.emit(Op::Variant, 0, 0, u32_ty, place.0, 0);
        let value = self.constant(u32_ty, Const::Int(good.into()));
        let is = self.emit(Op::Bin, BinOp::Ne as u8, 0, bool, Operand::value(variant as usize).bits(), value.bits());
        let on = self.label();
        self.unless(Operand::value(is as usize), on);
        if let Some(to) = to {
            let error = if is_option {
                let op = self.constant(ret, Const::Tree { variant: 0, parts: Vec::new() });
                self.val(ret, Is::Op(op))
            } else {
                let from = self.sol.ty.item(args, 1);
                let error = self.project(pl, Proj::Field { variant: 1, field: 0 });
                let error = self.val(from, Is::Place(error));
                self.hold(error);
                let want = self.sol.ty.item(to, 1);
                let converted = self.call_lang(self.world.lang.from, 0, &[want, from], 1, want);
                self.hold(converted);
                self.make(ret, 1, 1)
            };
            self.return_question(error);
        } else { self.s.f.live = false }
        self.put(on);
        let part = self.project(pl, Proj::Field { variant: good, field: 0 });
        self.val(of, Is::Place(part))
    }
}
