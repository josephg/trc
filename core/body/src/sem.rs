//! What expressions mean, once their parts are read. Nothing here looks at tokens other than to say where an error is.

use crate::check::*;
use crate::code::open::Const;
use crate::code::*;
use crate::coerce::{Adj, NoMethod};
use crate::door::Door;
use crate::emit::*;
use crate::items::*;
use crate::lints::Number;
use crate::problem::{Problem, Wrong};
use crate::solve::{Tri, Within};
use crate::token::{Kind, Literal, Symbol, Tok};
use crate::told::{Level, PathTo};
use crate::types::{IntTy, Ty, TyKind, Tys};
use derust_traits::term::{Kind as TermKind, Primitive};

/// A call whose arguments are read.
pub struct Call {
    pub to: To,
    /// Types of the parameters, without the receiver.
    pub params: Tys,
    /// What the surroundings make of them; the same list if they say nothing.
    pub wants: Tys,
    pub ret: Ty,
    /// Operands before the arguments: the receiver or the callee.
    pub lead: u32,
    pub given: u32,
    pub first: u32,
    pub known: bool,
    pub method: bool,
    /// It is all of its scope.
    pub own: bool,
    /// More arguments may follow than there are parameters.
    pub variadic: bool,
    /// Errors of single arguments, which count for nothing if there are too many or too few.
    wrong: Vec<(Problem, u32)>,
}
impl Call {
    /// With nothing before the arguments.
    fn new(to: To, params: Tys, ret: Ty, first: u32) -> Call {
        Call {
            to,
            params,
            wants: params,
            ret,
            lead: 0,
            given: 0,
            first,
            known: true,
            method: false,
            own: false,
            variadic: false,
            wrong: Vec::new(),
        }
    }
}

#[derive(Clone, Copy)]
pub enum To {
    Callee(CalleeId),
    Make { variant: u32 },
    Wrong,
}

/// `lhs op ..`
pub struct Binary {
    pub op: BinOp,
    lhs: Ty,
    pub want: Want,
    out: Option<Ty>,
    rhs: Option<Ty>,
    callee: Option<CalleeId>,
    first: u32,
    at: u32,
    by_val: Option<Val>,
    wrong: bool,
    none: bool,
    lhs_fact: Option<ExprFact>,
    side: Fact,
}

pub struct Indexed {
    val: Val,
    borrow: Option<(Option<InstId>, Fact)>,
    first: u32,
    /// Where the index begins.
    at: Position,
}

pub enum Assigned {
    Wrong,
    To { to: Target, op: Option<OpAssign> },
}
/// The left side.
#[derive(Clone, Copy)]
pub struct Target {
    pl: Pl,
    /// Its first token.
    first: u32,
    ty: Ty,
    /// Where its code begins and ends.
    at: Position,
    from: Position,
    /// How much there was then, above what the innermost scope began with.
    levels: [Level; 2],
}
pub struct OpAssign {
    side: Fact,
    lhs_fact: Option<ExprFact>,
    op: BinOp,
    borrow: Option<InstId>,
    rhs: Option<Ty>,
    callee: Option<CalleeId>,
    at: u32,
}

pub fn op_trait(lang: &Lang, op: BinOp, assign: bool) -> TraitId {
    use BinOp::*;
    match (op, assign) {
        (Add, false) => lang.add,
        (Sub, false) => lang.sub,
        (Mul, false) => lang.mul,
        (Div, false) => lang.div,
        (Rem, false) => lang.rem,
        (BitAnd, false) => lang.bit_and,
        (BitOr, false) => lang.bit_or,
        (BitXor, false) => lang.bit_xor,
        (Shl, false) => lang.shl,
        (Shr, false) => lang.shr,
        (Add, true) => lang.add_assign,
        (Sub, true) => lang.sub_assign,
        (Mul, true) => lang.mul_assign,
        (Div, true) => lang.div_assign,
        (Rem, true) => lang.rem_assign,
        (BitAnd, true) => lang.bit_and_assign,
        (BitOr, true) => lang.bit_or_assign,
        (BitXor, true) => lang.bit_xor_assign,
        (Shl, true) => lang.shl_assign,
        (Shr, true) => lang.shr_assign,
        (Eq | Ne, _) => lang.eq,
        (Lt | Le | Gt | Ge, _) => lang.ord,
    }
}
pub fn compares(op: BinOp) -> bool {
    op as u8 >= BinOp::Eq as u8
}

impl<W: Door> Check<'_, '_, W> {
    pub fn is_scalar(&self, ty: Ty) -> bool {
        self.sol.ty.is_int(ty)
            || self.sol.ty.is_float(ty)
            || matches!(self.sol.ty.kind(ty), TyKind::Bool | TyKind::Char)
    }
    /// Two of these are compared without a call, as rustc has it.
    fn compares_directly(&self, ty: Ty) -> bool {
        self.is_scalar(ty) || matches!(self.sol.ty.kind(ty), TyKind::Ptr { .. } | TyKind::FnPtr(..) | TyKind::FnDef(..))
    }
    fn may_be_built_in(&self, op: BinOp, ty: Ty) -> bool {
        self.sol.ty.is_int(ty) || self.is_scalar(ty) && self.built_in(op, ty, ty)
    }
    /// Are the operator and both types those that need no call?
    pub fn built_in(&self, op: BinOp, lhs: Ty, rhs: Ty) -> bool {
        let both = |is: &dyn Fn(Ty) -> bool| is(lhs) && is(rhs);
        let bool = |ty: Ty| self.sol.ty.kind(ty) == TyKind::Bool;
        match op {
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => both(&|ty| self.sol.ty.is_int(ty)) || both(&bool),
            _ if compares(op) => both(&|ty| self.compares_directly(ty)),
            BinOp::Shl | BinOp::Shr => both(&|ty| self.sol.ty.is_int(ty)),
            _ => both(&|ty| self.sol.ty.is_int(ty)) || both(&|ty| self.sol.ty.is_float(ty)),
        }
    }
    /// The type that is wanted, if it is known at all.
    /// `ty`, or if that is the open result of the closure that is read, what was returned from it before: its end is
    /// wanted to be that, too.
    pub fn returned_so_far(&mut self, ty: Ty) -> Ty {
        let is_result = |ret: Ty| self.sol.ty.shallow(ret) == self.sol.ty.shallow(ty);
        let returned = self.s.f.ret_merge.as_ref().filter(|_| self.s.f.ret.is_some_and(is_result)).and_then(|m| m.now);
        returned.map_or(ty, |ty| self.settle_if_open(ty))
    }
    pub fn wanted(&mut self, want: Want) -> Option<Ty> {
        let Want::Is(ty) = want else { return None };
        let ty = self.settle_if_open(ty);
        let ty = self.returned_so_far(ty);
        (!self.sol.ty.is_open(ty)).then_some(ty)
    }
    pub fn any_wanted(&mut self, want: Want) -> Option<Ty> {
        let (Want::Is(ty) | Want::Cast(ty) | Want::Unsized(ty)) = want else {
            return None;
        };
        let ty = self.settle_if_open(ty);
        (!self.sol.ty.is_open(ty)).then_some(ty)
    }
    /// What a value is wanted to be: a slice, `str` or `dyn` is only a hint, as no value has that type.
    pub fn hint(&mut self, ty: Ty) -> Want {
        if self.ends_unsized(ty) {
            Want::Unsized(ty)
        } else {
            Want::Is(ty)
        }
    }
    /// Whether it has no size that is known, or is a struct with such a type at its end. rustc: `struct_tail`.
    fn ends_unsized(&mut self, ty: Ty) -> bool {
        let mut within = Within::default();
        let is = self.ends_unsized_within(ty, &mut within);
        self.sol.s.endless |= within.endless;
        is
    }
    fn ends_unsized_within(&mut self, ty: Ty, within: &mut Within<bool>) -> bool {
        const STR: TermKind = TermKind::Primitive(Primitive::Str);
        match self.sol.ty.head(ty) {
            TermKind::Slice | STR | TermKind::Dyn => return true,
            TermKind::Adt(_) => {}
            _ => return false,
        }
        match self.sol.ty.kind(ty) {
            // Only an argument can bring one in.
            TyKind::Adt(adt, args)
                if (0..args.len).any(|n| {
                    let arg = self.sol.ty.head(self.sol.ty.item(args, n));
                    matches!(arg, TermKind::Slice | STR | TermKind::Dyn | TermKind::Adt(_))
                }) =>
            {
                let item = self.sol.adt(adt);
                if item.is_enum || item.is_union || self.is_box(ty) {
                    return false;
                }
                let Some(last) = item.variants[0].fields.last() else {
                    return false;
                };
                let last = self.sol.inst_only(last.ty.erased, args);
                within.answer(ty, false, |within| self.ends_unsized_within(last, within))
            }
            _ => false,
        }
    }

    // Literals and what is built from parts.

    pub fn literal(&mut self, tok: Tok, want: Want) -> Val {
        let plain = self.sol.ty.plain;
        let (ty, value) = match tok.kind {
            Kind::True | Kind::False => (plain.bool, Const::Int((tok.kind == Kind::True).into())),
            _ => match *self.sol.door.literal_there(tok.sym) {
                Literal::Int(n, Some(int)) => (self.sol.ty.int(int), Const::Int(n)),
                Literal::Int(n, None) => {
                    let ty = self.any_wanted(want).and_then(|ty| match self.sol.ty.kind(ty) {
                        TyKind::Int(_) => Some(ty),
                        TyKind::Var(_) => Some(ty),
                        TyKind::Char => Some(self.sol.ty.int(IntTy::U8)),
                        TyKind::Ptr { .. } | TyKind::FnDef(..) | TyKind::FnPtr(_) => {
                            Some(self.sol.ty.int(IntTy::Usize))
                        }
                        _ => None,
                    });
                    (ty.unwrap_or_else(|| self.sol.ty.int_var()), Const::Int(n))
                }
                Literal::Float(Some(of)) => (self.sol.door.global().primitive(of), Const::Float(tok.sym)),
                Literal::Float(None) => {
                    let ty = self.any_wanted(want).filter(|ty| self.sol.ty.is_float(*ty));
                    (ty.unwrap_or_else(|| self.sol.ty.float_var()), Const::Float(tok.sym))
                }
                Literal::ByteStr(ref bytes) => {
                    let u8_ty = self.sol.ty.int(IntTy::U8);
                    // A slice is made of it where one is wanted: rustc gives a pattern that type, a value not.
                    let array = self.sol.ty.make_array(u8_ty, bytes.len() as u64);
                    (self.sol.ty.make_ref(false, array), Const::Str(tok.sym))
                }
                Literal::Bad => {
                    self.error(Wrong::Syntax, self.at);
                    (self.sol.ty.error(), Const::Empty)
                }
                Literal::CStr => {
                    let of = self.sol.ty.make(TyKind::Adt(self.sol.lang.c_str, Tys::NONE));
                    (self.sol.ty.make_ref(false, of), Const::Str(tok.sym))
                }
                Literal::Str(_) => (plain.str_ref, Const::Str(tok.sym)),
                Literal::Char(c) => (plain.char, Const::Int(c.into())),
                Literal::Byte(b) => (self.sol.ty.int(IntTy::U8), Const::Int(b.into())),
            },
        };
        match value {
            Const::Int(n) if tok.kind == Kind::Int => self.note_number(ty, Number::Int(n), false, tok.at),
            Const::Float(text) => self.note_number(ty, Number::Float(text), false, tok.at),
            _ => {}
        }
        let op = self.constant(ty, value);
        self.val(ty, Is::Op(op))
    }

    /// Something made of the last `count` operands that wait.
    pub fn make(&mut self, ty: Ty, variant: u32, count: u32) -> Val {
        let ops = self.unwait_many(count as usize);
        let constant = ops.iter().all(|op| matches!(op.view(), View::Const(_))) && self.sol.drops(ty) == Tri::No;
        if constant {
            let parts = ops
                .iter()
                .map(|op| {
                    if let View::Const(at) = op.view() {
                        at
                    } else {
                        unreachable!("all are")
                    }
                })
                .collect::<Vec<_>>();
            let value = if parts.is_empty() && !matches!(self.sol.ty.kind(ty), TyKind::Array(..)) && !self.is_enum(ty) {
                Const::Empty
            } else {
                Const::Tree { variant, parts }
            };
            let op = self.constant(ty, value);
            return self.val(ty, Is::Op(op));
        }
        let list = self.list(&ops);
        let inst = self.emit_make(ty, variant, list, count);
        self.value(ty, inst)
    }
    pub fn is_enum(&mut self, ty: Ty) -> bool {
        matches!(self.sol.ty.kind(ty), TyKind::Adt(adt, _) if self.sol.adt(adt).is_enum)
    }

    /// The same for an operand of an expression that may be all of its scope.
    pub fn hold_for(&mut self, val: Val, own: bool) {
        self.owns = own;
        self.hold(val);
        self.owns = false;
    }
    /// A value that waits for others.
    pub fn hold(&mut self, val: Val) {
        let op = self.use_val(val);
        self.wait(op, val.ty);
    }

    // Unary operators.

    pub fn negate(&mut self, val: Val, not: bool, at: u32) -> Val {
        let ty = self.settle_if_open(val.ty);
        if self.sol.ty.is_int(ty) || !not && self.sol.ty.is_float(ty) || not && self.sol.ty.kind(ty) == TyKind::Bool {
            if !not {
                match self.sol.ty.kind(ty) {
                    TyKind::Int(int) if !int.signed() => {
                        self.error(Wrong::NoSuchOperator, at);
                        return self.error_val();
                    }
                    TyKind::Int(_) | TyKind::Float(_) => {}
                    _ if self.sol.ty.is_float(ty) => {}
                    _ => {
                        // It must have a sign, whatever it turns out to be.
                        let args = self.sol.ty.make_list(&[ty]);
                        self.need_trait(self.sol.lang.neg, args, None);
                    }
                }
            }
            // `-128i8` is one constant.
            if !not
                && let Is::Op(op) = val.is
                && let View::Const(c) = op.view()
                && let (_, Const::Int(n)) = self.s.out.consts[c.index()]
                && self.is_written_number(val.first, val.last)
            {
                // The one that was noted last is that of the number itself.
                let at = self.s.tape.place((val.first + val.last) / 2);
                match self.s.lints.large.last_mut().filter(|large| large.at == at) {
                    Some(large) => large.is_negative = true,
                    None if self.sol.ty.has_open(ty) => self.note_number(ty, Number::Int(n), true, at),
                    None => {}
                }
                let op = self.constant(ty, Const::Int(n.wrapping_neg()));
                return self.val(ty, Is::Op(op));
            }
            let op = self.use_val(val);
            let inst = self.emit_un(not, ty, op);
            return self.value(ty, inst);
        }
        match self.sol.ty.kind(ty) {
            TyKind::Error => return self.error_val(),
            TyKind::Never => return val,
            _ => {}
        }
        let of = if not { self.sol.lang.not } else { self.sol.lang.neg };
        let args = self.sol.ty.make_list(&[ty]);
        if self.sol.holds(of, args) == Tri::No {
            self.error(Wrong::NoSuchOperator, at);
            return self.error_val();
        }
        let id = self.sol.trait_fn(of, 0);
        let out = self.sol.trait_assoc(of, 0);
        let ret = self.sol.norm(out, args);
        self.flush();
        self.hold(Val { ty, ..val });
        if !self.sol.ty.is_open(ty) {
            return self.call_known(id, args, 1, ret, at);
        }
        let callee = self.new_callee(Callee::Fn { id, args, by: None });
        self.need_trait(of, args, Some(callee));
        let fact = self.fact_call(id, args, at, self.at - 1);
        let list = self.unwait_list(1);
        let call = self.emit_call(ret, callee, list, 1);
        // BACK: a call or built in, of a type not yet known.
        if let Some(call) = call {
            self.s
                .late
                .push(Late::Un(LateUn { f: self.s.f.id, call, not, ty, callee, fact }))
        }
        self.value(ret, Operand::result(call))
    }

    /// Whether these tokens are a number, in parentheses or not.
    fn is_written_number(&self, first: u32, last: u32) -> bool {
        let around = (first..last).take_while(|at| self.s.tape.kind(*at) == Kind::OpenParen).count() as u32;
        self.s.tape.kind(first + around) == Kind::Int && first + 2 * around == last
    }

    /// The function that a callee is, which was made as one.
    fn callee_fn(&self, callee: CalleeId) -> (FnId, Tys) {
        match self.s.out.callees[callee.index()] {
            Callee::Fn { id, args, .. } => (id, args),
            _ => unreachable!("made as a function"),
        }
    }

    /// A call of a trait's function with operands that wait already. Its fact has the span from `first` to the cursor.
    fn call_known(&mut self, id: FnId, args: Tys, count: u32, ret: Ty, first: u32) -> Val {
        let callee = self.new_callee(Callee::Fn { id, args, by: None });
        self.need_fn(id, args, Some(callee));
        self.fact_call(id, args, first, self.at - 1);
        let list = self.unwait_list(count as usize);
        let call = self.emit_call(ret, callee, list, count);
        self.value(ret, Operand::result(call))
    }

    pub fn deref_of(&mut self, val: Val, first: u32, hold: Option<ScopeNo>) -> Val {
        let ty = self.settle_if_open(val.ty);
        let wrong = Val { place: true, ..self.error_val() };
        if self.sol.ty.has_error(ty) {
            return wrong;
        }
        if self.sol.ty.is_open(ty) {
            self.error(Wrong::TypeNotKnown, val.first);
            return wrong;
        }
        let over = !self.is_built_in_deref(ty);
        let mut fact = Fact::None;
        let id = self.sol.trait_fn(self.sol.lang.deref, 0);
        if over && self.facts.is_some() {
            let args = self.sol.ty.make_list(&[ty]);
            fact = self.fact_call(id, args, first, self.at - 1).map_or(Fact::None, Fact::Call);
            self.over_base = self.fact_adjust(val.fact, crate::facts::Adjust::Ref);
        }
        match self.deref(Val { ty, ..val }, fact, hold) {
            Some(val) => Val { place: true, ..val },
            None => {
                if let (Some(facts), Fact::Call(n)) = (&mut self.facts, fact) {
                    facts.calls.truncate(n.index())
                }
                self.error(Wrong::NoDeref, first);
                wrong
            }
        }
    }

    // Operators with two sides.

    pub fn binary(&mut self, op: BinOp, lhs: Val, at: u32) -> Binary {
        let ty = self.settle_if_open(lhs.ty);
        let lhs = Val { ty, ..lhs };
        let mut b = Binary {
            op,
            lhs: ty,
            want: Want::None,
            out: None,
            rhs: None,
            callee: None,
            first: lhs.first,
            at,
            by_val: None,
            wrong: self.sol.ty.has_error(ty),
            none: false,
            lhs_fact: lhs.fact,
            side: Fact::None,
        };
        if self.may_be_built_in(op, ty) || b.wrong {
            self.hold(lhs);
            return b;
        }
        if compares(op) {
            // Both sides are borrowed.
            b.side = self.fact_adjust(lhs.fact, crate::facts::Adjust::Ref);
            let pl = self.place(lhs, None);
            let by_ref = self.borrow(Val { is: Is::Place(pl), ..lhs }, Borrow::Shared, None);
            if let Is::Op(op) = by_ref.is {
                self.wait(op, by_ref.ty);
            }
        } else {
            self.hold(lhs)
        }
        self.overloaded(&mut b);
        b
    }
    /// What the right side should be. For a bare number the left side tells it at once; anything larger gets no
    /// expectation, as in rustc: that an operator follows which binds tighter is seen when the number is read.
    pub fn want_right(&self, b: &Binary, number: bool) -> Want {
        let same = b.callee.is_none() && !b.wrong && !matches!(b.op, BinOp::Shl | BinOp::Shr);
        if number && same && self.sol.ty.is_int(b.lhs) {
            Want::Is(b.lhs)
        } else {
            b.want
        }
    }
    /// The left side has no operator of the language: which impl it is may tell what the right side should be.
    fn overloaded(&mut self, b: &mut Binary) {
        let of = op_trait(&self.sol.lang, b.op, false);
        let rhs = self.sol.ty.var();
        let args = self.sol.ty.make_list(&[b.lhs, rhs]);
        if self.sol.holds(of, args) == Tri::No {
            // Said when the right side is no error either.
            b.wrong = true;
            b.none = true;
            return;
        }
        // `partial_cmp` stands before the four operators.
        let n = match b.op {
            BinOp::Ne | BinOp::Lt => 1,
            BinOp::Le => 2,
            BinOp::Gt => 3,
            BinOp::Ge => 4,
            _ => 0,
        };
        let id = self.sol.trait_fn(of, n);
        b.callee = Some(self.new_callee(Callee::Fn { id, args, by: None }));
        self.need_trait(of, args, b.callee);
        b.out = Some(if compares(b.op) {
            self.sol.ty.plain.bool
        } else {
            let out = self.sol.trait_assoc(of, 0);
            self.sol.norm(out, args)
        });
        self.flush();
        (b.rhs, b.want) = (Some(rhs), Want::Is(rhs));
    }

    pub fn binary_done(&mut self, mut b: Binary, rhs: Val) -> Val {
        let rhs_ty = self.settle_if_open(rhs.ty);
        let mut rhs = Val { ty: rhs_ty, ..rhs };
        if b.wrong || self.sol.ty.has_error(rhs_ty) {
            self.unwait();
            if b.none && !self.sol.ty.has_error(rhs_ty) {
                self.error(Wrong::NoBinaryOp, b.at)
            }
            let ty = if compares(b.op) {
                self.sol.ty.plain.bool
            } else {
                self.sol.ty.error()
            };
            return self.val(ty, Is::Op(Operand::NOTHING));
        }
        let lhs = self.sol.ty.shallow(b.lhs);
        let never = self.sol.ty.kind(rhs_ty) == TyKind::Never;
        if b.callee.is_none() {
            if never {
                rhs = self.fit(rhs, lhs, false);
            }
            if self.built_in(b.op, lhs, rhs.ty) {
                let shifts = matches!(b.op, BinOp::Shl | BinOp::Shr);
                if !shifts && !self.sol.ty.try_unify(rhs.ty, lhs) {
                    self.mismatch(rhs);
                    if !compares(b.op) {
                        self.error(Wrong::TraitNotThere, b.at)
                    }
                }
                self.hold(rhs);
                let ops = self.unwait_many(2);
                let ty = if compares(b.op) { self.sol.ty.plain.bool } else { lhs };
                let inst = self.emit_bin(b.op, ty, ops[0], ops[1]);
                return self.value(ty, inst);
            }
            // A number on the left, but something else on the right.
            if compares(b.op) {
                let op = self.unwait();
                b.by_val = Some(self.val(lhs, Is::Op(op)));
            }
            self.overloaded(&mut b);
            if b.wrong {
                if b.by_val.is_none() {
                    self.unwait();
                }
                self.error(Wrong::NoBinaryOp, b.at);
                return self.error_val();
            }
            if let Some(val) = b.by_val {
                b.side = self.fact_adjust(b.lhs_fact, crate::facts::Adjust::Ref);
                let pl = self.place(val, None);
                let by_ref = self.borrow(Val { is: Is::Place(pl), ..val }, Borrow::Shared, None);
                self.hold(by_ref);
            }
        }
        let (want, out) = (b.rhs.expect("made with the callee"), b.out.expect("made with the callee"));
        let rhs = self.fit(rhs, want, false);
        let want = self.sol.ty.shallow(want);
        let mut sides = [b.side, Fact::None];
        if compares(b.op) {
            sides[1] = self.fact_adjust(rhs.fact, crate::facts::Adjust::Ref);
            let pl = self.place(Val { ty: want, ..rhs }, None);
            let by_ref = self.borrow(Val { ty: want, is: Is::Place(pl), ..rhs }, Borrow::Shared, None);
            self.hold(by_ref);
        } else {
            self.hold(rhs)
        }
        let callee = b.callee.expect("made above");
        let (id, args) = self.callee_fn(callee);
        let fact = self.fact_call(id, args, b.first, self.at - 1);
        let list = self.unwait_list(2);
        let call = self.emit_call(out, callee, list, 2);
        let lhs = self.settle_if_open(b.lhs);
        let rhs = self.settle_if_open(want);
        let number = |this: &Self, ty: Ty| match this.sol.ty.kind(ty) {
            TyKind::Ref { mutable: false, to } => this.sol.ty.shallow(to),
            _ => ty,
        };
        let (left, right) = (number(self, lhs), number(self, rhs));
        if self.built_in(b.op, left, right) {
            // rustc: `enforce_builtin_binop_types`, also behind references.
            let shifts = matches!(b.op, BinOp::Shl | BinOp::Shr);
            if !shifts {
                self.sol.ty.try_unify(right, left);
            }
            if !compares(b.op) {
                self.sol.ty.try_unify(out, left);
            }
        }
        let may_be = |ty: Ty| {
            let is_open = self.sol.ty.open_var(ty).is_some();
            is_open || self.is_scalar(ty) || compares(b.op) && self.compares_directly(ty)
        };
        if may_be(lhs) && may_be(rhs) {
            // BACK: a call or built in, of types not yet known.
            if let Some(call) = call {
                self.s
                    .late
                    .push(Late::Bin(LateBin { f: self.s.f.id, call, op: b.op, lhs, rhs, callee, fact, sides }))
            }
        }
        self.value(out, Operand::result(call))
    }

    // Assignment.

    pub fn is_place(&self, val: &Val) -> bool {
        val.place
    }
    /// The left side is read; `begin` is where its code began, and how much there was then, `sign` the token of `=` or
    /// `op=`.
    pub fn assign(&mut self, lhs: Val, op: Option<BinOp>, begin: (Position, Level), sign: u32) -> (Assigned, Want) {
        let (at, before) = begin;
        let ty = self.settle_if_open(lhs.ty);
        if !self.is_place(&lhs) {
            self.error(
                if op.is_some() {
                    Wrong::AssignOpToNoPlace
                } else {
                    Wrong::AssignToNoPlace
                },
                if op.is_some() { lhs.first } else { sign },
            );
            if let Some(op) = op
                && !self.sol.ty.has_error(ty)
            {
                let rhs = self.sol.ty.var();
                let args = self.sol.ty.make_list(&[ty, rhs]);
                if self.sol.holds(op_trait(&self.sol.lang, op, true), args) == Tri::No {
                    self.error(Wrong::NoAssignOp, lhs.first)
                }
            }
            return (Assigned::Wrong, if op.is_none() { self.hint(ty) } else { Want::None });
        }
        if self.sol.ty.has_error(ty) {
            return (Assigned::Wrong, Want::None);
        }
        let (pl, first) = (self.place(lhs, None), lhs.first);
        self.for_writing(pl.over);
        let Some(op) = op else {
            self.end_label();
            let from = self.position();
            let levels = [before, self.level_within()];
            return (Assigned::To { to: Target { pl, first, ty, at, from, levels }, op: None }, self.hint(ty));
        };
        let mut info = OpAssign {
            side: Fact::None,
            lhs_fact: lhs.fact,
            op,
            borrow: None,
            rhs: None,
            callee: None,
            at: sign,
        };
        let mut want = Want::None;
        if !self.may_be_built_in(op, ty) {
            let of = op_trait(&self.sol.lang, op, true);
            let rhs = self.sol.ty.var();
            let args = self.sol.ty.make_list(&[ty, rhs]);
            if self.sol.holds(of, args) == Tri::No {
                self.error(Wrong::NoAssignOp, lhs.first);
                return (Assigned::Wrong, Want::None);
            }
            info.side = self.fact_adjust(lhs.fact, crate::facts::Adjust::RefTwoPhase);
            let by_ref = self.borrow(Val { ty, is: Is::Place(pl), ..lhs }, Borrow::TwoPhase, None);
            if let Is::Op(op) = by_ref.is {
                info.borrow = op.inst();
                self.wait(op, by_ref.ty);
            }
            info.callee = Some(self.assign_callee(op, args));
            info.rhs = Some(rhs);
            want = Want::Is(rhs);
        }
        self.end_label();
        let from = self.position();
        let levels = [before, self.level_within()];
        (Assigned::To { to: Target { pl, first, ty, at, from, levels }, op: Some(info) }, want)
    }
    fn assign_callee(&mut self, op: BinOp, args: Tys) -> CalleeId {
        let of = op_trait(&self.sol.lang, op, true);
        let id = self.sol.trait_fn(of, 0);
        let callee = self.new_callee(Callee::Fn { id, args, by: None });
        self.need_trait(of, args, Some(callee));
        callee
    }

    pub fn assign_done(&mut self, to: Assigned, rhs: Val, first: u32) {
        let Assigned::To { to, op } = to else {
            return;
        };
        let place = self.place_id(to.pl);
        self.tell_spot(place, to.first);
        let Some(info) = op else {
            return self.assign_plain(to, place, rhs);
        };
        let rhs = Val { ty: self.settle_if_open(rhs.ty), ..rhs };
        let to = Target { ty: self.sol.ty.shallow(to.ty), ..to };
        match info.callee {
            None => self.assign_number(to, place, info, rhs, first),
            Some(callee) => self.assign_call(to, place, info, callee, rhs, first),
        }
    }
    /// `lhs = rhs`
    fn assign_plain(&mut self, to: Target, place: PlaceId, rhs: Val) {
        let Target { pl, first, ty, at, from, levels } = to;
        let wrote = from.inst > at.inst;

        let rhs = self.fit(rhs, ty, false);
        if self.lacks_size(ty) {
            return self.error(Wrong::TraitNotThere, first);
        }
        let mut op = self.use_val(rhs);
        let drops = self.sol.drops(ty) != Tri::No;
        let mut held = None;
        if wrote {
            if drops {
                // What is on the left may panic after the right side is there.
                let temp = self.place(Val { ty, is: Is::Op(op), ..rhs }, None);
                held = Some(temp.local);
                op = Operand::moved(self.place_id(temp));
            } else if matches!(op.view(), View::Copy(_) | View::Move(_)) {
                op = self.emit_use(ty, op);
            }
            self.move_code(at, from);
            self.end_later(levels);
        } else if drops && matches!(op.view(), View::Move(_)) {
            // `x = f(x)` in one: what is moved is out of the way before the old value is dropped.
            op = self.emit_use(ty, op);
        }
        self.note_use(pl, place, How::Mut);
        // It is on its way out of there while the old value is dropped.
        if let Some(path) = held.and_then(|local: LocalId| self.s.path[local.index()]) {
            self.event(What::Empty(path))
        }
        self.drop_old(pl, place, ty);
        self.emit_store(ty, place, op);
        self.now_full(pl, ty);
    }
    /// `lhs += rhs` where the left side is a number: built in, if the right side is one, too.
    fn assign_number(&mut self, to: Target, place: PlaceId, info: OpAssign, mut rhs: Val, first: u32) {
        let Target { pl, ty, at, from, .. } = to;
        let wrote = from.inst > at.inst;
        let rhs_ty = rhs.ty;

        if self.sol.ty.kind(rhs_ty) == TyKind::Never {
            rhs = self.fit(rhs, ty, false)
        }
        if self.sol.ty.has_error(rhs.ty) {
            return;
        }
        if self.built_in(info.op, ty, rhs.ty) {
            let shifts = matches!(info.op, BinOp::Shl | BinOp::Shr);
            if !shifts && !self.sol.ty.try_unify(rhs.ty, ty) {
                self.mismatch(rhs);
                self.error(Wrong::TraitNotThere, info.at);
            }
            let mut op = self.use_val(rhs);
            if wrote {
                if matches!(op.view(), View::Copy(_) | View::Move(_)) {
                    op = self.emit_use(rhs.ty, op)
                }
                self.move_code(at, from);
            }
            self.note_use(pl, place, How::Mut);
            let inst = self.emit_bin(info.op, ty, Operand::copy(place), op);
            self.emit_store(ty, place, inst);
            return;
        }
        // A number, and something that is none: `x += &1`.
        let of = op_trait(&self.sol.lang, info.op, true);
        let args = self.sol.ty.make_list(&[ty, rhs.ty]);
        if self.sol.holds(of, args) == Tri::No {
            self.error(Wrong::TraitNotThere, info.at);
            return;
        }
        let callee = self.assign_callee(info.op, args);
        let (id, args) = self.callee_fn(callee);
        let fact = self.fact_call(id, args, first, self.at - 1);
        let side = self.fact_adjust(info.lhs_fact, crate::facts::Adjust::RefTwoPhase);
        let op = self.use_val(rhs);
        self.end_label();
        let to = self.position();
        let by_ref = self.val(ty, Is::Place(pl));
        let by_ref = self.borrow(by_ref, Borrow::TwoPhase, None);
        let Is::Op(lhs) = by_ref.is else {
            unreachable!("a borrow is a value")
        };
        let list = self.list(&[lhs, op]);
        let unit = self.sol.ty.plain.unit;
        let call = self.emit_call(unit, callee, list, 2);
        // BACK: the same for `op=`, where the order of both sides hangs on it.
        if let (Some(borrow), Some(call)) = (lhs.inst(), call)
            && self.sol.ty.open_var(rhs.ty).is_some()
        {
            self.emit_nop();
            self.s.late.push(Late::Assign(LateAssign {
                f: self.s.f.id,
                borrow,
                call,
                op: info.op,
                lhs: ty,
                rhs: rhs.ty,
                place,
                callee,
                fact,
                side,
                order: Sides { lhs: at, rhs: from, end: to },
            }));
        }
    }
    /// `lhs += rhs` by the function of a trait.
    fn assign_call(&mut self, to: Target, place: PlaceId, info: OpAssign, callee: CalleeId, rhs: Val, first: u32) {
        let Target { ty, at, from, .. } = to;
        let want = info.rhs.expect("made with the callee");
        let rhs = self.fit(rhs, want, false);
        self.hold(rhs);
        let (id, args) = self.callee_fn(callee);
        let fact = self.fact_call(id, args, first, self.at - 1);
        let list = self.unwait_list(2);
        self.end_label();
        let to = self.position();
        let unit = self.sol.ty.plain.unit;
        let call = self.emit_call(unit, callee, list, 2);
        let rhs_ty = self.settle_if_open(want);
        let ty = self.settle_if_open(ty);
        if self.built_in(info.op, ty, rhs_ty) && !matches!(info.op, BinOp::Shl | BinOp::Shr) {
            self.sol.ty.try_unify(ty, rhs_ty);
        }
        // BACK: the same for `op=`, where the order of both sides hangs on it.
        if let (Some(borrow), Some(call)) = (info.borrow, call)
            && self.sol.ty.open_var(ty).is_some()
        {
            // Which side runs first is told with the type. There is room for the instruction that stores.
            self.emit_nop();
            self.s.late.push(Late::Assign(LateAssign {
                f: self.s.f.id,
                borrow,
                call,
                op: info.op,
                lhs: ty,
                rhs: rhs_ty,
                place,
                callee,
                fact,
                side: info.side,
                order: Sides { lhs: at, rhs: from, end: to },
            }));
        }
    }

    // Parts.

    pub fn field(&mut self, val: Val, name: Tok, at: u32, hold: Option<ScopeNo>) -> Val {
        Val { place: true, ..self.field_of(val, name, at, hold) }
    }
    fn field_of(&mut self, val: Val, name: Tok, at: u32, hold: Option<ScopeNo>) -> Val {
        let fact = val.fact;
        let mut now = val;
        let index = (name.kind == Kind::Int).then(|| self.sol.door.text(name.sym).parse::<u32>().unwrap_or(u32::MAX));
        for _ in 0..32 {
            now.ty = self.settle_if_open(now.ty);
            let found = match self.sol.ty.kind(now.ty) {
                TyKind::Error => return self.error_val(),
                // A `Box` has fields, too, for the crate that declares it.
                TyKind::Adt(adt, args) if !self.sol.adt(adt).is_enum => {
                    let fields = &self.sol.adt(adt).variants[0].fields;
                    // What is not visible here is passed over.
                    let from = self.s.tape.scope_of(name.mark);
                    let is_it = |f: &Field| f.name == name.sym && self.sol.door.is_visible_from(from, f.within);
                    fields.iter().position(is_it).map(|n| {
                        let ty = self.sol.inst(fields[n].ty.erased, args);
                        (n as u32, ty)
                    })
                }
                TyKind::Tuple(tys) => index.filter(|n| *n < tys.len).map(|n| (n, self.sol.ty.item(tys, n))),
                _ if self.sol.ty.is_open(now.ty) => {
                    self.error(Wrong::TypeNotKnown, val.first);
                    return self.error_val();
                }
                _ => None,
            };
            if let Some((field, ty)) = found {
                self.flush();
                let pl = self.place(now, hold);
                let pl = self.project(pl, Proj::Field { variant: 0, field });
                return Val { ty, is: Is::Place(pl), ..now };
            }
            let Some(next) = self.auto_deref(now, fact, hold) else {
                break;
            };
            now = next;
        }
        let ty = self.sol.ty.shallow(val.ty);
        let scope = self.scopes_of(name);
        let edition = self.sol.door.edition_at(name.at);
        let code = match self.sol.ty.kind(ty) {
            // Those that can be seen were found.
            _ if index.is_none() && self.has_private_field(ty, name.sym) => Wrong::PrivateFieldRead,
            _ if index.is_none() && self.sol.method(ty, name.sym, scope, edition).is_ok() => Wrong::MethodAsField,
            TyKind::Int(_) | TyKind::Var(_) | TyKind::Bool | TyKind::Char => Wrong::NoFieldOfNumber,
            _ => Wrong::NoFieldOfType,
        };
        self.error(code, at);
        self.error_val()
    }
    /// The arguments of `offset_of!`: a type, then fields and variants of enums with `.` between them.
    pub fn offset_of(&mut self, close: u32) -> Val {
        let of = self.read_ty();
        self.expect(Kind::Comma);
        let (mut ty, mut variant) = (of, None);
        let mut way = Vec::new();
        while self.at < close {
            let (name, at) = (self.tok(), self.at);
            self.next();
            match name.kind {
                // What a macro got comes in brackets of its own.
                Kind::Dot | Kind::OpenNone | Kind::CloseNone | Kind::Comma => continue,
                // `0.1` is one token, and so is `0.`.
                Kind::Float | Kind::Int => {
                    for index in self.sol.door.text(name.sym).split('.').filter(|part| !part.is_empty()) {
                        let index = index.parse().ok();
                        match self.part_of(ty, &mut variant, at, |n, _| Some(n) == index) {
                            Some(part) => {
                                ty = part.1;
                                way.extend(part.0)
                            }
                            None => return self.error_val(),
                        }
                    }
                }
                _ => match self.part_of(ty, &mut variant, at, |_, of| of == name.sym) {
                    Some(part) => {
                        ty = part.1;
                        way.extend(part.0)
                    }
                    None => return self.error_val(),
                },
            }
        }
        let usize_ty = self.sol.ty.int(crate::types::IntTy::Usize);
        let offset = self.constant(usize_ty, Const::Offset { of, way });
        self.val(usize_ty, Is::Op(offset))
    }
    /// The part of a value of type `ty` that `is` picks by number and name: a field and its type, or first of all a
    /// `variant`, for the field behind it.
    fn part_of(
        &mut self,
        ty: Ty,
        variant: &mut Option<u32>,
        at: u32,
        is: impl Fn(u32, Symbol) -> bool,
    ) -> Option<(Option<(u32, u32)>, Ty)> {
        let ty = self.settle_if_open(ty);
        let found = match self.sol.ty.kind(ty) {
            TyKind::Error => return None,
            TyKind::Adt(adt, args) => {
                let item = self.sol.adt(adt);
                if item.is_enum && variant.is_none() {
                    let n = item.variants.iter().position(|v| is(u32::MAX, v.name));
                    *variant = n.map(|n| n as u32);
                    n.map(|_| (None, ty))
                } else {
                    let of = variant.take().unwrap_or(0);
                    let fields = &item.variants[of as usize].fields;
                    let is_it = |f: &(usize, &Field)| is(f.0 as u32, f.1.name) && self.sol.door.is_visible(f.1.within);
                    let found = fields.iter().enumerate().find(is_it);
                    found.map(|(n, field)| (Some((of, n as u32)), self.sol.inst(field.ty.erased, args)))
                }
            }
            TyKind::Tuple(tys) => {
                let n = (0..tys.len).find(|n| is(*n, Symbol(0)));
                n.map(|n| (Some((0, n)), self.sol.ty.item(tys, n)))
            }
            _ => None,
        };
        match found {
            None => self.error(Wrong::NoFieldOfType, at),
            // Where a field without a size begins is known only by the value.
            Some((Some(_), ty)) if !self.sol.door.has_named_feature(self.scope_id(), "offset_of_slice") => {
                let goal = self.sol.ty.mk(TermKind::Trait(self.sol.lang.sized), &[ty]);
                let at = self.place_of(at);
                self.sol.register(goal, at, None)
            }
            _ => {}
        }
        found
    }

    fn auto_deref(&mut self, val: Val, fact: Option<ExprFact>, hold: Option<ScopeNo>) -> Option<Val> {
        // A raw pointer is never followed unasked.
        if matches!(self.sol.ty.kind(val.ty), TyKind::Ptr { .. }) {
            return None;
        }
        let over = !self.is_built_in_deref(val.ty);
        if over {
            // Is there one at all? Before anything is written.
            let first = self.sol.s.fresh.len();
            let is = self.sol.deref(val.ty).is_some();
            self.sol.s.fresh.truncate(first);
            if !is {
                return None;
            }
        }
        let n = self.fact_adjust(
            fact,
            if over {
                crate::facts::Adjust::Overloaded { mutable: false }
            } else {
                crate::facts::Adjust::Deref
            },
        );
        self.deref(val, n, hold)
    }

    /// `val[`: goes to the type that has an index.
    /// `is_plain`: the index is a name or a number, so nothing runs for it.
    pub fn index(&mut self, val: Val, hold: Option<ScopeNo>, is_plain: bool) -> Option<Indexed> {
        let fact = val.fact;
        let first = val.first;
        let mut now = val;
        for _ in 0..32 {
            now.ty = self.settle_if_open(now.ty);
            match self.sol.ty.kind(now.ty) {
                TyKind::Error => return None,
                TyKind::Array(..) | TyKind::Slice(_) => {
                    let pl = self.place(now, hold);
                    if !is_plain {
                        // If it is a range, the array is borrowed here.
                        self.flush_waits();
                        self.end_label();
                    }
                    let at = self.position();
                    return Some(Indexed { val: Val { is: Is::Place(pl), ..now }, borrow: None, first, at });
                }
                _ if self.sol.ty.is_open(now.ty) => {
                    self.error(Wrong::TypeNotKnown, first);
                    return None;
                }
                _ => {}
            }
            let of = self.sol.lang.index;
            let any = self.sol.ty.var();
            let args = self.sol.ty.make_list(&[now.ty, any]);
            if self.sol.holds(of, args) != Tri::No {
                let pl = self.place(now, hold);
                let now = Val { is: Is::Place(pl), ..now };
                let borrowed = self.fact_adjust(fact, crate::facts::Adjust::Ref);
                let (inst, by_ref) = self.borrow_for_call(now, pl, hold);
                self.wait(Operand::result(inst), by_ref.ty);
                let at = self.position();
                return Some(Indexed { val: now, borrow: Some((inst, borrowed)), first, at });
            }
            match self.auto_deref(now, fact, hold) {
                Some(next) => now = next,
                None => break,
            }
        }
        self.error(Wrong::NoIndex, first);
        None
    }

    /// `bracket`: the token `[`. A panic in a call of `index` tells its place.
    pub fn index_done(&mut self, base: Option<Indexed>, index: Val, bracket: u32, hold: Option<ScopeNo>) -> Val {
        Val { place: true, ..self.index_of(base, index, bracket, hold) }
    }
    fn index_of(&mut self, base: Option<Indexed>, index: Val, bracket: u32, hold: Option<ScopeNo>) -> Val {
        let Some(Indexed { val, mut borrow, first, at }) = base else {
            return self.error_val();
        };
        let ty = self.settle_if_open(index.ty);
        let index = Val { ty, ..index };
        let usize_ty = self.sol.ty.int(IntTy::Usize);
        if borrow.is_none() {
            let of = match self.sol.ty.kind(val.ty) {
                TyKind::Array(of, _) | TyKind::Slice(of) => of,
                _ => unreachable!("`index` made sure"),
            };
            if self.sol.ty.kind(ty) == TyKind::Error || self.sol.ty.kind(ty) == TyKind::Never {
                return Val { ty: of, ..self.error_val() };
            }
            if ty == usize_ty || matches!(self.sol.ty.open_var(ty), Some((_, true))) {
                self.sol.ty.unify(ty, usize_ty);
                let mut op = self.use_val(index);
                if matches!(op.view(), View::Copy(_) | View::Move(_)) {
                    op = self.emit_use(usize_ty, op)
                }
                let Is::Place(pl) = val.is else {
                    unreachable!("`index` made it one")
                };
                let place = self.place_id(pl);
                self.note_use(pl, place, How::Read);
                self.emit_bounds(place, op);
                let pl = self.project(pl, Proj::Index(op));
                return Val { ty: of, is: Is::Place(pl), ..val };
            }
            let fact = self.fact_adjust(val.fact, crate::facts::Adjust::Ref);
            // Where the index left nothing behind, as a variable does, the borrow stands in its place already.
            if self.position() != at {
                self.end_label();
            }
            let from = self.position();
            let Is::Place(pl) = val.is else {
                unreachable!("`index` made it one")
            };
            let (inst, by_ref) = self.borrow_for_call(val, pl, hold);
            self.wait(Operand::result(inst), by_ref.ty);
            borrow = Some((inst, fact));
            self.move_late(at, from);
        }
        let of = self.sol.lang.index;
        let want = self.sol.ty.var();
        let args = self.sol.ty.make_list(&[val.ty, want]);
        self.need_trait(of, args, None);
        let index = self.fit(index, want, false);
        self.sol.settle();
        let out = self.sol.trait_assoc(of, 0);
        let to = self.sol.norm(out, args);
        self.flush();
        self.hold(index);
        let id = self.sol.trait_fn(of, 0);
        let fact = self.fact_call(id, args, first, self.at - 1).map_or(Fact::None, Fact::Call);
        let before = match val.is {
            Is::Place(pl) => pl.over,
            _ => None,
        };
        self.told_at = bracket;
        self.over_call(val, Some(want), borrow.map(|(inst, fact)| (inst, before, fact)), to, fact, hold)
    }

    // Calls.

    /// What the type that is wanted of a result says about the arguments. rustc: `expected_inputs_for_expected_output`.
    fn wants(&mut self, ret: Ty, args: Tys, want: Want) -> Option<Tys> {
        if self.sol.ty.is_fixed(ret) || args.len == 0 {
            return None;
        }
        let want = self.wanted(want)?;
        let before: Vec<Ty> = (0..args.len).map(|i| self.sol.ty.shallow(self.sol.ty.item(args, i))).collect();
        let there = self.sol.ty.variables();
        let told = self.sol.trying(|sol| {
            if !sol.ty.unify(ret, want) {
                return None;
            }
            let of_one = |ty: &Ty| {
                let is = sol.ty.shallow(*ty);
                // rustc loses it if it is only another open type.
                if sol.ty.is_older(is, there) && !sol.ty.is_open(is) {
                    is
                } else {
                    *ty
                }
            };
            let new: Vec<Ty> = before.iter().map(of_one).collect();
            (new != before).then_some(new)
        });
        told.map(|new| self.sol.ty.make_list(&new))
    }

    /// A call of a function by its name. `ty_args`: all its type arguments.
    pub fn call_fn(&mut self, id: FnId, args: Tys, want: Want, first: u32, fact: (u32, u32)) -> Call {
        self.call_after(id, args, want, 0, first, fact)
    }
    /// What stands here may only be done in `unsafe` code.
    pub fn need_unsafe(&mut self, at: u32) {
        if !self.in_unsafe {
            self.error(Wrong::NeedsUnsafe, at)
        }
        self.s.lints.needs_unsafe();
    }
    /// The same for the use of a place, if it is not one that is only lent as a raw pointer.
    pub fn place_needs_unsafe(&mut self, at: u32) {
        if !matches!(self.lent.take(), Some((_, Lent::Raw))) {
            self.need_unsafe(at)
        }
    }
    fn call_allowed(&mut self, id: FnId, func: &Func, args: Tys, at: u32) {
        if func.container == Container::Trait(self.sol.lang.drop) {
            let of = self.sol.ty.item(args, 0);
            self.s.destroyed.push((of, self.s.tape.place(at)))
        }
        if func.is_unsafe && !(func.was_safe && self.is_before_2024(at)) {
            self.need_unsafe(at)
        } else if func.is_unsafe {
            // Before 2024 it is allowed without, and still what a block is for.
            self.s.lints.needs_unsafe()
        } else if func.has_features && self.sol.door.lacks_features_of(self.body, id) {
            self.need_unsafe(at)
        }
    }
    /// The same for the parameters after the first `skip`, which are given already.
    fn call_after(&mut self, id: FnId, args: Tys, want: Want, skip: usize, first: u32, fact: (u32, u32)) -> Call {
        let func = self.sol.func(id);
        self.call_allowed(id, func, args, first);
        let params = self.sol.inst_all(&func.params[skip..], args);
        let ret = self.sol.inst(func.ret, args);
        self.flush();
        let wants = match self.wants(ret, args, want) {
            Some(told) => {
                let first = self.sol.s.fresh.len();
                let wants = self.sol.inst_all(&func.params[skip..], told);
                self.sol.s.fresh.truncate(first);
                // rustc forgets what makes no sense, as `(dyn Send, ())` for the argument of
                // `fn f<T>(_: (T, ())) -> Box<T>`.
                let makes_no_sense = |n| {
                    let (want, param) = (self.sol.ty.item(wants, n), self.sol.ty.item(params, n));
                    want != param && self.sol.is_ill_formed(want)
                };
                if (0..wants.len).any(makes_no_sense) {
                    params
                } else {
                    wants
                }
            }
            None => params,
        };
        let to = match func.container {
            Container::Constructor(_, variant) => {
                self.need_fn(id, args, None);
                To::Make { variant }
            }
            _ => {
                let callee = self.new_callee(Callee::Fn { id, args, by: None });
                self.tell_path(PathTo::Callee(callee));
                self.need_fn(id, args, Some(callee));
                self.fact_call(id, args, fact.0, fact.1);
                To::Callee(callee)
            }
        };
        Call { wants, variadic: func.variadic, ..Call::new(to, params, ret, first) }
    }

    /// A call of a value: `f(..)` where `f` is a variable, a field, a closure.
    pub fn call_value(&mut self, val: Val, count: u32, last: u32) -> Call {
        let first = val.first;
        let fact = val.fact;
        let mut now = val;
        let none = self.sol.ty.make_list(&[]);
        let error = self.sol.ty.error();
        let wrong = Call { known: false, ..Call::new(To::Wrong, none, error, first) };
        for step in 0..32 {
            now.ty = self.settle_if_open(now.ty);
            match self.sol.ty.kind(now.ty) {
                TyKind::Error | TyKind::Never => return wrong,
                TyKind::FnDef(id, args) => return self.call_fn(id, args, Want::None, first, (first, last)),
                TyKind::FnPtr(tys) => return self.call_pointer(now, tys, first),
                TyKind::Closure(d, _) if let Some(sig) = self.sol.closure(d) => {
                    let ret = match sig.of_async {
                        // It is given away, so the second one is called.
                        Some(of) if sig.kind == Some(ClosureKind::FnOnce) => of.whole.gives_type,
                        _ => sig.ret,
                    };
                    let params = sig.params;
                    let TyKind::Tuple(tys) = self.sol.ty.kind(params) else {
                        return wrong;
                    };
                    let callee = self.call_closure(now, params, None, (first, last));
                    return Call { lead: 1, method: true, ..Call::new(To::Callee(callee), tys, ret, first) };
                }
                TyKind::Ref { .. } if step == 0 => {}
                _ if self.sol.ty.is_open(now.ty) => {
                    self.error(Wrong::TypeNotKnown, first);
                    return wrong;
                }
                _ => {
                    if let Some(call) = self.call_by_trait(now, count, (first, last)) {
                        return call;
                    }
                }
            }
            match self.auto_deref(now, fact, None) {
                Some(next) => now = next,
                None => break,
            }
        }
        self.error(Wrong::NotCallable, first);
        wrong
    }
    /// By `Fn`, `FnMut` or `FnOnce`, if the type has one of them.
    fn call_by_trait(&mut self, val: Val, count: u32, span: (u32, u32)) -> Option<Call> {
        let lang = self.sol.lang;
        for (of, kind) in [
            (lang.fn_, ClosureKind::Fn),
            (lang.fn_mut, ClosureKind::FnMut),
            (lang.fn_once, ClosureKind::FnOnce),
            (lang.async_fn, ClosureKind::Fn),
            (lang.async_fn_mut, ClosureKind::FnMut),
            (lang.async_fn_once, ClosureKind::FnOnce),
        ] {
            let params = self.sol.ty.var();
            let args = self.sol.ty.make_list(&[val.ty, params]);
            if self.sol.holds(of, args) == Tri::No {
                continue;
            }
            self.need_trait(of, args, None);
            self.sol.settle();
            if self.sol.ty.is_open(params) {
                let vars: Vec<Ty> = (0..count).map(|_| self.sol.ty.var()).collect();
                let tuple = self.sol.ty.make_tuple(&vars);
                self.sol.ty.unify(params, tuple);
            }
            let TyKind::Tuple(tys) = self.sol.ty.kind(params) else {
                return None;
            };
            let callee = self.call_closure(val, params, Some((of, kind)), span);
            let is_async = [lang.async_fn, lang.async_fn_mut, lang.async_fn_once].contains(&of);
            let (out, args) = match kind {
                _ if !is_async => (self.sol.trait_assoc(lang.fn_once, 0), args),
                ClosureKind::FnOnce => (self.sol.trait_assoc(lang.async_fn_once, 0), args),
                _ => {
                    let future = self.sol.trait_assoc(lang.async_fn_mut, 0);
                    let mut args = vec![val.ty, params];
                    // Its own lifetime, if the door counts these.
                    let count = self.sol.door.assoc_generics(future, args.len()).kinds.len();
                    args.resize(count, self.sol.ty.plain.erased);
                    (future, self.sol.ty.make_list(&args))
                }
            };
            let ret = self.sol.norm(out, args);
            self.flush();
            return Some(Call { lead: 1, method: true, ..Call::new(To::Callee(callee), tys, ret, span.0) });
        }
        None
    }
    fn call_pointer(&mut self, val: Val, tys: Tys, first: u32) -> Call {
        let of = self.sol.ty.shallow(val.ty);
        let variadic = matches!(self.sol.ty.a.terms.kind(of), TermKind::FnPointer(header, _) if header.variadic);
        if matches!(self.sol.ty.a.terms.kind(of), TermKind::FnPointer(header, _) if !header.safe) {
            self.need_unsafe(first)
        }
        let erased = vec![self.sol.ty.plain.erased; 64];
        let mut params: Vec<Ty> = self
            .sol
            .ty
            .list(tys)
            .to_vec()
            .into_iter()
            .map(|ty| self.sol.ty.a.terms.open(ty, &erased))
            .collect();
        let ret = params.pop().expect("a result");
        self.hold(val);
        let params = self.sol.ty.make_list(&params);
        let callee = self.new_callee(Callee::Value);
        return Call { lead: 1, variadic, ..Call::new(To::Callee(callee), params, ret, first) };
    }

    /// Writes how the closure itself is given: by `&`, `&mut` or value, by its kind. `by`: the trait that it is called
    /// by, and the kind of that.
    fn call_closure(
        &mut self,
        val: Val,
        params: Ty,
        by: Option<(TraitId, ClosureKind)>,
        span: (u32, u32),
    ) -> CalleeId {
        let closure = self.closure_of(val.ty);
        let kind = by.map(|by| by.1).or_else(|| closure.and_then(|id| self.sol.s.closures[id.index()].kind));
        let lang = self.sol.lang;
        let of = match kind {
            _ if let Some((of, _)) = by => of,
            Some(ClosureKind::FnMut) => lang.fn_mut,
            Some(ClosureKind::FnOnce) => lang.fn_once,
            _ => lang.fn_,
        };
        let id = self.sol.trait_fn(of, 0);
        let args = self.sol.ty.make_list(&[val.ty, params]);
        let callee = self.new_callee(Callee::Closure { of: id, args });
        let fact = self.fact_call(id, args, span.0, span.1);
        match kind {
            Some(ClosureKind::FnOnce) => self.hold(val),
            Some(kind) => {
                self.fact_adjust(
                    val.fact,
                    if kind == ClosureKind::Fn {
                        crate::facts::Adjust::Ref
                    } else {
                        crate::facts::Adjust::RefMut
                    },
                );
                let pl = self.place(val, None);
                let by_ref = self.borrow(
                    Val { is: Is::Place(pl), ..val },
                    if kind == ClosureKind::Fn {
                        Borrow::Shared
                    } else {
                        Borrow::Mut
                    },
                    None,
                );
                self.hold(by_ref);
            }
            None => {
                // Told when the closure's own captures are.
                let pl = self.place(val, None);
                let place = self.place_id(pl);
                self.note_use(pl, place, How::Call(val.ty));
                self.note_call_behind(pl.over, val.ty);
                let ty = self.sol.ty.make_ref(false, val.ty);
                self.flush_waits();
                let borrow = self.emit_borrow(Borrow::Shared, ty, place);
                let expr = self.fact_adjust(val.fact, crate::facts::Adjust::Ref);
                // BACK: by `&`, `&mut` or value: told by what the closure captures, at the end.
                if let Some(borrow) = borrow {
                    self.s
                        .late
                        .push(Late::Call(LateCall {
                            f: self.s.f.id,
                            borrow,
                            callee,
                            ty: val.ty,
                            fact,
                            expr,
                            over: pl.over,
                        }))
                }
                if let Some(id) = closure {
                    self.called(pl, id)
                }
                self.wait(Operand::result(borrow), ty);
            }
        }
        callee
    }

    /// `recv.name(..)`. `None`: an error, which is said.
    pub fn call_method(
        &mut self,
        recv: Val,
        name: Tok,
        own: Option<u32>,
        want: Want,
        at: u32,
        last: u32,
        whole: bool,
    ) -> Option<Call> {
        let mut ty = self.settle_if_open(recv.ty);
        if self.sol.ty.has_error(ty) {
            return None;
        }
        // rustc: `METHOD_CALL_ON_DIVERGING_INFER_VAR`, for the type where the search for the method would end.
        let mut end = ty;
        while let TyKind::Ref { to, .. } = self.sol.ty.kind(end) {
            end = to
        }
        if self.sol.ty.is_open(end) && self.sol.comes_of_never(end) {
            self.sol.ty.unify(end, self.sol.ty.plain.never);
            ty = self.sol.ty.resolve(ty)
        }
        let first = recv.first;
        let scope = self.scopes_of(name);
        let edition = self.sol.door.edition_at(name.at);
        let mut found = self.sol.method(ty, name.sym, scope, edition);
        // In the body that says what is behind an opaque type an impl may tell it.
        if matches!(found, Err(NoMethod::None)) && !self.sol.ty.a.hidden.is_empty() {
            let open = self.sol.with_opened(ty, false);
            if open != ty && !self.sol.ty.is_open(open) {
                self.sol.s.fresh.clear();
                ty = open;
                found = self.sol.method(ty, name.sym, scope, edition);
            }
        }
        let found = match found {
            Ok(found) => found,
            Err(why) => {
                self.sol.s.fresh.clear();
                let (code, at) = match why {
                    NoMethod::None if self.has_private_member(ty, name.sym) => (Wrong::PrivateMember, at),
                    NoMethod::None => (Wrong::NoSuchMember, at),
                    NoMethod::Open => (Wrong::TypeNotKnown, first),
                    NoMethod::OpenInt => (Wrong::MethodOfOpenNumber, at),
                    NoMethod::Two => (Wrong::Ambiguous, at),
                };
                self.error(code, at);
                return None;
            }
        };
        self.sol.s.fresh.clear();
        let place = self.place_of(at);
        self.sol.takes_item(Member::Fn(found.id), place);
        let mut to = ty;
        let mut last_step = None;
        if found.unsize {
            for _ in 0..found.derefs {
                to = self.sol.deref(to).map_or(to, |d| self.sol.ty.shallow(d.0))
            }
            if let TyKind::Array(of, _) = self.sol.ty.kind(to) {
                let slice = self.sol.ty.make(TyKind::Slice(of));
                to = self.sol.ty.make_ref(found.auto == Some(true), slice);
                last_step = Some(Coercion::Unsize);
            }
            self.sol.s.fresh.clear();
        }
        self.look_at_copied(ty, found, at);
        if std::mem::take(&mut self.from_temporary) {
            let ret = self.sol.func(found.id).ret;
            if matches!(self.sol.ty.kind(ret), TyKind::Ptr { .. }) {
                let ty = self.sol.ty.closed(ty);
                self.note_lint(crate::lints::Lint::PointerIntoTemporary { ty, by: found.id }, at)
            }
        }
        // Of an array whose method is that of a slice rustc says nothing.
        if let Some(mutable) = found.auto
            && recv.place
            && !found.unsize
        {
            self.look_at_receiver(&recv, mutable, found.id, first)
        }
        let recv = self.adjust(
            Val { ty, ..recv },
            Adj {
                never: false,
                derefs: found.derefs,
                auto: found.auto,
                last: last_step,
                raw: false,
            },
            to,
            true,
            None,
        );
        // `self` by value, of an object: whoever implements the trait may have it so.
        if found.auto.is_none()
            && matches!(self.sol.ty.kind(recv.ty), TyKind::Dyn(..) | TyKind::Slice(_) | TyKind::Str)
            && !self.sol.door.has_named_feature(self.scope_id(), "unsized_fn_params")
        {
            self.error(Wrong::UnsizedSelf, first)
        }
        let id = found.id;
        let args = self.fn_args(id, found.of, None, own, at);
        // What a dereference of a type that is not known yet gives is another variable each time it is looked up: that of
        // the search has to become that of the value.
        if !found.exact || found.derefs > 0 && self.sol.ty.has_open(recv.ty) {
            let func = self.sol.func(id);
            let self_param = self.sol.inst(func.params[0], args);
            // It may also be a subtype, see `takes_self`.
            if !self.sol.ty.try_unify(self_param, recv.ty) && !self.sol.relate(recv.ty, self_param) {
                self.mismatch(recv)
            }
            self.flush();
        }
        self.hold_for(recv, whole);
        let mut call = self.call_after(id, args, want, 1, first, (first, last));
        (call.own, call.lead, call.method) = (whole, 1, true);
        Some(call)
    }

    pub fn arg_want(&mut self, call: &Call, n: u32) -> Want {
        if n >= call.wants.len {
            return Want::None;
        }
        self.hint(self.sol.ty.item(call.wants, n))
    }
    pub fn arg(&mut self, call: &mut Call, n: u32, val: Val) {
        let val = self.arg_fit(call, n, val);
        self.hold_for(val, call.own);
        call.given += 1;
    }
    pub fn arg_fit(&mut self, call: &mut Call, n: u32, val: Val) -> Val {
        if n >= call.params.len {
            if call.variadic {
                self.s.variadic.push((val.ty, self.s.tape.place(val.first)))
            }
            return val;
        }
        let before = self.s.errors.len();
        let formal = self.sol.ty.item(call.params, n);
        let want = self.sol.ty.item(call.wants, n);
        let to = if matches!(self.hint(want), Want::Is(_)) {
            want
        } else {
            formal
        };
        let val = self.fit(val, to, true);
        if to != formal && !self.sol.ty.try_unify(formal, to) && !self.sol.are_same_pointers(formal, to) {
            self.mismatch(val)
        }
        call.wrong.extend_from_slice(&self.s.errors[before..]);
        val
    }
    /// All arguments wait. `at`: the closing bracket.
    pub fn call_done(&mut self, call: Call) -> Val {
        let count = (call.lead + call.given) as usize;
        let is_more = call.variadic && call.given > call.params.len;
        if call.given != call.params.len && call.known && !is_more {
            // The count hides what is wrong with single arguments.
            self.s.errors.retain(|error| !call.wrong.contains(error));
            let is_closure = call.method
                && matches!(call.to, To::Callee(n)
                    if matches!(self.s.out.callees[n.index()], Callee::Closure { .. } | Callee::Value))
                || matches!(call.to, To::Callee(n) if matches!(self.s.out.callees[n.index()], Callee::Value));
            if is_closure {
                self.error(Wrong::ClosureArgCount, call.first)
            } else {
                self.error(Wrong::ArgCount, call.first)
            }
            self.unwait_many(count);
            return Val { ty: call.ret, ..self.error_val() };
        }
        let ret = self.sol.ty.shallow(call.ret);
        match call.to {
            To::Wrong => {
                self.unwait_many(count);
                self.error_val()
            }
            To::Make { variant, .. } => self.make(ret, variant, call.given),
            To::Callee(callee) => {
                let list = self.unwait_list(count);
                let call = self.emit_call(ret, callee, list, count as u32);
                if self.sol.ty.kind(ret) == TyKind::Never {
                    self.s.f.live = false
                }
                self.value(ret, Operand::result(call))
            }
        }
    }

    // Structs.

    pub fn struct_type(&mut self, adt: AdtId, args: Option<Tys>, want: Want) -> (Ty, Tys) {
        let kinds = &self.sol.adt(adt).generics.kinds;
        let args = args.unwrap_or_else(|| self.sol.ty.vars_for(kinds));
        let ty = self.sol.ty.make(TyKind::Adt(adt, args));
        if let Some(want) = self.wanted(want) {
            self.sol.ty.try_unify(ty, want);
        }
        (ty, args)
    }
    /// The operands of the fields wait in the order in which they were written; `fields` says which each is for.
    pub fn struct_done(&mut self, ty: Ty, variant: u32, fields: &[u32], count: usize, base: Option<Val>) -> Val {
        if !fields.is_sorted() {
            // The instruction reads them in the order of the declaration: `S { count: self.count, of: self }` has to
            // read the first one before.
            let waits = &self.s.f.waits[self.s.f.waits.len() - fields.len()..];
            let has = |is: fn(View) -> bool| waits.iter().any(|wait| is(wait.op.view()));
            if has(|view| matches!(view, View::Copy(_))) && has(|view| matches!(view, View::Move(_))) {
                self.flush_waits()
            }
        }
        let ops = self.unwait_many(fields.len());
        let mut all: Vec<Option<Operand>> = vec![None; count];
        for (op, field) in ops.into_iter().zip(fields) {
            if let Some(slot) = all.get_mut(*field as usize) {
                *slot = Some(op)
            }
        }
        if let Some(base) = base {
            let pl = self.place(base, None);
            for (n, slot) in all.iter_mut().enumerate() {
                if slot.is_some() {
                    continue;
                }
                let pl = self.project(pl, Proj::Field { variant, field: n as u32 });
                let part = self.proj_ty(ty, Proj::Field { variant, field: n as u32 });
                self.flush();
                let part = self.val(part, Is::Place(pl));
                *slot = Some(self.use_val(part));
            }
        }
        for (n, op) in all.into_iter().enumerate() {
            let part = self.proj_ty(ty, Proj::Field { variant, field: n as u32 });
            self.wait(op.unwrap_or(Operand::NOTHING), part);
        }
        self.sol.s.fresh.clear();
        self.make(ty, variant, count as u32)
    }

    pub fn symbol(&self, text: &str) -> Option<Symbol> {
        self.sol.door.symbol(text)
    }

    /// Which type `a..b` or one of its kin has.
    pub fn range_type(&self, has_from: bool, has_to: bool, closed: bool) -> AdtId {
        let lang = self.sol.lang;
        match (has_from, has_to, closed) {
            (true, true, true) => lang.range_inclusive,
            (true, true, false) => lang.range,
            (true, false, _) => lang.range_from,
            (false, true, true) => lang.range_to_inclusive,
            (false, true, false) => lang.range_to,
            _ => lang.range_full,
        }
    }
    /// `a..b` and its kin.
    pub fn range(&mut self, from: Option<Val>, to: Option<Val>, closed: bool, first: u32) -> Val {
        let lang = self.sol.lang;
        let adt = self.range_type(from.is_some(), to.is_some(), closed);
        let args = if adt == lang.range_full {
            Tys::NONE
        } else {
            self.sol.ty.vars_for(&[ParamKind::Type])
        };
        let ty = self.sol.ty.make(TyKind::Adt(adt, args));
        let count = u32::from(from.is_some()) + u32::from(to.is_some());
        // The first one waited while the second one was read.
        if let Some(val) = from {
            self.sol.ty.try_unify(self.sol.ty.item(args, 0), val.ty);
        }
        let second = to.map(|val| self.fit(val, self.sol.ty.item(args, 0), false));
        if let Some(val) = second {
            self.hold(val)
        }

        if adt == lang.range_inclusive {
            let new = self
                .symbol("new")
                .and_then(|new| self.sol.door.inherent(Head::Adt(adt), new).first().copied());
            let Some(Member::Fn(id)) = new else {
                return self.error_val();
            };
            // rustc has this call in its library, not here.
            let calls = self.facts.as_ref().map_or(0, |f| f.calls.len());
            let val = self.call_known(id, args, count, ty, first);
            if let Some(facts) = &mut self.facts {
                facts.calls.truncate(calls)
            }
            return val;
        }
        self.make(ty, 0, count)
    }
    /// The first bound, whose type the second one has to have. `ty`: what it has to be itself, if that is known.
    pub fn range_from(&mut self, val: Val, ty: Option<Ty>) -> Val {
        let val = match ty {
            Some(ty) => self.fit(val, ty, false),
            None => self.of_any(val),
        };
        self.hold(val);
        val
    }

    /// `val as to`.
    pub fn cast(&mut self, val: Val, to: Ty, at: u32) -> Val {
        let from = self.settle_if_open(val.ty);
        let to = self.settle_if_open(to);
        if self.sol.ty.has_error(from) || self.sol.ty.has_error(to) {
            return Val { ty: to, ..self.error_val() };
        }
        let val = Val { ty: from, ..val };
        if self.is_scalar(from) && !self.sol.ty.has_open(to) && !self.sol.ty.has_open(from) {
            return self.cast_scalar(val, to, at);
        }
        if let (TyKind::Adt(adt, _), TyKind::Int(_)) = (self.sol.ty.kind(from), self.sol.ty.kind(to))
            && self.sol.adt(adt).is_enum
            && self.sol.adt(adt).variants.iter().all(|v| v.fields.is_empty())
            && !self
                .sol
                .adt(adt)
                .variants
                .iter()
                .any(|v| v.is_numbered && v.shape != Shape::Unit)
        {
            if self.sol.has_drop(adt) {
                self.s.bad_casts.push((Wrong::CastOfDropped, self.place_of(val.first)));
                return Val { ty: to, ..self.error_val() };
            }
            // Of a variant with a name the number is a constant, whatever that enum is.
            if let Is::Op(op) = val.is
                && let View::Const(of) = op.view()
                && matches!(&self.s.out.consts[of.index()].1, Const::Tree { parts, .. } if parts.is_empty())
            {
                let op = self.constant(to, Const::Cast(of));
                return Val { ty: to, is: Is::Op(op), ..val };
            }
            // The number of the variant. The enum itself is used up, if it is not `Copy`.
            let val = if self.sol.is_copy(from) == Tri::Yes {
                val
            } else {
                let op = self.use_val(val);
                Val { is: Is::Op(op), ..val }
            };
            let pl = self.place(val, None);
            let place = self.place_id(pl);
            self.note_use(pl, place, How::Value(from));
            let inst = self.emit_variant(place);
            let inst = self.emit_cast(to, inst, 0);
            return self.value(to, inst);
        }
        // `&vec as &[_]` may need calls of `deref`, which are written here.
        let is_told = match (self.sol.ty.kind(from), self.sol.ty.kind(to)) {
            (TyKind::Ref { to: from, .. }, TyKind::Ref { to, .. }) => {
                !self.sol.ty.is_open(from) && !self.sol.ty.is_open(to)
            }
            // `f as fn(_, _) -> _`: the fn tells it, and the next expression may need that.
            (TyKind::FnDef(..), TyKind::FnPtr(..)) => !self.sol.ty.has_open(from),
            _ => !self.sol.ty.has_open(from) && !self.sol.ty.has_open(to),
        };
        if is_told && !self.is_scalar(from) {
            if !self.points_to_same_trait(from, to)
                && let Some((val, _)) = self.coerce_to(val, to, false)
            {
                return Val { ty: to, ..val };
            }
            if let Some(wrong) = self.bad_cast(from, to) {
                self.s.bad_casts.push((wrong, self.place_of(val.first)));
                return Val { ty: to, ..self.error_val() };
            }
            let op = self.use_val(val);
            let flags = self.flags_of_cast(from, to);
            let inst = self.emit_cast(to, op, flags);
            return self.value(to, inst);
        }
        // rustc looks at casts when integers have fallen back.
        let op = match (self.sol.ty.kind(from), self.sol.ty.kind(to)) {
            // `r as *const _` lends on what `r` leads to: a `&mut` is not gone by it.
            (TyKind::Ref { mutable: true, .. }, TyKind::Ptr { mutable, .. } | TyKind::Ref { mutable, .. })
                if matches!(val.is, Is::Place(_) | Is::Behind(..)) =>
            {
                let behind = self.deref(val, Fact::None, None).expect("a reference");
                let how = if mutable { Borrow::Mut } else { Borrow::Shared };
                let by_ref = self.borrow(behind, how, None);
                self.use_val(by_ref)
            }
            _ => self.use_val(val),
        };
        let inst = self.emit_use(to, op);
        let tok = self.s.tape.place(val.first);
        // BACK: a cast of an integer whose type is not yet known; rustc looks at them after the fallback.
        self.s.late.push(Late::Cast(LateCast {
            f: self.s.f.id,
            inst: inst.inst(),
            val: Val { is: Is::Op(op), ..val },
            to,
            tok,
        }));
        self.value(to, inst)
    }
    fn cast_scalar(&mut self, val: Val, to: Ty, _at: u32) -> Val {
        if let Some(wrong) = self.bad_cast(val.ty, to) {
            self.s.bad_casts.push((wrong, self.place_of(val.first)));
            return Val { ty: to, ..self.error_val() };
        }
        let same = self.sol.ty.shallow(val.ty) == self.sol.ty.shallow(to);
        let op = self.use_val(val);
        let inst = if same {
            self.emit_use(to, op)
        } else {
            self.emit_cast(to, op, 0)
        };
        self.value(to, inst)
    }
    /// The function `name` of a trait of the language, called on operands that wait.
    pub fn call_lang(&mut self, of: TraitId, n: usize, args: &[Ty], count: u32, ret: Ty) -> Val {
        let id = self.sol.trait_fn(of, n);
        let mut args = args.to_vec();
        let kinds = &self.sol.func(id).generics.kinds;
        while args.len() < kinds.len() {
            args.push(self.sol.ty.var_for(kinds[args.len()]))
        }
        let args = self.sol.ty.make_list(&args);
        let callee = self.new_callee(Callee::Fn { id, args, by: None });
        self.need_fn(id, args, Some(callee));
        let list = self.unwait_list(count as usize);
        let call = self.emit_call(ret, callee, list, count);
        self.value(ret, Operand::result(call))
    }
}
