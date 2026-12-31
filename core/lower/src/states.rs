//! Coroutines: a fn that rests is one that is called again and goes on by a number in its state. Its captures, that
//! number and all that it keeps lie behind the pointer that it is called with, as the captures of a closure do.

use crate::calls::CallAs;
use crate::ir::{told, Node, Op as Out, Ref, Ty, NONE};
use crate::lower::{Pass, Res};
use crate::order::Span;
use crate::places::{Place, Spot, Value, Way};
use crate::resting::{Resting, What};
use crate::rows::{Class, Row, RowId};
use crate::target::{no, Refused, Target};
use derust_body::code::{By, Coroutine, FnCode, Inst, InstId, LabelId, Op, Operand, PlaceId, View};
use derust_traits::items::CoroutineKind;

/// The number in the state, where it is no place to go on.
const BEGINS: i64 = 0;
const ENDED: i64 = 1;
/// It runs, or a panic went through it.
const PANICKED: i64 = 2;
/// That of the first `Yield`.
const FIRST: i64 = 3;

/// How large the number of a coroutine with so many places to rest has to be, as log2 of its bytes. Its highest bit
/// says that what is there is to be dropped.
pub fn number_kind(rests: usize) -> u8 {
    match rests as i64 + FIRST {
        ..0x80 => 0,
        0x80..0x8000 => 1,
        _ => 2,
    }
}

/// What is known of the coroutine that is written.
#[derive(Default)]
pub(crate) struct States {
    /// Its number, in a register, until it is where it goes on: then 0.
    now: u32,
    /// Some place to go on is in a loop.
    has_loops: bool,
    /// Results that are kept: which, and the field.
    results: Vec<(InstId, u32, RowId)>,
    /// Flags for drops, and the fields that have them while it rests, with what they are when it begins.
    pub flags: Vec<(u32, u32, bool)>,
    /// By place to rest, the label at which all is dropped that is there.
    dropped: Vec<u32>,
}

impl<T: Target> Pass<'_, T> {
    fn state_type(&self) -> Ty {
        self.k.ints[number_kind(self.fun.rests.len()) as usize]
    }
    fn highest(&self) -> i64 {
        1 << ((8 << number_kind(self.fun.rests.len())) - 1)
    }
    /// The field with the number, behind the captures.
    fn number_field(&self) -> u32 {
        self.fun.captures.len() as u32
    }
    pub fn own_field(&mut self, n: u32, row: RowId) -> Res<Place> {
        let (at, coroutine) = self.env.ok_or(Refused::NoSuchCapture)?;
        let of = *self.s.rows.row(row);
        let spot = if of.class == Class::Unit && !of.drops {
            Spot::Nothing
        } else {
            let ty = self.s.rows.row(coroutine).ty;
            Spot::At(self.w.one(Out::FIELD, ty, at, n), 0)
        };
        Ok(Place { spot, row })
    }
    fn set_number(&mut self, n: i64) -> Res<()> {
        let row = self.s.rows.of_ty(self.t, self.state_type())?;
        let place = self.own_field(self.number_field(), row)?;
        let way = Way::One(self.w.number(n));
        self.write(place, Value { way, row: Some(row) })
    }

    /// A coroutine of type `ty` was made at this address: it has not begun.
    pub fn set_to_begin(&mut self, ty: Ty, at: Ref, made: &FnCode) {
        let number = self.k.ints[number_kind(made.rests.len()) as usize];
        let at = self.w.one(Out::FIELD, ty, at, made.captures.len() as u32);
        let begins = self.w.number(BEGINS);
        self.w.store(number, at, 0, begins)
    }
    /// Gives what it keeps its place in the state. What a panic or whoever drops it looks for gets its address at the
    /// beginning.
    pub fn find_kept(&mut self) -> Res<()> {
        let resting: &Resting = self.resting;
        self.s.states.results.clear();
        self.s.states.flags.clear();
        let first = self.number_field() + 1;
        for (n, kept) in resting.kept.iter().enumerate() {
            let (row, field) = (self.row_of(kept.ty)?, first + n as u32);
            match kept.what {
                What::Local(local) => {
                    let home = &mut self.s.homes[local.index()];
                    (home.row, home.field) = (Some(row), Some(field))
                }
                What::Result(inst) => self.s.states.results.push((inst, field, row)),
            }
        }
        self.s.states.results.sort_unstable_by_key(|(inst, ..)| *inst);
        for (local, capture, _) in &resting.in_captures {
            let row = self.row_of(self.code.locals[local.index()].ty)?;
            let home = &mut self.s.homes[local.index()];
            (home.row, home.field) = (Some(row), Some(*capture))
        }
        for node in &self.fun.drops {
            let local = self.code.places[node.place.index()].local.index();
            if let Some(field) = self.s.homes[local].field
                && self.s.homes[local].spot.is_none()
                && let Some(row) = self.s.homes[local].row
            {
                self.s.homes[local].spot = Some(self.own_field(field, row)?.spot)
            }
        }
        Ok(())
    }
    /// The way from the beginning to where it goes on.
    pub fn begin_states(&mut self) -> Res<()> {
        let count = self.fun.rests.len();
        let ty = self.state_type();
        let row = self.s.rows.of_ty(self.t, ty)?;
        let place = self.own_field(self.number_field(), row)?;
        let value = self.read(place);
        let value = self.one(value)?;
        let now = self.w.new_local(ty, 0);
        self.w.set(now, value);
        self.s.states.now = now;
        let place = |label: LabelId| self.s.order.place_of(self.fun.labels[label.index()].at);
        let is_in_loop = |at: u32| self.s.order.loops.iter().any(|span| span.from <= at && at < span.to);
        self.s.states.has_loops = self.fun.rests.iter().any(|rest| is_in_loop(place(rest.to)));
        self.s.states.dropped.clear();
        for _ in 0..=count {
            let label = self.w.new_label();
            self.s.states.dropped.push(label)
        }
        // If a panic goes through it, that is what it says.
        self.set_number(PANICKED)?;
        let begins = self.w.new_label();
        self.branch_if(Out::EQ, BEGINS, begins)?;
        for (flag, field, _) in self.s.states.flags.clone() {
            self.flag_back(flag, field)?
        }
        // It is dropped.
        let highest = self.highest();
        let goes_on = self.w.new_label();
        self.branch_if(Out::LT, highest, goes_on)?;
        let mut ways: Vec<(i64, u32)> = vec![(highest | BEGINS, self.s.states.dropped[count])];
        ways.extend((0..count).map(|n| (highest | (FIRST + n as i64), self.s.states.dropped[n])));
        self.choose(&ways)?;
        // It has ended, or a panic went through it: nothing is there.
        self.return_nothing()?;

        self.w.bind(goes_on);
        let ways = self.ways_into(None)?;
        self.choose(&ways.iter().map(|way| (way.0, way.1)).collect::<Vec<_>>())?;
        self.called_again()?;
        self.arrivals(&ways)?;
        self.w.bind(begins);
        for (_, field, on) in self.s.states.flags.clone() {
            self.keep_flag(field, on)?
        }
        Ok(())
    }
    /// At the head of loops that begin here: whoever came for a place in one of them goes on there.
    pub fn at_loop(&mut self, outer: Span) -> Res<()> {
        let ways = self.ways_into(Some(outer))?;
        if ways.is_empty() {
            return Ok(());
        }
        let is_new = self.w.new_label();
        self.branch_if(Out::EQ, BEGINS, is_new)?;
        self.choose(&ways.iter().map(|way| (way.0, way.1)).collect::<Vec<_>>())?;
        self.w.trap_never();
        self.arrivals(&ways)?;
        self.w.bind(is_new);
        Ok(())
    }
    /// For each place to go on in `within`, or everywhere: its number, the label for it, and which `Yield` it is if the
    /// label is still to be put. Of one in a loop further in, it is that of the loop.
    fn ways_into(&mut self, within: Option<Span>) -> Res<Vec<(i64, u32, Option<usize>)>> {
        let mut ways = vec![];
        for (n, rest) in self.fun.rests.iter().enumerate() {
            let inst = self.fun.labels[rest.to.index()].at;
            let place = self.s.order.place_of(inst);
            let is_in = |span: &Span| span.from <= place && place < span.to;
            if place == u32::MAX || within.is_some_and(|span| !is_in(&span)) {
                continue;
            }
            // The outer ones come first.
            let after = within.map(|span| span.from);
            let next = self
                .s
                .order
                .loops
                .iter()
                .find(|span| is_in(span) && after.is_none_or(|at| span.from > at));
            let number = FIRST + n as i64;
            match next {
                Some(span) => ways.push((number, self.s.label_at[span.head as usize], None)),
                None => ways.push((number, self.w.new_label(), Some(n))),
            }
        }
        Ok(ways)
    }
    fn arrivals(&mut self, ways: &[(i64, u32, Option<usize>)]) -> Res<()> {
        for (_, label, rest) in ways {
            let Some(rest) = rest else { continue };
            self.w.bind(*label);
            if self.w.dead {
                continue;
            }
            // No loop on the way takes it for one that is to go on in it.
            if self.s.states.has_loops {
                let none = self.w.number(BEGINS);
                self.w.set(self.s.states.now, none);
            }
            let rest = self.fun.rests[*rest];
            if let Some(takes) = rest.takes {
                self.take_argument(takes)?
            }
            let to = self.label_of(rest.to.0);
            self.w.jump(to)
        }
        Ok(())
    }

    /// What this call has brought goes where the `Yield` wants it.
    fn take_argument(&mut self, to: PlaceId) -> Res<()> {
        let first = self.code.locals.iter().position(|local| local.owner == self.owner);
        let first = first.ok_or(Refused::NoSuchPart)?;
        let place = self.code.places[to.index()];
        // Most have one variable for all of them.
        if place.local.index() == first && place.len == 0 {
            return Ok(());
        }
        let from = self.begin_local(first)?;
        let value = self.read(from);
        self.store(to, value)
    }
    fn branch_if(&mut self, op: Out, n: i64, label: u32) -> Res<()> {
        let n = self.w.number(n);
        let is = self.w.two(op, self.state_type(), Ref::local(self.s.states.now), n);
        self.w.branch(true, is, label);
        Ok(())
    }
    /// Goes to the label beside its number. They stand in order, so of many a few are asked.
    fn choose(&mut self, ways: &[(i64, u32)]) -> Res<()> {
        if ways.len() > 6 {
            let (low, high) = ways.split_at(ways.len() / 2);
            let below = self.w.new_label();
            self.branch_if(Out::LT, high[0].0, below)?;
            self.choose(high)?;
            // Those that are none of these are told apart behind all.
            let behind = self.w.new_label();
            self.w.jump(behind);
            self.w.bind(below);
            self.choose(low)?;
            self.w.bind(behind);
            return Ok(());
        }
        for (n, label) in ways {
            self.branch_if(Out::EQ, *n, *label)?
        }
        Ok(())
    }
    /// It is called although it has ended, or a panic went through it.
    fn called_again(&mut self) -> Res<()> {
        let Coroutine { kind, ended, .. } = self.fun.coroutine.ok_or(Refused::NoSuchKind)?;
        let has_panicked = self.w.new_label();
        self.branch_if(Out::NE, ENDED, has_panicked)?;
        match ended {
            // It drops nothing, and has ended then again.
            Some(gives) => {
                let first = self.fun.insts[0];
                self.return_(Inst { op: Op::Return, a: gives.bits(), b: 0, ..first }, gives)?
            }
            None => {
                self.set_number(ENDED)?;
                self.panics_as(kind, false)?
            }
        }
        self.w.bind(has_panicked);
        self.panics_as(kind, true)
    }
    fn panics_as(&mut self, kind: CoroutineKind, has_panicked: bool) -> Res<()> {
        let number = self.t.resumed(kind, has_panicked)?;
        let never = self.s.rows.of_ty(self.t, self.k.never)?;
        // Nothing of it is there.
        self.pinned = true;
        let (inst, _) = self.emit_to(number, never, CallAs::PLAIN, None)?;
        self.pinned = false;
        self.w.tell_at(inst, self.fun.at.first().copied().unwrap_or(0), told::CALL);
        Ok(())
    }

    // Where it rests.

    /// All that is dropped in this call is dropped: what the next one is to do.
    pub fn end_call(&mut self, x: Inst) -> Res<()> {
        if self.fun.coroutine.is_none() {
            return Ok(());
        }
        self.set_number(if x.op == Op::Yield { FIRST + x.b as i64 } else { ENDED })
    }
    /// Behind all other code: what is dropped of one that nobody calls any more.
    pub fn write_drops(&mut self) -> Res<()> {
        for n in 0..self.fun.rests.len() {
            self.w.bind(self.s.states.dropped[n]);
            if self.w.dead {
                continue;
            }
            let is_it = |x: &Inst| x.op == Op::Yield && x.b == n as u32;
            let inst = self.fun.insts.iter().position(is_it).ok_or(Refused::NoSuchKind)?;
            self.inst = inst as u32;
            self.leave(self.fun.rests[n].drops, usize::MAX)?;
            self.return_nothing()?;
        }
        self.w.bind(self.s.states.dropped[self.fun.rests.len()]);
        if self.w.dead {
            return Ok(());
        }
        self.drop_captures()?;
        self.return_nothing()
    }
    /// It has not begun: in order, and the others also if one panics.
    fn drop_captures(&mut self) -> Res<()> {
        let mut found = vec![];
        for (n, capture) in self.fun.captures.iter().enumerate() {
            if capture.by != By::Move {
                continue;
            }
            let place = self.capture(n)?;
            let row = *self.s.rows.row(place.row);
            if let (Spot::At(at, offset), true) = (place.spot, row.drops) {
                found.push((row.ty, at, offset))
            }
        }
        let mut due = vec![NONE];
        for (ty, at, offset) in found.iter().rev() {
            let up = *due.last().expect("one at least");
            self.w
                .b
                .nodes
                .push(Node { ty: *ty, at: *at, offset: *offset, x: 0, b: NONE, up });
            due.push(self.w.b.nodes.len() as u32 - 1);
        }
        for (ty, at, offset) in found {
            due.pop();
            if self.w.unwinds {
                self.set_due(*due.last().expect("one is below each"))
            }
            self.w.drop_at(ty, at, offset, 0, NONE);
        }
        Ok(())
    }
    /// Nobody looks at what a call gives that only drops.
    fn return_nothing(&mut self) -> Res<()> {
        let Row { class, ty, .. } = *self.s.rows.row(self.ret.ok_or(Refused::NotAType)?);
        if let Some(at) = self.ret_at {
            self.return_from(at, ty);
            return Ok(());
        }
        let zero = self.w.number(0);
        let mut used = || {
            self.w.uses(zero);
            zero
        };
        let (first, second) = match class {
            Class::One => (used(), Ref::NONE),
            Class::Two => (used(), used()),
            Class::Unit | Class::Memory => (Ref::NONE, Ref::NONE),
        };
        self.w.raw(Out::RET, 0, self.k.unit, first.0, second.0);
        self.w.dead = true;
        Ok(())
    }

    // What it keeps.

    /// The instruction that is written has given something that is kept.
    pub fn keep_result(&mut self) -> Res<()> {
        let inst = InstId::new(self.inst as usize);
        let Ok(at) = self.s.states.results.binary_search_by_key(&inst, |kept| kept.0) else {
            return Ok(());
        };
        let (_, field, row) = self.s.states.results[at];
        let value = self.s.values[self.inst as usize];
        // That is looked up again.
        if matches!(value.way, Way::Variant(_)) {
            return Ok(());
        }
        self.release(value.way);
        let place = self.own_field(field, row)?;
        self.write(place, value)
    }
    pub fn kept_result(&mut self, inst: InstId) -> Res<Option<Value>> {
        let Ok(at) = self.s.states.results.binary_search_by_key(&inst, |kept| kept.0) else {
            return Ok(None);
        };
        let x = self.fun.insts[inst.index()];
        if x.op == Op::Variant {
            // Its place stays as it is while the arms of a `match` ask, one after the other, and their guards rest.
            return self.variant_of(x).map(Some);
        }
        let (_, field, row) = self.s.states.results[at];
        let place = self.own_field(field, row)?;
        Ok(Some(self.read(place)))
    }
    /// A captured value that stays where it is, though it has got a variable of its own.
    pub fn is_in_place(&mut self, x: Inst) -> Res<bool> {
        let inst = InstId::new(self.inst as usize);
        if !self.resting.in_captures.iter().any(|(.., moves)| *moves == inst) {
            return Ok(false);
        }
        if let View::Move(from) = Operand::of_bits(x.b).view() {
            self.is_moved(from)?
        }
        self.is_there(PlaceId(x.a))?;
        Ok(true)
    }

    // Flags.

    /// A flag has a field of its own, behind all others.
    pub fn keeps_flag(&mut self, flag: u32, on: bool) {
        let states = &mut self.s.states;
        let field = self.fun.captures.len() + 1 + self.resting.kept.len() + states.flags.len();
        states.flags.push((flag, field as u32, on))
    }
    pub fn keep_flag(&mut self, field: u32, on: bool) -> Res<()> {
        let row = self.s.rows.of_ty(self.t, self.k.ints[0])?;
        let place = self.own_field(field, row)?;
        let way = Way::One(self.w.number(on.into()));
        self.write(place, Value { way, row: Some(row) })
    }
    fn flag_back(&mut self, flag: u32, field: u32) -> Res<()> {
        let row = self.s.rows.of_ty(self.t, self.k.ints[0])?;
        let place = self.own_field(field, row)?;
        let value = self.read(place);
        let is = self.one(value)?;
        let end = self.w.new_label();
        self.w.raw(Out::DSET, 0, self.k.unit, flag, 0);
        self.w.branch(false, is, end);
        self.w.raw(Out::DSET, 1, self.k.unit, flag, 0);
        self.w.bind(end);
        Ok(())
    }
}
