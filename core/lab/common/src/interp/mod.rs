//! Runs what a lab gave. Plain and slow, but strict: it knows at each moment what is there and what was moved, so it
//! stops where a lab's code would do something wrong, also if nothing of it would be seen in the output.
//!
//! Two kinds of end that are no result: a panic of the program, and `Halt::Wrong`, a mistake of the lab.

mod builtin;
mod memory;
mod select;

use crate::code::*;
use crate::types::{IntTy, Ty, TyKind, Types, Tys};
use crate::world::{BodyId, ConstId, FnId, ImplId, World};
use memory::{Memory, Pointer, Value, Where, WhereKind};
use rustc_hash::FxHashMap;

#[derive(Debug)]
enum Halt {
    Panic,
    /// The lab's code is wrong; the function where it happened is not named yet.
    Wrong(String),
    /// The same, with its place.
    Placed(String),
}

type Res<T> = Result<T, Halt>;

fn wrong<T>(what: impl Into<String>) -> Res<T> {
    Err(Halt::Wrong(what.into()))
}

/// What a program did.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Outcome {
    pub out: String,
    pub panicked: bool,
}

/// Runs the function `main` of the case. `codes` by body. `Err` says what is wrong with the code.
pub fn run(world: &World, codes: &[Code], steps: u64) -> Result<Outcome, String> {
    run_until(world, codes, steps, None)
}

/// The same, but the library's `tick` panics when it is called for the `tick`-th time.
pub fn run_until(world: &World, codes: &[Code], steps: u64, tick: Option<u32>) -> Result<Outcome, String> {
    let main = world.bodies().find(|body| match world.body(*body).owner {
        crate::world::Owner::Fn(id) => world.text(world.func(id).name) == "main",
        crate::world::Owner::Const(_) => false,
    }).ok_or("no `main`")?;
    let mut ranks = Vec::new();
    for code in codes {
        let mut counts = vec![0; code.fns.len()];
        ranks.push(code.locals.iter().map(|local| {
            let count = counts.get_mut(local.owner.index()).ok_or("a local of a closure that is not there")?;
            *count += 1;
            Ok(*count - 1)
        }).collect::<Result<Vec<u32>, String>>().map(|ranks| (ranks, counts))?);
    }
    let mut run = Run {
        world, codes, ranks, types: Types::default(), closures: Vec::new(), imported: FxHashMap::default(), glue: FxHashMap::default(),
        found: FxHashMap::default(), memory: Memory::default(), statics: FxHashMap::default(), out: String::new(), steps, depth: 0, ticks: 0, tick,
    };
    let none = run.types.add_list(&[]);
    let result = run.call_body(main, ClosureId(0), none, Vec::new(), None);
    match result {
        Ok(_) => Ok(Outcome { out: run.out, panicked: false }),
        Err(Halt::Panic) => Ok(Outcome { out: run.out, panicked: true }),
        Err(Halt::Wrong(what) | Halt::Placed(what)) => Err(what),
    }
}

struct Run<'a> {
    world: &'a World,
    codes: &'a [Code],
    /// For each body: the place of each local among those of its owner, and how many each owner has.
    ranks: Vec<(Vec<u32>, Vec<u32>)>,
    /// All types while running: no parameters, no associated types. `Closure(n)` means `closures[n]`.
    types: Types,
    closures: Vec<(BodyId, ClosureId, Tys)>,
    imported: FxHashMap<(Option<BodyId>, Ty, Tys), Ty>,
    glue: FxHashMap<Ty, bool>,
    /// Impls that were found, by trait and arguments.
    found: FxHashMap<(crate::world::TraitId, Tys), Option<(ImplId, Tys)>>,
    memory: Memory,
    statics: FxHashMap<(BodyId, ConstIx), Pointer>,
    out: String,
    steps: u64,
    depth: u32,
    ticks: u32,
    tick: Option<u32>,
}

/// One call that is running.
struct Frame<'a> {
    body: BodyId,
    code: &'a Code,
    this: ClosureId,
    fun: &'a FnCode,
    env: Tys,
    /// Its first cell.
    base: u32,
    results: Vec<Option<Value>>,
    /// Where the closure's own value is.
    closure: Option<Pointer>,
}

enum Next { On, To(u32), Return(Value) }

impl<'a> Run<'a> {
    fn call_body(&mut self, body: BodyId, this: ClosureId, env: Tys, args: Vec<Value>, closure: Option<Pointer>) -> Res<Value> {
        let Some(code) = self.codes.get(body.index()) else { return wrong("a body without code") };
        let Some(fun) = code.fns.get(this.index()) else { return wrong("a closure without code") };
        if fun.params as usize != args.len() {
            return wrong(format!("{} values for {} parameters", args.len(), fun.params));
        }
        if fun.at.len() != fun.insts.len() { return wrong("`at` has not one entry per instruction") }
        self.depth += 1;
        if self.depth > 5_000 { return wrong("calls without end") }
        let base = self.memory.len();
        let count = self.ranks[body.index()].1[this.index()] as usize;
        if count < args.len() { return wrong("parameters without locals") }
        for value in args.into_iter().chain(std::iter::repeat_with(|| Value::Gone)).take(count) {
            self.memory.push(value);
        }
        let mut frame = Frame { body, code, this, fun, env, base, results: vec![None; fun.insts.len()], closure };
        let mut at = 0;
        let result = self.run_frame(&mut frame, &mut at).and_then(|value| {
            self.check_empty(&frame, "at the end")?;
            Ok(value)
        });
        let result = match result {
            Err(Halt::Panic) => self.unwind(&mut frame, at),
            other => other,
        };
        self.memory.truncate(base);
        self.depth -= 1;
        result.map_err(|halt| match halt {
            Halt::Wrong(what) => {
                let name = match self.world.body(body).owner {
                    crate::world::Owner::Fn(id) => self.world.fn_name(id),
                    crate::world::Owner::Const(id) => self.world.text(self.world.const_(id).name).into(),
                };
                let line = fun.at.get(at as usize).and_then(|tok| self.world.toks(&self.world.body(body).toks).get(*tok as usize));
                let line = line.map_or(0, |tok| self.world.source.line_col(tok.at).0);
                let inst = fun.insts.get(at as usize);
                Halt::Placed(format!("{what}\n    in `{name}`, function {}, instruction {at} (line {line}): {inst:?}", this.0))
            }
            other => other,
        })
    }

    fn unwind(&mut self, frame: &mut Frame<'a>, at: u32) -> Res<Value> {
        let entry = frame.fun.unwind.partition_point(|(from, _)| *from <= at);
        let chain = entry.checked_sub(1).and_then(|i| frame.fun.unwind[i].1);
        self.drop_chain(frame, chain, None)?;
        self.check_empty(frame, "after a panic")?;
        Err(Halt::Panic)
    }

    /// Nothing that has to be dropped may be left when a function ends.
    fn check_empty(&mut self, frame: &Frame<'a>, when: &str) -> Res<()> {
        for (i, result) in frame.results.iter().enumerate() {
            let Some(value) = result else { continue };
            let ty = self.ty(frame, frame.fun.insts[i].ty)?;
            if self.survey(value, ty).0 { return wrong(format!("{when}, the value of instruction {i} is lost: never used or dropped")) }
        }
        let ranks = &self.ranks[frame.body.index()].0;
        let own: Vec<_> = (0..frame.code.locals.len()).filter(|i| frame.code.locals[*i].owner == frame.this).map(|i| (i, ranks[i])).collect();
        for (i, rank) in own {
            let local = &frame.code.locals[i];
            let ty = self.ty(frame, local.ty)?;
            let pointer = self.memory.pointer(frame.base + rank);
            let value = std::mem::replace(self.memory.get(&pointer)?, Value::Gone);
            if self.survey(&value, ty).0 {
                let name = local.name.map_or(format!("local {i}"), |name| format!("`{}`", self.world.text(name)));
                return wrong(format!("{when}, {name} still has something to drop"));
            }
        }
        Ok(())
    }

    fn run_frame(&mut self, frame: &mut Frame<'a>, at: &mut u32) -> Res<Value> {
        let order = &frame.fun.order;
        let mut chunk = 0;
        let mut pc = order.first().map_or(0, |(from, _)| *from);
        loop {
            while let Some((_, to)) = order.get(chunk) && pc == *to {
                chunk += 1;
                let Some((from, _)) = order.get(chunk) else { return wrong("the code ends without `Return`") };
                pc = *from;
            }
            *at = pc;
            let Some(inst) = frame.fun.insts.get(pc as usize) else { return wrong("the code ends without `Return`") };
            match self.steps.checked_sub(1) {
                Some(left) => self.steps = left,
                None => return wrong("too many steps"),
            }
            match self.step(frame, pc, *inst)? {
                Next::On => pc += 1,
                Next::To(to) => {
                    pc = to;
                    if !order.is_empty() {
                        let Some(found) = order.iter().position(|(from, end)| (*from..*end).contains(&pc)) else { return wrong("a label that is in no part of `order`") };
                        chunk = found;
                    }
                }
                Next::Return(value) => return Ok(value),
            }
        }
    }

    fn label(&self, frame: &Frame<'a>, id: u32) -> Res<Label> {
        frame.fun.labels.get(id as usize).copied().map_or_else(|| wrong("no such label"), Ok)
    }

    fn step(&mut self, frame: &mut Frame<'a>, pc: u32, inst: Inst) -> Res<Next> {
        let (a, b) = (Operand::of_bits(inst.a), Operand::of_bits(inst.b));
        let place = PlaceId(inst.a);
        let value = match inst.op {
            Op::Nop => return Ok(Next::On),
            Op::Use => self.operand(frame, a)?.0,
            Op::Bin => {
                let ((x, ty), (y, ty_y)) = (self.operand(frame, a)?, self.operand(frame, b)?);
                let Some(op) = BinOp::of_byte(inst.flags) else { return wrong("no such operator") };
                self.bin(op, x.int()?, y.int()?, ty, ty_y)?
            }
            Op::Un => {
                let (x, ty) = self.operand(frame, a)?;
                self.un(inst.flags == 1, x.int()?, ty)?
            }
            Op::Cast => {
                let (x, from) = self.operand(frame, a)?;
                let x = x.int()?;
                let to = self.ty(frame, inst.ty)?;
                match self.types.kind(to) {
                    TyKind::Int(int) => Value::Int(wrapped(int, x)),
                    TyKind::Char if self.types.kind(from) == TyKind::Int(IntTy::U8) => Value::Int(x),
                    _ => return wrong("a cast to a type that is not in the subset"),
                }
            }
            Op::Coerce => {
                let Some(coercion) = Coercion::of_byte(inst.flags) else { return wrong("no such coercion") };
                let (x, from) = self.operand(frame, a)?;
                let to = self.ty(frame, inst.ty)?;
                self.coerce(coercion, x, from, to)?
            }
            Op::Borrow => {
                let (at, ty) = self.place(frame, place)?;
                if inst.flags > 2 { return wrong("no such borrow") }
                self.reference(at, ty)?
            }
            Op::Make => {
                let operands = self.list(frame, inst.a, inst.b)?;
                let ty = self.ty(frame, inst.ty)?;
                let wanted = match self.types.kind(ty) {
                    TyKind::Tuple(tys) => tys.len as usize,
                    TyKind::Array(_, len) => len as usize,
                    TyKind::Adt(adt, _) => match self.world.adt(adt).variants.get(inst.n as usize) {
                        Some(variant) => variant.fields.len(),
                        None => return wrong("no such variant"),
                    },
                    _ => return wrong("`Make` of a type that has no parts"),
                };
                if operands.len() != wanted { return wrong(format!("{} operands for {wanted} fields", operands.len())) }
                let mut parts = Vec::with_capacity(operands.len());
                for operand in operands { parts.push(self.operand(frame, *operand)?.0) }
                Value::Tree(inst.n.into(), parts)
            }
            Op::Repeat => {
                let (x, ty) = self.operand(frame, a)?;
                if inst.b > 1 && !self.is_copy(ty) && !matches!(a.view(), View::Const(_)) { return wrong("`Repeat` of a value that is not `Copy`") }
                Value::Tree(0, vec![x; inst.b as usize])
            }
            Op::Closure => {
                let ty = self.ty(frame, inst.ty)?;
                let TyKind::Closure(id) = self.types.kind(ty) else { return wrong("`Closure` of another type") };
                let (_, id, _) = self.closures[id.index()];
                let Some(closure) = frame.code.fns.get(id.index()) else { return wrong("a closure without code") };
                let mut parts = Vec::with_capacity(closure.captures.len());
                for capture in &closure.captures {
                    let (at, ty) = self.place(frame, capture.place)?;
                    parts.push(match capture.by {
                        By::Ref | By::Mut => self.reference(at, ty)?,
                        By::Move => {
                            let take = !self.is_copy(ty);
                            self.load(&at, ty, take)?
                        }
                    });
                }
                Value::Tree(0, parts)
            }
            Op::Call => {
                let mut args = Vec::with_capacity(inst.n.into());
                for operand in self.list(frame, inst.a, inst.n.into())? { args.push(self.operand(frame, *operand)?) }
                self.call(frame, inst.b, args)?
            }
            Op::Variant => {
                let (at, _) = self.place(frame, place)?;
                match self.memory.get(&at.pointer)? {
                    Value::Tree(variant, _) => Value::Int((*variant).into()),
                    _ => return wrong("`Variant` of what is no enum, or was moved"),
                }
            }
            Op::Len => {
                let (at, ty) = self.place(frame, place)?;
                Value::Int(self.len(&at, ty)?)
            }
            Op::Bounds => {
                let (at, ty) = self.place(frame, place)?;
                let index = self.operand(frame, b)?.0.int()?;
                if index >= self.len(&at, ty)? { return Err(Halt::Panic) }
                return Ok(Next::On);
            }
            Op::Store => {
                let (value, _) = self.operand(frame, b)?;
                self.store(frame, place, value)?;
                return Ok(Next::On);
            }
            Op::Join => {
                let Some(join) = frame.code.joins.get(inst.a as usize) else { return wrong("no such join") };
                let (mut value, from) = self.operand(frame, b)?;
                if let Some((_, coercion)) = join.changes.iter().find(|(before, _)| pc < *before) {
                    let to = self.place(frame, join.place)?.1;
                    value = self.coerce(*coercion, value, from, to)?;
                }
                self.store(frame, join.place, value)?;
                return Ok(Next::On);
            }
            Op::Drop => {
                let Some(state) = DropState::of_byte(inst.flags) else { return wrong("no such state") };
                self.drop_place(frame, place, state, (inst.b, inst.b + u32::from(inst.n)))?;
                return Ok(Next::On);
            }
            Op::Jump => return Ok(Next::To(self.label(frame, inst.a)?.at)),
            Op::Unless => {
                let go = self.operand(frame, a)?.0.int()? == 0;
                return Ok(if go { Next::To(self.label(frame, inst.b)?.at) } else { Next::On });
            }
            Op::Switch => {
                let on = self.operand(frame, a)?.0.int()?;
                let Some(cases) = frame.code.cases.get(inst.b as usize..inst.b as usize + usize::from(inst.n)) else { return wrong("no such cases") };
                return Ok(match cases.iter().find(|(value, _)| *value == on) {
                    Some((_, label)) => Next::To(self.label(frame, label.0)?.at),
                    None => Next::On,
                });
            }
            Op::Exit => {
                let label = self.label(frame, inst.b)?;
                self.drop_chain(frame, inst.a.checked_sub(1).map(DropId), label.chain)?;
                return Ok(Next::To(label.at));
            }
            Op::Return => {
                let (value, _) = self.operand(frame, a)?;
                self.drop_chain(frame, inst.b.checked_sub(1).map(DropId), None)?;
                return Ok(Next::Return(value));
            }
            Op::Unreachable => return wrong("`Unreachable` was reached"),
        };
        if let Some(old) = frame.results[pc as usize].replace(value) {
            let ty = self.ty(frame, inst.ty)?;
            if self.survey(&old, ty).0 { return wrong("the value that this gave in the last round is lost: never used or dropped") }
        }
        Ok(Next::On)
    }

    fn list(&self, frame: &Frame<'a>, from: u32, len: u32) -> Res<&'a [Operand]> {
        frame.code.lists.get(from as usize..from as usize + len as usize).map_or_else(|| wrong("no such list"), Ok)
    }

    /// A value and its type.
    fn operand(&mut self, frame: &mut Frame<'a>, operand: Operand) -> Res<(Value, Ty)> {
        match operand.view() {
            View::Value(n) => {
                let Some(inst) = frame.fun.insts.get(n as usize) else { return wrong("no such value") };
                let ty = self.ty(frame, inst.ty)?;
                let slot = &mut frame.results[n as usize];
                let value = if self.needs_drop(ty) { slot.take() } else { slot.clone() };
                match value {
                    Some(value) => Ok((value, ty)),
                    None => wrong(format!("the value of instruction {n} is not there: used twice, or never made")),
                }
            }
            View::Copy(place) => {
                let (at, ty) = self.place(frame, place)?;
                if !self.is_copy(ty) { return wrong(format!("a copy of what is not `Copy`: {}", self.show_ty(ty))) }
                Ok((self.load(&at, ty, false)?, ty))
            }
            View::Move(place) => {
                let (at, ty) = self.place(frame, place)?;
                Ok((self.load(&at, ty, true)?, ty))
            }
            View::Const(at) => self.constant(frame, at),
        }
    }

    fn constant(&mut self, frame: &mut Frame<'a>, at: ConstIx) -> Res<(Value, Ty)> {
        let Some((ty, what)) = frame.code.consts.get(at.index()) else { return wrong("no such constant") };
        let ty = self.ty(frame, *ty)?;
        let value = match what {
            Const::Int(n) => match self.types.kind(ty) {
                TyKind::Int(int) if wrapped(int, *n) != *n => return wrong("a constant that its type cannot hold"),
                TyKind::Int(_) | TyKind::Bool | TyKind::Char => Value::Int(*n),
                _ => return wrong("a number of another type"),
            },
            Const::Str(sym) => match self.world.symbols.literal(*sym) {
                crate::token::Literal::Str(text) => Value::Str(text.as_ref().into()),
                _ => return wrong("a text that is no text"),
            },
            Const::Empty => match self.types.kind(ty) {
                TyKind::FnDef(..) => Value::Tree(0, Vec::new()),
                TyKind::Tuple(tys) if tys.len == 0 => Value::Tree(0, Vec::new()),
                TyKind::Adt(adt, _) if self.world.adt(adt).variants[0].fields.is_empty() => Value::Tree(0, Vec::new()),
                TyKind::Closure(id) if frame.code.fns.get(self.closures[id.index()].1.index()).is_some_and(|c| c.captures.is_empty()) => Value::Tree(0, Vec::new()),
                _ => return wrong("`Empty` of a type that has content"),
            },
            Const::Item(id) => self.const_item(*id)?,
            Const::Ref(inner) => {
                let pointer = match self.statics.get(&(frame.body, *inner)) {
                    Some(pointer) => pointer.clone(),
                    None => {
                        let (value, _) = self.constant(frame, *inner)?;
                        let pointer = self.memory.push_static(value);
                        self.statics.insert((frame.body, *inner), pointer.clone());
                        pointer
                    }
                };
                Value::Ref(pointer)
            }
            Const::Tree { variant, parts } => {
                let parts = parts.iter().map(|part| Ok(self.constant(frame, *part)?.0)).collect::<Res<_>>()?;
                Value::Tree(*variant, parts)
            }
        };
        Ok((value, ty))
    }

    fn const_item(&mut self, id: ConstId) -> Res<Value> {
        let Some(body) = self.world.const_(id).body else { return wrong("a constant without a value") };
        let none = self.types.add_list(&[]);
        self.call_body(body, ClosureId(0), none, Vec::new(), None)
    }

    // Places.

    fn place(&mut self, frame: &mut Frame<'a>, id: PlaceId) -> Res<(Where, Ty)> {
        let Some(&place) = frame.code.places.get(id.index()) else { return wrong("no such place") };
        let Some(projs) = frame.code.projs.get(place.from as usize..place.from as usize + place.len as usize) else { return wrong("a place without its way") };
        let Some(local) = frame.code.locals.get(place.local.index()) else { return wrong("no such local") };
        let mut ty = self.ty(frame, local.ty)?;
        let (mut at, mut rest) = if local.owner == frame.this {
            let rank = self.ranks[frame.body.index()].0[place.local.index()];
            (Where::thin(self.memory.pointer(frame.base + rank)), projs)
        } else {
            let Some(closure) = frame.closure.clone() else { return wrong("a local of another function") };
            let holds = |capture: &Capture| {
                let outer = frame.code.places[capture.place.index()];
                let way = &frame.code.projs[outer.from as usize..][..outer.len as usize];
                outer.local == place.local && projs.starts_with(way)
            };
            let Some(n) = frame.fun.captures.iter().position(holds) else { return wrong("a place that the closure does not capture") };
            let capture = frame.fun.captures[n];
            let taken = frame.code.places[capture.place.index()].len as usize;
            for proj in &projs[..taken] { ty = self.proj_ty(ty, *proj)? }
            let mut at = Where::thin(closure.child(n as u32));
            if capture.by != By::Move { at = self.follow(&at, ty)? }
            (at, &projs[taken..])
        };
        while let Some((proj, more)) = rest.split_first() {
            rest = more;
            let inner = self.proj_ty(ty, *proj)?;
            at = match *proj {
                Proj::Deref => self.follow(&at, inner)?,
                Proj::Field { variant, field } => {
                    match self.memory.get(&at.pointer)? {
                        Value::Tree(is, _) if *is == variant => {}
                        Value::Tree(is, _) => return wrong(format!("a field of variant {variant}, but the value is variant {is}")),
                        _ => return wrong("a field of what was moved, never set, or has no fields"),
                    }
                    Where::thin(at.pointer.child(field))
                }
                Proj::Index(index) => {
                    let index = self.operand(frame, index)?.0.int()?;
                    if index >= self.len(&at, ty)? { return wrong("an index beyond the end that `Bounds` did not check") }
                    Where::thin(at.pointer.child(at.offset() + index as u32))
                }
                Proj::At { index, from_end } => {
                    let len = self.len(&at, ty)? as u32;
                    let index = if from_end { len.wrapping_sub(index) } else { index };
                    if index >= len { return wrong("a pattern reads beyond the end") }
                    Where::thin(at.pointer.child(at.offset() + index))
                }
                Proj::Sub { from, to } => {
                    let len = self.len(&at, ty)? as u32;
                    if from + to > len { return wrong("a pattern reads beyond the end") }
                    Where { kind: WhereKind::Slice(at.offset() + from, len - from - to), pointer: at.pointer }
                }
            };
            ty = inner;
        }
        Ok((at, ty))
    }

    fn proj_ty(&mut self, ty: Ty, proj: Proj) -> Res<Ty> {
        Ok(match (self.types.kind(ty), proj) {
            (TyKind::Ref { to, .. }, Proj::Deref) => to,
            (TyKind::Adt(adt, args), Proj::Deref) if adt == self.world.lang.box_ => self.types.list(args)[0],
            (TyKind::Array(of, _) | TyKind::Slice(of), Proj::Index(_) | Proj::At { .. }) => of,
            (TyKind::Slice(_), Proj::Sub { .. }) => ty,
            (TyKind::Array(of, len), Proj::Sub { from, to }) => self.types.add(TyKind::Array(of, len.saturating_sub(u64::from(from + to)))),
            (_, Proj::Field { variant, field }) => match self.parts(ty, variant).get(field as usize) {
                Some(part) => *part,
                None => return wrong(format!("no field {field} in {}", self.show_ty(ty))),
            },
            _ => return wrong(format!("{proj:?} of {}", self.show_ty(ty))),
        })
    }

    /// The types of the parts of one variant.
    fn parts(&mut self, ty: Ty, variant: u32) -> Vec<Ty> {
        match self.types.kind(ty) {
            TyKind::Tuple(tys) => self.types.list(tys).to_vec(),
            TyKind::Array(of, len) => vec![of; len as usize],
            TyKind::Adt(adt, args) => {
                match self.library_name(adt) {
                    Some("Iter" | "IterMut") => return vec![self.unit()],
                    Some("IntoIter") => return vec![self.types.add(TyKind::Adt(self.world.lang.vec, args))],
                    _ => {}
                }
                let Some(variant) = self.world.adt(adt).variants.get(variant as usize) else { return Vec::new() };
                variant.fields.iter().map(|field| self.import(None, field.ty, args)).collect()
            }
            TyKind::Closure(id) => {
                let (body, id, env) = self.closures[id.index()];
                let code = &self.codes[body.index()];
                let captures = code.fns[id.index()].captures.clone();
                captures.iter().map(|capture| {
                    let place = code.places[capture.place.index()];
                    let mut ty = self.import(Some(body), code.locals[place.local.index()].ty, env);
                    for proj in &code.projs[place.from as usize..][..place.len as usize] {
                        ty = self.proj_ty(ty, *proj).unwrap_or(ty);
                    }
                    match capture.by {
                        By::Move => ty,
                        by => self.types.add(TyKind::Ref { mutable: by == By::Mut, to: ty }),
                    }
                }).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Where the reference or box in `at` leads. `to` is the type there.
    fn follow(&mut self, at: &Where, to: Ty) -> Res<Where> {
        let slice = matches!(self.types.kind(to), TyKind::Slice(_));
        Ok(match self.memory.get(&at.pointer)? {
            Value::Ref(pointer) => Where::thin(pointer.clone()),
            Value::Slice(pointer, from, len) => Where { pointer: pointer.clone(), kind: WhereKind::Slice(*from, *len) },
            Value::Dyn(pointer, ty) => Where { pointer: pointer.clone(), kind: WhereKind::Dyn(*ty) },
            Value::Str(text) => Where { pointer: at.pointer.clone(), kind: WhereKind::Str(text.clone()) },
            Value::Box(inside) => {
                let kind = match &**inside {
                    Value::Vec(all) if slice => WhereKind::Slice(0, all.len() as u32),
                    _ => WhereKind::Thin,
                };
                Where { pointer: at.pointer.child(0), kind }
            }
            Value::BoxDyn(_, ty) => Where { kind: WhereKind::Dyn(*ty), pointer: at.pointer.child(0) },
            _ => return wrong("a dereference of what was moved, never set, or is no reference"),
        })
    }

    fn len(&mut self, at: &Where, ty: Ty) -> Res<u64> {
        match (&at.kind, self.types.kind(ty)) {
            (WhereKind::Slice(_, len), _) => Ok((*len).into()),
            (_, TyKind::Array(_, len)) => Ok(len),
            _ => wrong("the length of what is no array or slice"),
        }
    }

    fn load(&mut self, at: &Where, ty: Ty, take: bool) -> Res<Value> {
        if !matches!(at.kind, WhereKind::Thin) { return wrong("reads a value without a size") }
        let from = self.memory.get(&at.pointer)?;
        let value = if take { std::mem::replace(from, Value::Gone) } else { from.clone() };
        if matches!(value, Value::Gone) { return wrong("reads what was moved or never set") }
        if !self.survey(&value, ty).1.is_empty() { return wrong("reads a value of which a part was moved") }
        Ok(value)
    }

    fn store(&mut self, frame: &mut Frame<'a>, place: PlaceId, value: Value) -> Res<()> {
        let (at, ty) = self.place(frame, place)?;
        let old = std::mem::replace(self.memory.get(&at.pointer)?, value);
        if self.survey(&old, ty).0 { return wrong("writes over a value that was not dropped") }
        Ok(())
    }

    fn reference(&mut self, at: Where, _: Ty) -> Res<Value> {
        if !matches!(at.kind, WhereKind::Str(_)) && matches!(self.memory.get(&at.pointer)?, Value::Gone) { return wrong("borrows what was moved or never set") }
        Ok(at.reference())
    }

    fn coerce(&mut self, coercion: Coercion, value: Value, from: Ty, to: Ty) -> Res<Value> {
        let boxed = |types: &Types, ty: Ty| match types.kind(ty) {
            TyKind::Adt(_, args) => Some(types.list(args)[0]),
            _ => None,
        };
        // rustc has an `Unsize` from `dyn Trait` to itself in some places.
        if coercion == Coercion::Unsize && from == to { return Ok(value) }
        Ok(match (coercion, value, self.types.kind(from), self.types.kind(to)) {
            (Coercion::Unsize, Value::Ref(pointer), TyKind::Ref { to: inner, .. }, TyKind::Ref { to: outer, .. }) => match (self.types.kind(inner), self.types.kind(outer)) {
                (TyKind::Array(_, len), TyKind::Slice(_)) => Value::Slice(pointer, 0, len as u32),
                (_, TyKind::Dyn(..)) => Value::Dyn(pointer, inner),
                _ => return wrong("`Unsize` between types that do not allow it"),
            },
            (Coercion::Unsize, Value::Box(inside), ..) => {
                let (Some(inner), Some(outer)) = (boxed(&self.types, from), boxed(&self.types, to)) else { return wrong("`Unsize` of no box") };
                match (self.types.kind(outer), *inside) {
                    (TyKind::Slice(_), Value::Tree(_, all)) => Value::Box(Box::new(Value::Vec(all))),
                    (TyKind::Dyn(..), inside) => Value::BoxDyn(Box::new(inside), inner),
                    _ => return wrong("`Unsize` between types that do not allow it"),
                }
            }
            (Coercion::FnPointer, _, TyKind::FnDef(id, args), TyKind::FnPtr(_)) => Value::Fn(id, args),
            (Coercion::ClosurePointer, _, TyKind::Closure(_), TyKind::FnPtr(_)) => Value::ClosureFn(from),
            _ => return wrong(format!("{coercion:?} from {} to {}", self.show_ty(from), self.show_ty(to))),
        })
    }

    // Drops.

    fn drop_chain(&mut self, frame: &mut Frame<'a>, mut from: Option<DropId>, to: Option<DropId>) -> Res<()> {
        while from != to {
            let Some(node) = from.and_then(|id| frame.fun.drops.get(id.index())).copied() else { return wrong("the drops do not lead to where they should end") };
            self.drop_place(frame, node.place, node.state, node.parts)?;
            from = node.next;
        }
        Ok(())
    }

    fn drop_place(&mut self, frame: &mut Frame<'a>, place: PlaceId, state: DropState, parts: (u32, u32)) -> Res<()> {
        let (at, ty) = self.place(frame, place)?;
        if !self.needs_drop(ty) { return Ok(()) }
        let value = self.memory.get(&at.pointer)?.clone();
        let (live, gone) = self.survey(&value, ty);
        match state {
            DropState::Full if !gone.is_empty() => return wrong("drops as `Full` what was moved or never set"),
            DropState::Empty if live => return wrong("leaves out a drop as `Empty`, but there is something"),
            DropState::Parts => {
                let Some(parts) = frame.fun.parts.get(parts.0 as usize..parts.1 as usize) else { return wrong("no such parts") };
                let mut may_miss = Vec::new();
                for part in parts {
                    let (at_part, part_ty) = self.place(frame, part.place)?;
                    let value = self.memory.get(&at_part.pointer)?.clone();
                    let (live, gone) = self.survey(&value, part_ty);
                    match part.state {
                        DropState::Full if !gone.is_empty() => return wrong("a part is `Full`, but was moved"),
                        DropState::Empty if live => return wrong("a part is `Empty`, but there is something"),
                        DropState::Empty | DropState::Flag => may_miss.push(at_part.pointer),
                        _ => {}
                    }
                }
                for way in gone {
                    let whole = way.iter().fold(at.pointer.clone(), |pointer, step| pointer.child(*step));
                    if !may_miss.iter().any(|part| whole.within(part)) { return wrong("a part was moved, and `parts` does not say so") }
                }
            }
            _ => {}
        }
        if state != DropState::Empty { self.drop_at(&at, ty)? }
        *self.memory.get(&at.pointer)? = Value::Gone;
        Ok(())
    }

    /// Is something in it that has to be dropped? And the ways to all parts that would have to be, but are gone.
    fn survey(&mut self, value: &Value, ty: Ty) -> (bool, Vec<Vec<u32>>) {
        let mut out = (false, Vec::new());
        self.survey_into(value, ty, &mut Vec::new(), &mut out);
        out
    }

    fn survey_into(&mut self, value: &Value, ty: Ty, way: &mut Vec<u32>, out: &mut (bool, Vec<Vec<u32>>)) {
        if !self.needs_drop(ty) { return }
        match value {
            Value::Gone => out.1.push(way.clone()),
            Value::Tree(variant, parts) => {
                let own = self.drop_impl(ty).is_some();
                out.0 |= own;
                for (i, (part, ty)) in parts.iter().zip(self.parts(ty, *variant)).enumerate() {
                    way.push(i as u32);
                    self.survey_into(part, ty, way, out);
                    way.pop();
                }
            }
            Value::Box(inside) => {
                // A box of which the content was moved out has still its own memory; nothing of that can be seen.
                let TyKind::Adt(_, args) = self.types.kind(ty) else { return };
                let inner = self.types.list(args)[0];
                if matches!(**inside, Value::Gone) {
                    way.push(0);
                    out.1.push(way.clone());
                    way.pop();
                } else if self.needs_drop(inner) && !matches!(**inside, Value::Vec(_)) {
                    way.push(0);
                    self.survey_into(inside, inner, way, out);
                    way.pop();
                } else {
                    out.0 = true;
                }
            }
            _ => out.0 = true,
        }
    }

    /// Runs what `Drop` has to do for the value there, and for its parts. Leaves the parts that are gone alone.
    fn drop_at(&mut self, at: &Where, ty: Ty) -> Res<()> {
        let ty = if let WhereKind::Dyn(ty) = at.kind { ty } else { ty };
        if !self.needs_drop(ty) { return Ok(()) }
        if matches!(self.memory.get(&at.pointer)?, Value::Gone) { return Ok(()) }
        if let Some((id, env)) = self.drop_impl(ty) {
            let this = Value::Ref(at.pointer.clone());
            match self.call_fn(id, env, vec![this]) {
                Err(Halt::Panic) => return wrong("a panic in a drop: left out"),
                other => other?,
            };
        }
        let count = self.memory.get(&at.pointer)?.count();
        let parts = match (self.types.kind(ty), self.memory.get(&at.pointer)?) {
            (_, Value::BoxDyn(_, inner)) => vec![*inner],
            (TyKind::Adt(adt, args), Value::Box(_)) if adt == self.world.lang.box_ => vec![self.types.list(args)[0]],
            (TyKind::Adt(_, args), Value::Vec(_)) => vec![self.types.list(args)[0]; count],
            (TyKind::Slice(of), _) => vec![of; count],
            (_, Value::Tree(variant, _)) => {
                let variant = *variant;
                self.parts(ty, variant)
            }
            _ => Vec::new(),
        };
        for (i, part) in parts.into_iter().enumerate() {
            self.drop_at(&Where::thin(at.pointer.child(i as u32)), part)?;
        }
        Ok(())
    }

    // Calls.

    fn call(&mut self, frame: &mut Frame<'a>, callee: u32, args: Vec<(Value, Ty)>) -> Res<Value> {
        let Some(callee) = frame.code.callees.get(callee as usize) else { return wrong("no such callee") };
        match *callee {
            Callee::Fn { id, args: tys, by } => {
                let env = self.ty_list(frame, tys)?;
                let func = self.world.func(id);
                if env.len as usize != func.generics.names.len() { return wrong(format!("{} type arguments for {}", env.len, self.world.fn_name(id))) }
                if args.len() != func.params.len() { return wrong(format!("{} values for {}", args.len(), self.world.fn_name(id))) }
                for (n, (param, (_, ty))) in func.params.iter().zip(&args).enumerate() {
                    let wanted = self.import(None, param.ty, env);
                    if wanted != *ty && !matches!(self.types.kind(*ty), TyKind::Never) {
                        return wrong(format!("value {n} for {} is {}, not {}", self.world.fn_name(id), self.show_ty(*ty), self.show_ty(wanted)));
                    }
                }
                if let (Some(by), crate::world::Container::Trait(of)) = (by, func.container) {
                    let count = self.world.trait_(of).generics.names.len();
                    let of_trait = self.types.list(env)[..count].to_vec();
                    match self.find_impl(of, &of_trait) {
                        Some((found, _)) if found == by => {}
                        found => return wrong(format!("the call goes to {:?}, not to {by:?}", found.map(|f| f.0))),
                    }
                }
                self.call_fn(id, env, args.into_iter().map(|(value, _)| value).collect())
            }
            Callee::Value => {
                let mut args = args.into_iter();
                let Some((callee, ty)) = args.next() else { return wrong("a call of nothing") };
                self.call_value(callee, ty, args.map(|(value, _)| value).collect())
            }
            Callee::Closure { of: _, args: tys } => {
                let env = self.ty_list(frame, tys)?;
                let mut args = args.into_iter();
                let Some((callee, _)) = args.next() else { return wrong("a call of nothing") };
                let this = self.types.list(env)[0];
                self.call_value(callee, this, args.map(|(value, _)| value).collect())
            }
        }
    }

    /// Calls something that is `Fn`, given itself or a reference to it. `ty` is its own type.
    fn call_value(&mut self, callee: Value, ty: Ty, args: Vec<Value>) -> Res<Value> {
        match self.types.kind(ty) {
            TyKind::FnDef(id, env) => self.call_fn(id, env, args),
            TyKind::Ref { to, .. } => {
                // `&F` is `Fn` if F is; so there may be one more reference around it.
                let inner = match &callee {
                    Value::Ref(pointer) => match self.memory.get(pointer)? {
                        Value::Ref(inner) => Value::Ref(inner.clone()),
                        _ => callee,
                    },
                    _ => callee,
                };
                self.call_value(inner, to, args)
            }
            TyKind::FnPtr(_) => {
                let callee = match callee {
                    Value::Ref(pointer) => self.memory.get(&pointer)?.clone(),
                    callee => callee,
                };
                match callee {
                    Value::Fn(id, env) => self.call_fn(id, env, args),
                    Value::ClosureFn(ty) => self.call_value(Value::Tree(0, Vec::new()), ty, args),
                    _ => wrong("a call of what is no function"),
                }
            }
            TyKind::Closure(id) => {
                let (body, id, env) = self.closures[id.index()];
                match callee {
                    Value::Ref(pointer) => self.call_body(body, id, env, args, Some(pointer)),
                    value => {
                        // By value: what is left of it is dropped when the call is over.
                        let base = self.memory.len();
                        let pointer = self.memory.push(value);
                        let at = Where::thin(pointer.clone());
                        let result = self.call_body(body, id, env, args, Some(pointer));
                        if matches!(result, Ok(_) | Err(Halt::Panic)) { self.drop_at(&at, ty)? }
                        self.memory.truncate(base);
                        result
                    }
                }
            }
            _ => wrong(format!("a call of {}", self.show_ty(ty))),
        }
    }

    /// Calls a function by its number; if a trait declares it, the one of the impl.
    fn call_fn(&mut self, id: FnId, env: Tys, args: Vec<Value>) -> Res<Value> {
        if let crate::world::Container::Constructor(_, variant) = self.world.func(id).container { return Ok(Value::Tree(variant, args)) }
        let (id, env) = match self.resolve(id, env)? {
            Some(found) => found,
            None => return self.builtin(id, env, args),
        };
        match self.world.func(id).body {
            Some(body) => self.call_body(body, ClosureId(0), env, args, None),
            None => self.builtin(id, env, args),
        }
    }

    // Numbers.

    fn bin(&mut self, op: BinOp, x: u64, y: u64, ty: Ty, ty_y: Ty) -> Res<Value> {
        use BinOp::*;
        let int = match self.types.kind(ty) {
            TyKind::Int(int) => int,
            TyKind::Bool | TyKind::Char => IntTy::U64,
            _ => return wrong(format!("an operator on {}", self.show_ty(ty))),
        };
        if ty != ty_y && !matches!(op, Shl | Shr) { return wrong("an operator on two types") }
        let wide = |n: u64| if int.signed() { i128::from(n as i64) } else { i128::from(n) };
        let (a, b) = (wide(x), wide(y));
        let truth = |is: bool| Ok(Value::Int(is.into()));
        let result = match op {
            Add => a + b,
            Sub => a - b,
            Mul => a * b,
            Div | Rem if b == 0 => return Err(Halt::Panic),
            Div => a / b,
            Rem if int.signed() && b == -1 && a == -(1i128 << (int.bits() - 1)) => return Err(Halt::Panic),
            Rem => a % b,
            BitAnd => a & b,
            BitOr => a | b,
            BitXor => a ^ b,
            Shl | Shr if y >= int.bits().into() => return Err(Halt::Panic),
            Shl => return Ok(Value::Int(wrapped(int, x << y))),
            Shr => a >> y,
            Eq => return truth(a == b),
            Ne => return truth(a != b),
            Lt => return truth(a < b),
            Le => return truth(a <= b),
            Gt => return truth(a > b),
            Ge => return truth(a >= b),
        };
        fits(int, result).map(Value::Int).ok_or(Halt::Panic)
    }

    fn un(&mut self, not: bool, x: u64, ty: Ty) -> Res<Value> {
        match (self.types.kind(ty), not) {
            (TyKind::Bool, true) => Ok(Value::Int(x ^ 1)),
            (TyKind::Int(int), true) => Ok(Value::Int(wrapped(int, !x))),
            (TyKind::Int(int), false) => fits(int, -i128::from(x as i64)).map(Value::Int).ok_or(Halt::Panic),
            _ => wrong(format!("an operator on {}", self.show_ty(ty))),
        }
    }
}

/// The low bits of a number as a value of this type, signs extended.
fn wrapped(int: IntTy, n: u64) -> u64 {
    let unused = 64 - int.bits();
    if int.signed() { ((n << unused) as i64 >> unused) as u64 } else { n << unused >> unused }
}

fn fits(int: IntTy, n: i128) -> Option<u64> {
    let bits = int.bits();
    let range = if int.signed() { -(1i128 << (bits - 1))..1i128 << (bits - 1) } else { 0..1i128 << bits };
    range.contains(&n).then_some(n as u64)
}
