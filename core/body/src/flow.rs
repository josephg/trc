//! Branches, loops, closures and `let`: the pieces of code and what holds at each. The grammar is in `walk.rs`.

use crate::check::*;
use crate::code::open::{Const, Inst};
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::facts::Span;
use crate::guards::{GuardCopy, Row};
use crate::items::*;
use crate::pat::{Pat, PatId, PatOf, When};
use crate::problem::{Missing, Wrong};
use crate::solve::{ClosureSig, OfAsync, Tri};
use crate::token::{Kind, Tok};
use crate::told::{Level, Tell, Written, BESIDE, FOUND_OUT, LEFT_OUT};
use crate::types::{AssocId, ClosureItem, Ty, TyKind, Tys};
use derust_traits::ids::AsyncClosureId;
use derust_traits::term::{Flags, Kind as TermKind, Primitive};
use rustc_hash::FxHashMap;

/// A condition with its ways out: each label, and how much was scheduled there since the condition began.
pub struct Cond {
    /// Counted from the level of the scope that the condition has.
    fails: Vec<(LabelId, Level)>,
    names: u32,
}
impl Cond {
    /// One within it, that goes elsewhere if it does not hold.
    pub fn part(&self) -> Cond {
        Cond { fails: Vec::new(), names: self.names }
    }
}

pub struct Match {
    pub ty: Ty,
    is_there: bool,
    pl: Pl,
    pub want: Want,
    merge: Merge,
    variant: Option<Operand>,
    next: Option<LabelId>,
    pats: Vec<PatId>,
    /// All of them, with whether a guard follows.
    arms: Vec<(PatId, bool)>,
    all_diverge: bool,
    outer: bool,
    tok: u32,
}
pub struct Arm {
    pat: PatId,
    guarded: bool,
    /// Where it goes when the guard fails: to the test of the next row, or the next arm.
    fail: LabelId,
    /// The next arm.
    next: LabelId,
    /// If a value may fit more than one: the choices of its alternatives, one after the other.
    rows: Vec<Row>,
    /// Of a guard: where it begins, and how many labels and copies of guards there were then.
    guard: (Position, u32, usize),
}

pub struct LetElse {
    pat: PatId,
    pl: Pl,
    on: LabelId,
    names: Vec<(Tok, LocalId)>,
}

/// The elements of an array, which become one type.
pub struct Elements {
    to: Ty,
    now: Option<Ty>,
    plain: bool,
    count: u32,
    ends: Vec<Position>,
    facts: Vec<Option<ExprFact>>,
    failed: bool,
    pub own: bool,
}

pub struct Struct {
    pub ty: Ty,
    args: Tys,
    adt: AdtId,
    variant: u32,
    fields: Vec<u32>,
    wrong: bool,
}

/// What the surroundings of a closure say of it.
#[derive(Default)]
pub struct Expected {
    kind: Option<ClosureKind>,
    /// how many lifetimes are bound in the types
    count: u16,
    params: Option<Vec<Ty>>,
    /// The parameters are types that only something else will tell.
    is_open: bool,
    ret: Option<Ty>,
    /// Of an `async` closure: what its future comes to.
    returns: Option<Ty>,
}
/// The signature that a bound asks of an `async` closure, until its coroutine has a type.
pub struct SigOfAsync {
    count: u16,
    params: Ty,
    /// What the coroutine comes to, perhaps with a lifetime that the `for` of the bound binds.
    returns: Ty,
}
impl Expected {
    fn tell_kind(&mut self, kind: ClosureKind) {
        self.kind = Some(self.kind.filter(|k| (*k as u8) < kind as u8).unwrap_or(kind));
    }
    /// The first bound tells the parameters, or the first that knows them.
    fn tell(&mut self, kind: ClosureKind, count: u16, params: Option<Vec<Ty>>, is_open: bool) {
        self.tell_kind(kind);
        if params.is_some() && (self.params.is_none() || self.is_open && !is_open) {
            (self.count, self.params, self.is_open) = (count, params, is_open)
        }
    }
}

impl<W: Door> Check<'_, '_, W> {
    // `let`.

    /// `let x;`
    pub fn let_nothing(&mut self, pat: PatId, declared: Option<Ty>, home: ScopeNo) {
        let ty = declared.unwrap_or_else(|| self.sol.ty.var());
        self.type_pattern(pat, ty, PatOf::Let);
        for (_, local) in self.pattern_names(pat) {
            self.begin_life(local, Some(home));
            let written = self.s.written.remove(&Written::Param(pat));
            self.tell_type(local, written);
            if self.sol.drops(ty) != Tri::No {
                self.schedule(local, false, Some(home))
            }
        }
    }
    pub fn pattern_names(&self, pat: PatId) -> Vec<(Tok, LocalId)> {
        let mut names = Vec::new();
        self.names_of(pat, &mut names);
        names
    }

    /// `let pat = val;` The scope of its temporaries is open, and is closed here.
    /// `home`: where the variables live.
    pub fn let_value(&mut self, pat: PatId, val: Val, hold: Option<ScopeNo>, of: PatOf, home: ScopeNo) {
        let locals = if let Pat::Bind { by_ref: None, sub: None, .. } = self.s.pats[pat].pat {
            // A name, as nearly always: no tree is looked at again.
            self.type_pattern(pat, val.ty, of);
            let Pat::Bind { local, .. } = self.s.pats[pat].pat else {
                unreachable!("it was one")
            };
            self.store_new(local, val);
            vec![local]
        } else {
            let is_wild = matches!(self.s.pats[pat].pat, Pat::Wild);
            if is_wild && let Is::Op(_) = val.is {
                self.discard(val);
            } else {
                if is_wild {
                    self.tell_place(&val, Tell::Mention)
                }
                let pl = if is_wild {
                    if let Is::Place(pl) = val.is {
                        self.forget_mention(pl.local);
                        pl
                    } else {
                        self.place(val, hold)
                    }
                } else {
                    self.place(val, hold)
                };
                if !is_wild {
                    self.tell_look(val.first, pl)
                }
                let from = self.s.f.sched.len();
                self.bind_sure(pat, Val { is: Is::Place(pl), ..val }, of);
                self.take_out(from);
            }
            self.pattern_names(pat).into_iter().map(|(_, local)| local).collect()
        };
        self.end_let(locals, home);
    }
    /// `let _ = x;` does nothing with it: a closure does not take `x` for that, nor does it count for the order of what
    /// it takes. Until edition 2021 it takes it, behind all else.
    fn forget_mention(&mut self, local: LocalId) {
        if !self
            .s
            .f
            .uses
            .iter()
            .any(|used| self.s.out.places[used.place.index()].local == local)
        {
            self.s.f.mentions.retain(|known| *known != local);
            let is_outer = self.s.f.id != ClosureId(0) && self.s.out.locals[local.index()].owner != self.s.f.id;
            if is_outer && self.sol.door.edition_at(self.s.f.code.begins) < 2021 {
                self.s.f.named.push(local)
            }
        }
    }
    /// The variables are there while the temporaries of the statement are dropped, below them.
    fn end_let(&mut self, locals: Vec<LocalId>, home: ScopeNo) {
        self.schedule_all(locals, Some(home));
        self.close_scope();
    }
    /// Variables were scheduled in the scope of a statement; they belong to the block.
    fn take_out(&mut self, from: usize) {
        while self.s.f.sched.len() > from {
            self.unschedule()
        }
    }
    fn schedule_all(&mut self, locals: Vec<LocalId>, scope: Option<ScopeNo>) {
        for local in locals {
            self.begin_life(local, scope);
            if self.sol.drops(self.s.out.locals[local.index()].ty) != Tri::No {
                self.schedule(local, true, scope)
            }
        }
    }

    /// `before`: how much there was before the statement. All of it since then has ended when the `else` begins, also a
    /// temporary that lives as long as the variables.
    pub fn let_test(&mut self, pat: PatId, val: Val, hold: Option<ScopeNo>, before: Level) -> LetElse {
        let names = self.names_len();
        let pl = self.place(val, hold);
        self.tell_look(val.first, pl);
        self.type_pattern(pat, val.ty, PatOf::Other);
        // The names are not there in the `else`.
        let bound = self.pattern_names(pat);
        self.forget_names(names);
        let fail = self.label();
        let on = self.label();
        self.test(pat, pl, fail, &mut None, &[]);
        self.goto(on);
        self.put(fail);
        self.drop_to(before, true);
        LetElse { pat, pl, on, names: bound }
    }
    pub fn let_bind(&mut self, l: LetElse, home: ScopeNo) {
        // Whatever the `else` leaves is not there on the way on.
        self.s.f.live = false;
        self.put(l.on);
        let from = self.s.f.sched.len();
        self.bind(l.pat, l.pl, When::All);
        self.take_out(from);
        self.end_let(l.names.iter().map(|n| n.1).collect(), home);
        for (tok, local) in l.names {
            self.declare(tok, local)
        }
    }

    // Conditions.

    pub fn open_cond(&mut self) -> Cond {
        self.open_scope();
        Cond { fails: Vec::new(), names: self.names_len() }
    }
    /// What a part of a condition comes to goes on behind that part, without leaving any scope.
    pub fn part_fails_here(&mut self, part: Cond) {
        for (label, _) in part.fails {
            self.put(label)
        }
    }
    fn fail_label(&mut self, c: &mut Cond) -> LabelId {
        let level = self.level().since(self.scope_level());
        if let Some((label, at)) = c.fails.last()
            && at.sched == level.sched
        {
            return *label;
        }
        let label = self.label();
        c.fails.push((label, level));
        label
    }
    /// The scope of the operand's temporaries is open, and is closed here.
    /// Goes on if the value is as `wanted`.
    pub fn cond_bool(&mut self, c: &mut Cond, val: Val, wanted: bool) {
        let bool = self.sol.ty.plain.bool;
        let val = self.fit(val, bool, false);
        let level = self.scope_level();
        let val = self.block_value(Some(val), Want::None, level, val.first);
        self.close_scope();
        let op = self.use_val(val);
        let fail = self.fail_label(c);
        if wanted {
            return self.unless(op, fail);
        }
        let on = self.label();
        self.unless(op, on);
        self.goto(fail);
        self.put(on);
    }
    pub fn cond_let(&mut self, c: &mut Cond, pat: PatId, val: Val) {
        let pl = self.place(val, None);
        self.tell_look(val.first, pl);
        self.type_pattern(pat, val.ty, PatOf::Other);
        let fail = self.fail_label(c);
        self.test(pat, pl, fail, &mut None, &[]);
        self.bind(pat, pl, When::All);
    }
    /// The guarded piece is read: it goes to `end`, and what comes next is for when the condition does not hold.
    pub fn close_cond(&mut self, c: Cond, end: LabelId) {
        self.forget_names(c.names);
        self.drop_to(self.scope_level(), true);
        self.goto(end);
        for (label, level) in c.fails.into_iter().rev() {
            self.drop_to(self.scope_level().plus(level), false);
            self.put(label);
        }
        self.close_scope();
    }
    pub fn no_else(&mut self, m: &mut Merge, first: u32) {
        let unit = self.sol.ty.plain.unit;
        match m.now {
            Some(ty) if self.sol.ty.has_error(ty) => {}
            Some(ty) => {
                if !self.sol.ty.try_unify(ty, unit) {
                    self.error(Wrong::IfWithoutElse, first);
                    m.now = Some(self.sol.ty.error());
                }
            }
            None => m.now = Some(unit),
        }
    }

    // `match`.

    /// `None`: there are no arms, so nothing comes back from here.
    pub fn match_begin(&mut self, scrut: Val, want: Want, empty: bool) -> Option<Match> {
        let ty = self.settle_if_open(scrut.ty);
        let outer = self.s.f.diverges;
        let tok = self.s.tape.place(scrut.first);
        let is_there = self.is_there(&scrut);
        let pl = self.place(scrut, None);
        self.tell_look(scrut.first, pl);
        if empty {
            let place = self.place_id(pl);
            self.note_use(pl, place, How::Read);
            self.s.exhaust.push(Exhaust {
                pats: Vec::new(),
                arms: Vec::new(),
                ty,
                is_there,
                tok,
                wrong: Wrong::NotAllArms,
            });
            self.emit_unreachable();
            self.s.f.live = false;
            self.s.f.diverges = true;
            return None;
        }
        let want = match self.wanted(want) {
            Some(ty) if self.sol.ty.shallow(ty) != self.sol.ty.plain.unit || self.sol.ty.has_error(ty) => Want::Is(ty),
            _ => Want::None,
        };
        let to = match want {
            Want::Is(ty) => ty,
            _ => self.sol.ty.var(),
        };
        let merge = self.merge(to);
        Some(Match {
            ty,
            is_there,
            pl,
            want,
            merge,
            variant: None,
            next: None,
            pats: Vec::new(),
            arms: Vec::new(),
            all_diverge: true,
            outer,
            tok,
        })
    }
    pub fn arm_pattern(&mut self, m: &mut Match, pat: PatId) {
        self.type_pattern(pat, m.ty, PatOf::Other)
    }
    pub fn declare_names(&mut self, pat: PatId) {
        for (tok, local) in self.pattern_names(pat) {
            self.declare(tok, local)
        }
    }
    pub fn arm_begin(&mut self, m: &mut Match, pat: PatId, guarded: bool) -> Arm {
        if let Some(next) = m.next.take() {
            self.put(next)
        }
        let next = self.label();
        m.next = Some(next);
        m.arms.push((pat, guarded));
        if !guarded {
            m.pats.push(pat)
        }
        self.open_scope();
        let mut rows = Vec::new();
        if guarded && !self.choices_exclude_each_other(pat) {
            match self.rows(pat) {
                Some(all) => rows = all,
                None => self.error(Missing::TooManyAlternatives, self.at),
            }
        }
        let mut variant = m.variant;
        let fail = if rows.len() > 1 { self.label() } else { next };
        self.test(pat, m.pl, fail, &mut variant, rows.first().map_or(&[], |row| row));
        // Only a value that all later arms come past may be used by them.
        if self.s.pats[pat].derefs == 0 || m.variant.is_none() {
            m.variant = variant
        }
        if guarded {
            match rows.first() {
                Some(row) if rows.len() > 1 => self.bind_row(pat, m.pl, When::Guards, row),
                _ => self.bind(pat, m.pl, When::Guard),
            }
        }
        self.s.f.diverges = false;
        let guard = self.guard_start();
        Arm { pat, guarded, fail, next, rows, guard }
    }
    /// The same for a guard with a `let`: an arm `pat if let .. => body` is `pat => if let .. { body } else { the next
    /// arm }`.
    pub fn conds_begin(&mut self, a: &mut Arm) -> Cond {
        self.flush_waits();
        a.guard = self.guard_start();
        self.open_cond()
    }
    /// The variables of the pattern get their values. They live longer than those of the guard.
    pub fn conds_hold(&mut self, m: &Match, a: &mut Arm) {
        self.s.alias.clear();
        self.s.f.diverges = false;
        let of_arm = ScopeNo::new(self.scope().index() - 1);
        let from = self.s.f.sched.len();
        self.arm_body(m, a);
        self.take_out(from);
        let locals = self.pattern_names(a.pat).into_iter().map(|(_, local)| local).collect();
        self.schedule_all(locals, Some(of_arm));
    }
    pub fn guarded_arm_end(&mut self, m: &mut Match, mut a: Arm, c: Cond, val: Val) {
        self.merge_value(&mut m.merge, val);
        m.all_diverge &= self.s.f.diverges;
        self.s.f.diverges = false;
        self.close_cond(c, m.merge.end);
        if a.rows.len() > 1 {
            self.other_rows_with_body(m, &mut a)
        }
        self.close_scope();
        self.goto(a.next)
    }
    /// Like `other_rows` for a guard with a `let`. What such a guard has made is dropped at the end of the body, or
    /// where the guard fails, so the body is copied with it, and the next choice is tried behind both.
    fn other_rows_with_body(&mut self, m: &Match, a: &mut Arm) {
        let (from, first_label, first_copy) = a.guard;
        self.end_label();
        let to = self.position();
        let labels = first_label..self.s.f.code.labels.len() as u32;
        let inner = first_copy..self.s.guard_copies.len();
        // May the guard fail?
        let goes_on = self.s.f.live;
        for (i, row) in a.rows.iter().enumerate().skip(1) {
            self.put(a.fail);
            a.fail = if i + 1 == a.rows.len() { a.next } else { self.label() };
            let mut variant = m.variant;
            self.test(a.pat, m.pl, a.fail, &mut variant, row);
            self.bind_row(a.pat, m.pl, When::Guards, row);
            self.s.alias.clear();
            self.end_label();
            if self.s.f.live {
                self.s.guard_copies.push(GuardCopy {
                    f: self.s.f.id,
                    from,
                    to,
                    labels: labels.clone(),
                    inner: inner.clone(),
                    at: self.position(),
                    result: None,
                });
                self.s.f.live = goes_on
            }
        }
    }
    /// The scope of the guard's temporaries.
    pub fn guard_begin(&mut self, a: &mut Arm) {
        self.flush_waits();
        a.guard = self.guard_start();
        self.open_scope()
    }
    fn guard_start(&self) -> (Position, u32, usize) {
        (self.position(), self.s.f.code.labels.len() as u32, self.s.guard_copies.len())
    }
    pub fn guard_end(&mut self, m: &Match, a: &mut Arm, val: Val) {
        let bool = self.sol.ty.plain.bool;
        let val = self.fit(val, bool, false);
        let level = self.scope_level();
        let val = self.block_value(Some(val), Want::None, level, val.first);
        self.close_scope();
        let op = self.use_val(val);
        if a.rows.len() > 1 {
            self.end_label()
        }
        let to = self.position();
        self.unless(op, a.fail);
        if a.rows.len() > 1 {
            self.other_rows(m, a, op, to)
        }
        self.s.alias.clear();
    }
    /// The tests of all choices but the first, each with the guard behind it.
    fn other_rows(&mut self, m: &Match, a: &mut Arm, op: Operand, to: Position) {
        let bool = self.sol.ty.plain.bool;
        let (from, first_label, first_copy) = a.guard;
        let labels = first_label..self.s.f.code.labels.len() as u32;
        let inner = first_copy..self.s.guard_copies.len();
        let body = self.label();
        self.goto(body);
        for (i, row) in a.rows.iter().enumerate().skip(1) {
            self.put(a.fail);
            a.fail = if i + 1 == a.rows.len() { a.next } else { self.label() };
            let mut variant = m.variant;
            self.test(a.pat, m.pl, a.fail, &mut variant, row);
            self.bind_row(a.pat, m.pl, When::Guards, row);
            self.end_label();
            let at = self.position();
            let result = self.emit_use(bool, op);
            if let Some(result) = result.inst() {
                self.s.guard_copies.push(GuardCopy {
                    f: self.s.f.id,
                    from,
                    to,
                    labels: labels.clone(),
                    inner: inner.clone(),
                    at,
                    result: Some(result),
                })
            }
            self.unless(result, a.fail);
            self.goto(body);
        }
        self.put(body);
    }
    pub fn arm_body(&mut self, m: &Match, a: &mut Arm) {
        self.bind(a.pat, m.pl, if a.guarded { When::After } else { When::All });
    }
    pub fn arm_end(&mut self, m: &mut Match, val: Val) {
        self.merge_value(&mut m.merge, val);
        self.close_scope();
        m.all_diverge &= self.s.f.diverges;
        self.s.f.diverges = false;
        self.goto(m.merge.end)
    }
    pub fn match_done(&mut self, mut m: Match) -> Val {
        if let Some(next) = m.next.take() {
            self.put(next);
            self.emit_unreachable();
            self.s.f.live = false;
        }
        self.s.exhaust.push(Exhaust {
            pats: m.pats,
            arms: m.arms,
            ty: m.ty,
            is_there: m.is_there,
            tok: m.tok,
            wrong: Wrong::NotAllArms,
        });
        let val = self.merge_done(m.merge);
        self.s.f.diverges = m.outer || m.all_diverge;
        val
    }

    // Loops.

    fn push_break(&mut self, name: Option<LoopName>, end: LabelId, next: Option<LabelId>, merge: Option<Merge>) {
        self.s.f.breaks.push(Breakable {
            name,
            end,
            next,
            merge,
            what: if next.is_some() { Leaves::Loop } else { Leaves::Block },
            in_condition: false,
            broken: false,
            way_out: None,
        });
    }
    /// `value`: what is wanted of a `loop`; `None` for `while`.
    pub fn begin_loop(&mut self, name: Option<LoopName>, value: Option<Want>) {
        let merge = value.map(|want| self.arms(want).0);
        let end = match &merge {
            Some(m) => m.end,
            None => self.label(),
        };
        let next = self.loop_head();
        self.push_break(name, end, Some(next), merge);
    }
    pub fn end_loop(&mut self, outer: bool) -> Val {
        let b = self.s.f.breaks.pop().expect("it was begun");
        self.goto(b.next.expect("of a loop"));
        self.s.f.diverges = outer || !b.broken;
        self.merge_done(b.merge.expect("of `loop`"))
    }
    pub fn end_while(&mut self, c: Cond, outer: bool) -> Val {
        let b = self.s.f.breaks.pop().expect("it was begun");
        self.close_cond(c, b.next.expect("of a loop"));
        self.s.f.diverges = outer;
        self.put(b.end);
        self.unit_val()
    }
    pub fn begin_for(&mut self, name: Option<LoopName>, pat: PatId, val: Val) {
        let lang = self.sol.lang;
        let (of, next_of) = (lang.into_iterator, lang.iterator);
        // The iterator lives as long as the loop.
        self.open_scope();
        let from = self.settle_if_open(val.ty);
        let args = self.sol.ty.make_list(&[from]);
        let assoc = self.sol.trait_assoc(of, 1);
        let iter_ty = self.sol.norm(assoc, args);
        self.flush();
        self.hold(val);
        let iter = self.call_lang(of, 0, &[from], 1, iter_ty);
        let pl = self.place(iter, None);
        let end = self.label();
        let head = self.loop_head();
        self.push_break(name, end, Some(head), None);
        self.open_scope();
        let iter_ty = self.settle_if_open(iter_ty);
        let val = self.val(iter_ty, Is::Place(pl));
        let by_ref = self.borrow(val, Borrow::Mut, None);
        self.hold(by_ref);
        let args = self.sol.ty.make_list(&[iter_ty]);
        let assoc = self.sol.trait_assoc(next_of, 0);
        let item = self.sol.norm(assoc, args);
        self.flush();
        let list = self.sol.ty.make_list(&[item]);
        let option = self.sol.ty.make(TyKind::Adt(self.sol.lang.option, list));
        let next = self.call_lang(next_of, 0, &[iter_ty], 1, option);
        let pl = self.place(next, None);
        let place = self.place_id(pl);
        let u32_ty = self.sol.ty.int(crate::types::IntTy::U32);
        let variant = self.emit_variant(place);
        let one = self.constant(u32_ty, Const::Int(1));
        let some = self.emit_bin(BinOp::Eq, self.sol.ty.plain.bool, variant, one);
        let fail = self.label();
        self.unless(some, fail);
        self.s.f.breaks.last_mut().expect("pushed").way_out = Some((fail, self.level()));
        let part = self.project(pl, Proj::Field { variant: 1, field: 0 });
        let item = self.settle_if_open(item);
        let val = self.val(item, Is::Place(part));
        self.bind_sure(pat, val, PatOf::Other);
    }
    pub fn end_for(&mut self, outer: bool) -> Val {
        let b = self.s.f.breaks.pop().expect("it was begun");
        let (fail, level) = b.way_out.expect("of `for`");
        self.drop_to(self.scope_level(), true);
        self.goto(b.next.expect("of a loop"));
        self.drop_to(level, false);
        self.put(fail);
        self.close_scope();
        self.put(b.end);
        self.close_scope();
        self.s.f.diverges = outer;
        self.unit_val()
    }
    pub fn begin_labeled(&mut self, name: Option<LoopName>, want: Want) {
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

    /// `try { .. }`, whose value is of type `ty`.
    pub fn begin_try(&mut self, ty: Ty) {
        self.begin_labeled(None, Want::Is(ty));
        self.s.f.breaks.last_mut().expect("it was begun").what = Leaves::Try;
    }
    /// What a `?` leaves here: a `try` block or, if there is none, the fn.
    pub fn question_leaves(&mut self) -> Option<usize> {
        self.s.f.breaks.iter().rposition(|b| b.what == Leaves::Try)
    }
    /// The type of what a `?` gives that leaves `block` or the fn.
    pub fn question_gives(&mut self, block: Option<usize>) -> Option<Ty> {
        let ty = match block {
            Some(n) => self.s.f.breaks[n].merge.as_ref().map(|merge| merge.want),
            None => self.s.f.ret,
        };
        ty.map(|ty| self.settle_if_open(ty))
    }

    /// The loop or block that `break` leaves, by its place.
    pub fn break_target(&mut self, name: Option<LoopName>, at: u32) -> Option<usize> {
        let found = match name {
            Some(name) => self.s.tape.seen_from(name.mark).find_map(|(mark, before)| {
                let is = |label: LoopName| label.sym == name.sym && label.mark == mark && label.at < before;
                self.s.f.breaks.iter().rposition(|b| b.name.is_some_and(is))
            }),
            None => self.s.f.breaks.iter().rposition(|b| b.what == Leaves::Loop),
        };
        if found.is_none() {
            self.error(
                if name.is_some() {
                    Wrong::NoSuchLabel
                } else if self.s.f.id != ClosureId(0) {
                    Wrong::BreakInClosure
                } else {
                    Wrong::OutsideLoop
                },
                at,
            )
        }
        if name.is_none()
            && let Some(n) = found
        {
            if self.s.f.breaks[n].in_condition {
                self.error(Wrong::BreakInCondition, at)
            } else if self.s.f.breaks[n..].iter().any(|b| b.what == Leaves::Block) {
                self.error(Wrong::UnlabeledInBlock, at)
            }
        }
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
            if let Some(val) = val {
                self.use_val(val);
            }
            self.s.f.live = false;
            return;
        };
        // `break return 5` does not leave the loop.
        self.s.f.breaks[n].broken |= !self.s.f.diverges;
        let takes = self.s.f.breaks[n].merge.is_some();
        if takes {
            let val = match val {
                Some(val) => val,
                None => {
                    let unit = self.unit_val();
                    Val { first: at, last: at, ..unit }
                }
            };
            let mut m = self.s.f.breaks[n].merge.take().expect("seen");
            self.merge_value(&mut m, val);
            let end = m.end;
            self.s.f.breaks[n].merge = Some(m);
            self.goto(end);
        } else {
            if let Some(val) = val {
                self.error(Wrong::BreakWithValue, at);
                self.use_val(val);
            }
            let end = self.s.f.breaks[n].end;
            self.goto(end);
        }
    }
    pub fn continue_(&mut self, name: Option<LoopName>, at: u32) {
        if let Some(n) = self.break_target(name, at) {
            match self.s.f.breaks[n].next {
                Some(next) => self.goto(next),
                None => self.error(Wrong::ContinueOfBlock, at),
            }
        }
        self.s.f.live = false;
    }

    // Functions.

    /// What a value has to be that is returned here: in a closure what the first one was.
    pub fn return_want(&mut self) -> Want {
        let so_far = self.s.f.ret_merge.as_ref().and_then(|m| m.now);
        so_far.or(self.s.f.ret).map_or(Want::None, |ty| self.hint(ty))
    }
    /// `None`: `return` alone.
    pub fn return_(&mut self, val: Option<Val>, at: u32) {
        let Some(ret) = self.s.f.ret else { return };
        if self.s.f.forever.is_some() {
            self.error(Wrong::ReturnOutsideFn, at);
            self.s.f.live = false;
            return;
        }
        let val = match val {
            Some(val) => val,
            None => {
                let unit = self.unit_val();
                if self.s.f.ret_merge.is_none() && !self.sol.ty.try_unify(unit.ty, ret) {
                    self.error(Wrong::ReturnWithoutValue, at);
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
    pub fn leave_by_question(&mut self, block: Option<usize>, val: Val) {
        match block {
            Some(_) => self.break_to(block, Some(val), 0),
            None => self.return_(Some(val), 0),
        }
    }

    // Closures.

    pub fn next_closure(&mut self) -> ClosureId {
        if self.sol.s.closures.is_empty() {
            // The body itself has number 0.
            self.add_no_closure(self.sol.ty.plain.unit, 0);
        }
        ClosureId::new(self.sol.s.closures.len())
    }
    /// A row for what has instructions of its own and is no closure. `ret`: the type of its value.
    fn add_no_closure(&mut self, ret: Ty, tok: u32) {
        let unit = self.sol.ty.plain.unit;
        self.sol.s.closures.push(ClosureSig {
            item: ClosureItem(0),
            ty: unit,
            kind_var: unit,
            sig_var: unit,
            holds_var: unit,
            params: unit,
            ret,
            kind: None,
            mentions: false,
            tok,
            has: Qualities::default(),
            of_async: None,
        });
    }

    /// `const { .. }`: its types are found with those of the body around it, but its instructions are a constant's.
    pub fn begin_const_block(&mut self, first: u32) -> ClosureId {
        let id = self.next_closure();
        let ret = self.sol.ty.var();
        self.add_no_closure(ret, self.here());
        self.s.done.push(None);
        let mut f = self.s.new_fn(id);
        (f.live, f.code.is_constant) = (self.s.f.live, true);
        f.code.begins = self.place_of(first);
        self.s.outer.push(std::mem::replace(&mut self.s.f, f));
        self.s.closure_names.push(self.names_len());
        self.open_scope();
        self.s.f.ret = Some(ret);
        let var = self.sol.ty.var();
        self.s.f.ret_merge = Some(self.merge(var));
        self.open_scope();
        self.s.f.forever = Some(self.scope());
        id
    }
    pub fn end_const_block(&mut self, id: ClosureId, val: Val) -> Val {
        let first = val.first;
        self.end_closure(id, val);
        if self.sol.s.closures[id.index()].mentions {
            self.error_at(Wrong::VariableInConstant, self.sol.s.closures[id.index()].tok);
            return self.error_val();
        }
        let ty = self.sol.s.closures[id.index()].ret;
        let op = self.constant(ty, Const::Block(id));
        if self.s.f.live
            && let View::Const(at) = op.view()
        {
            self.s.f.code.required.push(at)
        }
        Val { first, ..self.val(ty, Is::Op(op)) }
    }

    /// The instruction that makes a closure, before its text is read. The cursor is at it, or at brackets around it.
    pub fn reserve_closure(&mut self, is_async: bool) -> (ClosureId, Val) {
        let id = self.next_closure();
        let mut at = self.at;
        while matches!(self.s.tape.kind(at), Kind::OpenNone | Kind::OpenParen) {
            at += 1
        }
        let at = self.s.tape.place(at);
        let item = self.sol.door.closure_at(self.body, at);
        let item = item.unwrap_or_else(|| {
            self.error(Missing::ClosureOutOfTable, self.at);
            ClosureItem(0)
        });
        let (kind_var, sig_var, holds_var) = (self.sol.ty.var(), self.sol.ty.var(), self.sol.ty.var());
        let (params, ret) = (self.sol.ty.var(), self.sol.ty.var());
        let mut args = self.args_around();
        args.extend([kind_var, sig_var, holds_var]);
        let of_async = is_async.then(|| self.of_async());
        let ty = match of_async {
            Some(OfAsync { whole, .. }) => {
                args.push(self.sol.ty.make_tuple(&[whole.kind, whole.gives_type]));
                self.sol.ty.mk(TermKind::AsyncClosure(AsyncClosureId(item.0)), &args)
            }
            None => self.sol.ty.mk(TermKind::Closure(item), &args),
        };
        self.sol.s.closures.push(ClosureSig {
            item,
            ty,
            kind_var,
            sig_var,
            holds_var,
            params,
            ret,
            kind: None,
            mentions: true,
            tok: self.here(),
            has: Qualities::default(),
            of_async,
        });
        self.s.done.push(None);
        let inst = self.emit_closure(ty, id);
        self.event(What::Capture(id));
        (id, self.value(ty, inst))
    }

    /// The parameters of the item, as they stand first in the type of each closure.
    pub fn args_around(&mut self) -> Vec<Ty> {
        let kinds = &self.sol.door.body(self.body).generics.kinds;
        let param = |(n, kind): (usize, &ParamKind)| match kind {
            ParamKind::Lifetime => self.sol.ty.plain.erased,
            _ => self.sol.ty.mk(TermKind::Param(n as u32), &[]),
        };
        kinds.iter().enumerate().map(param).collect()
    }

    /// What is asked of a closure before it is read. rustc: `deduce_closure_signature`. Lifetimes that a `for` around
    /// it binds are bound in it.
    fn expected_sig(&mut self, want: Want, is_async: bool) -> Expected {
        let mut found = Expected::default();
        // `<F as AsyncFnOnce<..>>::Output`
        let comes_to = is_async.then(|| self.sol.trait_assoc(self.sol.lang.async_fn_once, 1));
        let (Want::Is(ty) | Want::Cast(ty) | Want::Unsized(ty)) = want else {
            return found;
        };
        let ty = self.sol.ty.shallow(ty);
        match self.sol.ty.kind(ty) {
            TyKind::FnPtr(tys) => {
                let TermKind::FnPointer(_, count) = self.sol.ty.a.terms.kind(ty) else {
                    unreachable!("seen")
                };
                let params: Vec<Ty> = self.sol.ty.list(tys)[..tys.len as usize - 1].to_vec();
                (found.count, found.ret) = (count, Some(self.sol.ty.item(tys, tys.len - 1)));
                found.params = Some(params);
            }
            TyKind::Dyn(..) => {
                for i in 1..self.sol.ty.a.terms.children(ty).len() {
                    let part = self.sol.ty.a.terms.child(ty, i);
                    match self.sol.ty.a.terms.kind(part) {
                        TermKind::DynTrait(d, count) => {
                            let mut kids = vec![ty];
                            kids.extend_from_slice(self.sol.ty.a.terms.children(part));
                            let args = self.sol.ty.make_list(&kids);
                            self.tell_expected(&mut found, d, args, count, is_async)
                        }
                        TermKind::DynAssoc(d, _) if self.is_fn_output(d) => {
                            found.ret = self.sol.ty.a.terms.children(part).last().copied()
                        }
                        _ => {}
                    }
                }
            }
            TyKind::Var(_) | TyKind::Opaque(..) => {
                let goals = if self.sol.ty.is_open(ty) {
                    self.sol.demands_on(ty)
                } else {
                    self.sol.ty.a.declared_facts(ty).into_iter().map(|f| f.fact).collect()
                };
                for mut goal in goals {
                    // `F: for<'a> Fn(<u32 as Ref<'a, F>>::Input)` may name the closure only until that is replaced.
                    let ts = &self.sol.ty.a.terms;
                    let inner = ts.inside_for(goal);
                    if matches!(ts.kind(inner), TermKind::Trait(_))
                        // What is asked of another closure, with an item of this one, is not for this one.
                        && self.sol.ty.shallow(ts.child(inner, 0)) == ty
                        && ts.children(inner)[1..].iter().any(|arg| self.sol.ty.mentions(*arg, ty))
                    {
                        goal = self.sol.normal(goal);
                        self.flush()
                    }
                    let ts = &self.sol.ty.a.terms;
                    let (count, inner) = match ts.kind(goal) {
                        TermKind::ForAll(n) => (n, ts.child(goal, 0)),
                        _ => (0, goal),
                    };
                    // What the parameters are can't be told by the closure itself: `F: Fn(<F as Trait>::Item)`.
                    let names_itself = |args: Ty| self.sol.ty.mentions(args, ty);
                    match ts.kind(inner) {
                        TermKind::Trait(d) if ts.children(inner)[1..].iter().any(|arg| names_itself(*arg)) => {
                            let kind = self.fn_kind(d, is_async);
                            if let Some(kind) = kind {
                                found.tell_kind(kind)
                            }
                        }
                        TermKind::Trait(d) => {
                            let args = self.sol.ty.kids(inner);
                            self.tell_expected(&mut found, d, args, count, is_async)
                        }
                        TermKind::Equal => {
                            let (alias, value) = (ts.child(inner, 0), ts.child(inner, 1));
                            let TermKind::Assoc(d) = ts.kind(alias) else { continue };
                            let is_value = Some(d) == comes_to;
                            if !self.is_fn_output(d) && !is_value {
                                continue;
                            }
                            let args = ts.child(alias, 1);
                            // `F: Fn(&A) -> G` says nothing of the parameters of a closure `G`.
                            if names_itself(args) || names_itself(value) {
                                continue;
                            }
                            if found.params.is_none() {
                                (found.count, found.params) = (count, self.tuple_parts(args))
                            }
                            // `Fn() -> &'r ()`: only the result has the lifetime, which is an error elsewhere.
                            found.count = found.count.max(count);
                            if is_value {
                                found.returns = Some(value)
                            } else {
                                found.ret = Some(value)
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        found
    }
    /// What the bound `of`, with these arguments, says of a closure: it is a trait of fns, or one of those stands above
    /// it.
    fn tell_expected(&mut self, found: &mut Expected, of: TraitId, args: Tys, count: u16, is_async: bool) {
        if let Some(kind) = self.fn_kind(of, is_async) {
            let params = self.sol.ty.item(args, 1);
            return found.tell(kind, count, self.tuple_parts(params), self.is_open_tuple(params));
        }
        let row = self.sol.trait_(of);
        for (above, pattern) in row.supers_for.iter().chain(&row.supers) {
            if let Some(kind) = self.fn_kind(*above, is_async) {
                let goal = self.sol.plain_inst(*pattern, args);
                let goal = self.sol.normal(goal);
                self.flush();
                // `trait Say: for<'a> FnMut(&'a str)`
                let (count, goal) = match self.sol.ty.a.terms.kind(goal) {
                    TermKind::ForAll(own) => (own, self.sol.ty.a.terms.child(goal, 0)),
                    _ => (count, goal),
                };
                let params = self.sol.ty.a.terms.child(goal, 1);
                found.tell(kind, count, self.tuple_parts(params), self.is_open_tuple(params));
            }
        }
    }
    /// `is_async`: for an `async` closure, which may also be asked for by traits of its own.
    fn fn_kind(&self, of: TraitId, is_async: bool) -> Option<ClosureKind> {
        let lang = self.sol.lang;
        let all = [
            (lang.fn_, lang.async_fn, ClosureKind::Fn),
            (lang.fn_mut, lang.async_fn_mut, ClosureKind::FnMut),
            (lang.fn_once, lang.async_fn_once, ClosureKind::FnOnce),
        ];
        let found = all.into_iter().find(|(plain, own, _)| of == *plain || is_async && of == *own);
        found.map(|(.., kind)| kind)
    }
    fn is_fn_output(&self, of: AssocId) -> bool {
        self.sol.door.trait_of(of) == Some(self.sol.lang.fn_once)
    }
    /// Is one of these types not known at all?
    fn is_open_tuple(&self, ty: Ty) -> bool {
        self.tuple_parts(ty)
            .is_some_and(|parts| parts.iter().any(|part| self.sol.ty.is_open(*part)))
    }
    fn tuple_parts(&self, ty: Ty) -> Option<Vec<Ty>> {
        match self.sol.ty.kind(ty) {
            TyKind::Tuple(tys) => Some(self.sol.ty.list(tys).to_vec()),
            _ => None,
        }
    }

    pub fn begin_closure(&mut self, id: ClosureId, first: u32, is_move: bool, want: Want) {
        let of_async = self.sol.s.closures[id.index()].of_async;
        let mut expected = self.expected_sig(want, of_async.is_some());
        if let Some(of_async) = of_async {
            // What the traits `Fn` give is the coroutine of the second closure.
            expected.ret = None;
            if let Some(returns) = expected.returns {
                // The body of the coroutine knows no lifetime of the `for`.
                let any = vec![self.sol.ty.plain.erased; expected.count.into()];
                let open = self.sol.ty.a.terms.open(returns, &any);
                if !self.sol.ty.try_unify(of_async.returns, open) {
                    expected.returns = None
                }
            }
        }
        if let Some(kind) = expected.kind {
            self.closure_kind(id, kind)
        }
        self.s.expected.push(expected);
        self.begin_own(id, first, Takes::of(is_move));
    }
    /// From here on instructions are those of this closure.
    pub fn begin_own(&mut self, id: ClosureId, first: u32, takes: Takes) {
        let live = self.s.f.live;
        let mut f = self.s.new_fn(id);
        (f.live, f.takes) = (live, takes);
        f.code.begins = self.place_of(first);
        self.s.outer.push(std::mem::replace(&mut self.s.f, f));
        self.s.closure_names.push(self.names_len());
        self.open_scope();
    }
    /// The parameters are read. Gives what is wanted of the body. `binds`: whether the patterns belong to the closure
    /// itself, and not to an `async` block in it.
    pub fn closure_params(
        &mut self,
        id: ClosureId,
        pats: &[PatId],
        tys: &[Option<Ty>],
        ret: Option<Ty>,
        binds: bool,
    ) -> Want {
        let expected = self.s.expected.pop().expect("it was begun");
        // An associated type that it names may be known here.
        let expected = Expected {
            params: expected
                .params
                .map(|tys| tys.into_iter().map(|ty| self.sol.normal(ty)).collect()),
            ret: expected.ret.map(|ty| self.sol.normal(ty)),
            ..expected
        };
        let mut count = expected.count;
        let erased = vec![self.sol.ty.plain.erased; 64];
        if expected.params.as_ref().is_some_and(|tys| tys.len() != pats.len()) {
            self.error_at(Wrong::ClosureParamCount, self.sol.s.closures[id.index()].tok)
        }
        let params = expected.params.filter(|tys| tys.len() == pats.len());
        // With the lifetimes that its own `for` binds, for the signature; and without, for the code.
        let mut bound: Vec<Ty> = Vec::new();
        let mut all: Vec<Ty> = Vec::new();
        for (i, ty) in tys.iter().enumerate() {
            let wanted = params.as_ref().map(|tys| tys[i]);
            // `<T as A<'a>>::B` may be told once the lifetime is any.
            let open = wanted.map(|ty| self.sol.ty.a.terms.open(ty, &erased));
            let open = open.map(|ty| self.sol.normal(ty));
            let (with, without) = match (ty, wanted.zip(open)) {
                (Some(ty), Some((wanted, open))) => {
                    if !self.sol.ty.try_unify(*ty, open) {
                        let tok = self.s.pats[pats[i]].tok;
                        self.error_at(Wrong::ClosureParamTypes, tok);
                    }
                    (wanted, *ty)
                }
                // Each lifetime that is left out in it may be any.
                (Some(ty), None) => {
                    let written = self.s.written.get(&Written::Param(pats[i])).copied();
                    (self.bind_lives(written.unwrap_or(*ty), &mut count), *ty)
                }
                (None, Some(both)) => both,
                (None, None) => {
                    let var = self.sol.ty.var();
                    self.sol.has_size(var);
                    (var, var)
                }
            };
            bound.push(with);
            all.push(without);
        }
        let tuple = self.sol.ty.make_tuple(&all);
        let (own_params, own_ret) = (self.sol.s.closures[id.index()].params, self.sol.s.closures[id.index()].ret);
        self.sol.ty.unify(own_params, tuple);
        let (bound_ret, ret) = match (ret, expected.ret) {
            (Some(ret), expected) => {
                // What is written may tell the bound its type, before the body is read. A mismatch is found with that.
                if let Some(expected) = expected {
                    let open = self.sol.ty.a.terms.open(expected, &erased);
                    let open = self.sol.normal(open);
                    // `|x: &str| -> &str` for a bound that binds the lifetime: the result has just that.
                    let is_it = self.sol.ty.try_unify(ret, open);
                    (if is_it { expected } else { ret }, ret)
                } else {
                    (ret, ret)
                }
            }
            (None, Some(ret)) => {
                let open = self.sol.ty.a.terms.open(ret, &erased);
                (ret, self.sol.normal(open))
            }
            _ => (own_ret, own_ret),
        };
        self.sol.ty.unify(own_ret, ret);
        let bound_tuple = self.sol.ty.make_tuple(&bound);
        // Of an `async` closure the bound says what the coroutine comes to, for which it may have bound a lifetime:
        // `sig_of_async` puts it there, once the coroutine has a type.
        match (self.sol.s.closures[id.index()].of_async, expected.returns) {
            (Some(_), Some(returns)) => self.s.sig_of_async = Some(SigOfAsync { count, params: bound_tuple, returns }),
            _ => self.tell_sig(id, count, bound_tuple, bound_ret),
        }
        self.s.f.code.params = all.len() as u32;
        let mut plain = Vec::new();
        for (&pat, &ty) in pats.iter().zip(&all) {
            if binds && let Some(local) = self.plain_param(pat, ty) {
                plain.push((pat, local, ty, true));
            } else {
                let local = self.new_local(ty, None);
                plain.push((pat, local, ty, false));
            }
        }
        for (pat, local, ty, is_plain) in plain {
            self.begin_life(local, None);
            let written = self.s.written.remove(&Written::Param(pat));
            self.tell_type(local, written);
            if self.sol.drops(ty) != Tri::No {
                self.schedule(local, true, None)
            }
            if !is_plain && binds {
                let val = self.val(ty, Is::Place(Pl::of(local)));
                self.bind_sure(pat, val, PatOf::Other);
            }
        }
        self.begin_value(ret)
    }
    fn tell_sig(&mut self, id: ClosureId, count: u16, params: Ty, ret: Ty) {
        let kind = TermKind::FnPointer(self.sol.ty.plain.closure_fn, count);
        let sig = self.sol.ty.mk(kind, &[params, ret]);
        self.sol.ty.unify(self.sol.s.closures[id.index()].sig_var, sig);
    }
    /// The signature of an `async` closure that gives this coroutine.
    pub fn sig_of_async(&mut self, id: ClosureId, coroutine: Ty) {
        let Some(SigOfAsync { count, params, returns }) = self.s.sig_of_async.take() else {
            return;
        };
        let own = self.sol.s.closures[id.index()].of_async.expect("it is one").returns;
        let told = self.sol.ty.shallow(own);
        let is_own = |part| part == own || part == told;
        let ret = self
            .sol
            .ty
            .a
            .terms
            .map_children(coroutine, |_, part| if is_own(part) { returns } else { part });
        self.tell_sig(id, count, params, ret)
    }
    /// The variable of a pattern that is no more than a name.
    pub fn plain_param(&mut self, pat: PatId, ty: Ty) -> Option<LocalId> {
        let Pat::Bind { by_ref: None, sub: None, .. } = self.s.pats[pat].pat else {
            return None;
        };
        self.type_pattern(pat, ty, PatOf::Other);
        let Pat::Bind { local, .. } = self.s.pats[pat].pat else {
            unreachable!("it was one")
        };
        Some(local)
    }
    /// The value of a closure, of type `ret`, is read next. Gives what is wanted of it.
    pub fn begin_value(&mut self, ret: Ty) -> Want {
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
    /// Lifetimes that were left out become bound by the closure.
    fn bind_lives(&mut self, ty: Ty, count: &mut u16) -> Ty {
        let any = Flags::LIFETIME.or(Flags::PLACEHOLDER);
        if !self.sol.ty.a.terms.has(ty, any) || !self.sol.door.binds_lifetimes() {
            return ty;
        }
        let erased = self.sol.ty.plain.erased;
        let mut numbered = FxHashMap::default();
        let bound = self.sol.ty.a.terms.map(ty, &mut |ts, t, depth| {
            if !ts.has(t, any) {
                return Some(t);
            }
            let mut new = || {
                *count += 1;
                *count - 1
            };
            let which = match ts.kind(t) {
                TermKind::Erased => new(),
                TermKind::Placeholder(FOUND_OUT..BESIDE) => return Some(erased),
                TermKind::Placeholder(n @ BESIDE..) => *numbered.entry(n - BESIDE).or_insert_with(new),
                TermKind::Placeholder(n @ LEFT_OUT..) => *numbered.entry(n - LEFT_OUT).or_insert_with(new),
                _ => return None,
            };
            Some(ts.make(TermKind::Bound(depth, which), &[]))
        });
        // One with a name is some lifetime from outside.
        let bound = self.sol.ty.a.terms.erase(bound);
        self.sol.normal(bound)
    }
    /// Its kind is told: by who asked for it, or at the end by what it captures.
    pub fn closure_kind(&mut self, id: ClosureId, kind: ClosureKind) {
        let c = &mut self.sol.s.closures[id.index()];
        c.kind = Some(kind);
        let var = c.kind_var;
        self.write_kind(var, kind)
    }
    /// The solver knows the kinds by these types, as rustc does.
    pub fn write_kind(&mut self, var: Ty, kind: ClosureKind) {
        let as_type = match kind {
            ClosureKind::Fn => Primitive::I8,
            ClosureKind::FnMut => Primitive::I16,
            ClosureKind::FnOnce => Primitive::I32,
        };
        self.sol.ty.unify(var, self.sol.door.global().primitive(as_type));
    }
    pub fn end_closure(&mut self, id: ClosureId, val: Val) -> Val {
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
                if !self.sol.ty.try_unify(ret, val.ty) {
                    self.mismatch(val)
                }
                let op = self.use_val(val);
                self.ret(op);
            }
            Some(mut m) => {
                self.merge_value(&mut m, val);
                // The end of the join has no temporaries of the last value.
                self.drop_to(self.scope_level(), true);
                self.goto(m.end);
                let val = Val { first: val.first, last: val.last, ..self.merge_done(m) };
                if !self.sol.ty.try_unify(ret, val.ty) {
                    self.mismatch(val)
                }
                let op = self.use_val(val);
                self.ret(op);
            }
        }
        self.close_scope();
        let mark = self.s.f.marks.pop().expect("of the parameters");
        while self.s.f.sched.len() as u32 > mark.sched {
            self.unschedule()
        }
        let names = self.s.closure_names.pop().expect("it was begun");
        self.forget_names(names);
        let outer = self.s.outer.pop().expect("a closure is in a function");
        let mut f = std::mem::replace(&mut self.s.f, outer);
        f.parent = self.s.f.id;
        self.sol.s.closures[id.index()].mentions = !f.mentions.is_empty() || !f.named.is_empty();
        let named = f.named.iter().filter(|local| self.s.out.locals[local.index()].owner != self.s.f.id);
        self.s.f.named.extend(named);
        for &local in &f.mentions {
            if self.s.out.locals[local.index()].owner != self.s.f.id && !self.s.f.mentions.contains(&local) {
                self.s.f.mentions.push(local)
            }
        }
        self.sol.s.closures[id.index()].has = f.has;
        self.s.done[id.index()] = Some(f);
        self.s.ended.push(id);
        let ty = self.sol.s.closures[id.index()].ty;
        self.val(ty, Is::Op(Operand::NOTHING))
    }
    pub fn closure_fact(&mut self, id: ClosureId, first: u32) {
        let span = Span { first: self.s.tape.tok(first), last: self.s.tape.tok(self.at - 1) };
        if let Some(facts) = &mut self.facts {
            facts.closures.push((span, id, self.sol.s.closures[id.index()].item))
        }
    }
    pub fn read_param_pattern(&mut self) -> PatId {
        self.read_one()
    }

    // Arrays.

    pub fn elements(&mut self, of: Option<Ty>) -> Elements {
        let to = of.unwrap_or_else(|| self.sol.ty.var());
        Elements {
            to,
            now: None,
            plain: true,
            count: 0,
            ends: Vec::new(),
            facts: Vec::new(),
            failed: false,
            own: false,
        }
    }
    pub fn element(&mut self, list: &mut Elements, val: Val) {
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
                    // The change of the last one runs where that ends. If the pieces began just there, that place would go
                    // to where the first of them runs, before the last one is made.
                    if self.s.f.live && list.ends.last().is_some_and(|end| end.inst == self.position().inst) {
                        self.write(Inst::of(Op::Nop, self.sol.ty.plain.unit));
                    }
                    // BACK: an element changes the type of all before it.
                    for i in 0..list.count as usize {
                        let slot = first + i;
                        let from = self.position();
                        let mut old = self.s.f.waits[slot].op;
                        // Written out it has a place of its own, but only since later than here, where it is changed:
                        // then it is changed as it was, and not written.
                        if self.s.f.waits[slot].done
                            && let View::Move(place) | View::Copy(place) = old.view()
                        {
                            let mut stores = self.s.f.code.insts.iter_mut().rev();
                            if let Some(at) = stores.find(|at| at.op == Op::Store && at.a == place.0) {
                                old = Operand::of_bits(at.b);
                                at.op = Op::Nop;
                            }
                        }
                        // A `&mut` that becomes a `&` is lent on and not moved.
                        if matches!(self.sol.ty.kind(before), TyKind::Ref { mutable: true, .. })
                            && matches!(self.sol.ty.kind(ty), TyKind::Ref { mutable: false, .. })
                        {
                            match old.view() {
                                View::Move(place) => old = Operand::copy(place),
                                View::Value(inst) => {
                                    let at = &mut self.s.f.code.insts[inst.index()];
                                    if at.op == Op::Use
                                        && let View::Move(place) = Operand::of_bits(at.a).view()
                                    {
                                        at.a = Operand::copy(place).bits()
                                    }
                                }
                                _ => {}
                            }
                            // While it is changed it may be written out: not as a move, then.
                            self.s.f.waits[slot].op = old;
                        }
                        let old = Val { fact: list.facts[i], ..self.val(before, Is::Op(old)) };
                        let new = self.adjust(old, adj, ty, false, None);
                        let new = self.use_val(new);
                        let new = match new.view() {
                            View::Copy(_) | View::Move(_) => self.emit_use(ty, new),
                            _ => new,
                        };
                        self.s.f.waits[slot].op = new;
                        self.s.f.waits[slot].ty = ty;
                        // It runs where the element was made.
                        if self.s.f.live {
                            self.move_late(list.ends[i], from)
                        }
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
        if list.plain {
            self.end_label()
        }
        list.ends.push(self.position());
    }
    pub fn elements_done(&mut self, list: Elements) -> Val {
        let of = list.now.unwrap_or(list.to);
        let ty = self.sol.ty.make_array(of, list.count.into());
        self.make(ty, 0, list.count)
    }
    pub fn repeat(&mut self, val: Val, len: Ty) -> Val {
        let ty = self.sol.ty.make(TyKind::Array(val.ty, len));
        let op = self.use_val(val);
        // A path to a constant and `const { .. }` may be repeated; any other value has to be `Copy`.
        let is_constant = |of: &Const| matches!(of, Const::Item(..) | Const::Block(_));
        let item = matches!(op.view(), View::Const(at) if is_constant(&self.s.out.consts[at.index()].1));
        // One that is not told yet, or a parameter, may be more than one.
        let count = self.sol.ty.len_of(len).unwrap_or(u32::MAX.into());
        // BACK: whether it is `Copy` is asked at the end.
        // That it must be may tell an open part of the type.
        if count > 1 && !item && (self.sol.ty.has_open(val.ty) || self.sol.is_copy(val.ty) != Tri::Yes) {
            self.s
                .repeats
                .push(Repeated { ty: val.ty, len, tok: self.s.tape.place(val.first) })
        }
        // Nobody asks for the value of the block in `[const { panic!() }; 0]`.
        if count == 0
            && let View::Const(at) = op.view()
            && let Const::Block(_) = self.s.out.consts[at.index()].1
        {
            self.s.f.code.required.retain(|other| *other != at);
            return self.make(ty, 0, 0);
        }
        if count == 0 && !item && self.sol.drops(val.ty) != Tri::No {
            // It is made all the same, and dropped at once.
            self.open_scope();
            self.place(Val { is: Is::Op(op), ..val }, None);
            self.close_scope();
            let none = crate::write::ListAt(self.s.out.lists.len() as u32);
            let inst = self.emit_make(ty, 0, none, 0);
            return self.value(ty, inst);
        }
        let inst = self.emit_repeat(ty, op, count as u32);
        self.value(ty, inst)
    }

    // Structs.

    pub fn struct_begin(&mut self, adt: AdtId, variant: u32, args: Option<Tys>, want: Want) -> Struct {
        let mark = self.sol.adt(adt).variants[variant as usize].is_open;
        if self.sol.door.is_open(mark) {
            self.error(Wrong::MayGetMore, self.at)
        }
        let (ty, args) = self.struct_type(adt, args, want);
        // A bound may tell a closure its types.
        let needs = &self.sol.adt(adt).needs;
        self.sol.need(needs, args);
        self.flush();
        Struct { ty, args, adt, variant, fields: Vec::new(), wrong: false }
    }
    pub fn struct_field(&mut self, s: &mut Struct, name: Tok, at: u32) -> Option<Ty> {
        let item = self.sol.adt(s.adt);
        let fields = &item.variants[s.variant as usize].fields;
        let Some(n) = fields.iter().position(|f| f.name == name.sym) else {
            self.error(
                if item.is_enum {
                    Wrong::NoSuchFieldOfVariant
                } else {
                    Wrong::NoSuchFieldOfStruct
                },
                at,
            );
            s.wrong = true;
            return None;
        };
        if !self.is_visible_at(at, fields[n].within) {
            self.error(Wrong::PrivateField, at)
        }
        let ty = self.sol.inst(fields[n].ty.erased, s.args);
        self.flush();
        if s.fields.contains(&(n as u32)) {
            self.error(Wrong::FieldTwice, at);
            s.wrong = true;
        }
        s.fields.push(n as u32);
        Some(ty)
    }
    /// A union gets one field: the value is written there, and the rest of it is nothing.
    fn union_end(&mut self, s: Struct, first: u32) -> Val {
        let [field] = s.fields[..] else {
            if !s.wrong {
                self.error(Wrong::UnionFieldCount, first)
            }
            self.unwait_many(s.fields.len());
            return Val { ty: s.ty, ..self.error_val() };
        };
        let op = self.unwait();
        let proj = Proj::Field { variant: 0, field };
        let ty = self.proj_ty(s.ty, proj);
        self.flush();
        let local = self.new_local(s.ty, None);
        self.s.loose[local.index()] = true;
        self.begin_life(local, None);
        let part = self.project(Pl::of(local), proj);
        let place = self.place_id(part);
        self.emit_store(ty, place, op);
        self.s.holds[local.index()] = op;
        // It is read once, so it can be moved also if it could be copied.
        let whole = self.place_id(Pl::of(local));
        self.val(s.ty, Is::Op(Operand::moved(whole)))
    }
    pub fn struct_end(&mut self, s: Struct, base: Option<Val>, first: u32) -> Val {
        if self.sol.adt(s.adt).is_union && base.is_none() {
            return self.union_end(s, first);
        }
        let count = self.sol.adt(s.adt).variants[s.variant as usize].fields.len();
        if base.is_none() && !s.wrong && s.fields.len() < count {
            self.error(Wrong::FieldLeftOut, first)
        }
        if s.wrong || base.is_none() && s.fields.len() != count {
            self.unwait_many(s.fields.len());
            return Val { ty: s.ty, ..self.error_val() };
        }
        // `..base` names the others, too.
        let others = self.sol.adt(s.adt).variants[s.variant as usize].fields.iter().enumerate();
        let mut others = others.filter(|(n, _)| !s.fields.contains(&(*n as u32)));
        if base.is_some() && others.any(|(_, field)| !self.is_visible_at(first, field.within)) {
            self.error(Wrong::PrivateField, first)
        }
        self.struct_done(s.ty, s.variant, &s.fields, count, base)
    }
}

impl Elements {
    pub fn want<W: Door>(&self, check: &mut Check<'_, '_, W>) -> Want {
        check.hint(self.now.unwrap_or(self.to))
    }
}
