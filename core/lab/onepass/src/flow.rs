//! Branches, loops, closures and `let`: the pieces of code and what holds at each. The grammar is in `walk.rs`.

use crate::check::*;
use crate::emit::*;
use crate::pat::{Retry, When};
use crate::solve::{ClosureSig, Tri, What};
use common::code::*;
use common::code::Const;
use common::facts::Span;
use common::token::{Symbol, Tok};
use common::types::{Ty, TyKind, Tys};
use common::world::*;

/// A condition with its ways out: each label, and how much was scheduled there since the condition began.
pub struct Cond { fails: Vec<(LabelId, u32)>, names: u32 }

pub struct Match { pub ty: Ty, pl: Pl, pub want: Want, merge: Merge, variant: Option<u32>, next: Option<LabelId>, pats: Vec<u32>, all_diverge: bool, outer: bool, tok: u32 }
pub struct Arm { pat: u32, retry: Option<Retry>, fail: LabelId }

pub struct LetElse { pat: u32, pl: Pl, on: LabelId, names: Vec<(Tok, LocalId)> }

/// The elements of an array, which become one type.
pub struct Elements { to: Ty, now: Option<Ty>, plain: bool, count: u32, ends: Vec<(u32, u32)>, facts: Vec<u32>, failed: bool, pub own: bool }

pub struct Struct { pub ty: Ty, args: Tys, adt: AdtId, variant: u32, fields: Vec<u32>, wrong: bool }

impl Check<'_, '_> {
    // `let`.

    /// `let x;`
    pub fn let_nothing(&mut self, pat: u32, declared: Option<Ty>) {
        let ty = declared.unwrap_or_else(|| self.sol.ty.var());
        self.type_pattern(pat, ty);
        for (_, local) in self.pattern_names(pat) {
            if self.sol.drops(ty) != Tri::No { self.schedule(local, false, NONE) }
        }
    }
    pub fn pattern_names(&self, pat: u32) -> Vec<(Tok, LocalId)> {
        let mut names = Vec::new();
        self.names_of(pat, &mut names);
        names
    }

    /// `let pat = val;` The scope of its temporaries is open, and is closed here.
    pub fn let_value(&mut self, pat: u32, val: Val, hold: u32) {
        let locals = if let crate::pat::Pat::Bind { by_ref: None, sub: NONE, .. } = self.s.pats[pat as usize].pat {
            // A name, as nearly always: no tree is looked at again.
            self.type_pattern(pat, val.ty);
            let crate::pat::Pat::Bind { local, .. } = self.s.pats[pat as usize].pat else { unreachable!("it was one") };
            self.store_new(local, val);
            vec![local]
        } else {
            let is_wild = matches!(self.s.pats[pat as usize].pat, crate::pat::Pat::Wild);
            if is_wild && let Is::Op(_) = val.is { self.discard(val); }
            else {
                let pl = if is_wild { if let Is::Place(pl) = val.is { pl } else { self.place(val, hold) } } else { self.place(val, hold) };
                let from = self.s.f.sched.len();
                self.bind_sure(pat, Val { is: Is::Place(pl), ..val });
                self.take_out(from);
            }
            self.pattern_names(pat).into_iter().map(|(_, local)| local).collect()
        };
        self.close_scope();
        self.schedule_all(locals);
    }
    /// Variables were scheduled in the scope of a statement; they belong to the block.
    fn take_out(&mut self, from: usize) {
        while self.s.f.sched.len() > from { self.unschedule() }
    }
    pub fn schedule_all(&mut self, locals: Vec<LocalId>) {
        for local in locals {
            if self.sol.drops(self.s.out.locals[local.index()].ty) != Tri::No { self.schedule(local, true, NONE) }
        }
    }

    pub fn let_test(&mut self, pat: u32, val: Val, hold: u32) -> LetElse {
        let names = self.names_len();
        let pl = self.place(val, hold);
        let mark = self.s.f.marks.last().copied().unwrap_or(0);
        self.type_pattern(pat, val.ty);
        // The names are not there in the `else`.
        let bound = self.pattern_names(pat);
        self.forget_names(names);
        let fail = self.label();
        let on = self.label();
        self.test(pat, pl, &mut { fail }, &mut None, None);
        self.goto(on);
        self.put(fail);
        self.drop_to(mark, true);
        LetElse { pat, pl, on, names: bound }
    }
    pub fn let_bind(&mut self, l: LetElse) {
        // Whatever the `else` leaves is not there on the way on.
        self.s.f.live = false;
        self.put(l.on);
        let from = self.s.f.sched.len();
        self.bind(l.pat, l.pl, When::All);
        self.take_out(from);
        self.close_scope();
        self.schedule_all(l.names.iter().map(|n| n.1).collect());
        for (tok, local) in l.names { self.declare(tok, local) }
    }

    // Conditions.

    pub fn open_cond(&mut self) -> Cond {
        self.open_scope();
        Cond { fails: Vec::new(), names: self.names_len() }
    }
    fn fail_label(&mut self, c: &mut Cond) -> LabelId {
        let len = self.s.f.sched.len() as u32 - self.s.f.marks.last().copied().unwrap_or(0);
        if let Some((label, at)) = c.fails.last() && *at == len { return *label }
        let label = self.label();
        c.fails.push((label, len));
        label
    }
    /// The scope of the operand's temporaries is open, and is closed here.
    pub fn cond_bool(&mut self, c: &mut Cond, val: Val) {
        let bool = self.sol.ty.plain.bool;
        let val = self.fit(val, bool, false);
        let mark = self.s.f.marks.last().copied().unwrap_or(0) as usize;
        let val = self.block_value(Some(val), Want::None, mark, val.first);
        self.close_scope();
        let op = self.use_val(val);
        let fail = self.fail_label(c);
        self.unless(op, fail);
    }
    pub fn cond_let(&mut self, c: &mut Cond, pat: u32, val: Val) {
        let pl = self.place(val, NONE);
        self.type_pattern(pat, val.ty);
        let fail = self.fail_label(c);
        self.test(pat, pl, &mut { fail }, &mut None, None);
        self.bind(pat, pl, When::All);
    }
    /// The guarded piece is read: it goes to `end`, and what comes next is for when the condition does not hold.
    pub fn close_cond(&mut self, c: Cond, end: LabelId) {
        self.forget_names(c.names);
        let mark = self.s.f.marks.last().copied().unwrap_or(0);
        self.drop_to(mark, true);
        self.goto(end);
        for (label, len) in c.fails.into_iter().rev() {
            self.drop_to(mark + len, false);
            self.put(label);
        }
        self.close_scope();
    }
    pub fn no_else(&mut self, m: &mut Merge, first: u32) {
        let unit = self.sol.ty.plain.unit;
        match m.now {
            Some(ty) if self.sol.ty.has_error(ty) => {}
            Some(ty) => if !self.sol.ty.try_unify(ty, unit) {
                self.error(317, first);
                m.now = Some(self.sol.ty.error());
            },
            None => m.now = Some(unit),
        }
    }

    // `match`.

    /// `None`: there are no arms, so nothing comes back from here.
    pub fn match_begin(&mut self, scrut: Val, want: Want, empty: bool) -> Option<Match> {
        let ty = self.settle_if_open(scrut.ty);
        let outer = self.s.f.diverges;
        let tok = self.s.tape.tok(scrut.first).at;
        let pl = self.place(scrut, NONE);
        if empty {
            let place = self.place_id(pl);
            self.note_use(pl, place, How::Read);
            self.s.exhaust.push(Exhaust { pats: Vec::new(), ty, tok, code: 4 });
            self.emit(Op::Unreachable, 0, 0, self.sol.ty.plain.never, 0, 0);
            self.s.f.live = false;
            self.s.f.diverges = true;
            return None;
        }
        let want = match self.wanted(want) { Some(ty) if self.sol.ty.shallow(ty) != self.sol.ty.plain.unit || self.sol.ty.has_error(ty) => Want::Is(ty), _ => Want::None };
        let to = match want { Want::Is(ty) => ty, _ => self.sol.ty.var() };
        let merge = self.merge(to);
        Some(Match { ty, pl, want, merge, variant: None, next: None, pats: Vec::new(), all_diverge: true, outer, tok })
    }
    pub fn arm_pattern(&mut self, m: &mut Match, pat: u32) { self.type_pattern(pat, m.ty) }
    pub fn declare_names(&mut self, pat: u32) {
        for (tok, local) in self.pattern_names(pat) { self.declare(tok, local) }
    }
    pub fn arm_begin(&mut self, m: &mut Match, pat: u32, guarded: bool) -> Arm {
        if let Some(next) = m.next.take() { self.put(next) }
        let next = self.label();
        m.next = Some(next);
        if !guarded { m.pats.push(pat) }
        self.open_scope();
        let mut retry = guarded.then(Retry::default);
        let mut variant = m.variant;
        let mut fail = next;
        self.test(pat, m.pl, &mut fail, &mut variant, retry.as_mut());
        // Only a value that all later arms come past may be used by them.
        if self.s.pats[pat as usize].derefs == 0 || m.variant.is_none() { m.variant = variant }
        if guarded { self.bind(pat, m.pl, When::Guard) }
        self.s.f.diverges = false;
        Arm { pat, retry, fail }
    }
    /// The scope of the guard's temporaries.
    pub fn guard_begin(&mut self, _: &mut Arm) { self.open_scope() }
    pub fn guard_end(&mut self, a: &mut Arm, val: Val) {
        let bool = self.sol.ty.plain.bool;
        let val = self.fit(val, bool, false);
        let mark = self.s.f.marks.last().copied().unwrap_or(0) as usize;
        let val = self.block_value(Some(val), Want::None, mark, val.first);
        self.close_scope();
        self.s.alias.clear();
        let op = self.use_val(val);
        self.unless(op, a.fail);
        self.s.f.diverges = false;
    }
    pub fn arm_body(&mut self, m: &Match, a: &mut Arm) {
        self.bind(a.pat, m.pl, if a.retry.is_some() { When::After } else { When::All });
    }
    pub fn arm_end(&mut self, m: &mut Match, a: Arm, val: Val) {
        self.merge_value(&mut m.merge, val);
        self.close_scope();
        m.all_diverge &= self.s.f.diverges;
        self.s.f.diverges = false;
        self.goto(m.merge.end);
        if let Some(retry) = a.retry { self.try_again(retry) }
    }
    pub fn match_done(&mut self, mut m: Match) -> Val {
        if let Some(next) = m.next.take() {
            self.put(next);
            self.emit(Op::Unreachable, 0, 0, self.sol.ty.plain.never, 0, 0);
            self.s.f.live = false;
        }
        self.s.exhaust.push(Exhaust { pats: m.pats, ty: m.ty, tok: m.tok, code: 4 });
        let val = self.merge_done(m.merge);
        self.s.f.diverges = m.outer || m.all_diverge;
        val
    }

    // Loops.

    fn push_break(&mut self, name: Option<Symbol>, end: LabelId, next: Option<LabelId>, merge: Option<Merge>) {
        self.s.f.breaks.push(Breakable { name, end, next, merge, is_loop: next.is_some(), broken: false, way_out: None });
    }
    /// `value`: what is wanted of a `loop`; `None` for `while`.
    pub fn begin_loop(&mut self, name: Option<Symbol>, value: Option<Want>) {
        let merge = value.map(|want| self.arms(want).0);
        let end = match &merge { Some(m) => m.end, None => self.label() };
        let next = self.loop_head();
        self.push_break(name, end, Some(next), merge);
    }
    pub fn end_loop(&mut self, outer: bool) -> Val {
        let b = self.s.f.breaks.pop().expect("it was begun");
        self.goto(b.next.expect("of a loop"));
        self.s.f.diverges = outer;
        let m = b.merge.expect("of `loop`");
        if !b.broken { return Val { ty: self.sol.ty.plain.never, ..self.merge_done(m) } }
        self.merge_done(m)
    }
    pub fn end_while(&mut self, c: Cond, outer: bool) -> Val {
        let b = self.s.f.breaks.pop().expect("it was begun");
        self.close_cond(c, b.next.expect("of a loop"));
        self.s.f.diverges = outer;
        self.put(b.end);
        self.unit_val()
    }
    pub fn begin_for(&mut self, name: Option<Symbol>, pat: u32, val: Val) {
        let lang = &self.world.lang;
        let (of, next_of) = (lang.into_iterator, lang.iterator);
        // The iterator lives as long as the loop.
        self.open_scope();
        let from = self.settle_if_open(val.ty);
        let args = self.sol.ty.make_list(&[from]);
        let assocs = &self.sol.trait_(of).assocs;
        let iter_ty = self.sol.norm(assocs[1], args);
        self.flush();
        self.hold(val);
        let iter = self.call_lang(of, 0, &[from], 1, iter_ty);
        let pl = self.place(iter, NONE);
        let end = self.label();
        let head = self.loop_head();
        self.push_break(name, end, Some(head), None);
        self.open_scope();
        let iter_ty = self.settle_if_open(iter_ty);
        let val = self.val(iter_ty, Is::Place(pl));
        let by_ref = self.borrow(val, Borrow::Mut, NONE);
        self.hold(by_ref);
        let args = self.sol.ty.make_list(&[iter_ty]);
        let assoc = self.sol.trait_(next_of).assocs[0];
        let item = self.sol.norm(assoc, args);
        self.flush();
        let list = self.sol.ty.make_list(&[item]);
        let option = self.sol.ty.make(TyKind::Adt(self.world.lang.option, list));
        let next = self.call_lang(next_of, 0, &[iter_ty], 1, option);
        let pl = self.place(next, NONE);
        let place = self.place_id(pl);
        let u32_ty = self.sol.ty.int(common::types::IntTy::U32);
        let variant = self.emit(Op::Variant, 0, 0, u32_ty, place.0, 0);
        let one = self.constant(u32_ty, Const::Int(1));
        let some = self.emit(Op::Bin, BinOp::Eq as u8, 0, self.sol.ty.plain.bool, Operand::value(variant as usize).bits(), one.bits());
        let fail = self.label();
        self.unless(Operand::value(some as usize), fail);
        self.s.f.breaks.last_mut().expect("pushed").way_out = Some((fail, self.s.f.sched.len() as u32));
        let part = self.project(pl, Proj::Field { variant: 1, field: 0 });
        let item = self.settle_if_open(item);
        let val = self.val(item, Is::Place(part));
        self.bind_sure(pat, val);
    }
    pub fn end_for(&mut self, outer: bool) -> Val {
        let b = self.s.f.breaks.pop().expect("it was begun");
        let (fail, len) = b.way_out.expect("of `for`");
        let mark = self.s.f.marks.last().copied().unwrap_or(0);
        self.drop_to(mark, true);
        self.goto(b.next.expect("of a loop"));
        self.drop_to(len, false);
        self.put(fail);
        self.close_scope();
        self.put(b.end);
        self.close_scope();
        self.s.f.diverges = outer;
        self.unit_val()
    }
    pub fn begin_labeled(&mut self, name: Option<Symbol>, want: Want) {
        let (m, _) = self.arms(want);
        self.push_break(name, m.end, None, Some(m));
    }
    pub fn end_labeled(&mut self, val: Val, outer: bool) -> Val {
        let b = self.s.f.breaks.pop().expect("it was begun");
        let mut m = b.merge.expect("of a block");
        self.merge_value(&mut m, val);
        let after = self.s.f.diverges && !b.broken;
        self.s.f.diverges = outer || after;
        self.merge_done(m)
    }

    /// The loop or block that `break` leaves, by its place.
    pub fn break_target(&mut self, name: Option<Symbol>, at: u32) -> Option<usize> {
        let found = match name {
            Some(name) => self.s.f.breaks.iter().rposition(|b| b.name == Some(name)),
            None => self.s.f.breaks.iter().rposition(|b| b.is_loop),
        };
        if found.is_none() { self.error(if name.is_some() { 426 } else { 268 }, at) }
        found
    }
    pub fn break_want(&mut self, n: usize) -> Want {
        match &self.s.f.breaks[n] {
            Breakable { merge: Some(m), .. } => {
                let ty = m.now.unwrap_or(m.want);
                self.hint(ty)
            }
            _ => Want::None,
        }
    }
    pub fn break_to(&mut self, n: Option<usize>, val: Option<Val>, at: u32) {
        let Some(n) = n else {
            if let Some(val) = val { self.use_val(val); }
            self.s.f.live = false;
            return;
        };
        self.s.f.breaks[n].broken = true;
        let takes = self.s.f.breaks[n].merge.is_some();
        if takes {
            let val = match val { Some(val) => val, None => {
                let unit = self.unit_val();
                Val { first: at, last: at, ..unit }
            } };
            let mut m = self.s.f.breaks[n].merge.take().expect("seen");
            self.merge_value(&mut m, val);
            let end = m.end;
            self.s.f.breaks[n].merge = Some(m);
            self.goto(end);
        } else {
            if let Some(val) = val {
                self.error(571, at);
                self.use_val(val);
            }
            let end = self.s.f.breaks[n].end;
            self.goto(end);
        }
    }
    pub fn continue_(&mut self, name: Option<Symbol>, at: u32) {
        if let Some(n) = self.break_target(name, at) {
            match self.s.f.breaks[n].next {
                Some(next) => self.goto(next),
                None => self.error(696, at),
            }
        }
        self.s.f.live = false;
    }

    // Functions.

    /// `None`: `return` alone.
    pub fn return_(&mut self, val: Option<Val>, at: u32) {
        let Some(ret) = self.s.f.ret else { return };
        let val = match val {
            Some(val) => val,
            None => {
                let unit = self.unit_val();
                if self.s.f.ret_merge.is_none() && !self.sol.ty.try_unify(unit.ty, ret) {
                    self.error(69, at);
                    self.s.f.live = false;
                    return;
                }
                Val { first: at, last: at, ..unit }
            }
        };
        if let Some(mut m) = self.s.f.ret_merge.take() {
            self.merge_value(&mut m, val);
            let end = m.end;
            self.s.f.ret_merge = Some(m);
            self.goto(end);
        } else {
            let val = self.fit(val, ret, false);
            let op = self.use_val(val);
            self.ret(op);
        }
        self.s.f.live = false;
    }
    /// `return`, by a `?`: the type fits.
    pub fn return_question(&mut self, val: Val) { self.return_(Some(val), 0) }

    // Closures.

    /// The instruction that makes a closure, before its text is read.
    pub fn reserve_closure(&mut self) -> (u32, Val) {
        let id = self.sol.s.closures.len() as u32 + 1;
        if self.sol.s.closures.is_empty() {
            // The body itself has number 0.
            let unit = self.sol.ty.plain.unit;
            self.sol.s.closures.push(ClosureSig { params: unit, ret: unit, kind: None, mentions: false, tok: 0, holds: Some(Vec::new()) });
        }
        let id = id.max(1).min(self.sol.s.closures.len() as u32);
        let (params, ret) = (self.sol.ty.var(), self.sol.ty.var());
        self.sol.s.closures.push(ClosureSig { params, ret, kind: None, mentions: true, tok: self.here(), holds: None });
        self.s.done.push(None);
        let ty = self.sol.ty.make(TyKind::Closure(ClosureId(id)));
        let inst = self.emit(Op::Closure, 0, 0, ty, 0, 0);
        self.event(EventKind::Capture, id, 0);
        (id, self.value(ty, inst))
    }

    /// What is asked of a closure before it is read. rustc: `deduce_closure_signature`.
    fn expected_sig(&mut self, want: Want) -> (Option<ClosureKind>, Option<Tys>, Option<Ty>) {
        let (Want::Is(ty) | Want::Cast(ty) | Want::Unsized(ty)) = want else { return (None, None, None) };
        let ty = self.sol.ty.shallow(ty);
        match self.sol.ty.kind(ty) {
            TyKind::FnPtr(tys) => {
                let params: Vec<Ty> = self.sol.ty.list(tys)[..tys.len as usize - 1].to_vec();
                let ret = self.sol.ty.item(tys, tys.len - 1);
                (None, Some(self.sol.ty.make_list(&params)), Some(ret))
            }
            TyKind::Var(var) => {
                let lang = &self.world.lang;
                let (mut kind, mut params, mut ret) = (None::<ClosureKind>, None, None);
                for what in self.sol.waiting(var) {
                    match what {
                        What::Trait(of, args) => {
                            let is = if of == lang.fn_ { ClosureKind::Fn } else if of == lang.fn_mut { ClosureKind::FnMut } else if of == lang.fn_once { ClosureKind::FnOnce } else { continue };
                            kind = Some(kind.filter(|k| (*k as u8) < is as u8).unwrap_or(is));
                            if let TyKind::Tuple(tys) = self.sol.ty.kind(self.sol.ty.item(args, 1)) { params.get_or_insert(tys); }
                        }
                        What::Assoc(assoc, args, out) if self.world.assoc(assoc).0 == lang.fn_once => {
                            if let TyKind::Tuple(tys) = self.sol.ty.kind(self.sol.ty.item(args, 1)) { params.get_or_insert(tys); }
                            ret = Some(out);
                        }
                        _ => {}
                    }
                }
                (kind, params, ret)
            }
            _ => (None, None, None),
        }
    }

    pub fn begin_closure(&mut self, id: u32, is_move: bool, want: Want) {
        let (kind, params, ret) = self.expected_sig(want);
        self.sol.s.closures[id as usize].kind = kind;
        self.s.expected.push((params, ret));
        let live = self.s.f.live;
        let mut f = self.s.new_fn(id);
        (f.live, f.is_move) = (live, is_move);
        self.s.outer.push(std::mem::replace(&mut self.s.f, f));
        self.s.closure_names.push(self.names_len());
        self.open_scope();
    }
    /// The parameters are read. Gives what is wanted of the body.
    pub fn closure_params(&mut self, id: u32, pats: &[u32], tys: &[Option<Ty>], ret: Option<Ty>) -> Want {
        let (params, expected_ret) = self.s.expected.pop().expect("it was begun");
        if let Some(tys) = params && tys.len as usize != pats.len() {
            self.error_at(593, self.sol.s.closures[id as usize].tok);
            // It counts as what was asked for.
            let error = self.sol.ty.error();
            self.sol.ty.unify(self.sol.s.closures[id as usize].params, error);
        }
        let params = params.filter(|tys| tys.len as usize == pats.len());
        let all: Vec<Ty> = tys.iter().enumerate().map(|(i, ty)| {
            let expected = params.map(|tys| self.sol.ty.item(tys, i as u32));
            match (ty, expected) {
                (Some(ty), Some(expected)) => {
                    if !self.sol.ty.try_unify(*ty, expected) {
                        let tok = self.s.pats[pats[i] as usize].tok;
                        self.error_at(631, tok);
                    }
                    *ty
                }
                (Some(ty), None) => *ty,
                (None, Some(ty)) => ty,
                (None, None) => self.sol.ty.var(),
            }
        }).collect();
        let tuple = self.sol.ty.make_tuple(&all);
        let (own_params, own_ret) = (self.sol.s.closures[id as usize].params, self.sol.s.closures[id as usize].ret);
        self.sol.ty.unify(own_params, tuple);
        let ret = match (ret, expected_ret) { (Some(ret), _) => ret, (None, Some(ret)) => ret, _ => own_ret };
        self.sol.ty.unify(own_ret, ret);
        self.s.f.code.params = all.len() as u32;
        let mut plain = Vec::new();
        for (&pat, &ty) in pats.iter().zip(&all) {
            if let crate::pat::Pat::Bind { by_ref: None, sub: NONE, .. } = self.s.pats[pat as usize].pat {
                self.type_pattern(pat, ty);
                let crate::pat::Pat::Bind { local, .. } = self.s.pats[pat as usize].pat else { unreachable!("it was one") };
                plain.push((pat, local, ty, true));
            } else {
                let local = self.new_local(ty, None);
                plain.push((pat, local, ty, false));
            }
        }
        for (pat, local, ty, is_plain) in plain {
            if self.sol.drops(ty) != Tri::No { self.schedule(local, true, NONE) }
            if !is_plain {
                let val = self.val(ty, Is::Place(Pl::of(local)));
                self.bind_sure(pat, val);
            }
        }
        self.flush();
        self.s.f.ret = Some(ret);
        let ret = self.settle_if_open(ret);
        if self.sol.ty.is_open(ret) {
            // What is returned first does not decide alone.
            let var = self.sol.ty.var();
            self.s.f.ret_merge = Some(self.merge(var));
        }
        self.open_scope();
        self.hint(ret)
    }
    pub fn end_closure(&mut self, id: u32, val: Val) -> Val {
        let ret = self.s.f.ret.expect("set when it was begun");
        match self.s.f.ret_merge.take() {
            None => {
                let val = self.fit(val, ret, false);
                let op = self.use_val(val);
                self.ret(op);
            }
            Some(mut m) if m.pushed == 0 && m.now.is_none() && !self.s.f.labels[m.end.index()].used => {
                // No `return`: the value is the only one.
                let (val, _) = self.coerce_to(val, m.want, false).expect("a new variable takes anything");
                m.now = Some(m.want);
                if !self.sol.ty.try_unify(ret, val.ty) { self.mismatch(val) }
                let op = self.use_val(val);
                self.ret(op);
            }
            Some(mut m) => {
                self.merge_value(&mut m, val);
                // The end of the join has no temporaries of the last value.
                let mark = self.s.f.marks.last().copied().unwrap_or(0);
                self.drop_to(mark, true);
                self.goto(m.end);
                let val = Val { first: val.first, last: val.last, ..self.merge_done(m) };
                if !self.sol.ty.try_unify(ret, val.ty) { self.mismatch(val) }
                let op = self.use_val(val);
                self.ret(op);
            }
        }
        self.close_scope();
        let mark = self.s.f.marks.pop().expect("of the parameters");
        while self.s.f.sched.len() as u32 > mark { self.unschedule() }
        let names = self.s.closure_names.pop().expect("it was begun");
        self.forget_names(names);
        let outer = self.s.outer.pop().expect("a closure is in a function");
        let mut f = std::mem::replace(&mut self.s.f, outer);
        f.parent = self.s.f.id;
        self.sol.s.closures[id as usize].mentions = !f.mentions.is_empty();
        for &local in &f.mentions {
            if self.s.out.locals[local.index()].owner.0 != self.s.f.id && !self.s.f.mentions.contains(&local) { self.s.f.mentions.push(local) }
        }
        self.s.done[id as usize] = Some(f);
        self.s.ended.push(id);
        let ty = self.sol.ty.make(TyKind::Closure(ClosureId(id)));
        self.val(ty, Is::Op(Operand::value(DEAD as usize)))
    }
    pub fn closure_fact(&mut self, id: u32, first: u32) {
        let span = Span { first: self.s.tape.tok(first), last: self.s.tape.tok(self.at - 1) };
        if let Some(facts) = &mut self.facts { facts.closures.push((span, ClosureId(id))) }
    }
    pub fn read_param_pattern(&mut self) -> u32 { self.read_one() }

    // Arrays.

    pub fn elements(&mut self, of: Option<Ty>) -> Elements {
        let to = of.unwrap_or_else(|| self.sol.ty.var());
        Elements { to, now: None, plain: true, count: 0, ends: Vec::new(), facts: Vec::new(), failed: false, own: false }
    }
    pub fn element(&mut self, list: &mut Elements, val: Val, _begin: (u32, u32)) {
        let val = match list.now {
            None => {
                list.now = Some(list.to);
                match self.coerce_to(val, list.to, false) {
                    Some((val, adj)) => {
                        list.plain &= adj.is_plain();
                        val
                    }
                    None => {
                        self.mismatch(val);
                        list.failed = true;
                        val
                    }
                }
            }
            Some(before) => match self.widen(list.plain, before, val) {
                Some(Widen::New(val, adj)) => {
                    list.plain &= adj.is_plain();
                    val
                }
                Some(Widen::Old(adj, ty, val)) => {
                    list.plain = false;
                    list.now = Some(ty);
                    // The new one waits already when the earlier ones are changed.
                    let op = self.use_val(val);
                    let first = self.s.f.waits.len() - list.count as usize;
                    self.wait(op, val.ty);
                    // BACK: an element changes the type of all before it.
                    for i in 0..list.count as usize {
                        let slot = first + i;
                        let from = self.position();
                        let old = self.s.f.waits[slot].op;
                        let old = Val { fact: list.facts[i], ..self.val(before, Is::Op(old)) };
                        let new = self.adjust(old, adj, ty, false, NONE);
                        let new = self.use_val(new);
                        let new = match new.view() {
                            View::Copy(_) | View::Move(_) => Operand::value(self.emit(Op::Use, 0, 0, ty, new.bits(), 0) as usize),
                            _ => new,
                        };
                        self.s.f.waits[slot].op = new;
                        self.s.f.waits[slot].ty = ty;
                        // It runs where the element was made.
                        if self.s.f.live { self.move_late(list.ends[i], from) }
                    }
                    list.count += 1;
                    list.facts.push(val.fact);
                    self.end_label();
                    list.ends.push(self.position());
                    return;
                }
                None => {
                    self.mismatch(val);
                    list.failed = true;
                    list.now = Some(self.sol.ty.error());
                    val
                }
            },
        };
        self.hold_for(val, list.own);
        list.facts.push(val.fact);
        list.count += 1;
        // Code for a change of this element may be put here.
        if list.plain { self.end_label() }
        list.ends.push(self.position());
    }
    pub fn elements_done(&mut self, list: Elements) -> Val {
        let of = list.now.unwrap_or(list.to);
        let ty = self.sol.ty.make(TyKind::Array(of, list.count.into()));
        self.make(ty, 0, list.count)
    }
    pub fn repeat(&mut self, val: Val, count: u64) -> Val {
        let ty = self.sol.ty.make(TyKind::Array(val.ty, count));
        let op = self.use_val(val);
        // A path to a constant may be repeated; any other value has to be `Copy`.
        let item = matches!(op.view(), View::Const(at) if matches!(self.s.out.consts[at.index()].1, Const::Item(_)));
        // BACK: whether it is `Copy` is asked at the end.
        if count > 1 && !item && self.sol.is_copy(val.ty) != Tri::Yes { self.s.repeats.push((val.ty, self.s.tape.tok(val.first).at)) }
        let inst = self.emit(Op::Repeat, 0, 0, ty, op.bits(), count as u32);
        self.value(ty, inst)
    }

    // Structs.

    pub fn struct_begin(&mut self, adt: AdtId, variant: u32, args: Option<Tys>, want: Want) -> Struct {
        let (ty, args) = self.struct_type(adt, args, want);
        // A bound may tell a closure its types.
        self.sol.need(&self.world.adt(adt).generics.bounds, args);
        self.flush();
        Struct { ty, args, adt, variant, fields: Vec::new(), wrong: false }
    }
    pub fn struct_field(&mut self, s: &mut Struct, name: Tok, at: u32) -> Option<Ty> {
        let item = self.sol.adt(s.adt);
        let fields = &item.variants[s.variant as usize].fields;
        let Some(n) = fields.iter().position(|f| f.name == name.sym) else {
            self.error(if item.is_enum { 559 } else { 560 }, at);
            s.wrong = true;
            return None;
        };
        let ty = self.sol.inst(fields[n].ty, s.args);
        self.flush();
        if s.fields.contains(&(n as u32)) {
            self.error(62, at);
            s.wrong = true;
        }
        s.fields.push(n as u32);
        Some(ty)
    }
    pub fn struct_end(&mut self, s: Struct, base: Option<Val>, first: u32) -> Val {
        let count = self.sol.adt(s.adt).variants[s.variant as usize].fields.len();
        if base.is_none() && !s.wrong && s.fields.len() < count { self.error(63, first) }
        if s.wrong || base.is_none() && s.fields.len() != count {
            self.unwait_many(s.fields.len());
            return Val { ty: s.ty, ..self.error_val() };
        }
        self.struct_done(s.ty, s.variant, &s.fields, count, base)
    }
}

impl Elements {
    pub fn want(&self, check: &Check<'_, '_>) -> Want { check.hint(self.now.unwrap_or(self.to)) }
}
