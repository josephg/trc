//! The end of a body: what was told late is filled in, in rustc's order. Goes through the lists of what stayed open,
//! never through tokens or all instructions.

use crate::check::*;
use crate::coerce::Adj;
use crate::emit::*;
use crate::infer::State;
use crate::sem::compares;
use crate::solve::{Tri, What};
use common::code::*;
use common::facts::Adjust;
use common::token::Mark;
use common::types::{IntTy, Ty, TyKind};

impl Check<'_, '_> {
    pub fn finish(mut self) -> (Checked, Counts) {
        let mut counts = Counts {
            bodies: 1, tokens: self.world.body(self.body).toks.len() as u64, late: self.s.late.len() as u64, jumps: self.jumps.into(), skipped: self.skipped.into(),
            obligations: self.sol.s.obs.len() as u64, open_types: self.sol.ty.s.vars.len() as u64, own_types: self.sol.ty.s.own.kinds.len() as u64, ..Counts::default()
        };
        for (ty, tok) in std::mem::take(&mut self.s.repeats) {
            let args = self.sol.ty.make_list(&[ty]);
            self.sol.register(What::Trait(self.world.lang.copy, args), tok, None);
        }
        self.sol.settle();
        self.fall_back();
        self.sol.settle();
        self.check_casts();
        self.sol.settle();
        let wrong = !self.s.errors.is_empty() || !self.sol.s.errors.is_empty();
        self.settle_closures(wrong);
        self.sol.queue_left();
        self.sol.settle();
        self.fall_back();
        self.sol.settle();
        for (code, at) in std::mem::take(&mut self.sol.s.errors) { self.error_at(code, at) }
        if self.s.errors.is_empty() { self.never_told() }
        if self.s.errors.is_empty() {
            for Exhaust { pats, ty, tok, code } in std::mem::take(&mut self.s.exhaust) {
                // BACK: whether patterns cover all is asked at the end, as rustc is silent about it after any error.
                if !self.is_covered(&pats, ty) { self.error_at(code, tok) }
            }
        }
        counts.woken = self.sol.s.woken.into();
        if !self.s.errors.is_empty() {
            let errors = std::mem::take(&mut self.s.errors).into_iter().map(|(code, at)| Error { code, at }).collect();
            return (Checked { code: None, errors, deps: self.sol.s.asked.list() }, counts);
        }
        self.settle_late();
        // BACK: the impl that a call goes to was found later than the call was written.
        for (callee, id) in std::mem::take(&mut self.sol.s.by) {
            if let Callee::Fn { by, .. } = &mut self.s.out.callees[callee as usize] { *by = Some(id) }
        }
        (counts.drops, counts.flags) = self.settle_drops();
        self.close_types();
        let mut fns = Vec::with_capacity(self.s.done.len());
        for id in 0..self.s.done.len() {
            let done = self.s.done[id].take().expect("every function that was begun has ended");
            // The lists stay here for the next body; what goes out has the size it needs.
            let mut code = done.code.clone();
            let pieces: Vec<_> = done.moved.iter().map(|m| (m.at, m.from, m.to)).collect();
            code.order = crate::drops::in_order(code.insts.len() as u32, &pieces);
            counts.insts += code.insts.len() as u64;
            counts.events += done.events.len() as u64;
            counts.moved += done.moved.len() as u64;
            fns.push(code);
            self.s.give_back(done);
        }
        let code = Code { fns, types: self.sol.ty.s.own.clone(), ..self.s.out.clone() };
        (Checked { code: Some(code), errors: Vec::new(), deps: self.sol.s.asked.list() }, counts)
    }

    /// Integers of which nothing was told are `i32`; what only a `!` came to is `!`.
    fn fall_back(&mut self) {
        let i32_ty = self.sol.ty.int(IntTy::I32);
        // After an error nothing is guessed, as wrong guesses would only give more of them.
        let wrong = !self.s.errors.is_empty() || !self.sol.s.errors.is_empty();
        let error = self.sol.ty.error();
        for n in 0..self.sol.ty.s.vars.len() {
            let var = self.sol.ty.s.vars[n];
            match var.state {
                State::Open { .. } if wrong => { self.sol.ty.unify(var.entry, error); }
                State::Open { int: true, .. } => { self.sol.ty.unify(var.entry, i32_ty); }
                State::Open { never: true, .. } => { self.sol.ty.unify(var.entry, self.sol.ty.plain.never); }
                _ => {}
            }
        }
    }

    /// The first type that nothing told; rustc speaks of one only.
    fn never_told(&mut self) {
        let lang = &self.world.lang;
        let left = self.sol.left().map(|ob| (ob.what, ob.tok)).next();
        let open = |this: &Self| {
            let locals = this.s.out.locals.iter().filter(|l| l.name.is_some()).find_map(|l| this.sol.ty.first_open(l.ty));
            locals.or_else(|| (0..this.sol.ty.s.vars.len()).find(|n| matches!(this.sol.ty.s.vars[*n].state, State::Open { .. })).map(|n| n as u32))
        };
        match left {
            Some((What::Trait(of, args), tok)) => {
                let is_open = self.sol.ty.is_open(self.sol.ty.item(args, 0));
                let code = if of == lang.default && is_open { 790 } else if is_open { 282 } else { 283 };
                self.error_at(code, tok);
            }
            Some((What::Assoc(..), tok)) => self.error_at(284, tok),
            None => if let Some(n) = open(self) {
                // A type that nothing in the output has is no harm.
                let used = self.s.out.locals.iter().any(|l| self.sol.ty.has_open(l.ty)) || self.s.out.callees.iter().any(|c| matches!(c, Callee::Fn { args, .. } if self.sol.ty.list(*args).iter().any(|ty| self.sol.ty.has_open(*ty)))) || self.s.out.consts.iter().any(|c| self.sol.ty.has_open(c.0));
                if used { self.error_at(282, self.sol.ty.s.vars[n as usize].tok) }
            },
        }
    }

    fn check_casts(&mut self) {
        for (code, at) in std::mem::take(&mut self.s.bad_casts) { self.error_at(code, at) }
        let mut late = std::mem::take(&mut self.s.late);
        for item in &mut late {
            let Late::Cast { f, inst, val, to, tok } = item else { continue };
            let from = self.sol.ty.shallow(val.ty);
            let to = self.sol.ty.shallow(*to);
            if self.sol.ty.has_error(from) || self.sol.ty.has_error(to) { continue }
            if self.is_scalar(from) && from != to {
                match self.bad_cast(from, to) {
                    Some(code) => self.error_at(code, *tok),
                    None => if *inst != DEAD { self.inst(*f, *inst).op = Op::Cast },
                }
                continue;
            }
            match self.sol.coerce(from, to) {
                Some(Adj { last: Some(last), derefs, .. }) if derefs <= 1 => if *inst != DEAD {
                    let inst = self.inst(*f, *inst);
                    (inst.op, inst.flags) = (Op::Coerce, last as u8);
                },
                Some(Adj { derefs, .. }) if derefs <= 1 => {}
                _ => self.error_at(605, *tok),
            }
            self.sol.flush(*tok);
        }
        self.s.late = late;
    }
    fn inst(&mut self, f: u32, inst: u32) -> &mut Inst {
        &mut self.s.done[f as usize].as_mut().expect("it has ended").code.insts[inst as usize]
    }

    // Closures.

    fn settle_closures(&mut self, wrong: bool) {
        for id in std::mem::take(&mut self.s.ended) {
            // BACK: what a closure takes hangs on copy or move, so on all types.
            let kind = self.captures(id);
            let sig = &mut self.sol.s.closures[id as usize];
            let kind = *sig.kind.get_or_insert(kind);
            if let Some(done) = &mut self.s.done[id as usize] {
                done.code.kind = Some(kind);
                let (params, ret) = (sig.params, sig.ret);
                let mut signature = match self.sol.ty.kind(params) { TyKind::Tuple(tys) => self.sol.ty.list(tys).to_vec(), _ => Vec::new() };
                signature.push(ret);
                done.code.signature = signature;
            }
        }
        if !wrong {
            for (id, wanted, tok) in std::mem::take(&mut self.sol.s.kinds) {
                if self.sol.s.closures[id as usize].kind.is_some_and(|kind| kind as u8 > wanted as u8) { self.error_at(525, tok) }
            }
        }
    }

    fn place_types(&mut self, place: Place) -> Vec<Ty> {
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
    fn captures(&mut self, id: u32) -> ClosureKind {
        let Some(mut done) = self.s.done[id as usize].take() else { return ClosureKind::Fn };
        let mut kind = ClosureKind::Fn;
        // By variable, in the order in which they are named; within one, places of which none is part of another.
        let mut found: Vec<(LocalId, Vec<(Vec<Proj>, By)>)> = done.mentions.iter().map(|local| (*local, Vec::new())).collect();
        for Use { place, how } in &done.uses {
            let place = self.s.out.places[place.index()];
            let types = self.place_types(place);
            let mut way = self.s.out.projs[place.from as usize..][..place.len as usize].to_vec();
            let mut by = match *how {
                How::Read | How::Capture(By::Ref) => By::Ref,
                How::Mut | How::Capture(By::Mut) => By::Mut,
                How::Capture(By::Move) => if self.sol.is_copy(types[way.len()]) == Tri::Yes { By::Ref } else { By::Move },
                How::Value(ty) => if self.sol.is_copy(ty) == Tri::Yes { By::Ref } else { By::Move },
                How::Call(ty) => match self.closure_of(ty).and_then(|id| self.sol.s.closures[id as usize].kind) {
                    Some(ClosureKind::FnMut) => By::Mut,
                    Some(ClosureKind::FnOnce) => if self.sol.is_copy(ty) == Tri::Yes { By::Ref } else { By::Move },
                    _ => By::Ref,
                },
            };
            // An element is not taken alone: all of the array is.
            if let Some(at) = way.iter().position(|p| matches!(p, Proj::Index(_) | Proj::At { .. } | Proj::Sub { .. })) { way.truncate(at) }
            // Behind a shared reference, parts make no difference.
            if let Some(at) = way.iter().rposition(|p| *p == Proj::Deref) && matches!(self.sol.ty.kind(types[at]), TyKind::Ref { mutable: false, .. }) { way.truncate(at + 1) }
            match by {
                By::Move => kind = ClosureKind::FnOnce,
                By::Mut => if kind == ClosureKind::Fn { kind = ClosureKind::FnMut },
                By::Ref => {}
            }
            if done.is_move { by = By::Move }
            if by == By::Move {
                if let Some(at) = way.iter().position(|p| *p == Proj::Deref) { way.truncate(at) }
                // Out of what has a `Drop` of its own nothing can be taken, but copied.
                let copies = self.sol.is_copy(types[way.len()]) == Tri::Yes;
                if !copies { for (i, ty) in types.iter().enumerate().take(way.len()) {
                    if let TyKind::Adt(adt, _) = self.sol.ty.kind(*ty) && self.sol.has_drop(adt) {
                        way.truncate(i);
                        break;
                    }
                } }
            }
            let slot = match found.iter().position(|(local, _)| *local == place.local) {
                Some(at) => at,
                None => {
                    found.push((place.local, Vec::new()));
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
                if part { by = stronger(by, *has) }
                !part
            });
            list.push((way, by));
        }
        let mut captures = Vec::new();
        let mut holds = Vec::new();
        for (local, mut list) in found {
            list.sort_by(|(a, _), (b, _)| {
                a.iter().zip(b).find_map(|(a, b)| match (a, b) {
                    (Proj::Field { field: x, .. }, Proj::Field { field: y, .. }) if x != y => Some(x.cmp(y)),
                    _ => None,
                }).unwrap_or(std::cmp::Ordering::Equal)
            });
            for (way, by) in list {
                let from = self.s.out.projs.len() as u32;
                self.s.out.projs.extend_from_slice(&way);
                let place = Place { local, from, len: way.len() as u32 };
                self.s.out.places.push(place);
                let ty = *self.place_types(place).last().expect("one at least");
                holds.push(match by { By::Move => ty, by => self.sol.ty.make_ref(by == By::Mut, ty) });
                let place = PlaceId::new(self.s.out.places.len() - 1);
                captures.push(Capture { place, by });
                // For the function around, the closure's making is a use.
                if self.s.out.locals[local.index()].owner.0 != done.parent && let Some(parent) = &mut self.s.done[done.parent as usize] {
                    parent.uses.push(Use { place, how: How::Capture(by) });
                }
            }
        }
        // A closure that would hold itself has no type.
        if holds.iter().any(|ty| self.has_closure(*ty, id)) { self.error_at(308, self.sol.s.closures[id as usize].tok) }
        self.sol.s.closures[id as usize].holds = Some(holds);
        done.code.captures = captures;
        self.s.done[id as usize] = Some(done);
        kind
    }

    fn has_closure(&self, ty: Ty, id: u32) -> bool {
        let kind = self.sol.ty.kind(ty);
        let mut found = kind == TyKind::Closure(ClosureId(id));
        if !found { self.sol.ty.each_part(kind, &mut |part| found |= self.has_closure(part, id)) }
        found
    }

    // Choices.

    fn settle_late(&mut self) {
        for item in std::mem::take(&mut self.s.late) {
            match item {
                Late::Copy { f, inst, ty } => if self.sol.is_copy(ty) == Tri::Yes {
                    let inst = self.inst(f, inst);
                    if let View::Move(place) = Operand::of_bits(inst.a).view() { inst.a = Operand::copy(place).bits() }
                },
                Late::Cast { .. } => {}
                Late::Bin { f, call, op, lhs, rhs, borrows, callee, fact, sides } => {
                    if !self.is_scalar(lhs) || !self.is_scalar(rhs) { continue }
                    let list = self.inst(f, call).a as usize;
                    let (a, b) = (self.s.out.lists[list], self.s.out.lists[list + 1]);
                    if let Some((x, y)) = borrows && compares(op) {
                        for (inst, ty) in [(x, lhs), (y, rhs)] {
                            let inst = self.inst(f, inst);
                            *inst = Inst { op: Op::Use, flags: 0, ty, a: Operand::copy(PlaceId(inst.a)).bits(), ..*inst };
                        }
                    }
                    let inst = self.inst(f, call);
                    *inst = Inst { op: Op::Bin, flags: op as u8, n: 0, a: a.bits(), b: b.bits(), ..*inst };
                    self.forget_call(callee, fact);
                    for side in sides { self.forget_adjust(side) }
                }
                Late::Assign { f, borrow, call, op, lhs, rhs, place, callee, fact, side, order } => {
                    if !self.is_scalar(lhs) || !self.is_scalar(rhs) { continue }
                    let list = self.inst(f, call).a as usize;
                    let right = self.s.out.lists[list + 1];
                    self.inst(f, borrow).op = Op::Nop;
                    let inst = self.inst(f, call);
                    *inst = Inst { op: Op::Bin, flags: op as u8, n: 0, ty: lhs, a: Operand::copy(place).bits(), b: right.bits() };
                    let store = self.inst(f, call + 1);
                    *store = Inst { op: Op::Store, flags: 0, n: 0, ty: lhs, a: place.0, b: Operand::value(call as usize).bits() };
                    if let (Some((at, from, to, head)), Some(done)) = (order, &mut self.s.done[f as usize]) { swap(&mut done.code, &mut done.moved, at, from, to, head) }
                    self.forget_call(callee, fact);
                    self.forget_adjust(side);
                }
                Late::Call { f, borrow, callee, ty, fact, expr } => {
                    let kind = self.closure_of(ty).and_then(|id| self.sol.s.closures[id as usize].kind);
                    let lang = &self.world.lang;
                    let of = match kind {
                        Some(ClosureKind::FnMut) => {
                            let by_ref = self.sol.ty.make_ref(true, ty);
                            let inst = self.inst(f, borrow);
                            (inst.flags, inst.ty) = (Borrow::Mut as u8, by_ref);
                            lang.fn_mut
                        }
                        Some(ClosureKind::FnOnce) => {
                            let copy = self.sol.is_copy(ty) == Tri::Yes;
                            let inst = self.inst(f, borrow);
                            let place = PlaceId(inst.a);
                            *inst = Inst { op: Op::Use, flags: 0, ty, a: if copy { Operand::copy(place) } else { Operand::moved(place) }.bits(), ..*inst };
                            lang.fn_once
                        }
                        _ => continue,
                    };
                    let id = self.sol.trait_(of).fns[0];
                    if let (Some(facts), Fact::Adjust(expr, n)) = (&mut self.facts, expr) {
                        let list = &mut facts.exprs[expr as usize].2;
                        if of == self.world.lang.fn_mut { list[n as usize] = Adjust::RefMut } else { list.truncate(n as usize) }
                    }
                    if let Callee::Closure { of, .. } = &mut self.s.out.callees[callee as usize] { *of = id }
                    if let Some(facts) = &mut self.facts && let Some(call) = facts.calls.get_mut(fact as usize) { call.1 = id }
                }
            }
        }
    }
    fn forget_adjust(&mut self, side: Fact) {
        if let (Some(facts), Fact::Adjust(expr, n)) = (&mut self.facts, side) { facts.exprs[expr as usize].2.truncate(n as usize) }
    }
    /// It is no call after all.
    fn forget_call(&mut self, callee: u32, fact: u32) {
        self.sol.s.by.retain(|(c, _)| *c != callee);
        if let Some(facts) = &mut self.facts && let Some(call) = facts.calls.get_mut(fact as usize) { call.0.first.mark = Mark(1) }
    }

    /// Overwrites each variable with what it is, so every type that names it is right.
    fn close_types(&mut self) {
        for n in 0..self.sol.ty.s.vars.len() {
            let entry = self.sol.ty.s.vars[n].entry;
            let is = self.sol.ty.shallow(entry);
            let kind = match self.sol.ty.raw(is) {
                TyKind::Var(_) => TyKind::Error,
                kind => kind,
            };
            let at = entry.index() - self.world.types().len();
            // BACK: one entry of the table for each open type, not one for each instruction.
            self.sol.ty.s.own.kinds[at] = kind;
        }
    }
}

fn stronger(a: By, b: By) -> By {
    let rank = |by| match by { By::Ref => 0, By::Mut => 1, By::Move => 2 };
    if rank(a) >= rank(b) { a } else { b }
}
