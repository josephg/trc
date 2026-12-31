//! One pass over the code of a fn or closure, in the order of `order.rs`. What is below an instruction is in
//! `places.rs`, `calls.rs`, `flow.rs` and `owned.rs`.

use crate::ir::{self, Body, Op as Out, Ref, Ty, pn};
use crate::order::Order;
use crate::owned::Owned;
use crate::places::{Home, Place, Spot, Value, Way};
use crate::pointers::Access;
use crate::resting::Resting;
use crate::rows::{Class, Form, Passing, RowId, Rows, Tail, Tells};
use crate::states::States;
use crate::target::{no, Convention, Known, Overflow, Refused, Rest, Target};
use crate::write::{Room, Writer};
use derust_body::code::{
    chain_of, BinOp, Borrow, By, ClosureId, Code, Coercion, Const, DropState, FnCode, Inst, InstId, Op, Operand,
    PlaceId, View,
};
use derust_body::types::{Ty as Term, Tys};
use derust_traits::items::ParamKind;
use derust_traits::term::Settled;

pub type Res<T> = Result<T, Refused>;

/// What a thread keeps from body to body.
pub struct Lowerer {
    s: State,
    room: Room,
    bodies: Vec<Body>,
    known: Option<Known>,
    /// By fn, if it is a coroutine: what it keeps, and how many flags.
    resting: Vec<(Resting, u32)>,
    /// How many fns were written twice, and in how many blocks had to be moved.
    pub twice: usize,
    pub moved: usize,
}
#[derive(Default)]
pub(crate) struct State {
    pub rows: Rows,
    pub order: Order,
    pub homes: Vec<Home>,
    /// See `Pass::hold`: where the value is, the type that drops it, and where the one of that type is.
    pub held: Vec<(Ref, Ty, Ref)>,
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
    /// By fn: which constant a `const { .. }` is, and its arguments, see `Target::evaluate`.
    pub blocks: Vec<Option<(u32, u32)>>,
    pub states: States,
}

/// What has been made of a body.
pub struct Lowered<'a> {
    /// The body, then its closures. Whoever takes a list out may leave another one there, for its memory.
    pub bodies: &'a mut [Body],
    /// What each keeps while it rests, if it is a coroutine. In its type these fields follow the captures and the
    /// number: what is kept, then so many flags of a byte each.
    pub resting: &'a [(Resting, u32)],
}

/// The body that is asked for.
#[derive(Clone, Copy)]
pub struct Wanted<'a> {
    pub code: &'a Code,
    /// The parameters of its item.
    pub params: &'a [ParamKind],
    /// What the body itself gives.
    pub ret: Option<Term>,
    /// Of the body itself; closures are always called as Rust does.
    pub convention: Convention,
    /// Its last parameter stands for the arguments behind the others.
    pub rest: Rest,
    pub unwinds: bool,
    /// See `pointers.rs`.
    pub checks_pointers: bool,
    /// Constants stand in the body also if no instruction needs them, see `FnCode::required`.
    pub names_constants: bool,
    /// So do branches that are never taken: they may name some, or call fns that do.
    pub keeps_dead_branches: bool,
    /// It is no fn but computes the value of a constant or static, which its first local holds at the end.
    pub is_initializer: bool,
    /// `Body::lines` is wanted.
    pub notes_lines: bool,
    /// It is only for the interpreter of constants, which is told more: what a pointer may not do, and which locals
    /// have a name.
    pub is_interpreted: bool,
}

impl Default for Lowerer {
    fn default() -> Self {
        Lowerer {
            s: State::default(),
            room: Room::default(),
            bodies: Vec::new(),
            resting: Vec::new(),
            known: None,
            twice: 0,
            moved: 0,
        }
    }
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
        target.begin(wanted.code, wanted.params)?;
        self.resting.clear();
        self.resting.extend(wanted.code.fns.iter().enumerate().map(|(n, fun)| {
            let resting = fun.coroutine.map(|_| Resting::of(wanted.code, ClosureId::new(n)));
            (resting.unwrap_or_default(), 0)
        }));
        self.s.blocks.clear();
        self.s.blocks.resize(count, None);
        // What `const { .. }` is comes before the fns that name it, which stand before it.
        let is_block = |n: &usize| wanted.code.fns[*n].is_constant;
        // One that stands where nothing gets to has no value: it may well panic.
        let is_reached = |n: usize| {
            let named = wanted.code.fns.iter().flat_map(|f| &f.required);
            let mut named = named.map(|at| &wanted.code.consts[at.index()].1);
            named.any(|value| *value == Const::Block(ClosureId::new(n)))
        };
        for n in (0..count)
            .rev()
            .filter(|n| is_block(n) && is_reached(*n))
            .chain((0..count).filter(|n| !is_block(n)))
        {
            // Hardly ever a variable changes between the place where its value is taken and the one where it is used.
            // Then the fn is written once more, with a copy of each such value.
            if self.function(target, wanted, n, false)? == Changed::Yes {
                self.twice += 1;
                self.function(target, wanted, n, true)?;
            }
            if is_block(&n) {
                let ty = *wanted.code.fns[n].signature.last().ok_or(Refused::NotAType)?;
                let row = self.s.rows.of(target, ty.term())?;
                let ty = self.s.rows.row(row).ty;
                self.s.blocks[n] = Some(target.evaluate(ty, &mut self.bodies[n])?);
            }
        }
        Ok(Lowered { bodies: &mut self.bodies[..count], resting: &self.resting })
    }
    fn pass<'a, T: Target>(
        &'a mut self,
        target: &'a mut T,
        wanted: Wanted<'a>,
        n: usize,
        careful: bool,
    ) -> Pass<'a, T> {
        let known = self.known.get_or_insert_with(|| target.known());
        let fun = &wanted.code.fns[n];
        Pass {
            w: Writer::new(&mut self.bodies[n], &mut self.room, known.unit, known.floats, wanted.unwinds),
            code: wanted.code,
            fun,
            id: ClosureId::new(n),
            owner: fun.like.unwrap_or(ClosureId::new(n)),
            convention: if n == 0 { wanted.convention } else { Convention::Rust },
            rest: if n == 0 { wanted.rest } else { Rest::No },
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
            overflow: target.overflow(ClosureId::new(n)),
            checks_pointers: wanted.checks_pointers,
            names_constants: wanted.names_constants,
            keeps_dead_branches: wanted.keeps_dead_branches,
            notes_lines: wanted.notes_lines,
            is_constant: false,
            is_interpreted: wanted.is_interpreted || fun.is_constant,
            resting: &self.resting[n].0,
            t: target,
            s: &mut self.s,
            k: known,
        }
    }
    /// Has `write` write a body that has no code to go by.
    pub(crate) fn alone<T: Target>(
        &mut self,
        target: &mut T,
        unwinds: bool,
        write: impl FnOnce(&mut Pass<T>) -> Res<()>,
    ) -> Res<&mut Body> {
        let code = Code { fns: vec![FnCode::default()], ..Code::default() };
        self.s.rows.begin(&[]);
        if self.bodies.is_empty() {
            self.bodies.push(Body::default());
        }
        if self.resting.is_empty() {
            self.resting.resize_with(1, Default::default);
        }
        let wanted = Wanted {
            code: &code,
            params: &[],
            ret: None,
            convention: Convention::Rust,
            rest: Rest::No,
            unwinds,
            checks_pointers: false,
            names_constants: false,
            keeps_dead_branches: false,
            is_initializer: false,
            notes_lines: false,
            is_interpreted: false,
        };
        write(&mut self.pass(target, wanted, 0, false))?;
        Ok(&mut self.bodies[0])
    }
    fn function(
        &mut self,
        target: &mut impl Target,
        wanted: Wanted,
        n: usize,
        careful: bool,
    ) -> Res<Changed> {
        let fun = &wanted.code.fns[n];
        let mut pass = self.pass(target, wanted, n, careful);
        let ret = fun
            .signature
            .last()
            .copied()
            .map(Settled::term)
            .or(wanted.ret)
            .ok_or(Refused::NotAType)?;
        pass.run(ret, if n == 0 { wanted.is_initializer } else { fun.is_constant })?;
        let changed = pass.changed;
        self.resting[n].1 = self.s.states.flags.len() as u32;
        self.moved += self.s.order.moved as usize;
        Ok(changed)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Changed {
    No,
    Yes,
}

pub(crate) struct Pass<'a, T: Target> {
    pub code: &'a Code,
    pub fun: &'a FnCode,
    pub id: ClosureId,
    /// The fn whose locals it has: mostly itself.
    pub owner: ClosureId,
    pub convention: Convention,
    pub rest: Rest,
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
    /// See `pointers.rs`.
    pub checks_pointers: bool,
    /// What is written is the value of a constant: numbers that do not fit are cut off.
    pub is_constant: bool,
    /// What it keeps, if it is a coroutine.
    pub resting: &'a Resting,
    pub t: &'a mut T,
    pub names_constants: bool,
    pub keeps_dead_branches: bool,
    pub notes_lines: bool,
    pub is_interpreted: bool,
    pub s: &'a mut State,
    pub w: Writer<'a>,
    pub k: &'a Known,
}

impl<'a, T: Target> Pass<'a, T> {
    fn run(&mut self, ret: Term, is_initializer: bool) -> Res<()> {
        self.survey()?;
        // A body that was refused may have left some.
        self.s.args.clear();
        self.s.parts.clear();
        self.s.values.clear();
        self.s.values.resize(self.fun.insts.len(), Value::NONE);
        let ret = self.row_of(ret)?;
        self.ret = Some(ret);
        if is_initializer {
            self.w.b.ret = self.k.unit;
            self.ret_at = Some(self.w.new_memory(self.s.rows.row(ret).ty));
        } else {
            self.begin_params(ret)?;
        }
        self.find_captures()?;
        self.s.states.flags.clear();
        if self.fun.coroutine.is_some() {
            self.find_kept()?
        }
        self.entry = self.w.position();
        self.find_flags()?;
        if self.s.order.run.is_empty() {
            // A closure that is made where nobody comes.
            self.w.trap_never();
            return Ok(());
        }
        if self.names_constants {
            self.required()?
        }
        self.place_labels()?;
        if self.fun.coroutine.is_some() {
            self.begin_states()?
        }
        for place in 0..self.s.order.run.len() as u32 {
            let inst = self.s.order.run[place as usize];
            (self.here, self.inst) = (place, inst);
            if place >= self.stop {
                self.arrive()?;
            }
            if self.w.dead {
                continue;
            }
            if self.notes_lines {
                self.note_line();
            }
            self.step(self.fun.insts[inst as usize])?;
            if !self.resting.kept.is_empty() {
                self.keep_result()?
            }
            self.go_on();
        }
        self.end_loops(u32::MAX);
        if self.fun.coroutine.is_some() && self.w.dead {
            self.write_drops()?
        }
        if self.w.dead {
            Ok(())
        } else {
            no(Refused::NoEnd)
        }
    }

    /// Parameters come as today's reader of bodies takes them.
    fn begin_params(&mut self, ret: RowId) -> Res<()> {
        self.w.b.ret = self.s.rows.row(ret).ty;
        if self.id != ClosureId(0) {
            // What it holds comes first, by address.
            let env = self.w.new_local(self.k.usize_, 0);
            if !self.fun.captures.is_empty() || self.fun.coroutine.is_some() {
                let ty = self.t.closure(self.id);
                let row = self.s.rows.of_ty(self.t, ty)?;
                self.env = Some((Ref::local(env), row));
                self.w.b.params.push(env);
            }
        }
        let row = *self.s.rows.row(ret);
        let is_foreign = self.convention != Convention::Rust;
        if row.class == Class::Memory || is_foreign && row.class == Class::Two {
            let at = Ref::local(self.w.new_local(self.k.usize_, 0));
            self.w.b.result_at = Some(at);
            self.ret_at = Some(if row.passing == Passing::ByAddress && !is_foreign {
                at
            } else {
                self.w.new_memory(row.ty)
            });
        }
        let first = match self.owner {
            ClosureId(0) => 0,
            id => self.code.locals.iter().position(|local| local.owner == id).unwrap_or(0),
        };
        let params = first..first + self.fun.params as usize;
        for n in params.clone() {
            if self.rest != Rest::No && n + 1 == params.end {
                self.rest_param(n)?
            } else {
                self.param(n)?
            }
        }
        // All of them are there from the start, so none goes to memory before the last one has its registers.
        for n in params {
            let Home { spot, row, in_memory, .. } = self.s.homes[n];
            if let (Some(Spot::Long(at, tail)), Some(row)) = (spot, row) {
                self.hold(row, at, tail);
            }
            if in_memory && let (Some(spot @ Spot::Registers(_)), Some(row)) = (spot, row) {
                let value = self.read(Place { spot, row });
                self.s.homes[n].spot = None;
                let place = self.begin_local(n)?;
                self.write(place, value)?;
            }
        }
        Ok(())
    }
    /// `mut args: ...`, a `VaList`.
    fn rest_param(&mut self, n: usize) -> Res<()> {
        let id = self.row_of(self.code.locals[n].ty.term())?;
        let list = self.w.new_memory(self.s.rows.row(id).ty);
        let word = self.k.usize_;
        if self.rest == Rest::InRegisters {
            // The prologue writes: where the arguments on the stack begin, how much of the registers the parameters
            // have taken, then the 6 registers for numbers and the 8 vector registers.
            let words = self.t.array(word, 2 + 6 + 8 * 2);
            let saved = self.w.new_memory(words);
            self.w.b.params.push(saved.n() | ir::REST);
            // C's `va_list` has the second first.
            for (from, to) in [(0, 8), (8, 0)] {
                let value = self.w.load(word, saved, from);
                self.w.store(word, list, to, value)
            }
            let registers = self.w.address(saved, 16);
            self.w.store(word, list, 16, registers)
        } else {
            let local = self.w.new_local(word, 0);
            self.w.b.params.push(local | ir::REST);
            self.w.store(word, list, 0, Ref::local(local))
        }
        let home = &mut self.s.homes[n];
        (home.row, home.spot, home.has_begun) = (Some(id), Some(Spot::At(list, 0)), true);
        Ok(())
    }
    fn param(&mut self, n: usize) -> Res<()> {
        let id = self.row_of(self.code.locals[n].ty.term())?;
        let row = *self.s.rows.row(id);
        let w = &mut self.w;
        let is_foreign = self.convention != Convention::Rust;
        let spot = match row.class {
            // It lies where the caller had it, and is this fn's to drop.
            _ if row.tail != Tail::Sized => {
                let [at, tail] = [(); 2].map(|()| w.new_local(self.k.usize_, 0));
                w.b.params.extend([at, tail]);
                Spot::Long(Ref::local(at), Ref::local(tail))
            }
            Class::Unit => {
                if self.convention == Convention::Windows {
                    let local = w.new_local(row.ty, 0);
                    w.b.params.push(local);
                }
                Spot::Nothing
            }
            Class::Two | Class::Memory if is_foreign => {
                let at = w.new_memory(row.ty);
                w.b.params.push(at.n());
                Spot::At(at, 0)
            }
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
                let local = w.new_local(self.k.usize_, ir::OWNED);
                w.b.params.push(local);
                Spot::At(Ref::local(local), 0)
            }
            Class::Memory => {
                let at = w.new_memory(row.ty);
                match row.passing {
                    Passing::ByInstance => w.b.params.push(at.n() | ir::PM_PTR << 30),
                    Passing::TwoRegisters => w.b.params.extend([at.n() | ir::PM_LO << 30, at.n() | ir::PM_HI << 30]),
                    Passing::OneRegister => w.b.params.push(at.n() | ir::PM_LO << 30),
                    Passing::Nothing | Passing::ByAddress => {}
                }
                Spot::At(at, 0)
            }
        };
        let home = &mut self.s.homes[n];
        (home.row, home.spot, home.has_begun) = (Some(id), Some(spot), true);
        Ok(())
    }

    /// Type arguments of a callee or constant.
    pub fn types_of(&self, list: Tys) -> &'a [Settled] {
        self.code.types(list)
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
    /// The instruction behind the next one.
    fn after_next(&self) -> Option<Inst> {
        let inst = *self.s.order.run.get(self.here as usize + 2)?;
        Some(self.fun.insts[inst as usize])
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
                let is_new = place.len == 0 && self.is_own(n) && !self.s.homes[n].has_begun;
                if is_new && let Spot::At(at, offset) = self.begin_local(n)?.spot {
                    return Ok((at, offset));
                }
            }
            // What the arms of a `match` give. Nobody reads it before one of them is done.
            Some((_, x))
                if x.op == Op::Join
                    && self.is_this(Operand::of_bits(x.b))
                    && self.code.joins[x.a as usize].changes.is_empty() =>
            {
                let place = self.code.places[self.code.joins[x.a as usize].place.index()];
                if place.len == 0
                    && self.is_own(place.local.index())
                    && let Spot::At(at, offset) = self.begin_local(place.local.index())?.spot
                {
                    return Ok((at, offset));
                }
            }
            Some((_, x)) if matches!(x.op, Op::Return | Op::Yield) && self.is_this(Operand::of_bits(x.a)) => {
                if let Some(at) = self.ret_at {
                    return Ok((at, 0));
                }
            }
            // The value of a coroutine: it is made where the `Poll` around it goes.
            Some((made, x)) if x.op == Op::Make && x.b == 1 && self.is_this(self.code.lists[x.a as usize]) => {
                let row = self.row_of(x.ty.term())?;
                if let (Some(at), Some(back)) = (self.ret_at, self.after_next())
                    && matches!(back.op, Op::Return | Op::Yield)
                    && Operand::of_bits(back.a).inst() == Some(InstId::new(made as usize))
                    && self.s.rows.row(row).form == Form::Enum
                    && let Spot::At(at, offset) = self.field(Place { spot: Spot::At(at, 0), row }, x.variant(), 0)?.spot
                {
                    return Ok((at, offset));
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
                        let way = self.unary_wide(x.flags == <Inst>::NOT, value, signed)?;
                        self.gives(way, row);
                        return Ok(());
                    }
                    Form::SoftFloat => {
                        let way = self.negated_soft(value)?;
                        self.gives(way, row);
                        return Ok(());
                    }
                    _ => {}
                }
                let r = self.one(value)?;
                let ty = self.s.rows.row(row).ty;
                let r = if x.flags == <Inst>::NOT {
                    if ty == self.k.bool_ {
                        self.not(r)
                    } else {
                        self.w.one(Out::NOT, ty, r, 0)
                    }
                } else {
                    self.due_now()?;
                    self.w.uses(r);
                    let r = self.w.raw_panics(Out::NEG, 0, ty, r.0, 0);
                    self.tell(pn::NEG);
                    r
                };
                self.gives(Way::One(r), row);
            }
            Op::Cast => {
                let value = self.operand(a)?;
                let to = self.row_of(x.ty.term())?;
                let way = self.cast(value, to)?;
                self.gives(way, to);
            }
            Op::Coerce => {
                let value = self.operand(a)?;
                let to = self.row_of(x.ty.term())?;
                let coercion = Coercion::of_byte(x.flags).ok_or(Refused::NoSuchKind)?;
                let way = self.coerced(coercion, value, to)?;
                let way = match coercion {
                    Coercion::ConstPointer | Coercion::UnsafePointer => self.held(way, to, false),
                    _ => way,
                };
                self.gives(way, to);
            }
            Op::Borrow => {
                let access = match Borrow::of_byte(x.flags).ok_or(Refused::NoSuchKind)? {
                    Borrow::Shared | Borrow::Mut | Borrow::TwoPhase => Access::Lent,
                    Borrow::RawConst | Borrow::RawMut => Access::Named,
                };
                let place = self.place_for(PlaceId(x.a), access)?;
                let row = self.row_of(x.ty.term())?;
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
                let way = match way {
                    Way::One(at) if self.is_interpreted && x.flags == Borrow::Shared as u8 => {
                        let of = self.s.rows.row(place.row).ty;
                        Way::One(if self.t.has_cell(of) { at } else { self.w.unwritable(self.k.usize_, at) })
                    }
                    way => way,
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
                let row = self.row_of(x.ty.term())?;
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
                self.tell(pn::INDEX);
            }
            Op::Store if !self.resting.in_captures.is_empty() && self.is_in_place(x)? => {}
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
                    let way = self.coerced(*change, value, to)?;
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
                let mut condition = self.one(condition)?;
                // What stands in a branch that is never taken names constants, too, and calls fns that do.
                if self.keeps_dead_branches && self.w.known(condition).is_some() {
                    let at = self.w.new_memory(self.k.bool_);
                    self.w.store(self.k.bool_, at, 0, condition);
                    self.w.uses(at);
                    self.w.raw(Out::HIDE, 0, self.k.unit, at.0, 0);
                    condition = self.w.load(self.k.bool_, at, 0)
                }
                let label = self.label_of(x.b);
                self.w.branch(false, condition, label);
            }
            Op::Switch => self.switch(x, a)?,
            Op::Return | Op::Yield => self.return_(x, a)?,
            Op::Unreachable => self.w.trap_never(),
        }
        Ok(())
    }

    /// Where the instruction that is written stands in the text, 0 for one that nobody wrote.
    pub fn token(&self) -> u32 {
        self.fun.at.get(self.inst as usize).copied().unwrap_or(0)
    }
    pub fn tell(&mut self, kind: u32) {
        let token = self.token();
        self.w.tell(token, kind);
    }
    fn note_line(&mut self) {
        let (token, position) = (self.token(), self.w.position());
        let lines = &mut self.w.b.lines;
        if token == 0 || lines.last().is_some_and(|last| last.1 == token) {
            return;
        }
        // Nothing came of the instruction before.
        lines.pop_if(|last| last.0 == position);
        lines.push((position, token));
    }

    pub fn return_(&mut self, x: Inst, a: Operand) -> Res<()> {
        let ret = self.ret.ok_or(Refused::NotAType)?;
        let ty = self.s.rows.row(ret).ty;
        // It is read before the drops, which may free what it is in.
        if let Some(at) = self.ret_at {
            self.write_result(a, ret, at)?;
            self.leave_all(x)?;
            self.return_from(at, ty);
            return Ok(());
        }
        let (first, second) = match self.operand(a)?.way {
            Way::One(r) => (r, Ref::NONE),
            Way::Two(r, s) => (r, s),
            _ => (Ref::NONE, Ref::NONE),
        };
        self.w.goes_to_argument(first, 0);
        self.leave_all(x)?;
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

    /// Goes back with what is in memory. An instance may give it in registers.
    pub fn return_from(&mut self, at: Ref, ty: Ty) {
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
    }

    fn leave_all(&mut self, x: Inst) -> Res<()> {
        if x.op == Op::Return {
            self.leave(chain_of(x.b), usize::MAX)?
        }
        self.end_call(x)
    }

    // Values that consist of others.

    fn make(&mut self, x: Inst) -> Res<()> {
        let id = self.row_of(x.ty.term())?;
        let row = *self.s.rows.row(id);
        let (list, variant) = (&self.code.lists[x.a as usize..][..x.b as usize], x.variant());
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
        let id = self.row_of(x.ty.term())?;
        let row = *self.s.rows.row(id);
        let value = self.operand(a)?;
        if row.class == Class::Unit {
            self.gives(Way::Nothing, id);
            return Ok(());
        }
        let way = if value.way == Way::Nothing {
            let (at, offset) = self.room(id)?;
            Way::Memory(at, offset)
        } else {
            let room = self.room(id)?;
            self.repeated(id, value, room)?
        };
        self.gives(way, id);
        Ok(())
    }
    /// An array with this value in each place, in `room`.
    pub fn repeated(&mut self, id: RowId, value: Value, room: (Ref, u32)) -> Res<Way> {
        let row = *self.s.rows.row(id);
        let inner = self.s.rows.inner(self.t, id)?;
        let ty = self.s.rows.row(inner).ty;
        let to = self.w.address(room.0, room.1);
        let (from, is_address) = match value.way {
            Way::Nothing => return Ok(Way::Memory(room.0, room.1)),
            Way::One(r) => (r, false),
            Way::Memory(at, offset) => (self.w.address(at, offset), true),
            _ => {
                let at = self.w.new_memory(ty);
                self.write(Place { spot: Spot::At(at, 0), row: inner }, value)?;
                (at, true)
            }
        };
        self.w.fill(ty, to, from, is_address, row.count);
        Ok(Way::Memory(room.0, room.1))
    }
    fn make_closure(&mut self, x: Inst) -> Res<()> {
        let id = ClosureId(x.a);
        let ty = self.t.closure(id);
        let row = self.s.rows.of_ty(self.t, ty)?;
        let (at, offset) = self.room(row)?;
        for (n, capture) in self.code.fns[id.index()].captures.iter().enumerate() {
            let access = if capture.by == By::Move {
                Access::Value
            } else {
                Access::Lent
            };
            let place = self.place_for(capture.place, access)?;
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
        let made = &self.code.fns[id.index()];
        if made.coroutine.is_some() {
            let base = self.w.address(at, offset);
            self.set_to_begin(ty, base, made)
        }
        self.gives(Way::Memory(at, offset), row);
        Ok(())
    }

    fn binary(&mut self, x: Inst, a: Operand, b: Operand) -> Res<()> {
        let op = operator_of(BinOp::of_byte(x.flags).ok_or(Refused::NoSuchKind)?);
        let left = self.operand(a)?;
        let id = self.row_of(x.ty.term())?;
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
        let right = self.operand(b)?;
        let way = self.operate(op, left, right)?;
        self.gives(way, id);
        Ok(())
    }
    /// A word of a pointer as one of a number of 128 bits.
    fn as_long(&mut self, word: Ref) -> Ref {
        if self.k.pointer_bits == 64 || self.w.known(word).is_some() {
            word
        } else {
            self.w.one(Out::CAST, self.k.ints[3], word, self.k.usize_.bits())
        }
    }
    /// An operator on two scalars, or on what has no content.
    pub fn operate(&mut self, op: Out, left: Value, right: Value) -> Res<Way> {
        let id = left.row()?;
        let row = *self.s.rows.row(id);
        match (row.form, self.s.rows.row(right.row()?).form) {
            (Form::Wide { .. }, _) | (_, Form::Wide { .. }) => return self.binary_wide(op, left, right),
            (Form::SoftFloat, _) => return self.binary_soft(op, left, right),
            _ => {}
        }
        if row.class == Class::Unit {
            return Ok(Way::One(self.w.number(matches!(op, Out::EQ | Out::LE | Out::GE) as i64)));
        }
        // By address, then by what comes with it.
        if let (Way::Two(at, tail), Way::Two(other, other_tail)) = (left.way, right.way) {
            let [tail, at, other_tail, other] = [tail, at, other_tail, other].map(|r| self.as_long(r));
            return Ok(Way::One(self.compare(op, (tail, at), (other_tail, other), false)));
        }
        let (left, right) = (self.one(left)?, self.one(right)?);
        Ok(Way::One(if op == Out::REM && row.scalar & FLOAT != 0 {
            self.float_remainder(row, id, left, right)?
        } else {
            self.operator(op, row.ty, row.scalar, left, right)?
        }))
    }
    pub fn operator(&mut self, op: Out, ty: Ty, scalar: u8, left: Ref, right: Ref) -> Res<Ref> {
        if let (Some(a), Some(b)) = (self.w.known(left), self.w.known(right))
            && let Some(n) = folded(op, a, b, scalar)
        {
            return Ok(self.w.number(n));
        }
        if !matches!(op, ir::op::checked!()) {
            return Ok(self.w.two(op, ty, left, right));
        }
        self.due_now()?;
        let r = self.w.two(op, ty, left, right);
        self.tell(pn::OP);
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

    pub fn cast(&mut self, value: Value, to: RowId) -> Res<Way> {
        let (id, value) = (to, self.discriminant(value)?);
        let (from, to) = (*self.s.rows.row(value.row()?), *self.s.rows.row(to));
        if from.ty == to.ty {
            return Ok(value.way);
        }
        match (from.form, to.form, value.way) {
            (Form::Pointer, Form::Pointer, Way::Two(at, length)) => {
                return Ok(if to.class == Class::One {
                    Way::One(at)
                } else {
                    Way::Two(at, length)
                });
            }
            (Form::Pointer, Form::Pointer, _) if to.class == Class::Two => return no(Refused::Cast),
            (Form::FnName | Form::Closure, ..) => {
                let way = Way::One(self.w.raw(Out::FNADDR, 0, self.k.usize_, 0, from.ty.bits()));
                if to.form != Form::Other && !matches!(to.form, Form::Wide { .. }) {
                    return Ok(way);
                }
                // To an integer it goes as the address that it is.
                let word = self.s.rows.of_ty(self.t, self.k.usize_)?;
                return self.cast(Value { way, row: Some(word) }, id);
            }
            (Form::SoftFloat, ..) | (_, Form::SoftFloat, _) => return self.cast_with_soft(value, id),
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
            self.w.one(Out::CAST, to.ty, r, from.ty.bits())
        }))
    }
    pub fn coerced(&mut self, coercion: Coercion, value: Value, to: RowId) -> Res<Way> {
        Ok(match coercion {
            Coercion::Unsize => self.unsize(value, to, None)?,
            Coercion::FnPointer | Coercion::ClosurePointer => {
                let of = self.s.rows.row(value.row()?).ty;
                Way::One(self.w.raw(Out::FNADDR, 0, self.k.usize_, 0, of.bits()))
            }
            Coercion::ConstPointer | Coercion::UnsafePointer => value.way,
        })
    }
    /// The number that an enum without fields is as an integer.
    fn discriminant(&mut self, value: Value) -> Res<Value> {
        let id = value.row()?;
        let row = *self.s.rows.row(id);
        let way = match (value.way, row.class) {
            (Way::Variant(r), Class::One) => Way::One(r),
            // With one variant nothing need be read.
            (_, Class::Unit | Class::Memory) if row.form == Form::Enum && row.count == 1 => {
                let wide = self.s.rows.of_ty(self.t, self.k.wide)?;
                let n = self.t.discriminant(row.ty, 0)?;
                return Ok(Value { way: self.wide_number(n), row: Some(wide) });
            }
            // There is no value of one without variants.
            _ if row.form == Form::Enum && row.count == 0 => {
                let wide = self.s.rows.of_ty(self.t, self.k.wide)?;
                return Ok(Value { way: self.wide_number(0), row: Some(wide) });
            }
            // `variant` has read it, unless only an instance knows where it is.
            (Way::Variant(at), _) if !row.laid => {
                let number = self.s.rows.of_ty(self.t, self.k.ints[7])?;
                return Ok(Value { way: Way::One(self.w.one(Out::DISC, row.ty, at, 0)), row: Some(number) });
            }
            (Way::Variant(r), _) if self.s.rows.variant(self.t, id, 0)?.tells != Tells::Asked => {
                let kind = self.s.rows.variant(self.t, id, 0)?.kind;
                let number = self.s.rows.of_ty(self.t, self.k.ints[(kind & 7) as usize])?;
                return Ok(Value { way: Way::One(r), row: Some(number) });
            }
            // It has 128 bits, and lies there.
            (Way::Variant(at), _) => {
                let wide = self.s.rows.of_ty(self.t, self.k.wide)?;
                return Ok(self.read(Place { spot: Spot::At(at, 0), row: wide }));
            }
            _ => return Ok(value),
        };
        Ok(Value { way, ..value })
    }
    /// `&[T; n]` as `&[T]`, `&T` as `&dyn Trait`, `&dyn Trait` as one of a trait above it, and the same in a `Box`.
    /// `Rc<T>` as `Rc<dyn Trait>` is that of a pointer in it. `room`: where a value in memory goes, if not where the
    /// instruction wants it.
    fn unsize(&mut self, value: Value, to: RowId, room: Option<(Ref, u32)>) -> Res<Way> {
        let from = value.row()?;
        let forms = (self.s.rows.row(from).form, self.s.rows.row(to).form);
        let in_box = match forms {
            (Form::Pointer, Form::Pointer) => None,
            (Form::Box { offset, wide }, Form::Box { offset: to, .. }) => Some((offset, to, wide)),
            (Form::NotNull { wide }, Form::NotNull { .. }) => Some((0, 0, wide)),
            (Form::Fields, Form::Fields) => return self.unsize_field(value, to, room),
            _ => return no(Refused::Unsize),
        };
        let (sized, unsized_) = (self.s.rows.inner(self.t, from)?, self.s.rows.inner(self.t, to)?);
        // `T: Unsize<U>`. No `U` has a size, and for such types the body is written once more: nobody runs this one, in
        // which a pointer to a `U` is thin.
        if self.s.rows.row(unsized_).form == Form::Param {
            return Ok(value.way);
        }
        // The address, and what comes with it already.
        let (at, had) = match (in_box, value.way) {
            (None, Way::Two(at, more)) => (at, Some(more)),
            (None, _) => (self.one(value)?, None),
            (Some((before, _, is_wide)), Way::Memory(at, offset)) => {
                let first = self.w.load(self.k.usize_, at, offset + before);
                let more = is_wide.then(|| self.w.load(self.k.usize_, at, offset + before + self.k.word_size()));
                (first, more)
            }
            _ => return no(Refused::NotInMemory),
        };
        // A struct loses the size of what it ends in.
        let ends = self.t.ends(self.s.rows.row(sized).ty, self.s.rows.row(unsized_).ty);
        let (sized, unsized_) = (self.s.rows.of_ty(self.t, ends.0)?, self.s.rows.of_ty(self.t, ends.1)?);
        let more = match (self.s.rows.row(sized).form, self.s.rows.row(unsized_).form) {
            (Form::Array | Form::OpenArray, Form::Slice) => self.length_of(sized),
            _ if let Some(table) = had => {
                if !self.t.is_object(ends.0) || !self.t.is_object(ends.1) {
                    return no(Refused::Unsize);
                }
                self.step_in_table(table, ends)
            }
            // `T: Unsize<[U]>`: only an instance knows the length.
            (Form::Param, Form::Slice) if had.is_none() => {
                let both = self.t.tuple(&[ends.0, ends.1]);
                self.w.raw(Out::SIZEOF, 0, both, self.k.asks_length, 0)
            }
            (Form::Unsized | Form::Slice, _) | (_, Form::Slice) => return no(Refused::Unsize),
            (_, Form::Unsized) if self.t.is_object(ends.1) => {
                let both = self.t.tuple(&[self.s.rows.row(sized).ty, self.s.rows.row(unsized_).ty]);
                self.w.raw(Out::FNADDR, 0, self.k.usize_, ir::TABLE, both.bits())
            }
            _ => return no(Refused::Unsize),
        };
        let Some((_, offset, _)) = in_box else {
            return Ok(Way::Two(at, more));
        };
        let (room, before) = room.map_or_else(|| self.room(to), Ok)?;
        self.w.store(self.k.usize_, room, before + offset, at);
        self.w.store(self.k.usize_, room, before + offset + self.k.word_size(), more);
        if let (Way::Memory(at, offset), Form::Box { .. }) = (value.way, forms.0) {
            // The allocator goes along.
            let from = Place { spot: Spot::At(at, offset), row: from };
            let (old, new) = (self.field(from, 0, 1)?, Place { spot: Spot::At(room, before), row: to });
            let new = self.field(new, 0, 1)?;
            if self.s.rows.row(old.row).class != Class::Unit {
                let allocator = self.read(old);
                self.write(new, allocator)?;
            }
        }
        Ok(Way::Memory(room, before))
    }
    /// A struct of which one field loses its size. The others go over as they are.
    fn unsize_field(&mut self, value: Value, to: RowId, room: Option<(Ref, u32)>) -> Res<Way> {
        let Way::Memory(at, offset) = value.way else {
            return no(Refused::NotInMemory);
        };
        let from = Place { spot: Spot::At(at, offset), row: value.row()? };
        let (room, before) = room.map_or_else(|| self.room(to), Ok)?;
        let whole = Place { spot: Spot::At(room, before), row: to };
        for n in 0..self.s.rows.row(to).count {
            let (old, new) = (self.field(from, 0, n)?, self.field(whole, 0, n)?);
            let Spot::At(at, offset) = new.spot else { continue };
            let value = self.read(old);
            if old.row == new.row {
                self.write(new, value)?;
                continue;
            }
            let way = self.unsize(value, new.row, Some((at, offset)))?;
            // One in memory is there already.
            if !matches!(way, Way::Memory(..)) {
                self.write(new, Value { way, row: Some(new.row) })?;
            }
        }
        Ok(Way::Memory(room, before))
    }
    /// The table of an object of the first type, as that of the second, whose trait stands above that of the first.
    fn step_in_table(&mut self, table: Ref, objects: (Ty, Ty)) -> Ref {
        let both = self.t.tuple(&[objects.0, objects.1]);
        let word = self.k.usize_;
        let new = self.w.new_local(word, 0);
        self.w.set(new, table);
        let step = self.w.raw(Out::SIZEOF, 0, both, self.k.asks_step, 0);
        let zero = self.w.number(0);
        let differs = self.w.two(Out::NE, word, step, zero);
        let end = self.w.new_label();
        self.w.branch(false, differs, end);
        let step = self.w.raw(Out::SIZEOF, 0, both, self.k.asks_step, 0);
        let at = self.w.two(Out::WADD, word, table, step);
        let there = self.w.load(word, at, 0);
        self.w.set(new, there);
        self.w.bind(end);
        Ref::local(new)
    }
}

/// In `Row::scalar`: it is a float.
pub(crate) const FLOAT: u8 = 1 << 4;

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
pub(crate) fn operator_of(op: BinOp) -> Out {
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
pub(crate) fn wrapping(op: Out, a: i64, b: i64, scalar: u8) -> Option<i64> {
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
