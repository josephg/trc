//! One pass over the code of a fn or closure, in the order of `order.rs`. What is below an instruction is in
//! `places.rs`, `calls.rs`, `flow.rs` and `owned.rs`.

use crate::ir::{self, Body, Op as Out, Ref, Ty, told};
use crate::order::Order;
use crate::owned::Owned;
use crate::places::{Home, Place, Spot, Value, Way};
use crate::rows::{Class, Form, Passing, RowId, Rows};
use crate::target::{Constants, Known, Overflow, Refused, Target, no};
use crate::write::{Room, Writer};
use derust_body::code::{
    BinOp, By, ClosureId, Code, Coercion, Const, ConstIx, DropState, FnCode, Inst, InstId, Op, Operand, PlaceId, View,
};
use derust_body::items::ConstId;
use derust_body::types::{Ty as Term, Tys, TysAt};
use derust_traits::items::ParamKind;

pub type Res<T> = Result<T, Refused>;

/// What a thread keeps from body to body.
#[derive(Default)]
pub struct Lowerer {
    s: State,
    room: Room,
    bodies: Vec<Body>,
    known: Option<Known>,
    /// How many fns were written twice, and in how many blocks had to be moved.
    pub twice: usize,
    pub moved: usize,
}
#[derive(Default)]
pub(crate) struct State {
    pub rows: Rows,
    pub order: Order,
    pub homes: Vec<Home>,
    /// By instruction of the reader, what it gave.
    pub values: Vec<Value>,
    /// By instruction, the label in front of it; and of the first one of a loop, the one behind that.
    pub label_at: Vec<u32>,
    /// By place in the order: locals that begin there, as they are needed on both sides of a loop's edge.
    pub begins: Vec<(u32, u32)>,
    /// Loops that are open: the place where each ends, its first instruction, and the label for jumps back.
    pub open: Vec<(u32, u32, u32)>,
    pub owned: Owned,
    /// By capture of the closure, where it is, if a chain of drops names it.
    pub captures: Vec<Option<Place>>,
    /// Operands of the instruction that is written, and arguments of the call.
    pub parts: Vec<Value>,
    pub args: Vec<(Ref, Ty)>,
    pub arg_types: Vec<Ty>,
}

/// What has been made of a body.
pub struct Lowered<'a> {
    /// The body, then its closures.
    pub bodies: &'a mut [Body],
}

/// The body that is asked for.
#[derive(Clone, Copy)]
pub struct Wanted<'a> {
    pub code: &'a Code,
    /// The parameters of its item.
    pub params: &'a [ParamKind],
    pub ret: Term,
    pub unwinds: bool,
    pub overflow: Overflow,
}

impl Lowerer {
    /// See `Rows::asked`.
    pub fn asked(&self) -> [usize; 5] {
        self.s.rows.asked()
    }
    pub fn lower<'a>(&'a mut self, target: &mut impl Target, wanted: Wanted) -> Res<Lowered<'a>> {
        self.s.rows.begin(wanted.params);
        let count = wanted.code.fns.len();
        if self.bodies.len() < count {
            self.bodies.resize_with(count, Body::default);
        }
        if count > 1 {
            target.closures(wanted.code, wanted.params)?;
        }
        for n in 0..count {
            // Hardly ever a variable changes between the place where its value is taken and the one where it is used.
            // Then the fn is written once more, with a copy of each such value.
            if self.function(target, wanted, n, false)? == Changed::Yes {
                self.twice += 1;
                self.function(target, wanted, n, true)?;
            }
        }
        Ok(Lowered { bodies: &mut self.bodies[..count] })
    }
    fn function(&mut self, target: &mut impl Target, wanted: Wanted, n: usize, careful: bool) -> Res<Changed> {
        let known = self.known.get_or_insert_with(|| target.known());
        let fun = &wanted.code.fns[n];
        let mut pass = Pass {
            w: Writer::new(&mut self.bodies[n], &mut self.room, known.unit, known.floats, wanted.unwinds),
            code: wanted.code,
            fun,
            id: ClosureId::new(n),
            ret: None,
            ret_at: None,
            env: None,
            here: 0,
            inst: 0,
            entry: 0,
            stop: 0,
            next_loop: 0,
            next_unwind: 0,
            careful,
            changed: Changed::No,
            chain: None,
            pinned: false,
            overflow: wanted.overflow,
            t: target,
            s: &mut self.s,
            k: known,
        };
        pass.run(fun.signature.last().copied().unwrap_or(wanted.ret))?;
        let changed = pass.changed;
        self.moved += self.s.order.moved as usize;
        Ok(changed)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Changed {
    No,
    Yes,
}

pub(crate) struct Pass<'a, T> {
    pub code: &'a Code,
    pub fun: &'a FnCode,
    pub id: ClosureId,
    pub ret: Option<RowId>,
    /// Where the result goes, if that is an address.
    pub ret_at: Option<Ref>,
    /// Of a closure that holds something: the address of that, and its type.
    pub env: Option<(Ref, RowId)>,
    /// The place in the order that is being written, and the instruction there.
    pub here: u32,
    pub inst: u32,
    /// Instructions before this one run on every way through the body.
    pub entry: u32,
    /// The next place where something happens before the instruction.
    pub stop: u32,
    pub next_loop: usize,
    /// Behind the entry of `FnCode::unwind` that counts.
    pub next_unwind: usize,
    pub careful: bool,
    pub changed: Changed,
    /// The chain that `Writer::due` stands for.
    pub chain: Option<Option<derust_body::code::DropId>>,
    /// `Writer::due` stands for something else for now.
    pub pinned: bool,
    pub overflow: Overflow,
    pub t: &'a mut T,
    pub s: &'a mut State,
    pub w: Writer<'a>,
    pub k: &'a Known,
}

impl<'a, T: Target> Pass<'a, T> {
    fn run(&mut self, ret: Term) -> Res<()> {
        self.survey()?;
        // A body that was refused may have left some.
        self.s.args.clear();
        self.s.parts.clear();
        self.s.values.clear();
        self.s.values.resize(self.fun.insts.len(), Value::NONE);
        let ret = self.row_of(ret)?;
        self.ret = Some(ret);
        self.begin_params(ret)?;
        self.find_captures()?;
        self.entry = self.w.position();
        self.find_flags()?;
        if self.s.order.run.is_empty() {
            // A closure that is made where nobody comes.
            self.w.trap_never();
            return Ok(());
        }
        self.place_labels()?;
        for place in 0..self.s.order.run.len() as u32 {
            let inst = self.s.order.run[place as usize];
            (self.here, self.inst) = (place, inst);
            if place >= self.stop {
                self.arrive()?;
            }
            if self.w.dead {
                continue;
            }
            self.step(self.fun.insts[inst as usize])?;
            self.go_on();
        }
        self.end_loops(u32::MAX);
        if self.w.dead { Ok(()) } else { no(Refused::NoEnd) }
    }

    /// Parameters come as today's reader of bodies takes them.
    fn begin_params(&mut self, ret: RowId) -> Res<()> {
        self.w.b.ret = self.s.rows.row(ret).ty;
        if self.id != ClosureId(0) {
            // What it holds comes first, by address.
            let env = self.w.new_local(self.k.usize_, 0);
            if !self.fun.captures.is_empty() {
                let ty = self.t.closure(self.id);
                let row = self.s.rows.of_ty(self.t, ty)?;
                self.env = Some((Ref::local(env), row));
                self.w.b.params.push(env);
            }
        }
        let row = *self.s.rows.row(ret);
        if row.class == Class::Memory {
            let at = Ref::local(self.w.new_local(self.k.usize_, 0));
            self.w.b.result_at = Some(at);
            self.ret_at = Some(if row.passing == Passing::ByAddress {
                at
            } else {
                self.w.new_memory(row.ty)
            });
        }
        let first = match self.id {
            ClosureId(0) => 0,
            id => self.code.locals.iter().position(|local| local.owner == id).unwrap_or(0),
        };
        let params = first..first + self.fun.params as usize;
        for n in params.clone() {
            self.param(n)?;
        }
        // All of them are there from the start, so none goes to memory before the last one has its registers.
        for n in params {
            let Home { spot, row, in_memory } = self.s.homes[n];
            if in_memory && let (Some(spot @ Spot::Registers(_)), Some(row)) = (spot, row) {
                let value = self.read(Place { spot, row });
                self.s.homes[n].spot = None;
                let place = self.begin_local(n)?;
                self.write(place, value)?;
            }
        }
        Ok(())
    }
    fn param(&mut self, n: usize) -> Res<()> {
        let id = self.row_of(self.code.locals[n].ty)?;
        let row = *self.s.rows.row(id);
        let w = &mut self.w;
        let spot = match row.class {
            _ if matches!(row.form, Form::Slice | Form::Unsized) => return no(Refused::Unsized),
            Class::Unit => Spot::Nothing,
            Class::One | Class::Two => {
                let local = w.new_local(if row.class == Class::Two { self.k.usize_ } else { row.ty }, 0);
                w.b.params.push(local);
                if row.class == Class::Two {
                    let second = w.new_local(self.k.usize_, 0);
                    w.b.params.push(second);
                }
                Spot::Registers(local)
            }
            Class::Memory if row.passing == Passing::ByAddress => {
                let local = w.new_local(self.k.usize_, ir::local::OWNED);
                w.b.params.push(local);
                Spot::At(Ref::local(local), 0)
            }
            Class::Memory => {
                let at = w.new_memory(row.ty);
                match row.passing {
                    Passing::ByInstance => w.b.params.push(at.n() | ir::param::BY_INSTANCE),
                    Passing::TwoRegisters => w.b.params.extend([at.n() | ir::param::LOW, at.n() | ir::param::HIGH]),
                    Passing::OneRegister => w.b.params.push(at.n() | ir::param::LOW),
                    Passing::Nothing | Passing::ByAddress => {}
                }
                Spot::At(at, 0)
            }
        };
        let home = &mut self.s.homes[n];
        (home.row, home.spot) = (Some(id), Some(spot));
        Ok(())
    }

    /// Type arguments of a callee or constant.
    pub fn types_of(&self, list: Tys) -> &'a [Term] {
        match list.at {
            TysAt::List(at) => &self.code.tys[at as usize..][..list.len as usize],
            // Finished code has them all in its own list.
            TysAt::Term(_) => &[],
        }
    }
    pub fn row_of(&mut self, term: Term) -> Res<RowId> {
        self.s.rows.of(self.t, term)
    }

    /// What an instruction gave, for those that ask for it.
    fn gives(&mut self, way: Way, row: RowId) {
        self.s.values[self.inst as usize] = Value { way, row: Some(row) };
    }
    fn next(&self) -> Option<(u32, Inst)> {
        let inst = *self.s.order.run.get(self.here as usize + 1)?;
        Some((inst, self.fun.insts[inst as usize]))
    }
    /// Is this what the instruction gives that is being written?
    fn is_this(&self, operand: Operand) -> bool {
        operand.inst() == Some(InstId::new(self.inst as usize))
    }
    /// Memory for what this instruction gives: where it goes anyway, if nobody can look there before, or its own.
    pub fn room(&mut self, row: RowId) -> Res<(Ref, u32)> {
        let ty = self.s.rows.row(row).ty;
        match self.next() {
            Some((_, x)) if x.op == Op::Store && self.is_this(Operand::of_bits(x.b)) => {
                let place = self.code.places[x.a as usize];
                let n = place.local.index();
                // Its first use: nothing has its address yet.
                let is_new = place.len == 0 && self.is_own(n) && self.s.homes[n].spot.is_none();
                if is_new && let Spot::At(at, offset) = self.begin_local(n)?.spot {
                    return Ok((at, offset));
                }
            }
            Some((_, x)) if x.op == Op::Return && self.is_this(Operand::of_bits(x.a)) => {
                if let Some(at) = self.ret_at {
                    return Ok((at, 0));
                }
            }
            _ => {}
        }
        Ok((self.w.new_memory(ty), 0))
    }

    fn step(&mut self, x: Inst) -> Res<()> {
        let (a, b) = (Operand::of_bits(x.a), Operand::of_bits(x.b));
        match x.op {
            Op::Nop => {}
            Op::Use => {
                let value = self.operand(a)?;
                let row = value.row()?;
                let way = match value.way {
                    Way::Memory(at, offset) => {
                        let to = self.room(row)?;
                        self.w.copy(self.s.rows.row(row).ty, to.0, to.1, at, offset);
                        Way::Memory(to.0, to.1)
                    }
                    way => self.held(way, row, true),
                };
                self.gives(way, row);
            }
            Op::Bin => self.binary(x, a, b)?,
            Op::Un => {
                let value = self.operand(a)?;
                let row = value.row()?;
                match self.s.rows.row(row).form {
                    Form::Wide { signed } => {
                        let way = self.unary_wide(x, value, signed)?;
                        self.gives(way, row);
                        return Ok(());
                    }
                    Form::SoftFloat => return no(Refused::SoftFloat),
                    _ => {}
                }
                let r = self.one(value)?;
                let ty = self.s.rows.row(row).ty;
                let r = if x.flags == Inst::NOT {
                    if ty == self.k.bool_ {
                        self.not(r)
                    } else {
                        self.w.one(Out::NOT, ty, r, 0)
                    }
                } else {
                    self.due_now()?;
                    self.w.uses(r);
                    let r = self.w.raw_panics(Out::NEG, ir::goes::OPEN, ty, r.0, 0);
                    self.tell(told::NEGATE);
                    r
                };
                self.gives(Way::One(r), row);
            }
            Op::Cast => {
                let value = self.operand(a)?;
                let to = self.row_of(x.ty)?;
                let way = self.cast(value, to)?;
                self.gives(way, to);
            }
            Op::Coerce => {
                let value = self.operand(a)?;
                let to = self.row_of(x.ty)?;
                let way = match Coercion::of_byte(x.flags) {
                    Some(Coercion::Unsize) => self.unsize(value, to)?,
                    Some(Coercion::FnPointer | Coercion::ClosurePointer) => {
                        let of = self.s.rows.row(value.row()?).ty;
                        Way::One(self.w.raw(Out::FNADDR, 0, self.k.usize_, 0, of.0))
                    }
                    Some(Coercion::ConstPointer | Coercion::UnsafePointer) => self.held(value.way, to, false),
                    None => return no(Refused::NoSuchKind),
                };
                self.gives(way, to);
            }
            Op::Borrow => {
                let place = self.place(PlaceId(x.a))?;
                let row = self.row_of(x.ty)?;
                let way = match place.spot {
                    Spot::At(at, offset) => Way::One(self.w.address(at, offset)),
                    Spot::Long(at, length) => Way::Two(at, length),
                    // An address that is aligned to everything small, as today.
                    Spot::Nothing => {
                        let is_unit = self.s.rows.row(place.row).ty == self.k.unit;
                        Way::One(self.w.number(if is_unit { 1 } else { 8 }))
                    }
                    Spot::Registers(_) => return no(Refused::NotInMemory),
                };
                let way = self.held(way, row, false);
                self.gives(way, row);
            }
            Op::Make => self.make(x)?,
            Op::Repeat => self.repeat(x, a)?,
            Op::Closure => self.make_closure(x)?,
            Op::Call => self.call(x)?,
            Op::Variant => self.variant(x)?,
            Op::Len => {
                let place = self.place(PlaceId(x.a))?;
                let row = self.row_of(x.ty)?;
                let length = self.length(place)?;
                self.gives(Way::One(length), row);
            }
            Op::Bounds => {
                let place = self.place(PlaceId(x.a))?;
                let length = self.length(place)?;
                let index = self.operand(b)?;
                let index = self.one(index)?;
                if let (Some(index), Some(length)) = (self.w.known(index), self.w.known(length))
                    && (index as u64) < length as u64
                {
                    return Ok(());
                }
                self.due_now()?;
                self.w.two(Out::CHKIDX, self.k.usize_, index, length);
                self.tell(told::INDEX);
            }
            Op::Store => {
                let value = self.operand(b)?;
                self.store(PlaceId(x.a), value)?;
            }
            Op::Join => {
                let join = &self.code.joins[x.a as usize];
                let mut value = self.operand(b)?;
                let inst = self.inst;
                if let Some((_, change)) = join.changes.iter().find(|(before, _)| inst < *before) {
                    let to = self.place(join.place)?.row;
                    let way = match change {
                        Coercion::Unsize => self.unsize(value, to)?,
                        Coercion::FnPointer | Coercion::ClosurePointer => {
                            let of = self.s.rows.row(value.row()?).ty;
                            Way::One(self.w.raw(Out::FNADDR, 0, self.k.usize_, 0, of.0))
                        }
                        Coercion::ConstPointer | Coercion::UnsafePointer => value.way,
                    };
                    value = Value { way, row: Some(to) };
                }
                self.store(join.place, value)?;
            }
            Op::Drop => self.drop_place(x)?,
            Op::Format => self.format(x)?,
            Op::Jump => {
                let label = self.label_of(x.a);
                self.w.jump(label);
            }
            Op::Exit => {
                self.leave(chain_of(x.a), x.n as usize)?;
                let label = self.label_of(x.b);
                self.w.jump(label);
            }
            Op::Unless => {
                let condition = self.operand(a)?;
                let condition = self.one(condition)?;
                let label = self.label_of(x.b);
                self.w.branch(false, condition, label);
            }
            Op::Switch => self.switch(x, a)?,
            Op::Return => self.return_(x, a)?,
            Op::Unreachable => self.w.trap_never(),
        }
        Ok(())
    }

    pub fn tell(&mut self, kind: u32) {
        let token = self.fun.at.get(self.inst as usize).copied().unwrap_or(0);
        self.w.tell(token, kind);
    }

    fn return_(&mut self, x: Inst, a: Operand) -> Res<()> {
        let ret = self.ret.ok_or(Refused::NotAType)?;
        let ty = self.s.rows.row(ret).ty;
        let value = self.operand(a)?;
        // It is read before the drops, which may free what it is in.
        if let Some(at) = self.ret_at {
            self.write(Place { spot: Spot::At(at, 0), row: ret }, Value { row: Some(ret), ..value })?;
            self.leave(chain_of(x.b), usize::MAX)?;
            let w = &mut self.w;
            match w.b.result_at {
                Some(to) if to != at => {
                    w.uses(at);
                    w.uses(to);
                    w.raw(Out::RETG, 0, ty, at.0, to.0);
                }
                _ => {
                    w.raw(Out::RET, 0, self.k.unit, Ref::NONE.0, Ref::NONE.0);
                }
            }
            w.dead = true;
            return Ok(());
        }
        let (first, second) = match value.way {
            Way::One(r) => (r, Ref::NONE),
            Way::Two(r, s) => (r, s),
            _ => (Ref::NONE, Ref::NONE),
        };
        self.w.goes_to_argument(first, 0);
        self.leave(chain_of(x.b), usize::MAX)?;
        let w = &mut self.w;
        for r in [first, second] {
            if r != Ref::NONE {
                w.uses(r);
            }
        }
        w.raw(Out::RET, 0, self.k.unit, first.0, second.0);
        w.dead = true;
        Ok(())
    }

    // Values that consist of others.

    fn make(&mut self, x: Inst) -> Res<()> {
        let id = self.row_of(x.ty)?;
        let row = *self.s.rows.row(id);
        let (list, variant) = (&self.code.lists[x.a as usize..][..x.b as usize], x.n as u32);
        match row.class {
            Class::Memory => {}
            Class::Unit => {
                self.gives(Way::Nothing, id);
                return Ok(());
            }
            _ => {
                let variant = self.s.rows.variant(self.t, id, variant)?;
                let n = variant.writes.ok_or(Refused::DoesNotFit)?;
                let r = self.w.number(n);
                self.gives(Way::One(r), id);
                return Ok(());
            }
        }
        if row.packed {
            return no(Refused::Packed);
        }
        // The operands are read before the place is written, as it may be the one they come from.
        let mut parts = std::mem::take(&mut self.s.parts);
        let first = parts.len();
        for operand in list {
            parts.push(self.operand(*operand)?);
        }
        let (at, offset) = self.room(id)?;
        for (n, value) in parts[first..].iter().enumerate() {
            self.put_part(id, variant, n as u32, (at, offset), *value)?;
        }
        parts.truncate(first);
        self.s.parts = parts;
        if row.form == Form::Enum {
            self.set_variant(id, variant, at, offset)?;
        }
        self.gives(Way::Memory(at, offset), id);
        Ok(())
    }
    /// Writes field or element `n` of the value at an address.
    pub fn put_part(&mut self, id: RowId, variant: u32, n: u32, (at, offset): (Ref, u32), value: Value) -> Res<()> {
        let of = Place { spot: Spot::At(at, offset), row: id };
        let place = if matches!(self.s.rows.row(id).form, Form::Array) {
            let row = self.s.rows.inner(self.t, id)?;
            if self.s.rows.row(id).laid {
                let size = self.t.size(self.s.rows.row(row).ty);
                Place { spot: Spot::At(at, offset + n * size), row }
            } else {
                let n = self.w.number(n as i64);
                self.element(of, n)?
            }
        } else {
            self.field(of, variant, n)?
        };
        self.write(place, value)
    }
    fn repeat(&mut self, x: Inst, a: Operand) -> Res<()> {
        let id = self.row_of(x.ty)?;
        let row = *self.s.rows.row(id);
        let value = self.operand(a)?;
        if row.class == Class::Unit || value.way == Way::Nothing {
            if row.class != Class::Unit {
                let (at, offset) = self.room(id)?;
                self.gives(Way::Memory(at, offset), id);
                return Ok(());
            }
            self.gives(Way::Nothing, id);
            return Ok(());
        }
        let inner = self.s.rows.inner(self.t, id)?;
        let ty = self.s.rows.row(inner).ty;
        let to = self.w.new_memory(row.ty);
        let (from, is_address) = match value.way {
            Way::One(r) => (r, false),
            Way::Memory(at, offset) => (self.w.address(at, offset), true),
            _ => {
                let at = self.w.new_memory(ty);
                self.write(Place { spot: Spot::At(at, 0), row: inner }, value)?;
                (at, true)
            }
        };
        self.w.fill(ty, to, from, is_address, row.count);
        self.gives(Way::Memory(to, 0), id);
        Ok(())
    }
    fn make_closure(&mut self, x: Inst) -> Res<()> {
        let id = ClosureId(x.a);
        let ty = self.t.closure(id);
        let row = self.s.rows.of_ty(self.t, ty)?;
        let (at, offset) = self.room(row)?;
        for (n, capture) in self.code.fns[id.index()].captures.iter().enumerate() {
            let place = self.place(capture.place)?;
            // Where it lies in the closure is known once all closures are.
            let base = self.w.address(at, offset);
            let part = self.s.rows.field(self.t, row, 0, n as u32)?;
            let value = if capture.by == By::Move {
                let value = self.read(place);
                self.is_moved(capture.place)?;
                value
            } else {
                let way = match place.spot {
                    Spot::At(at, offset) => Way::One(self.w.address(at, offset)),
                    Spot::Long(at, length) => Way::Two(at, length),
                    Spot::Nothing => Way::One(self.w.number(8)),
                    Spot::Registers(_) => return no(Refused::NotInMemory),
                };
                Value { way, row: Some(part.row) }
            };
            if value.way != Way::Nothing {
                let to = self.w.one(Out::FIELD, ty, base, part.number);
                self.write(Place { spot: Spot::At(to, 0), row: part.row }, value)?;
            }
        }
        self.gives(Way::Memory(at, offset), row);
        Ok(())
    }

    // Constants.

    pub fn constant(&mut self, at: ConstIx) -> Res<Value> {
        let (ty, what) = &self.code.consts[at.index()];
        let id = self.row_of(*ty)?;
        let row = *self.s.rows.row(id);
        let way = match what {
            Const::Int(n) => {
                match row.form {
                    Form::Wide { .. } => self.wide_number(*n),
                    _ if row.class == Class::One => Way::One(self.w.number(*n as i64)),
                    _ => return no(Refused::DoesNotFit),
                }
            }
            Const::Float(_) if row.form == Form::SoftFloat => return no(Refused::SoftFloat),
            Const::Float(text) => {
                let bits = self.t.float(*text, row.ty)?;
                Way::One(self.w.number(bits))
            }
            Const::Empty if row.class == Class::Memory => Way::Memory(self.w.new_memory(row.ty), 0),
            Const::Empty => Way::Nothing,
            Const::Str(text) => {
                let (object, length) = self.t.text(*text)?;
                match length {
                    Some(length) => Way::Two(Ref::object(object), self.w.number(length as i64)),
                    None => Way::One(Ref::object(object)),
                }
            }
            Const::Item(item, args) => match self.item(*item, *args, row.ty)? {
                Constants::Number(n) => Way::One(self.w.number(n)),
                Constants::Wide(n) => self.wide_number(n),
                Constants::Object(object, offset) => {
                    self.read(Place { spot: Spot::At(Ref::object(object), offset), row: id }).way
                }
                Constants::Static(object) => Way::One(Ref::object(object)),
                Constants::Late(which, args) if row.class == Class::One && row.form == Form::Other => {
                    Way::One(self.w.raw(Out::ACONST, 0, row.ty, which, args))
                }
                Constants::Late(which, args) => {
                    let at = self.w.raw(Out::ACADDR, 0, self.k.usize_, which, args);
                    self.read(Place { spot: Spot::At(at, 0), row: id }).way
                }
            },
            Const::Param(term) => {
                let param = self.row_of(*term)?;
                if let Form::Wide { .. } = row.form {
                    let (param, word) = (self.s.rows.row(param).ty, self.k.ints[3]);
                    let [low, high] =
                        self.k.const_param_words.map(|which| self.w.raw(Out::ACONST, 0, word, which, param.0));
                    return Ok(Value { way: Way::Two(low, high), row: Some(id) });
                }
                if row.class != Class::One {
                    return no(Refused::ConstantParameter);
                }
                let param = self.s.rows.row(param).ty;
                Way::One(self.w.raw(Out::ACONST, 0, row.ty, self.k.const_param, param.0))
            }
            Const::Format => return no(Refused::Literal),
            Const::Ref(inner) => self.lent_constant(*inner)?,
            Const::Tree { variant, parts } => return self.constant_tree(id, *variant, parts),
            Const::Un { .. }
            | Const::Bin { .. }
            | Const::Cast(_)
            | Const::Coerce { .. }
            | Const::Repeat(_)
            | Const::Call { .. }
            | Const::Field { .. } => return no(Refused::ComputedConstant),
        };
        Ok(Value { way, row: Some(id) })
    }
    fn item(&mut self, id: ConstId, args: Tys, ty: Ty) -> Res<Constants> {
        self.s.arg_types.clear();
        for term in self.types_of(args) {
            if let Some(row) = self.s.rows.of_argument(self.t, *term)? {
                self.s.arg_types.push(self.s.rows.row(row).ty);
            }
        }
        self.t.constant(id, &self.s.arg_types, ty)
    }
    #[inline(never)]
    fn constant_tree(&mut self, id: RowId, variant: u32, parts: &[ConstIx]) -> Res<Value> {
        let row = *self.s.rows.row(id);
        let way = match row.class {
            Class::Unit => Way::Nothing,
            Class::Memory => {
                let at = self.w.new_memory(row.ty);
                for (n, part) in parts.iter().enumerate() {
                    let value = self.constant(*part)?;
                    self.put_part(id, variant, n as u32, (at, 0), value)?;
                }
                if row.form == Form::Enum {
                    self.set_variant(id, variant, at, 0)?;
                }
                Way::Memory(at, 0)
            }
            _ => {
                let variant = self.s.rows.variant(self.t, id, variant)?;
                Way::One(self.w.number(variant.writes.ok_or(Refused::DoesNotFit)?))
            }
        };
        Ok(Value { way, row: Some(id) })
    }
    /// The address of a constant that lives for ever.
    #[inline(never)]
    fn lent_constant(&mut self, at: ConstIx) -> Res<Way> {
        let (ty, what) = &self.code.consts[at.index()];
        let id = self.row_of(*ty)?;
        if let Const::Item(..) = what
            && let Way::Memory(at, offset) = self.constant(at)?.way
        {
            return Ok(Way::One(self.w.address(at, offset)));
        }
        let row = *self.s.rows.row(id);
        if !row.laid {
            return no(Refused::ReferenceToOpenConstant);
        }
        let mut bytes = vec![0; self.t.size(row.ty) as usize];
        let mut addresses = Vec::new();
        self.bytes_of(at, &mut bytes, 0, &mut addresses)?;
        addresses.sort_unstable();
        Ok(Way::One(Ref::object(self.t.object(row.ty, bytes, addresses))))
    }
    /// The value of a scalar that is computed of constants.
    fn number_of(&mut self, at: ConstIx) -> Res<i64> {
        let (ty, what) = &self.code.consts[at.index()];
        let id = self.row_of(*ty)?;
        let scalar = self.s.rows.row(id).scalar;
        let computed = Refused::ReferenceToComputedConstant;
        if self.s.rows.row(id).class != Class::One || scalar & FLOAT != 0 {
            return no(computed);
        }
        let n = match what {
            Const::Int(n) => *n as i64,
            Const::Un { not: false, of } => self.number_of(*of)?.wrapping_neg(),
            Const::Un { not: true, of } if self.s.rows.row(id).ty == self.k.bool_ => 1 - self.number_of(*of)?,
            Const::Un { not: true, of } => !self.number_of(*of)?,
            Const::Cast(of) => self.number_of(*of)?,
            Const::Bin { op, sides } => {
                let of = self.row_of(self.code.consts[sides[0].index()].0)?;
                let scalar = self.s.rows.row(of).scalar;
                let [a, b] = [self.number_of(sides[0])?, self.number_of(sides[1])?];
                wrapping(operator_of(*op), a, b, scalar).ok_or(computed)?
            }
            _ => return no(computed),
        };
        Ok(wrapped(n, scalar))
    }
    fn bytes_of(&mut self, at: ConstIx, all: &mut [u8], offset: u32, addresses: &mut Vec<(u32, u32)>) -> Res<()> {
        let (ty, what) = &self.code.consts[at.index()];
        let id = self.row_of(*ty)?;
        let row = *self.s.rows.row(id);
        let size = self.t.size(row.ty) as usize;
        let mut put = |at: u32, n: i64, size: usize| {
            all[at as usize..][..size].copy_from_slice(&n.to_le_bytes()[..size]);
        };
        match what {
            Const::Empty => {}
            Const::Int(n) if size > 8 => all[offset as usize..][..size].copy_from_slice(&n.to_le_bytes()[..size]),
            Const::Int(n) => put(offset, *n as i64, size),
            Const::Float(_) if row.form == Form::SoftFloat => return no(Refused::SoftFloat),
            Const::Float(text) => put(offset, self.t.float(*text, row.ty)?, size),
            Const::Str(text) => {
                let (object, length) = self.t.text(*text)?;
                addresses.push((offset, object));
                if let Some(length) = length {
                    put(offset + 8, length as i64, 8);
                }
            }
            Const::Ref(inner) => {
                let Way::One(r) = self.lent_constant(*inner)? else {
                    return no(Refused::ReferenceToOpenConstant);
                };
                if r.kind() != ir::Kind::Object {
                    return no(Refused::ReferenceToOpenConstant);
                }
                addresses.push((offset, r.n()));
            }
            Const::Tree { variant, parts } if row.form != Form::Enum => {
                for (n, part) in parts.iter().enumerate() {
                    let at = if row.form == Form::Array {
                        let inner = self.s.rows.inner(self.t, id)?;
                        n as u32 * self.t.size(self.s.rows.row(inner).ty)
                    } else {
                        self.s.rows.field(self.t, id, *variant, n as u32)?.offset
                    };
                    self.bytes_of(*part, all, offset + at, addresses)?;
                }
            }
            Const::Un { .. } | Const::Bin { .. } | Const::Cast(_) => {
                let n = self.number_of(at)?;
                put(offset, n, size);
            }
            Const::Item(item, args) => match self.item(*item, *args, row.ty)? {
                Constants::Number(n) if size <= 8 => put(offset, n, size),
                Constants::Wide(n) => all[offset as usize..][..size].copy_from_slice(&n.to_le_bytes()[..size]),
                _ => return no(Refused::ReferenceToConstantWithItem),
            },
            _ => return no(Refused::ReferenceToConstantWithItem),
        }
        Ok(())
    }

    /// An operator on two scalars.
    fn binary(&mut self, x: Inst, a: Operand, b: Operand) -> Res<()> {
        let op = operator_of(BinOp::of_byte(x.flags).ok_or(Refused::NoSuchKind)?);
        let left = self.operand(a)?;
        let id = self.row_of(x.ty)?;
        if let Way::Variant(r) = left.way {
            // Which variant is there: seen by its scalar, without the number.
            let right = self.operand(b)?;
            let right = self.one(right)?;
            let n = self.w.known(right).ok_or(Refused::VariantAsValue)?;
            let is = self.is_variant(left.row()?, r, n as u32)?;
            let is = if op == Out::NE { self.not(is) } else { is };
            self.gives(Way::One(is), id);
            return Ok(());
        }
        let row = *self.s.rows.row(left.row()?);
        let right = self.operand(b)?;
        match (row.form, self.s.rows.row(right.row()?).form) {
            (Form::Wide { .. }, _) | (_, Form::Wide { .. }) => {
                let way = self.binary_wide(op, left, right)?;
                self.gives(way, id);
                return Ok(());
            }
            (Form::SoftFloat, _) => return no(Refused::SoftFloat),
            _ => {}
        }
        if row.class == Class::Unit {
            let r = self.w.number(matches!(op, Out::EQ | Out::LE | Out::GE) as i64);
            self.gives(Way::One(r), id);
            return Ok(());
        }
        let of = left.row()?;
        let (left, right) = (self.one(left)?, self.one(right)?);
        let r = if op == Out::REM && row.scalar & FLOAT != 0 {
            self.float_remainder(row, of, left, right)?
        } else {
            self.operator(op, row.ty, row.scalar, left, right)?
        };
        self.gives(Way::One(r), id);
        Ok(())
    }
    pub fn operator(&mut self, op: Out, ty: Ty, scalar: u8, left: Ref, right: Ref) -> Res<Ref> {
        if let (Some(a), Some(b)) = (self.w.known(left), self.w.known(right))
            && let Some(n) = folded(op, a, b, scalar)
        {
            return Ok(self.w.number(n));
        }
        if !op.is_checked() {
            return Ok(self.w.two(op, ty, left, right));
        }
        self.due_now()?;
        let r = self.w.two(op, ty, left, right);
        self.tell(told::OPERATOR);
        Ok(r)
    }
    pub fn not(&mut self, condition: Ref) -> Ref {
        if let Some(n) = self.w.known(condition) {
            return self.w.number(1 - n);
        }
        if self.w.negate(condition, self.k.floats) {
            return condition;
        }
        let one = self.w.number(1);
        self.w.two(Out::XOR, self.k.bool_, condition, one)
    }

    fn cast(&mut self, value: Value, to: RowId) -> Res<Way> {
        let (id, value) = (to, self.discriminant(value)?);
        let (from, to) = (*self.s.rows.row(value.row()?), *self.s.rows.row(to));
        if from.ty == to.ty {
            return Ok(value.way);
        }
        match (from.form, to.form, value.way) {
            (Form::Pointer, Form::Pointer, Way::Two(at, length)) => {
                return Ok(if to.class == Class::Two {
                    Way::Two(at, length)
                } else {
                    Way::One(at)
                });
            }
            (Form::Pointer, Form::Pointer, _) if to.class == Class::Two => return no(Refused::Cast),
            (Form::FnName | Form::Closure, ..) => {
                let way = Way::One(self.w.raw(Out::FNADDR, 0, self.k.usize_, 0, from.ty.0));
                if to.form != Form::Other && !matches!(to.form, Form::Wide { .. }) {
                    return Ok(way);
                }
                // To an integer it goes as the address that it is.
                let word = self.s.rows.of_ty(self.t, self.k.usize_)?;
                return self.cast(Value { way, row: Some(word) }, id);
            }
            (Form::SoftFloat, ..) | (_, Form::SoftFloat, _) => return no(Refused::SoftFloat),
            (Form::Wide { .. }, ..) | (_, Form::Wide { .. }, _) => return self.cast_wide(value, id),
            _ => {}
        }
        if from.class != Class::One || to.class != Class::One {
            return no(Refused::Cast);
        }
        let r = self.one(value)?;
        let floats = (from.scalar | to.scalar) & FLOAT != 0;
        if !floats && let Some(n) = self.w.known(r) {
            return Ok(Way::One(self.w.number(wrapped(n, to.scalar))));
        }
        // Of the same width, or both of 8 bytes: the register is already as it should be.
        let same = from.scalar == to.scalar || !floats && from.scalar & 3 == 3 && to.scalar & 3 == 3;
        Ok(Way::One(if same {
            r
        } else {
            self.w.one(Out::CAST, to.ty, r, from.ty.0)
        }))
    }
    /// The number that an enum without fields is as an integer.
    fn discriminant(&mut self, value: Value) -> Res<Value> {
        let Way::Variant(r) = value.way else {
            return Ok(value);
        };
        let id = value.row()?;
        let way = match self.s.rows.row(id).class {
            Class::One => Way::One(r),
            Class::Unit => {
                let only = self.s.rows.variant(self.t, id, 0)?.writes.ok_or(Refused::NoSuchPart)?;
                Way::One(self.w.number(only))
            }
            _ => return no(Refused::WideDiscriminant),
        };
        Ok(Value { way, ..value })
    }
    /// `&[T; n]` as `&[T]`, `&T` as `&dyn Trait`, and the same in a `Box`.
    fn unsize(&mut self, value: Value, to: RowId) -> Res<Way> {
        let from = value.row()?;
        let forms = (self.s.rows.row(from).form, self.s.rows.row(to).form);
        let in_box = match forms {
            (Form::Pointer, Form::Pointer) => None,
            (Form::Box { offset, wide: false }, Form::Box { offset: to, wide: true }) => Some((offset, to)),
            _ => return no(Refused::Unsize),
        };
        let (sized, unsized_) = (self.s.rows.inner(self.t, from)?, self.s.rows.inner(self.t, to)?);
        let at = match (in_box, value.way) {
            (None, _) => self.one(value)?,
            (Some((before, _)), Way::Memory(at, offset)) => self.w.load(self.k.usize_, at, offset + before),
            _ => return no(Refused::NotInMemory),
        };
        let more = match (self.s.rows.row(sized).form, self.s.rows.row(unsized_).form) {
            (Form::Array | Form::OpenArray, Form::Slice) => self.length_of(sized),
            // To another trait it is a step in the table, and a struct may end in what loses its size.
            (Form::Unsized | Form::Slice, _) | (_, Form::Slice) => return no(Refused::Unsize),
            (_, Form::Unsized) => {
                let both = self.t.tuple(&[self.s.rows.row(sized).ty, self.s.rows.row(unsized_).ty]);
                self.w.raw(Out::FNADDR, 0, self.k.usize_, ir::TABLE, both.0)
            }
            _ => return no(Refused::Unsize),
        };
        let Some((_, offset)) = in_box else {
            return Ok(Way::Two(at, more));
        };
        let (room, before) = self.room(to)?;
        self.w.store(self.k.usize_, room, before + offset, at);
        self.w.store(self.k.usize_, room, before + offset + 8, more);
        Ok(Way::Memory(room, before))
    }
}

/// In `Row::scalar`: it is a float.
pub(crate) const FLOAT: u8 = 1 << 4;

pub(crate) fn chain_of(bits: u32) -> Option<derust_body::code::DropId> {
    bits.checked_sub(1).map(derust_body::code::DropId)
}
pub(crate) fn state_of(byte: u8) -> Res<DropState> {
    DropState::of_byte(byte).ok_or(Refused::NoSuchKind)
}
pub(crate) fn moved(operand: Operand) -> Option<PlaceId> {
    match operand.view() {
        View::Move(place) => Some(place),
        _ => None,
    }
}

/// `n` as a scalar of this kind has it in a register.
pub(crate) fn wrapped(n: i64, scalar: u8) -> i64 {
    let unused = 64 - (8 << (scalar & 3));
    if scalar & 4 != 0 {
        n << unused >> unused
    } else {
        ((n as u64) << unused >> unused) as i64
    }
}
fn operator_of(op: BinOp) -> Out {
    match op {
        BinOp::Add => Out::ADD,
        BinOp::Sub => Out::SUB,
        BinOp::Mul => Out::MUL,
        BinOp::Div => Out::DIV,
        BinOp::Rem => Out::REM,
        BinOp::BitAnd => Out::AND,
        BinOp::BitOr => Out::OR,
        BinOp::BitXor => Out::XOR,
        BinOp::Shl => Out::SHL,
        BinOp::Shr => Out::SHR,
        BinOp::Eq => Out::EQ,
        BinOp::Ne => Out::NE,
        BinOp::Lt => Out::LT,
        BinOp::Le => Out::LE,
        BinOp::Gt => Out::GT,
        BinOp::Ge => Out::GE,
    }
}
/// The same, but a number that does not fit is cut off: whoever computes it has panicked before.
fn wrapping(op: Out, a: i64, b: i64, scalar: u8) -> Option<i64> {
    match op {
        Out::ADD => Some(a.wrapping_add(b)),
        Out::SUB => Some(a.wrapping_sub(b)),
        Out::MUL => Some(a.wrapping_mul(b)),
        Out::SHL => Some(a.wrapping_shl(b as u32)),
        Out::SHR => Some(a.wrapping_shr(b as u32)).filter(|_| scalar & 4 != 0 || a >= 0),
        Out::REM => a.checked_rem(b).filter(|_| scalar & 4 != 0 || a >= 0 && b > 0),
        _ => folded(op, a, b, scalar),
    }
}
/// What an operator gives for two numbers, if that is no panic.
pub(crate) fn folded(op: Out, a: i64, b: i64, scalar: u8) -> Option<i64> {
    if scalar & FLOAT != 0 || scalar == 0 {
        return None;
    }
    let wide = |n: i64| if scalar & 4 != 0 { n as i128 } else { n as u64 as i128 };
    let (x, y) = (wide(a), wide(b));
    let exact = match op {
        Out::ADD => x + y,
        Out::SUB => x - y,
        Out::MUL => x * y,
        Out::DIV => x.checked_div(y)?,
        Out::AND => return Some(a & b),
        Out::OR => return Some(a | b),
        Out::XOR => return Some(a ^ b),
        Out::WSUB => return Some(wrapped(a.wrapping_sub(b), scalar)),
        Out::EQ => return Some((x == y) as i64),
        Out::NE => return Some((x != y) as i64),
        Out::LT => return Some((x < y) as i64),
        Out::LE => return Some((x <= y) as i64),
        Out::GT => return Some((x > y) as i64),
        Out::GE => return Some((x >= y) as i64),
        _ => return None,
    };
    let n = exact as i64;
    (wide(wrapped(n, scalar)) == exact).then_some(n)
}
