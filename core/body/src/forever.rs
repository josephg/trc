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
//!
//! What rustc 1.101 looks at in `rustc_mir_transform/src/promote_consts.rs`, line by line, and what is done here. In
//! brackets a function that runs it, in `lives/for_ever.rs` on the branch `core-body-programs`, or `small/forever.rs`.
//!
//! `validate_candidate`: which `&` it may be
//! - of a temporary that is written once; no variable, no `if`: the same [`no::either`]
//! - any part of it but through a `*`, and then all of it: the same [`of_second`, `element_at`, `by_pattern`]
//! - nothing to drop in all of it, by its value: the same [`no_drop`; `lives/for_a_while.rs`]
//!
//! `validate_ref`
//! - no cell in all of it, by its value: the same [`no_cell`, `no::beside_a_cell`]
//! - `&mut` only of `[T; 0]`: the same [`empty`], but not for a part; the temporary then has no size
//!
//! `validate_rvalue`: how it was computed
//! - copy, tuple, array, struct, variant, `[x; N]`: the same [`tuple`, `repeated`, `in_struct`]
//! - a union: the same if its first field is written, else `UnionInConstant`
//! - a closure of constants: the same [`closure`]; what one captures is a variable
//! - the number of a variant: the same [`variant`, `variant_of_part`]
//! - casts, but from an address to a number: the same [`cast`, `pointer`]; from address to address, too
//! - `-`, `!`, `+` and the like, also if they overflow, and comparisons, but of addresses: the same [`sum`,
//!   `too_great`]
//! - `/` and `%` by a known number, not 0, and not the least number by -1: the same [`divided`, `low_by_minus_one`];
//!   a constant with a name by its value
//! - `&` and `&*` of a reference: the same [`twice`, `slices`]
//! - `&raw const *` of a reference, as a coercion makes it: the same
//!
//! `validate_place`: a part of a temporary as an operand, `(1, 2).0 + 1`
//! - a field, but of an enum or union: the same [`of_part`]
//! - an element whose number is known: the same [`of_element`]; a constant with a name by its value
//! - `*`, only of a static in a static: never
//!
//! `validate_operand`
//! - constants: the same, and of a static only within constants
//!
//! `validate_call`
//! - functions with `#[rustc_promotable]`: the same [`range`]
//! - in constants and statics every `const fn` that surely runs. Here its result is a temporary of the constant, and
//!   those stay as long as the value: see `FnCx::forever`, and `publish.rs` of the evaluator

use crate::code::open::{Const, Inst};
use crate::{
    check::{Check, LateBorrow},
    code::{BinOp, Borrow, Callee, Coercion, ConstIx, LocalId, Op, Operand, Place, PlaceId, Proj, View},
    door::Door,
    emit::Pl,
    items::{Container, Qualities, Value},
    problem::Missing,
    solve::{Tri, Within},
    types::{IntTy, Ty, TyKind},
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
        // Nothing uses these any more, but for those of which one that stays has the result. The last one comes first.
        let nop = Inst::of(Op::Nop, self.sol.ty.plain.unit);
        let mut needed = Vec::new();
        for n in spent.into_iter().rev() {
            let inst = self.s.f.code.insts[n];
            if matches!(inst.op, Op::Make | Op::Repeat | Op::Coerce | Op::Call) && !needed.contains(&n) {
                self.s.f.code.insts[n] = nop
            } else {
                self.s
                    .out
                    .each_operand(&inst, |operand| needed.extend(operand.inst().map(|inst| inst.index())));
            }
        }
        Some(at)
    }
    /// The constant that a value is, if only its type, which is not told yet, can say whether that may live for ever:
    /// `&Matrix::IDENTITY`, where a call will say that it is a matrix of `f32`.
    pub fn constant_perhaps(&mut self, op: Operand, ty: Ty) -> Option<ConstIx> {
        if !self.sol.ty.has_open(ty) {
            return None;
        }
        let first = self.s.out.consts.len();
        let found = self.constant_of(op, &mut Vec::new()).ok();
        if found.is_none() {
            self.s.out.consts.truncate(first)
        }
        found
    }
    /// All types are told.
    pub fn settle_borrow(&mut self, late: LateBorrow) {
        let LateBorrow { f, borrow, of } = late;
        if self.may_stay(of).is_ok() {
            let ty = self.inst(f, borrow).ty;
            let op = self.constant(ty, Const::Ref(of));
            *self.inst(f, borrow) = Inst { a: op.bits(), ..Inst::of(Op::Use, ty) }
        }
    }
    /// The same for a temporary or a part of it: `&(1, 2).0`, and what `ref` binds in `let ref x = 1`. As in rustc, all
    /// of the temporary lives for ever, whichever part is meant. The constant ends where only the running program knows
    /// the part: at a field of an enum, which is there if the `match` has found the variant, and at `[i]`. So many
    /// steps from the end of `pl` are left for it. The temporary keeps its value, as somebody may still write to it.
    pub fn constant_field(&mut self, pl: Pl, tok: u32) -> Option<(ConstIx, u32)> {
        let held = self.held_here(pl.local);
        if held == Operand::NOTHING {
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
            // The temporaries of a constant are there as long as its value, whoever refers to them.
            Err(Not::Told(_)) if self.s.f.forever.is_some() => {}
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
            let field = match proj {
                Proj::Field { field, .. } if self.is_product(ty) => Some(field),
                Proj::Index(index) => self.element_number(at, index),
                _ => None,
            };
            let Some(field) = field else {
                let follows = self.s.out.projs[i as usize..end as usize].contains(&Proj::Deref);
                return if follows { Err(Not::Constant) } else { Ok((at, end - i)) };
            };
            let ty = self.proj_ty(ty, proj);
            at = self.new_const(ty, Const::Field { of: at, field });
        }
        Ok((at, 0))
    }

    /// A tuple or a struct, whose fields are all there.
    fn is_product(&mut self, ty: Ty) -> bool {
        match self.sol.ty.kind(ty) {
            TyKind::Adt(adt, _) => !self.sol.adt(adt).is_enum && !self.sol.adt(adt).is_union,
            kind => matches!(kind, TyKind::Tuple(_)),
        }
    }
    /// From a reference to an array to one to a slice, or from one to anything that has a size to one to an object.
    fn loses_size(&self, from: Ty, to: Ty) -> bool {
        let behind = |ty| match self.sol.ty.kind(ty) {
            TyKind::Ref { to, .. } => Some(self.sol.ty.kind(self.sol.ty.shallow(to))),
            _ => None,
        };
        match (behind(from), behind(to)) {
            (Some(from), Some(TyKind::Slice(_))) => matches!(from, TyKind::Array(..)),
            (Some(from), Some(TyKind::Dyn(..))) => !matches!(from, TyKind::Dyn(..)),
            _ => false,
        }
    }
    /// The number of an element, if it is a constant and there is such an element.
    fn element_number(&self, of: ConstIx, index: Operand) -> Option<u32> {
        let View::Const(index) = index.view() else {
            return None;
        };
        let TyKind::Array(_, len) = self.sol.ty.kind(self.s.out.consts[of.index()].0) else {
            return None;
        };
        let number = self.number_of(index)?;
        let len = self.sol.ty.len_of(len)?;
        u32::try_from(number).ok().filter(|n| u64::from(*n) < len)
    }

    fn new_const(&mut self, ty: Ty, value: Const) -> ConstIx {
        self.s.out.consts.push((ty, value));
        ConstIx::new(self.s.out.consts.len() - 1)
    }

    /// The constant that has this value. `spent`: the instructions that computed it.
    fn constant_of(&mut self, op: Operand, spent: &mut Vec<usize>) -> Result<ConstIx, Not> {
        match op.view() {
            // The address of a static is none, outside of constants.
            View::Const(at) if self.s.f.forever.is_none() && self.static_at(at).is_some() => return Err(Not::Constant),
            View::Const(at) => return Ok(at),
            View::Copy(place) | View::Move(place) => return self.constant_in(place),
            View::Value(_) => {}
        }
        let at = op.inst().ok_or(Not::Constant)?.index();
        let inst = self.s.f.code.insts[at];
        let operand = Operand::of_bits(inst.a);
        let value = match inst.op {
            // `Use` is a cast whose type is told later, or one to the same type.
            Op::Use | Op::Cast => {
                let of = self.constant_of(operand, spent)?;
                let was = self.s.out.consts[of.index()].0;
                match (self.is_address(was), inst.op) {
                    // `&[] as &[u8]`, whose elements are told by the cast, and `&1 as &dyn Debug`, whose number is told later.
                    (_, Op::Use) if self.loses_size(was, inst.ty) => Const::Coerce { coercion: Coercion::Unsize, of },
                    // The name of a fn is no pointer yet.
                    (true, Op::Use) if !matches!(self.sol.ty.kind(was), TyKind::FnDef(..)) => return Ok(of),
                    // `None as Option<u8>`: only a coercion, to the very type.
                    (_, Op::Use) if matches!(self.sol.ty.kind(inst.ty), TyKind::Adt(..) | TyKind::Tuple(_) | TyKind::Array(..)) => {
                        return Ok(of);
                    }
                    (true, _) if !self.is_address(inst.ty) => return Err(Not::Constant),
                    _ => Const::Cast(of),
                }
            }
            Op::Borrow => match self.reborrowed(inst)? {
                (of, true) => Const::Cast(of),
                (of, false) => return Ok(of),
            },
            Op::Un => Const::Un { not: inst.flags == Inst::NOT, of: self.constant_of(operand, spent)? },
            Op::Bin => self.constant_bin(inst, spent)?,
            Op::Coerce => Const::Coerce {
                coercion: Coercion::of_byte(inst.flags).expect("a coercion"),
                of: self.constant_of(operand, spent)?,
            },
            Op::Repeat => Const::Repeat(self.constant_of(operand, spent)?),
            Op::Make => Const::Tree { variant: inst.variant(), parts: self.constants_of(inst.a, inst.b, spent)? },
            Op::Closure if self.takes_nothing(inst.ty) => Const::Empty,
            // The number of a variant, for `A::B as u8`: the cast takes the enum itself.
            Op::Variant => {
                return self.constant_in(PlaceId(inst.a));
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
    /// What a temporary of this function holds: one of a function around it is a captured value, and what it holds
    /// an instruction over there.
    fn held_here(&self, local: LocalId) -> Operand {
        if self.s.out.locals[local.index()].owner == self.s.f.id {
            self.s.holds[local.index()]
        } else {
            Operand::NOTHING
        }
    }
    /// What stands in a temporary or a part of it: `(1, 2).0`.
    fn constant_in(&mut self, place: PlaceId) -> Result<ConstIx, Not> {
        let Place { local, from, len } = self.s.out.places[place.index()];
        let held = self.held_here(local);
        if held == Operand::NOTHING {
            return Err(Not::Constant);
        }
        // `union_end` says what it holds: the one field that was written.
        let ty = self.s.out.locals[local.index()].ty;
        if self.s.loose[local.index()]
            && matches!(self.sol.ty.kind(ty), TyKind::Adt(adt, _) if self.sol.adt(adt).is_union)
        {
            let at = self.constant_of(held, &mut Vec::new())?;
            // Written like a struct with one field, for which it has to be the first.
            let first = self.proj_ty(ty, Proj::Field { variant: 0, field: 0 });
            if len > 0 || self.sol.ty.resolve(first) != self.sol.ty.resolve(self.s.out.consts[at.index()].0) {
                return Err(Not::Told(Missing::UnionInConstant));
            }
            return Ok(self.new_const(ty, Const::Tree { variant: 0, parts: vec![at] }));
        }
        // What made the temporary stays, as it is stored there.
        let at = self.constant_of(held, &mut Vec::new())?;
        match self.field_within(at, Pl { local, from, len, over: None })? {
            (at, 0) => Ok(at),
            _ => Err(Not::Constant),
        }
    }
    /// `&*r` and `&raw const *r` of a reference that is a constant, and whether it becomes a raw pointer. Other parts
    /// lead into a temporary.
    fn reborrowed(&mut self, inst: Inst) -> Result<(ConstIx, bool), Not> {
        let Place { local, from, len } = self.s.out.places[inst.a as usize];
        let is_raw = matches!(Borrow::of_byte(inst.flags), Some(Borrow::RawConst));
        let leads = len > 0 && self.s.out.projs[(from + len - 1) as usize] == Proj::Deref;
        if !leads || !is_raw && Borrow::of_byte(inst.flags) != Some(Borrow::Shared) {
            return Err(Not::Constant);
        }
        let held = self.held_here(local);
        if held == Operand::NOTHING {
            return Err(Not::Constant);
        }
        let at = self.constant_of(held, &mut Vec::new())?;
        let (at, left) = self.field_within(at, Pl { local, from, len: len - 1, over: None })?;
        let is_ref = matches!(self.sol.ty.kind(self.s.out.consts[at.index()].0), TyKind::Ref { .. });
        if left == 0 && is_ref {
            Ok((at, is_raw))
        } else {
            Err(Not::Constant)
        }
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
        // rustc looks at a divisor only if it is written as a constant.
        let written = matches!(rhs.view(), View::Const(_));
        let [lhs, rhs] = [self.constant_of(lhs, spent)?, self.constant_of(rhs, spent)?];
        if self.is_address(self.s.out.consts[lhs.index()].0) {
            return Err(Not::Constant);
        }
        if matches!(op, BinOp::Div | BinOp::Rem) && !self.sol.ty.is_float(self.s.out.consts[lhs.index()].0) {
            self.divides(lhs, rhs, written)?
        }
        Ok(Const::Bin { op, sides: [lhs, rhs] })
    }
    /// A number, written or by the name of a constant whose value hangs on no parameter.
    fn number_of(&self, at: ConstIx) -> Option<i128> {
        let (ty, value) = &self.s.out.consts[at.index()];
        match value {
            Const::Int(n) => Some(n.cast_signed()),
            Const::Item(id, args) => match self.value_of(*id, *args)? {
                Value::Number(n) if self.sol.ty.kind(*ty) == TyKind::Int(IntTy::U128) => Some(n ^ i128::MIN),
                Value::Number(n) => Some(n),
                _ => None,
            },
            _ => None,
        }
    }
    fn divides(&self, lhs: ConstIx, rhs: ConstIx, written: bool) -> Result<(), Not> {
        let is_fine = match self.number_of(rhs).filter(|_| written) {
            None | Some(0) => false,
            // The least number of a type divided by -1 is none of that type.
            Some(-1) => match (self.number_of(lhs), self.sol.ty.kind(self.s.out.consts[lhs.index()].0)) {
                (Some(n), TyKind::Int(int)) => n > i128::MIN >> (128 - int.bits()),
                // Its type is told later: one of 32 bits, if nothing else is.
                (Some(n), _) => n > i8::MIN.into(),
                (None, _) => false,
            },
            Some(_) => true,
        };
        if is_fine {
            Ok(())
        } else {
            Err(Not::Constant)
        }
    }
    /// An address has no number before the program runs.
    fn is_address(&self, ty: Ty) -> bool {
        matches!(self.sol.ty.kind(ty), TyKind::Ptr { .. } | TyKind::FnPtr(_) | TyKind::FnDef(..))
    }
    fn takes_nothing(&self, closure: Ty) -> bool {
        self.sol
            .closure_id(closure)
            .is_some_and(|id| !self.sol.s.closures[id.index()].mentions)
    }

    /// What a value has in it that a constant gives. Where it comes from a call or a join, its type tells. rustc:
    /// `qualifs::in_operand`, but for what is moved out of a variable before.
    pub fn value_has(&mut self, op: Operand) -> Qualities {
        let first = self.s.out.consts.len();
        let has = match self.constant_of(op, &mut Vec::new()) {
            // One that only the door could tell counts as if it had.
            Ok(at) => [Has::Cell, Has::Drop].map(|what| self.has(at, what).unwrap_or(true)),
            Err(_) => [Has::Cell, Has::Drop].map(|what| self.made_has(op, what)),
        };
        self.s.out.consts.truncate(first);
        let [cell, drops] = has;
        Qualities { cell, drops }
    }
    fn made_has(&mut self, op: Operand, what: Has) -> bool {
        let op = match op.view() {
            // A temporary or variable that is written once.
            View::Copy(place) | View::Move(place) if self.s.out.places[place.index()].len == 0 => {
                match self.s.holds[self.s.out.places[place.index()].local.index()] {
                    Operand::NOTHING => op,
                    held => held,
                }
            }
            _ => op,
        };
        match op.view() {
            View::Const(at) => self.has(at, what).unwrap_or(true),
            View::Copy(place) | View::Move(place) => {
                let mut ty = self.s.out.locals[self.s.out.places[place.index()].local.index()].ty;
                let Place { from, len, .. } = self.s.out.places[place.index()];
                for i in from..from + len {
                    ty = self.proj_ty(ty, self.s.out.projs[i as usize]);
                }
                self.type_may_have(ty, what)
            }
            View::Value(_) => {
                let Some(inst) = op.inst() else { return false };
                let inst = self.s.f.code.insts[inst.index()];
                if !self.type_may_have(inst.ty, what) {
                    return false;
                }
                match inst.op {
                    Op::Make if !self.has_itself(inst.ty, what) => {
                        (inst.a..inst.a + inst.b).any(|i| self.made_has(self.s.out.lists[i as usize], what))
                    }
                    Op::Use | Op::Coerce | Op::Repeat => self.made_has(Operand::of_bits(inst.a), what),
                    _ => true,
                }
            }
        }
    }
    fn type_may_have(&mut self, ty: Ty, what: Has) -> bool {
        match what {
            Has::Cell => !self.sol.is_frozen(ty),
            Has::Drop => self.sol.drops(ty) != Tri::No,
        }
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
        // rustc looks at all of a temporary, whichever field is meant: all of it is dropped.
        if let Const::Field { of, .. } = &value {
            return self.has(*of, what);
        }
        if !self.type_may_have(ty, what) {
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
            Const::Block(id) => {
                let has = self.sol.s.closures[id.index()].has;
                Ok(match what {
                    Has::Cell => has.cell,
                    Has::Drop => has.drops,
                })
            }
            Const::Param(_) | Const::Offset { .. } | Const::Call { .. } => Ok(true),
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
