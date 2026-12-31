//! The end of a body: what was told late is filled in, in rustc's order. Goes through the lists of what stayed open,
//! never through tokens or all instructions.

use crate::check::*;
use crate::code::*;
use crate::coerce::Adj;
use crate::door::Door;
use crate::emit::*;
use crate::facts::Adjust;
use crate::problem::{Missing, Problem, Wrong};
use crate::sem::compares;
use crate::solve::Tri;
use crate::token::Mark;
use crate::told::{Tell, Tells};
use crate::types::{Ty, TyKind, Tys, TysAt};
use derust_traits::term::{Flags, Kind as TermKind};

/// What a closure takes for one use of a variable.
struct Taken {
    local: LocalId,
    way: Vec<Proj>,
    by: By,
    /// The kind that the closure has at least.
    kind: ClosureKind,
}

impl<W: Door> Check<'_, '_, W> {
    /// `None`: the code of the body and its closures lies in `BodyState::out`.
    pub fn finish(mut self) -> Option<Verdict<'static>> {
        let mut repeats = std::mem::take(&mut self.s.repeats);
        // First how many each has: that a value is `Copy` may tell the length of another.
        self.sol.settle();
        repeats.retain(|repeated| self.sol.ty.len_of(repeated.len).is_none_or(|count| count != 1));
        // What must be known by now, as `Copy` may not tell of a length which would not have asked for it.
        let is_open = |this: &mut Self, repeated: &Repeated| {
            let len = this.sol.ty.shallow(repeated.len);
            matches!(this.sol.ty.a.terms.kind(len), TermKind::ConstVar(_))
        };
        let (open, repeats): (Vec<_>, Vec<_>) = repeats.into_iter().partition(|repeated| is_open(&mut self, repeated));
        for Repeated { tok, .. } in open {
            self.error_at(Wrong::TypeNotKnown, tok)
        }
        for Repeated { ty, tok, len } in repeats {
            if self.sol.ty.len_of(len) == Some(0) && self.sol.drops(ty) != Tri::No {
                self.error_at(Missing::RepeatedNone, tok);
                continue;
            }
            let args = self.sol.ty.make_list(&[ty]);
            let goal = self.sol.goal(self.sol.lang.copy, args);
            self.sol.register(goal, tok, None);
        }
        self.sol.settle();
        // Before edition 2024, what only a `!` came to is `()`.
        self.sol.fall_back();
        self.sol.settle();
        self.check_casts();
        self.sol.settle();
        self.settle_closures();
        self.sol.settle();
        // Before edition 2024, what only a `!` came to is `()`.
        self.sol.fall_back();
        self.sol.settle();
        self.sol.close();
        self.check_locals_have_size();
        for (of, tok) in std::mem::take(&mut self.s.destroyed) {
            if !matches!(self.sol.ty.kind(of), TyKind::Param(_)) && !self.sol.door.may_call_drop(self.body) {
                self.error_at(Wrong::ExplicitDrop, tok)
            }
        }
        for (of, tok) in std::mem::take(&mut self.s.variadic) {
            use derust_traits::term::Primitive::{Bool, F32, I16, I8, U16, U8};
            // C makes them larger, so there is no such argument.
            let is_small = matches!(self.sol.ty.head(of), TermKind::Primitive(Bool | F32 | I16 | I8 | U16 | U8));
            if is_small || matches!(self.sol.ty.kind(of), TyKind::FnDef(..)) {
                self.error_at(Wrong::VariadicNeedsCast, tok)
            }
        }
        for (wrong, at) in std::mem::take(&mut self.sol.s.errors) {
            self.error_at(wrong, at)
        }
        self.check_ranges();
        self.check_constants();
        if self.s.errors.is_empty() {
            let mut exhaust = std::mem::take(&mut self.s.exhaust);
            for Exhaust { pats, arms, ty, is_there, tok, wrong } in exhaust.drain(..) {
                self.note_unreached_arms(&arms, ty, is_there);
                // BACK: whether patterns cover all is asked at the end, as rustc is silent about it after any error.
                if self.is_covered(&pats, ty, is_there) {
                    continue;
                }
                if self.s.lints.cover_steps_left == 0 {
                    self.error_at(Wrong::PatternTooComplex, tok)
                } else if pats.iter().any(|pat| self.has_unknown_value(*pat)) {
                    self.error_at(Missing::ConstantInMatch, tok)
                } else {
                    self.error_at(wrong, tok)
                }
            }
            self.s.exhaust = exhaust;
        }
        if self.is_refused() {
            return Some(self.refusal());
        }
        self.look_at_lints();
        if self.is_refused() {
            return Some(self.refusal());
        }
        self.settle_late();
        // BACK: the impl that a call goes to was found later than the call was written.
        for (callee, id) in self.sol.impls_of_callees() {
            if let Callee::Fn { by, .. } = &mut self.s.out.callees[callee.index()] {
                *by = Some(id)
            }
        }
        self.copy_guards();
        self.add_wholes();
        self.settle_drops();
        if self.is_refused() {
            return Some(self.refusal());
        }
        if self.s.tells != Tells::Nothing {
            self.tell_ways()
        }
        let hidden = match self.sol.hidden_types() {
            Ok(hidden) => hidden,
            Err(wrong) => {
                self.error_at(wrong, 0);
                return Some(self.refusal());
            }
        };
        for (done, closure) in self.s.done.iter_mut().zip(&self.sol.s.closures).skip(1) {
            let done = done.as_mut().expect("every function that was begun has ended");
            done.code.ty = (!done.code.is_constant).then_some(closure.ty)
        }
        if self.close_types(&hidden) {
            self.error_at(Wrong::TypeNotKnown, self.open_type());
            return Some(self.refusal());
        }
        for id in 0..self.s.done.len() {
            let mut done = self.s.done[id].take().expect("every function that was begun has ended");
            let told = crate::told::in_running_order(&done);
            let mut code = std::mem::take(&mut done.code);
            code.told = told;
            let pieces: Vec<_> = done.moved.iter().map(|m| m.insts).collect();
            code.closure = (id > 0 && !code.is_constant).then(|| self.sol.s.closures[id].item);
            code.order = crate::drops::in_order(code.insts.len() as u32, &pieces);
            debug_assert_eq!(crate::guards::leads_back(&done, &code, &self.s.out.cases), None, "a jump leads back");
            self.s.out.fns.push(code);
            self.s.give_back(done);
        }
        None
    }

    fn is_refused(&mut self) -> bool {
        if self.sol.s.endless {
            self.error(Missing::TypeWithinItself, 0)
        }
        !self.s.errors.is_empty()
    }
    /// What is not known yet goes before errors: they may only follow from it.
    fn refusal(&mut self) -> Verdict<'static> {
        let mut errors = Vec::new();
        for (problem, at) in std::mem::take(&mut self.s.errors) {
            match problem {
                Problem::Missing(what) => return Verdict::Missing(what, at),
                Problem::Wrong(wrong) => errors.push(Error { wrong, at }),
            }
        }
        // rustc's borrow checker tells it, of bodies that have no other errors.
        let is_told_last = |error: &Error| error.wrong == Wrong::UnsizedSelf;
        if !errors.iter().all(is_told_last) {
            errors.retain(|error| !is_told_last(error))
        }
        Verdict::Wrong(errors)
    }

    fn check_casts(&mut self) {
        for (wrong, at) in std::mem::take(&mut self.s.bad_casts) {
            self.error_at(wrong, at)
        }
        let mut late = std::mem::take(&mut self.s.late);
        for item in &mut late {
            let Late::Cast(LateCast { f, inst, val, to, tok }) = item else {
                continue;
            };
            let from = self.sol.ty.shallow(val.ty);
            let to = self.sol.ty.shallow(*to);
            if self.sol.ty.has_error(from) || self.sol.ty.has_error(to) {
                continue;
            }
            // First as a coercion, which a cast may be, then what only a cast can do.
            let coerced = if self.points_to_same_trait(from, to) {
                None
            } else {
                self.sol.coerce(from, to)
            };
            match coerced {
                Some(Adj { last, derefs, .. }) => {
                    let is_reference = matches!(self.sol.ty.kind(from), TyKind::Ref { .. });
                    // `&*r` of a reference is the same address.
                    if derefs > u8::from(is_reference).into() {
                        self.error_at(Missing::LateDeref, *tok)
                    }
                    if let Some(inst) = *inst {
                        let inst = self.inst(*f, inst);
                        match last {
                            Some(last) => (inst.op, inst.flags) = (Op::Coerce, last as u8),
                            None => inst.op = Op::Cast,
                        }
                    }
                }
                None => match self.bad_cast(from, to) {
                    Some(wrong) if !(self.is_enum(from) && self.sol.ty.is_int(to)) => self.error_at(wrong, *tok),
                    _ => {
                        let flags = self.flags_of_cast(from, to);
                        if let Some(inst) = *inst {
                            let inst = self.inst(*f, inst);
                            (inst.op, inst.flags) = (Op::Cast, flags)
                        }
                    }
                },
            }
            self.sol.flush(*tok);
        }
        self.s.late = late;
    }
    pub fn inst(&mut self, f: ClosureId, inst: InstId) -> &mut Inst {
        &mut self.s.done[f.index()].as_mut().expect("it has ended").code.insts[inst.index()]
    }

    // Closures.

    fn settle_closures(&mut self) {
        for id in std::mem::take(&mut self.s.ended) {
            // BACK: what a closure takes hangs on copy or move, so on all types.
            if let Some(done) = &mut self.s.done[id.index()]
                && done.code.is_constant
            {
                done.code.signature = vec![self.sol.s.closures[id.index()].ret];
                continue;
            }
            let kind = self.captures(id);
            let kind = match self.sol.s.closures[id.index()].kind {
                Some(kind) => kind,
                None => {
                    self.closure_kind(id, kind);
                    kind
                }
            };
            let (params, ret) = (self.sol.s.closures[id.index()].params, self.sol.s.closures[id.index()].ret);
            if let Some(done) = &mut self.s.done[id.index()] {
                done.code.kind = Some(kind);
                let mut signature = match self.sol.ty.kind(params) {
                    TyKind::Tuple(tys) => self.sol.ty.list(tys).to_vec(),
                    _ => Vec::new(),
                };
                signature.push(ret);
                done.code.signature = signature;
            }
            self.settle_whole(id);
            // What waits for it can go on, also what closures around this one ask.
            self.sol.settle();
        }
    }

    pub fn place_types(&mut self, place: Place) -> Vec<Ty> {
        let mut ty = self.s.out.locals[place.local.index()].ty;
        let mut all = vec![ty];
        for i in place.from..place.from + place.len {
            ty = self.proj_ty(ty, self.s.out.projs[i as usize]);
            all.push(ty);
        }
        self.sol.s.fresh.clear();
        all
    }

    /// What a closure takes, and how, from the uses in its body. rustc: `upvar.rs`. Gives the kind that follows.
    /// rustc: `ObligationCauseCode::VariableType`.
    fn check_locals_have_size(&mut self) {
        // The parameters come first.
        let params = self
            .s
            .done
            .first()
            .and_then(|done| done.as_ref())
            .map_or(0, |whole| whole.code.params as usize);
        for n in 0..self.s.out.locals.len() {
            let Local { ty, name: Some(_), at, .. } = self.s.out.locals[n] else {
                continue;
            };
            let ty = self.sol.ty.resolve(ty);
            if self.sol.ty.a.terms.has(ty, Flags::VAR.or(Flags::ERROR))
                || self.sol.ty.a.is_plainly_sized(ty, self.sol.env)
            {
                continue;
            }
            let may_lack = |this: &Self| n < params && this.sol.door.has_named_feature(this.scope_id(), "unsized_fn_params");
            if self.sol.has(ty, self.sol.lang.sized) == Tri::No && !may_lack(self) {
                self.error_at(Wrong::TraitNotThere, at)
            }
        }
    }
    fn captures(&mut self, id: ClosureId) -> ClosureKind {
        let Some(mut done) = self.s.done[id.index()].take() else {
            return ClosureKind::Fn;
        };
        let mut kind = ClosureKind::Fn;
        // By variable, in the order in which they are named; within one, places of which none is part of another.
        let mut found: Vec<(LocalId, Vec<(Vec<Proj>, By)>)> =
            done.mentions.iter().map(|local| (*local, Vec::new())).collect();
        // Until edition 2021 a closure takes whole variables.
        let takes_all = self.sol.door.edition_at(done.code.begins) < 2021;
        let is_move = match done.takes {
            Takes::AsUsed => false,
            Takes::ByValue => true,
            Takes::ByValueIfAny => {
                let uses_up = |this: &mut Self, of: &Use| {
                    !done.params.contains(&this.s.out.places[of.place.index()].local)
                        && this.taken(of.place, of.how, false, takes_all).kind == ClosureKind::FnOnce
                };
                done.uses.iter().any(|of| uses_up(self, of))
            }
        };
        for Use { place, how } in &done.uses {
            let is_param = done.params.contains(&self.s.out.places[place.index()].local);
            let Taken { local, way, by, kind: least } = self.taken(*place, *how, is_move || is_param, takes_all);
            kind = kind.max(least);
            let slot = match found.iter().position(|(other, _)| *other == local) {
                Some(at) => at,
                None => {
                    found.push((local, Vec::new()));
                    found.len() - 1
                }
            };
            let list = &mut found[slot].1;
            if let Some(whole) = list.iter_mut().find(|(other, _)| way.starts_with(other)) {
                whole.1 = stronger(whole.1, by);
                continue;
            }
            // It may be the whole of several parts.
            let mut by = by;
            list.retain(|(other, has)| {
                let part = other.starts_with(&way);
                if part {
                    by = stronger(by, *has)
                }
                !part
            });
            list.push((way, by));
        }
        for local in &done.named {
            if !found.iter().any(|(other, list)| other == local && !list.is_empty()) {
                let by = if is_move { By::Move } else { By::Ref };
                found.push((*local, vec![(vec![], by)]))
            }
        }
        let mut captures = Vec::new();
        let mut holds = Vec::new();
        for (local, mut list) in found {
            list.sort_by(|(a, _), (b, _)| {
                a.iter()
                    .zip(b)
                    .find_map(|(a, b)| match (a, b) {
                        (Proj::Field { field: x, .. }, Proj::Field { field: y, .. }) if x != y => Some(x.cmp(y)),
                        _ => None,
                    })
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            for (way, by) in list {
                let from = self.s.out.projs.len() as u32;
                self.s.out.projs.extend_from_slice(&way);
                let place = Place { local, from, len: way.len() as u32 };
                self.s.out.places.push(place);
                let ty = *self.place_types(place).last().expect("one at least");
                let place = PlaceId::new(self.s.out.places.len() - 1);
                let copies = by == By::Move && self.sol.is_copy(ty) == Tri::Yes;
                let capture = Capture { place, by, copies };
                holds.push(self.capture_type(&capture));
                captures.push(capture);
                // For the function around, the closure's making is a use.
                if self.s.out.locals[local.index()].owner != done.parent
                    && let Some(parent) = &mut self.s.done[done.parent.index()]
                {
                    parent.uses.push(Use { place, how: How::Capture(by) });
                }
            }
        }
        // `false`: a closure that would hold itself has no type.
        let tuple = self.sol.ty.make_tuple(&holds);
        if !self.sol.ty.unify(self.sol.s.closures[id.index()].holds_var, tuple) {
            self.error_at(Wrong::Mismatch, self.sol.s.closures[id.index()].tok)
        }
        done.code.captures = captures;
        self.s.done[id.index()] = Some(done);
        kind
    }
    /// The type of the field that a closure has for it.
    pub fn capture_type(&mut self, capture: &Capture) -> Ty {
        let place = self.s.out.places[capture.place.index()];
        let ty = *self.place_types(place).last().expect("one at least");
        match capture.by {
            By::Move => ty,
            by => self.sol.ty.make_ref(by == By::Mut, ty),
        }
    }
    fn is_raw(&self, ty: Ty) -> bool {
        matches!(self.sol.ty.kind(ty), TyKind::Ptr { .. })
    }
    pub fn is_union(&mut self, ty: Ty) -> bool {
        matches!(self.sol.ty.kind(ty), TyKind::Adt(adt, _) if self.sol.adt(adt).is_union)
    }
    /// What a use of a variable around a closure makes it take.
    fn taken(&mut self, place: PlaceId, how: How, is_move: bool, takes_all: bool) -> Taken {
        let place = self.s.out.places[place.index()];
        let types = self.place_types(place);
        let mut way = self.s.out.projs[place.from as usize..][..place.len as usize].to_vec();
        let mut by = match how {
            How::Read | How::Capture(By::Ref) => By::Ref,
            How::Mut | How::Capture(By::Mut) => By::Mut,
            How::Capture(By::Move) => {
                if self.sol.is_copy(types[way.len()]) == Tri::Yes {
                    By::Ref
                } else {
                    By::Move
                }
            }
            How::Value(ty) => {
                if self.sol.is_copy(ty) == Tri::Yes {
                    By::Ref
                } else {
                    By::Move
                }
            }
            How::Call(ty) => match self.closure_of(ty).and_then(|id| self.sol.s.closures[id.index()].kind) {
                Some(ClosureKind::FnMut) => By::Mut,
                Some(ClosureKind::FnOnce) => {
                    if self.sol.is_copy(ty) == Tri::Yes {
                        By::Ref
                    } else {
                        By::Move
                    }
                }
                _ => By::Ref,
            },
        };
        // To write through a raw pointer, it is only read.
        if by == By::Mut && (0..way.len()).any(|i| way[i] == Proj::Deref && self.is_raw(types[i])) {
            by = By::Ref
        }
        if takes_all {
            way.clear()
        }
        // Neither what a raw pointer leads to is taken, nor a field of a union, as only `unsafe` code may name them.
        // rustc: `restrict_precision_for_unsafe`.
        if let Some(at) = (0..way.len()).find(|i| self.is_raw(types[*i]) || self.is_union(types[*i])) {
            way.truncate(at)
        }
        // An element is not taken alone: all of the array is.
        if let Some(at) = way
            .iter()
            .position(|p| matches!(p, Proj::Index(_) | Proj::At { .. } | Proj::Sub { .. }))
        {
            way.truncate(at)
        }
        // What a raw pointer leads to is not taken: the pointer is, and to change something behind it changes nothing
        // in the closure.
        if let Some(at) = (0..way.len())
            .find(|at| way[*at] == Proj::Deref && matches!(self.sol.ty.kind(types[*at]), TyKind::Ptr { .. }))
        {
            way.truncate(at);
            by = By::Ref
        }
        // Behind a shared reference, parts make no difference.
        if let Some(at) = way.iter().rposition(|p| *p == Proj::Deref)
            && matches!(self.sol.ty.kind(types[at]), TyKind::Ref { mutable: false, .. })
        {
            way.truncate(at + 1)
        }
        let kind = match by {
            By::Move => ClosureKind::FnOnce,
            By::Mut => ClosureKind::FnMut,
            By::Ref => ClosureKind::Fn,
        };
        if is_move {
            by = By::Move
        }
        if by == By::Move {
            if let Some(at) = way.iter().position(|p| *p == Proj::Deref) {
                way.truncate(at)
            }
            // Out of what has a `Drop` of its own nothing can be taken, but copied.
            let copies = self.sol.is_copy(types[way.len()]) == Tri::Yes;
            if !copies {
                for (i, ty) in types.iter().enumerate().take(way.len()) {
                    if let TyKind::Adt(adt, _) = self.sol.ty.kind(*ty)
                        && self.sol.has_drop(adt)
                    {
                        way.truncate(i);
                        break;
                    }
                }
            }
        }
        Taken { local: place.local, way, by, kind }
    }

    // Choices.

    fn settle_late(&mut self) {
        let mut late = std::mem::take(&mut self.s.late);
        for item in late.drain(..) {
            match item {
                Late::Copy(late) => self.settle_copy(late),
                // Settled before, as types may follow from it.
                Late::Cast(_) => {}
                Late::Un(late) => self.settle_unary(late),
                Late::Bin(late) => self.settle_operator(late),
                Late::Assign(late) => self.settle_assign(late),
                Late::Call(late) => self.settle_closure_call(late),
                Late::Borrow(late) => self.settle_borrow(late),
            }
        }
        self.s.late = late;
    }

    fn settle_copy(&mut self, late: LateCopy) {
        let LateCopy { f, inst, ty } = late;
        if self.sol.is_copy(ty) == Tri::Yes {
            let inst = self.inst(f, inst);
            if let View::Move(place) = Operand::of_bits(inst.a).view() {
                inst.a = Operand::copy(place).bits()
            }
        }
    }

    fn settle_unary(&mut self, late: LateUn) {
        let LateUn { f, call, not, ty, callee, fact } = late;
        let ty = self.sol.ty.shallow(ty);
        let is_built_in = if not {
            self.sol.ty.is_int(ty) || self.sol.ty.kind(ty) == TyKind::Bool
        } else {
            self.sol.ty.is_int(ty) || self.sol.ty.is_float(ty)
        };
        if !is_built_in {
            return;
        }
        let list = self.inst(f, call).a as usize;
        let operand = self.s.out.lists[list];
        let flags = if not { Inst::NOT } else { Inst::NEGATE };
        let inst = self.inst(f, call);
        *inst = Inst { op: Op::Un, flags, n: 0, a: operand.bits(), b: 0, ..*inst };
        self.forget_call(callee, fact);
    }

    fn settle_operator(&mut self, late: LateBin) {
        let LateBin { f, call, op, lhs, rhs, callee, fact, sides } = late;
        if !self.built_in(op, lhs, rhs) {
            return;
        }
        let list = self.inst(f, call).a as usize;
        let mut ops = [self.s.out.lists[list], self.s.out.lists[list + 1]];
        if compares(op) {
            ops = [(ops[0], lhs), (ops[1], rhs)].map(|(op, ty)| self.not_borrowed(f, op, ty))
        }
        let [a, b] = ops;
        let n = if self.is_scalar(lhs) { 0 } else { Inst::OF_ADDRESSES };
        let inst = self.inst(f, call);
        *inst = Inst { op: Op::Bin, flags: op as u8, n, a: a.bits(), b: b.bits(), ..*inst };
        self.forget_call(callee, fact);
        for side in sides {
            self.forget_adjust(side)
        }
    }

    /// The value itself, of type `ty`, where a comparison has borrowed it.
    fn not_borrowed(&mut self, f: ClosureId, by_ref: Operand, ty: Ty) -> Operand {
        match by_ref.view() {
            View::Const(at) => match self.s.out.consts[at.index()].1 {
                Const::Ref(of) => Operand::constant(of),
                _ => unreachable!("a reference to a constant is written so"),
            },
            View::Value(borrow) if by_ref != Operand::NOTHING => {
                let inst = self.inst(f, borrow);
                *inst = Inst { op: Op::Use, flags: 0, ty, a: Operand::copy(PlaceId(inst.a)).bits(), ..*inst };
                by_ref
            }
            _ => by_ref,
        }
    }

    fn settle_assign(&mut self, late: LateAssign) {
        let LateAssign { f, borrow, call, op, lhs, rhs, place, callee, fact, side, order } = late;
        if !self.is_scalar(lhs) || !self.is_scalar(rhs) {
            return;
        }
        let list = self.inst(f, call).a as usize;
        let right = self.s.out.lists[list + 1];
        self.inst(f, borrow).op = Op::Nop;
        let inst = self.inst(f, call);
        *inst = Inst {
            op: Op::Bin,
            flags: op as u8,
            n: 0,
            ty: lhs,
            a: Operand::copy(place).bits(),
            b: right.bits(),
        };
        let store = self.inst(f, InstId::new(call.index() + 1));
        *store = Inst {
            op: Op::Store,
            flags: 0,
            n: 0,
            ty: lhs,
            a: place.0,
            b: Operand::result(Some(call)).bits(),
        };
        if let Some(done) = &mut self.s.done[f.index()] {
            swap(&mut done.moved, order)
        }
        self.forget_call(callee, fact);
        self.forget_adjust(side);
    }

    fn settle_closure_call(&mut self, late: LateCall) {
        let LateCall { f, borrow, callee, ty, fact, expr, over } = late;
        let kind = self.closure_of(ty).and_then(|id| self.sol.s.closures[id.index()].kind);
        let lang = self.sol.lang;
        let of = match kind {
            Some(ClosureKind::FnMut) => {
                self.for_writing(over);
                let by_ref = self.sol.ty.make_ref(true, ty);
                let inst = self.inst(f, borrow);
                (inst.flags, inst.ty) = (Borrow::Mut as u8, by_ref);
                lang.fn_mut
            }
            Some(ClosureKind::FnOnce) => {
                let copy = self.sol.is_copy(ty) == Tri::Yes;
                let inst = self.inst(f, borrow);
                let place = PlaceId(inst.a);
                *inst = Inst {
                    op: Op::Use,
                    flags: 0,
                    ty,
                    a: if copy {
                        Operand::copy(place)
                    } else {
                        Operand::moved(place)
                    }
                    .bits(),
                    ..*inst
                };
                lang.fn_once
            }
            _ => return,
        };
        let id = self.sol.trait_fn(of, 0);
        if let (Some(facts), Fact::Adjust(expr, n)) = (&mut self.facts, expr) {
            let list = &mut facts.exprs[expr.index()].2;
            if of == self.sol.lang.fn_mut {
                list[n as usize] = Adjust::RefMut
            } else {
                list.truncate(n as usize)
            }
        }
        if let Callee::Closure { of, .. } = &mut self.s.out.callees[callee.index()] {
            *of = id
        }
        if let Some(facts) = &mut self.facts
            && let Some(call) = fact.and_then(|fact| facts.calls.get_mut(fact.index()))
        {
            call.1 = id
        }
    }
    fn forget_adjust(&mut self, side: Fact) {
        if let (Some(facts), Fact::Adjust(expr, n)) = (&mut self.facts, side) {
            facts.exprs[expr.index()].2.truncate(n as usize)
        }
    }
    /// It is no call after all.
    fn forget_call(&mut self, callee: CalleeId, fact: Option<CallFact>) {
        self.sol.s.callees.retain(|(_, c)| *c != callee);
        self.sol.s.impls.retain(|(c, _)| *c != callee);
        if let Some(facts) = &mut self.facts
            && let Some(call) = fact.and_then(|fact| facts.calls.get_mut(fact.index()))
        {
            call.0.first.mark = Mark(1)
        }
    }

    /// Each type with a variable is replaced by the one it came to be, which all bodies share. Of nearly all
    /// instructions only the number is looked at.
    /// `hidden`: what is behind the opaque types that the body defines. Within it their values are of that type.
    /// Whether one has stayed open that nothing asked for. rustc: `WritebackCx::resolve`.
    fn close_types(&mut self, hidden: &[(Ty, Ty)]) -> bool {
        let mut is_open = false;
        // BACK: one look at each instruction, as an open type stands in it by its own number. The solver keeps with a
        // type what it came to be.
        let ty = &mut self.sol.ty;
        let mut close = |of: &mut Ty| *of = ty.finished(*of, hidden, &mut is_open);
        for done in self.s.done.iter_mut().flatten() {
            for inst in &mut done.code.insts {
                close(&mut inst.ty)
            }
            done.code.signature.iter_mut().chain(&mut done.code.ty).for_each(&mut close)
        }
        for done in self.s.done.iter_mut().flatten() {
            for (_, tell) in &mut done.telling.list {
                if let Tell::Typed(_, ty)
                | Tell::Valued(_, ty)
                | Tell::ValuedAt(_, ty)
                | Tell::Stated(ty)
                | Tell::Result(ty)
                | Tell::Named(_, _, ty) = tell
                {
                    close(ty)
                }
            }
        }
        for local in &mut self.s.out.locals {
            close(&mut local.ty)
        }
        for (of, _) in &mut self.s.out.consts {
            close(of)
        }
        if let Some(facts) = &mut self.facts {
            for e in &mut facts.exprs {
                close(&mut e.1)
            }
            for b in &mut facts.binds {
                close(&mut b.1)
            }
            for c in &mut facts.calls {
                for of in &mut c.2 {
                    close(of)
                }
            }
        }
        for (opaque, ty) in hidden {
            if let TyKind::Opaque(id, _) = self.sol.ty.raw(*opaque) {
                self.s.out.hidden.push((id, *ty))
            }
        }
        // Type arguments go with the body, in one list.
        for n in 0..self.s.out.callees.len() {
            self.s.out.callees[n] = match self.s.out.callees[n] {
                Callee::Fn { id, args, by } => Callee::Fn { id, args: self.close_args(args, hidden, &mut is_open), by },
                Callee::Closure { of, args } => {
                    Callee::Closure { of, args: self.close_args(args, hidden, &mut is_open) }
                }
                Callee::Value => Callee::Value,
            };
        }
        for n in 0..self.s.out.consts.len() {
            use crate::code::Const::{Call, Item};
            if let Item(_, tys) | Call { args: tys, .. } = self.s.out.consts[n].1 {
                let closed = self.close_args(tys, hidden, &mut is_open);
                if let Item(_, tys) | Call { args: tys, .. } = &mut self.s.out.consts[n].1 {
                    *tys = closed
                }
            }
        }
        is_open
    }
    /// The place in the text of a type that has stayed open.
    fn open_type(&self) -> u32 {
        let is_open = |ty: Ty| ty.is_local() && self.sol.ty.a.terms.has(ty, Flags::VAR);
        let local = self.s.out.locals.iter().find(|local| is_open(local.ty) && local.name.is_some());
        let in_code = || {
            let codes = self.s.done.iter().flatten().map(|done| &done.code);
            let mut insts = codes.flat_map(|code| code.insts.iter().zip(&code.at));
            let has_open = |args: Tys| self.s.out.types(args).iter().any(|ty| is_open(*ty));
            let is_it = |inst: &Inst| {
                let mut found = is_open(inst.ty);
                if inst.op == Op::Call
                    && let Callee::Fn { args, .. } | Callee::Closure { args, .. } = self.s.out.callees[inst.b as usize]
                {
                    found |= has_open(args)
                }
                self.s.out.each_operand(inst, |op| {
                    if let View::Const(at) = op.view() {
                        let (ty, value) = &self.s.out.consts[at.index()];
                        let args = match value {
                            crate::code::Const::Item(_, args) | crate::code::Const::Call { args, .. } => Some(*args),
                            _ => None,
                        };
                        found |= is_open(*ty) || args.is_some_and(has_open)
                    }
                });
                found
            };
            insts.find(|(inst, _)| is_it(inst)).map(|(_, at)| self.place_of(*at))
        };
        local.map(|local| local.at).or_else(in_code).unwrap_or(0)
    }
    /// Fills `Code::ways`.
    fn tell_ways(&mut self) {
        let mut found = Vec::new();
        for done in self.s.done.iter().flatten() {
            for inst in &done.code.insts {
                match inst.op {
                    Op::Store => found.push(PlaceId(inst.a)),
                    Op::Borrow if !matches!(Borrow::of_byte(inst.flags), Some(Borrow::Shared | Borrow::RawConst)) => {
                        found.push(PlaceId(inst.a))
                    }
                    _ => {}
                }
                self.s.out.each_operand(inst, |op| {
                    if let View::Move(place) = op.view()
                        && op != Operand::NOTHING
                    {
                        found.push(place)
                    }
                });
            }
            found.extend(done.code.captures.iter().filter(|c| c.by != By::Ref).map(|c| c.place));
        }
        // For parts of arrays, how long they are: also where they are only read.
        let is_sub = |place: &&Place| {
            place.len > 0 && matches!(self.s.out.projs[(place.from + place.len - 1) as usize], Proj::Sub { .. })
        };
        let subs = self.s.out.places.iter().enumerate().filter(|(_, place)| is_sub(place));
        found.extend(subs.map(|(n, _)| PlaceId::new(n)));
        found.retain(|place| self.s.out.places[place.index()].len > 0);
        found.sort_unstable();
        found.dedup();
        for id in found {
            let place = self.s.out.places[id.index()];
            let steps = self.s.out.steps.len() as u32;
            let mut of = self.s.out.locals[place.local.index()].ty;
            for step in 0..place.len {
                let proj = self.s.out.projs[(place.from + step) as usize];
                let holds = self.s.holds[place.local.index()].view();
                let from = match (self.sol.ty.kind(of), holds) {
                    (TyKind::Ref { .. }, View::Const(at))
                        if step == 0
                            && let Some(mutable) = self.static_at(at) =>
                    {
                        Within::Static { mutable }
                    }
                    (TyKind::Ref { mutable: false, .. }, _) => Within::Shared,
                    (TyKind::Ref { mutable: true, .. }, _) => Within::Unique,
                    (TyKind::Ptr { mutable, .. }, _) => Within::Raw { mutable },
                    (TyKind::Array(..), _) => Within::Array,
                    (TyKind::Slice(_), _) => Within::Slice,
                    (TyKind::Adt(..), _) if proj == Proj::Deref => Within::Box,
                    (TyKind::Adt(adt, _), _) if self.sol.has_drop(adt) => Within::HasDrop,
                    (TyKind::Adt(adt, _), _) if self.sol.adt(adt).is_union => Within::Union,
                    _ => Within::Plain,
                };
                let ty = self.sol.ty.closed(of);
                self.s.out.steps.push(Step { from, of: ty });
                if step + 1 < place.len {
                    of = self.proj_ty(of, proj)
                }
            }
            self.sol.s.fresh.clear();
            self.s.out.ways.push(Way { place: id, steps })
        }
    }
    /// Is this constant the address of a static, and may that be changed?
    pub fn static_at(&mut self, at: ConstIx) -> Option<bool> {
        let Const::Item(id, _) = self.s.out.consts[at.index()].1 else {
            return None;
        };
        let item = self.sol.const_(id);
        item.is_static.then_some(item.is_mut)
    }
    fn close_args(&mut self, args: Tys, hidden: &[(Ty, Ty)], is_open: &mut bool) -> Tys {
        let at = self.s.out.tys.len() as u32;
        for i in 0..args.len {
            let ty = self.sol.ty.item(args, i);
            let ty = self.sol.ty.finished(ty, hidden, is_open);
            // A bound with a `for<..>` was opened with lifetimes of this body.
            let ty = if ty.is_local() {
                self.sol.ty.a.terms.erase(ty)
            } else {
                ty
            };
            self.s.out.tys.push(ty);
        }
        Tys { at: TysAt::List(at), len: args.len }
    }
}

fn stronger(a: By, b: By) -> By {
    let rank = |by| match by {
        By::Ref => 0,
        By::Mut => 1,
        By::Move => 2,
    };
    if rank(a) >= rank(b) {
        a
    } else {
        b
    }
}
