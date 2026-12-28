//! Which values live for ever, so that `&` of them is `&'static`. rustc: `promote_consts`.
//!
//! What is made of constants alone is itself a constant: a tuple, an array, a sum, a cast. It is one behind a `&` if
//! nothing in it can be changed through the reference and nothing in it is dropped. Both are asked of the value where
//! the type alone does not tell: `None::<Cell<i32>>` lives for ever, `Cell::new(1)` is made anew for each use.
//!
//! The instructions that computed the value were written before its `&` was read. Those that may panic stay, as in
//! rustc: `&(u8::MAX + 1)` panics where it stands. What has no value, as `1 / 0`, is no constant.
//!
//! A call is a constant if rustc has marked its function for this (`#[rustc_promotable]`, such as `size_of` and
//! what `a..=b` calls).

use crate::{
    check::Check,
    code::{BinOp, Callee, Coercion, Const, ConstIx, Inst, Op, Operand, Proj, View},
    door::Door,
    emit::Pl,
    items::Container,
    problem::Missing,
    solve::{Tri, Within},
    types::{Ty, TyKind},
};

/// Why there is no constant: it is a temporary, or only the value of another constant could tell.
enum Not {
    Constant,
    Told(Missing),
}

/// What a value must not have in it.
#[derive(Clone, Copy, PartialEq)]
enum Has {
    /// Something that changes behind a `&`.
    Cell,
    Drop,
}

impl<'w, W: Door> Check<'_, 'w, W> {
    /// The constant that `&` of this value refers to; none if it is a temporary. `tok`: where the value stands.
    pub fn constant_behind(&mut self, op: Operand, tok: u32) -> Option<ConstIx> {
        let first = self.s.out.consts.len();
        let mut spent = Vec::new();
        let found = self.constant_of(op, &mut spent).and_then(|at| self.may_stay(at));
        let at = self.or_none(found, first, tok)?;
        // Nothing uses these any more. The others have no effect, or panic.
        let nop = Inst::of(Op::Nop, self.sol.ty.plain.unit);
        for inst in spent {
            let inst = &mut self.s.f.code.insts[inst];
            if matches!(inst.op, Op::Make | Op::Repeat | Op::Coerce | Op::Call) {
                *inst = nop
            }
        }
        Some(at)
    }
    /// The same for a field of a temporary: `&(1, 2).0`. The constant ends where an enum begins, as only the way
    /// through a `match` tells which variant is there: so many steps from the end of `pl` are left for the program.
    pub fn constant_field(&mut self, pl: Pl, tok: u32) -> Option<(ConstIx, u32)> {
        let held = self.s.holds[pl.local.index()];
        if held == Operand::NOTHING || pl.len == 0 {
            return None;
        }
        let first = self.s.out.consts.len();
        let found = self
            .constant_of(held, &mut Vec::new())
            .and_then(|at| self.field_within(at, pl))
            .and_then(|(at, left)| self.may_stay(at).map(|at| (at, left)));
        self.or_none(found, first, tok)
    }
    fn or_none<X>(&mut self, found: Result<X, Not>, first: usize, tok: u32) -> Option<X> {
        match found {
            Ok(at) => return Some(at),
            Err(Not::Constant) => {}
            Err(Not::Told(missing)) => self.error(missing, tok),
        }
        self.s.out.consts.truncate(first);
        None
    }

    fn field_within(&mut self, mut at: ConstIx, pl: Pl) -> Result<(ConstIx, u32), Not> {
        let end = pl.from + pl.len;
        for i in pl.from..end {
            let proj = self.s.out.projs[i as usize];
            let ty = self.s.out.consts[at.index()].0;
            if self.is_enum(ty) {
                let follows = self.s.out.projs[i as usize..end as usize].contains(&Proj::Deref);
                return if follows { Err(Not::Constant) } else { Ok((at, end - i)) };
            }
            let field = match proj {
                Proj::Field { field, .. } => field,
                Proj::Index(index) if matches!(index.view(), View::Const(_)) => self.element_number(at, index)?,
                _ => return Err(Not::Constant),
            };
            let ty = self.proj_ty(ty, proj);
            at = self.new_const(ty, Const::Field { of: at, field });
        }
        Ok((at, 0))
    }

    /// The number of an element. One that is not there panics, and is no constant.
    fn element_number(&self, of: ConstIx, index: Operand) -> Result<u32, Not> {
        let View::Const(index) = index.view() else {
            return Err(Not::Constant);
        };
        let TyKind::Array(_, len) = self.sol.ty.kind(self.s.out.consts[of.index()].0) else {
            return Err(Not::Constant);
        };
        match (&self.s.out.consts[index.index()].1, self.sol.ty.len_of(len)) {
            (Const::Int(n), Some(len)) if *n < len.into() => u32::try_from(*n).map_err(|_| Not::Constant),
            (Const::Int(_), Some(_)) => Err(Not::Constant),
            _ => Err(Not::Told(Missing::ElementOfConstant)),
        }
    }

    fn new_const(&mut self, ty: Ty, value: Const) -> ConstIx {
        self.s.out.consts.push((ty, value));
        ConstIx::new(self.s.out.consts.len() - 1)
    }

    /// The constant that has this value. `spent`: the instructions that computed it.
    fn constant_of(&mut self, op: Operand, spent: &mut Vec<usize>) -> Result<ConstIx, Not> {
        if let View::Const(at) = op.view() {
            return Ok(at);
        }
        let at = op.inst().ok_or(Not::Constant)?.index();
        let inst = self.s.f.code.insts[at];
        let operand = Operand::of_bits(inst.a);
        let value = match inst.op {
            // `Use` is a cast whose type is told later, or one to the same type.
            Op::Use | Op::Cast if !self.is_address(operand) => Const::Cast(self.constant_of(operand, spent)?),
            Op::Un => Const::Un { not: inst.flags == Inst::NOT, of: self.constant_of(operand, spent)? },
            Op::Bin => self.constant_bin(inst, spent)?,
            Op::Coerce => Const::Coerce {
                coercion: Coercion::of_byte(inst.flags).expect("a coercion"),
                of: self.constant_of(operand, spent)?,
            },
            Op::Repeat => Const::Repeat(self.constant_of(operand, spent)?),
            Op::Make => Const::Tree { variant: inst.n.into(), parts: self.constants_of(inst.a, inst.b, spent)? },
            Op::Closure if self.takes_nothing(inst.ty) => Const::Empty,
            // The number of a variant, for `A::B as u8`: the cast takes the enum itself.
            Op::Variant => {
                let place = self.s.out.places[inst.a as usize];
                let held = self.s.holds[place.local.index()];
                if held == Operand::NOTHING || place.len > 0 {
                    return Err(Not::Constant);
                }
                return self.constant_of(held, &mut Vec::new());
            }
            Op::Call => match self.s.out.callees[inst.b as usize] {
                Callee::Fn { id, args, .. } if self.sol.door.func(id).is_promotable => {
                    Const::Call { of: id, args, parts: self.constants_of(inst.a, inst.n.into(), spent)? }
                }
                _ => return Err(Not::Constant),
            },
            _ => return Err(Not::Constant),
        };
        spent.push(at);
        Ok(self.new_const(inst.ty, value))
    }
    fn constants_of(&mut self, from: u32, count: u32, spent: &mut Vec<usize>) -> Result<Vec<ConstIx>, Not> {
        let mut parts = Vec::with_capacity(count as usize);
        let mut told = None;
        for i in from..from + count {
            match self.constant_of(self.s.out.lists[i as usize], spent) {
                Ok(at) => parts.push(at),
                // Another part may settle it.
                Err(Not::Told(missing)) => told = Some(missing),
                Err(Not::Constant) => return Err(Not::Constant),
            }
        }
        told.map_or(Ok(parts), |missing| Err(Not::Told(missing)))
    }
    fn constant_bin(&mut self, inst: Inst, spent: &mut Vec<usize>) -> Result<Const, Not> {
        let op = BinOp::of_byte(inst.flags).expect("an operator");
        let [lhs, rhs] = [inst.a, inst.b].map(Operand::of_bits);
        if self.is_address(lhs) {
            return Err(Not::Constant);
        }
        // rustc looks at a divisor only if it is written as a constant.
        let written = matches!(rhs.view(), View::Const(_));
        let [lhs, rhs] = [self.constant_of(lhs, spent)?, self.constant_of(rhs, spent)?];
        if matches!(op, BinOp::Div | BinOp::Rem) && !self.sol.ty.is_float(self.s.out.consts[lhs.index()].0) {
            self.divides(lhs, rhs, written)?
        }
        Ok(Const::Bin { op, sides: [lhs, rhs] })
    }
    fn divides(&self, lhs: ConstIx, rhs: ConstIx, written: bool) -> Result<(), Not> {
        let value = |at: ConstIx| match self.s.out.consts[at.index()].1 {
            Const::Int(n) => Some(n.cast_signed()),
            _ => None,
        };
        match value(rhs) {
            Some(0) => Err(Not::Constant),
            // The least number of a type divided by -1 is none of that type.
            Some(-1) if value(lhs).is_none_or(|n| n <= i8::MIN.into()) => Err(Not::Constant),
            Some(_) => Ok(()),
            None if written && matches!(self.s.out.consts[rhs.index()].1, Const::Item(..)) => {
                Err(Not::Told(Missing::DivisorByName))
            }
            None => Err(Not::Constant),
        }
    }
    /// An address has no number before the program runs.
    fn is_address(&self, op: Operand) -> bool {
        let ty = match (op.view(), op.inst()) {
            (View::Const(at), _) => self.s.out.consts[at.index()].0,
            (_, Some(inst)) => self.s.f.code.insts[inst.index()].ty,
            _ => return false,
        };
        matches!(self.sol.ty.kind(ty), TyKind::Ptr { .. } | TyKind::FnPtr(_) | TyKind::FnDef(..))
    }
    fn takes_nothing(&self, closure: Ty) -> bool {
        self.sol
            .closure_id(closure)
            .is_some_and(|id| !self.sol.s.closures[id.index()].mentions)
    }

    fn may_stay(&mut self, at: ConstIx) -> Result<ConstIx, Not> {
        match (self.has(at, Has::Cell), self.has(at, Has::Drop)) {
            (Ok(false), Ok(false)) => Ok(at),
            (Ok(true), _) | (_, Ok(true)) => Err(Not::Constant),
            (Err(missing), _) | (_, Err(missing)) => Err(Not::Told(missing)),
        }
    }
    /// `Err`: the door does not know a constant whose value has to tell.
    fn has(&mut self, at: ConstIx, what: Has) -> Result<bool, Missing> {
        let (ty, value) = self.s.out.consts[at.index()].clone();
        // All of a temporary is dropped, whichever field is meant.
        if let (Has::Drop, Const::Field { of, .. }) = (what, &value) {
            return self.has(*of, what);
        }
        let by_type = match what {
            Has::Cell => !self.sol.is_frozen(ty),
            Has::Drop => self.sol.drops(ty) != Tri::No,
        };
        if !by_type {
            return Ok(false);
        }
        match value {
            Const::Empty | Const::Tree { .. } if self.has_itself(ty, what) => Ok(true),
            Const::Tree { parts, .. } => self.any_has(&parts, what),
            Const::Bin { sides, .. } => self.any_has(&sides, what),
            Const::Un { of, .. }
            | Const::Cast(of)
            | Const::Coerce { of, .. }
            | Const::Repeat(of)
            | Const::Field { of, .. } => self.has(of, what),
            // rustc goes by the type for one of a trait, as each impl has its own.
            Const::Item(id, _) => match self.sol.const_(id).container {
                Container::Trait(_) => Ok(true),
                _ if self.always_has(ty, what) => Ok(true),
                _ => self.sol.door.qualities(id).map(|has| match what {
                    Has::Cell => has.cell,
                    Has::Drop => has.drops,
                }),
            },
            Const::Param(_) | Const::Call { .. } => Ok(true),
            Const::Int(_) | Const::Float(_) | Const::Str(_) | Const::Empty | Const::Format | Const::Ref(_) => Ok(false),
        }
    }
    fn any_has(&mut self, parts: &[ConstIx], what: Has) -> Result<bool, Missing> {
        let mut any = Ok(false);
        for part in parts {
            match self.has(*part, what) {
                Ok(true) => return Ok(true),
                Ok(false) => {}
                missing => any = missing,
            }
        }
        any
    }
    /// Whatever the value is: a struct has all of its fields, an enum those of one variant.
    fn always_has(&mut self, ty: Ty, what: Has) -> bool {
        let mut within = Within::default();
        let is = self.always_has_within(ty, what, &mut within);
        self.sol.s.endless |= within.endless;
        is
    }
    fn always_has_within(&mut self, ty: Ty, what: Has, within: &mut Within<bool>) -> bool {
        if self.has_itself(ty, what) {
            return true;
        }
        match self.sol.ty.kind(ty) {
            TyKind::Param(_) | TyKind::Assoc(..) | TyKind::Opaque(..) => true,
            TyKind::Tuple(tys) => within.answer(ty, true, |within| {
                (0..tys.len).any(|i| self.always_has_within(self.sol.ty.item(tys, i), what, within))
            }),
            TyKind::Array(of, len) => self.sol.ty.len_of(len) != Some(0) && self.always_has_within(of, what, within),
            TyKind::Adt(adt, _) if adt == self.sol.lang.phantom => false,
            TyKind::Adt(adt, _) if adt == self.sol.lang.manually_drop && what == Has::Drop => false,
            TyKind::Adt(adt, tys) => {
                let variants = &self.sol.adt(adt).variants;
                within.answer(ty, true, |within| {
                    variants.iter().all(|variant| {
                        variant.fields.iter().any(|field| {
                            let ty = self.sol.inst_only(field.ty.erased, tys);
                            self.always_has_within(ty, what, within)
                        })
                    })
                })
            }
            _ => false,
        }
    }
    /// The type itself, whatever its fields hold.
    fn has_itself(&mut self, ty: Ty, what: Has) -> bool {
        let TyKind::Adt(adt, _) = self.sol.ty.kind(ty) else {
            return false;
        };
        match what {
            Has::Cell => adt == self.sol.lang.unsafe_cell || self.sol.adt(adt).is_union,
            Has::Drop => self.sol.has_drop(adt),
        }
    }
}
