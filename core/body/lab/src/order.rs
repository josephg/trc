//! In what order the instructions of a function drop its values, without a panic and with one at each step. It follows
//! the one path that the function takes, and knows at each moment what is there: what is dropped twice, or lost, is a
//! mistake. The values are those of `small/core.rs`: numbers, structs, tuples, enums, references and closures.
//!  It goes when programs made of the reader's code run and cover the same programs (steps 0g and 6a of
//! `designs/CORE.md`), unless somebody then finds that it still earns its place. Until then it does not grow: what it
//! does not know it says.

use crate::world::World;
use derust_body::code::*;
use derust_body::door::Door;
use derust_body::items::FnId;
use derust_body::types::{kind, TyKind};
use derust_body::Worker;
use derust_traits::terms::Terms;
use rustc_hash::FxHashMap;

/// The part of a value that was moved out of it is `None`.
#[derive(Clone, Debug)]
enum Value {
    Number(u128),
    /// `variant` is 0 for what is no enum. `speaks`: it is an `R`, whose drop is noted.
    Tree {
        variant: u32,
        parts: Vec<Option<Value>>,
        speaks: bool,
    },
    Ref(Place),
    /// With the function whose code has it.
    Closure((FnId, ClosureId), Vec<Option<Value>>),
}

/// A variable of a function that runs, and a way into it.
#[derive(Clone, Debug)]
struct Place {
    frame: usize,
    root: Root,
    way: Vec<usize>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Root {
    Local(u32),
    /// What a closure has captured, by number.
    Captured(usize),
}

enum End {
    Panic,
    Mistake(String),
}
type Res<T> = Result<T, End>;

fn mistake<T>(what: String) -> Res<T> {
    Err(End::Mistake(what))
}

/// A function or closure that runs.
struct Frame {
    function: FnId,
    values: FxHashMap<Root, Value>,
    results: Vec<Option<Value>>,
}

struct Run<'a> {
    world: &'a World,
    codes: &'a FxHashMap<FnId, (String, Code)>,
    frames: Vec<Frame>,
    said: Vec<String>,
    steps: u32,
    panic_at: u32,
    panicking: bool,
}

/// What `function` does with a panic at step `panic_at`, and how many steps it takes. `Err`: what is wrong with its
/// code.
pub fn told(
    world: &World,
    codes: &FxHashMap<FnId, (String, Code)>,
    function: FnId,
    panic_at: u32,
) -> Result<(String, u32), String> {
    let mut run = Run {
        world,
        codes,
        frames: Vec::new(),
        said: Vec::new(),
        steps: 0,
        panic_at,
        panicking: false,
    };
    match run.call(function, Vec::new()) {
        Ok(_) | Err(End::Panic) => Ok((run.said.join(" "), run.steps)),
        Err(End::Mistake(what)) => Err(format!("{what}, after: {}", run.said.join(" "))),
    }
}

/// The code of each function of the crate that has any, with its name.
pub fn codes(world: &World, worker: &mut Worker<World>) -> FxHashMap<FnId, (String, Code)> {
    let bodies = world.bodies().filter_map(|body| match worker.check(body, None).verdict {
        Verdict::Code(code) => {
            let item = world.items_of_bodies[body.index()];
            Some((FnId(item.0), (world.name_of(body).to_string(), code.clone())))
        }
        _ => None,
    });
    bodies.collect()
}

impl Run<'_> {
    /// Something that may panic.
    fn step(&mut self) -> Res<()> {
        if self.panicking {
            return Ok(());
        }
        self.steps += 1;
        if self.steps != self.panic_at {
            return Ok(());
        }
        self.said.push("!".into());
        self.panicking = true;
        Err(End::Panic)
    }

    // Places.

    fn slot(&mut self, place: &Place) -> Res<&mut Option<Value>> {
        let Some((last, way)) = place.way.split_last() else {
            return mistake("a whole variable has no slot".into());
        };
        let mut now = self.frames[place.frame].values.get_mut(&place.root);
        for &i in way {
            now = match now {
                Some(Value::Tree { parts, .. } | Value::Closure(_, parts)) => parts[i].as_mut(),
                _ => None,
            }
        }
        match now {
            Some(Value::Tree { parts, .. } | Value::Closure(_, parts)) => Ok(&mut parts[*last]),
            other => mistake(format!("no part of {other:?}")),
        }
    }
    fn get(&mut self, place: &Place) -> Res<Option<Value>> {
        if place.way.is_empty() {
            return Ok(self.frames[place.frame].values.get(&place.root).cloned());
        }
        Ok(self.slot(place)?.clone())
    }
    fn take(&mut self, place: &Place) -> Res<Option<Value>> {
        if place.way.is_empty() {
            return Ok(self.frames[place.frame].values.remove(&place.root));
        }
        Ok(self.slot(place)?.take())
    }
    fn put(&mut self, place: &Place, value: Value) -> Res<()> {
        if self.get(place)?.is_some_and(|old| is_there(&old)) {
            return mistake(format!("a value is written over at {place:?}"));
        }
        if place.way.is_empty() {
            self.frames[place.frame].values.insert(place.root, value);
            return Ok(());
        }
        *self.slot(place)? = Some(value);
        Ok(())
    }
    /// Where a place of the code is. A closure names a variable around it as the function around does.
    fn place(&mut self, code: &Code, id: ClosureId, at: PlaceId) -> Res<Place> {
        let derust_body::code::Place { local, from, len } = code.places[at.index()];
        let mut projs = &code.projs[from as usize..][..len as usize];
        let mut now = Place { frame: self.frames.len() - 1, root: Root::Local(local.0), way: Vec::new() };
        if code.locals[local.index()].owner != id {
            let whole = |c: &Capture| {
                let place = code.places[c.place.index()];
                let way = &code.projs[place.from as usize..][..place.len as usize];
                (place.local == local && projs.starts_with(way)).then_some((way.len(), c.by))
            };
            let captures = &code.fns[id.index()].captures;
            let Some((n, (skip, by))) = captures.iter().enumerate().find_map(|(n, c)| Some((n, whole(c)?))) else {
                return mistake(format!("{local:?} is not captured"));
            };
            now.root = Root::Captured(n);
            projs = &projs[skip..];
            if by != By::Move {
                now = self.behind(&now)?
            }
        }
        for proj in projs {
            match proj {
                Proj::Deref => now = self.behind(&now)?,
                Proj::Field { field, .. } => now.way.push(*field as usize),
                other => return mistake(format!("{other:?} is not known here")),
            }
        }
        Ok(now)
    }
    fn behind(&mut self, place: &Place) -> Res<Place> {
        match self.get(place)? {
            Some(Value::Ref(to)) => Ok(to),
            other => mistake(format!("{other:?} is no reference")),
        }
    }

    // Values.

    fn operand(&mut self, code: &Code, id: ClosureId, op: Operand) -> Res<Value> {
        let gone = |value: Option<Value>| match value {
            Some(value) => Ok(value),
            None => mistake(format!("{op:?} is not there")),
        };
        match op.view() {
            View::Value(inst) => {
                let frame = self.frames.last_mut().expect("one runs");
                // Only what has something to drop can be used just once.
                match &mut frame.results[inst.index()] {
                    Some(Value::Number(n)) => Ok(Value::Number(*n)),
                    result => gone(result.take()),
                }
            }
            View::Copy(place) => {
                let place = self.place(code, id, place)?;
                gone(self.get(&place)?)
            }
            View::Move(place) => {
                let place = self.place(code, id, place)?;
                gone(self.take(&place)?)
            }
            View::Const(at) => Ok(constant(code, at)),
        }
    }
    fn operands(&mut self, code: &Code, id: ClosureId, from: u32, count: u32) -> Res<Vec<Option<Value>>> {
        let list = &code.lists[from as usize..][..count as usize];
        list.iter().map(|op| self.operand(code, id, *op).map(Some)).collect()
    }
    /// If a part panics, the others are dropped all the same.
    fn drop_value(&mut self, value: Value) -> Res<()> {
        let (parts, speaks) = match value {
            Value::Tree { parts, speaks, .. } => (parts, speaks),
            Value::Closure(_, parts) => (parts, false),
            Value::Number(_) | Value::Ref(_) => return Ok(()),
        };
        if speaks {
            let Some(Some(Value::Number(n))) = parts.first() else {
                return mistake("an `R` without its number".into());
            };
            self.said.push(n.to_string());
            return self.step();
        }
        let mut end = Ok(());
        for part in parts.into_iter().flatten() {
            end = end.and(self.drop_value(part))
        }
        end
    }
    /// `parts`: those that are named, by their way within the place, and what is said of them.
    fn drop_place(&mut self, place: &Place, state: DropState, parts: &[(Vec<usize>, DropState)]) -> Res<()> {
        let there = self.get(place)?;
        let whole = there.as_ref().is_some_and(is_whole);
        let some = there.as_ref().is_some_and(is_there);
        match state {
            DropState::Full if !whole => return mistake(format!("{place:?} is dropped, but it is gone")),
            DropState::Empty if some => return mistake(format!("{place:?} is lost")),
            DropState::Parts => {
                let mut rest = there.clone();
                for (way, state) in parts {
                    let part = part_of(&mut rest, way);
                    // A flag is right whatever is there.
                    if *state == DropState::Empty && part.is_some_and(|part| part.is_some()) {
                        return mistake(format!("part {way:?} of {place:?} is said to be gone, and is there"));
                    }
                    if let Some(part) = part_of(&mut rest, way) {
                        *part = Some(Value::Number(0))
                    }
                }
                if !rest.as_ref().is_some_and(is_whole) {
                    return mistake(format!("a part of {place:?} is gone, and is not named"));
                }
            }
            _ => {}
        }
        match self.take(place)? {
            Some(value) => self.drop_value(value),
            None => Ok(()),
        }
    }
    /// Follows a chain of drops. After a panic it goes on behind the value whose drop has panicked.
    fn chain(&mut self, code: &Code, id: ClosureId, mut from: Option<DropId>, count: usize) -> Res<()> {
        for _ in 0..count {
            let Some(node) = from else { break };
            let node = code.fns[id.index()].drops[node.index()];
            from = node.next;
            let place = self.place(code, id, node.place)?;
            let parts = node.parts.0..node.parts.1;
            let parts = named(code, id, node.place, parts);
            match self.drop_place(&place, node.state, &parts) {
                Err(End::Panic) => {
                    self.chain(code, id, from, usize::MAX)?;
                    return Err(End::Panic);
                }
                end => end?,
            }
        }
        Ok(())
    }

    // Functions.

    fn call(&mut self, function: FnId, args: Vec<Option<Value>>) -> Res<Value> {
        let codes = self.codes;
        let Some((name, code)) = codes.get(&function) else {
            return mistake(format!("no code of {function:?}"));
        };
        if name.ends_with("::values::step") || name.ends_with("::values::make") {
            self.step()?
        }
        self.enter(function, code, ClosureId(0), args, Vec::new())
            .map(|(value, _)| value)
    }
    /// Gives back what is left of the captures of a closure as well.
    fn enter(
        &mut self,
        function: FnId,
        code: &Code,
        id: ClosureId,
        args: Vec<Option<Value>>,
        captured: Vec<Option<Value>>,
    ) -> Res<(Value, Vec<Option<Value>>)> {
        let own = (0..code.locals.len()).filter(|n| code.locals[*n].owner == id);
        let args = own.zip(args).map(|(n, arg)| (Root::Local(n as u32), arg));
        let count = captured.len();
        let captured = captured.into_iter().enumerate().map(|(n, value)| (Root::Captured(n), value));
        let values = args.chain(captured).filter_map(|(root, value)| Some((root, value?))).collect();
        let results = vec![None; code.fns[id.index()].insts.len()];
        self.frames.push(Frame { function, values, results });
        let end = self.insts(code, id);
        let mut frame = self.frames.pop().expect("pushed");
        let captured = (0..count).map(|n| frame.values.remove(&Root::Captured(n))).collect();
        if let Some((root, _)) = frame.values.iter().find(|(_, value)| is_there(value))
            && end.is_ok()
        {
            return mistake(format!("{root:?} of {id:?} is lost at the end"));
        }
        Ok((end?, captured))
    }

    fn insts(&mut self, code: &Code, id: ClosureId) -> Res<Value> {
        let f = &code.fns[id.index()];
        // The instructions in the order in which they run, and by instruction where it stands there.
        let order: Vec<usize> = match &f.order[..] {
            [] => (0..f.insts.len()).collect(),
            ranges => ranges.iter().flat_map(|(from, to)| *from as usize..*to as usize).collect(),
        };
        let mut stands = vec![0; f.insts.len() + 1];
        for (n, inst) in order.iter().enumerate() {
            stands[*inst] = n
        }
        let mut now = 0;
        loop {
            let Some(&at) = order.get(now) else {
                return mistake("the code goes on behind its end".into());
            };
            let inst = f.insts[at];
            match self.inst(code, id, at) {
                Ok(None) if matches!(inst.op, Op::Return) => {
                    return self.frames.last_mut().expect("it runs").results[at]
                        .take()
                        .map_or_else(|| mistake("nothing is returned".into()), Ok)
                }
                Ok(None) => now += 1,
                Ok(Some(label)) => now = stands[f.labels[label.index()].at as usize],
                Err(End::Panic) => {
                    // `Exit` and `Return` have followed their own chains.
                    if !matches!(inst.op, Op::Exit | Op::Return) {
                        let entry = f.unwind.partition_point(|(from, _)| *from as usize <= at);
                        let head = entry.checked_sub(1).and_then(|n| f.unwind[n].1);
                        self.chain(code, id, head, usize::MAX)?;
                    }
                    return Err(End::Panic);
                }
                Err(end) => return Err(end),
            }
        }
    }
    /// Does one instruction. Gives the label that it goes to.
    fn inst(&mut self, code: &Code, id: ClosureId, at: usize) -> Res<Option<LabelId>> {
        let f = &code.fns[id.index()];
        let Inst { op, flags, n, ty, a, b } = f.insts[at];
        let chain = |bits: u32| bits.checked_sub(1).map(DropId);
        let value = match op {
            Op::Nop | Op::Bounds => return Ok(None),
            Op::Use | Op::Cast | Op::Coerce => self.operand(code, id, Operand::of_bits(a))?,
            Op::Bin => {
                let sides = [a, b].map(|side| self.operand(code, id, Operand::of_bits(side)));
                match (sides, BinOp::of_byte(flags)) {
                    ([Ok(Value::Number(x)), Ok(Value::Number(y))], Some(BinOp::Eq)) => Value::Number((x == y).into()),
                    ([Ok(Value::Number(x)), Ok(Value::Number(y))], Some(BinOp::Ne)) => Value::Number((x != y).into()),
                    ([Ok(Value::Number(x)), Ok(Value::Number(y))], Some(BinOp::Le)) => Value::Number((x <= y).into()),
                    ([Ok(Value::Number(x)), Ok(Value::Number(y))], Some(BinOp::Ge)) => Value::Number((x >= y).into()),
                    _ => return mistake("this operator is not known here".into()),
                }
            }
            Op::Borrow => Value::Ref(self.place(code, id, PlaceId(a))?),
            Op::Make => {
                let terms = Terms::new(self.world.global());
                let speaks = matches!(kind(&terms, ty), TyKind::Adt(adt, _)
                    if self.world.symbols.text(Door::adt(self.world, adt).name) == "R");
                Value::Tree { variant: n.into(), parts: self.operands(code, id, a, b)?, speaks }
            }
            Op::Closure => {
                let captures = code.fns[a as usize].captures.clone();
                let mut values = Vec::new();
                for Capture { place, by, .. } in captures {
                    let place = self.place(code, id, place)?;
                    values.push(match by {
                        By::Move if matches!(self.get(&place)?, Some(Value::Number(_) | Value::Ref(_))) => {
                            self.get(&place)?
                        }
                        By::Move => self.take(&place)?,
                        By::Ref | By::Mut => Some(Value::Ref(place)),
                    })
                }
                let function = self.frames.last().expect("it runs").function;
                Value::Closure((function, ClosureId(a)), values)
            }
            Op::Call => {
                let args = self.operands(code, id, a, n.into())?;
                match code.callees[b as usize] {
                    Callee::Fn { id, .. } => self.call(id, args)?,
                    Callee::Closure { .. } => self.call_closure(args)?,
                    Callee::Value => return mistake("a call of a value is not known here".into()),
                }
            }
            Op::Variant => {
                let place = self.place(code, id, PlaceId(a))?;
                match self.get(&place)? {
                    Some(Value::Tree { variant, .. }) => Value::Number(variant.into()),
                    other => return mistake(format!("{other:?} has no variant")),
                }
            }
            Op::Store | Op::Join => {
                let place = if op == Op::Store {
                    PlaceId(a)
                } else {
                    code.joins[a as usize].place
                };
                let value = self.operand(code, id, Operand::of_bits(b))?;
                let place = self.place(code, id, place)?;
                self.put(&place, value)?;
                return Ok(None);
            }
            Op::Drop => {
                let state = DropState::of_byte(flags).expect("written so");
                let place = self.place(code, id, PlaceId(a))?;
                let parts = if state == DropState::Parts {
                    b..b + u32::from(n)
                } else {
                    0..0
                };
                let parts = named(code, id, PlaceId(a), parts);
                let end = self.drop_place(&place, state, &parts);
                if let (Err(End::Panic), Some(with)) = (&end, f.replacement(InstId::new(at))) {
                    let value = self.operand(code, id, with)?;
                    self.put(&place, value)?;
                }
                return end.map(|()| None);
            }
            Op::Jump => return Ok(Some(LabelId(a))),
            Op::Unless => {
                let is = self.operand(code, id, Operand::of_bits(a))?;
                return Ok(matches!(is, Value::Number(0)).then_some(LabelId(b)));
            }
            Op::Switch => {
                let Value::Number(is) = self.operand(code, id, Operand::of_bits(a))? else {
                    return mistake("a choice by what is no number is not known here".into());
                };
                let cases = &code.cases[b as usize..][..n.into()];
                return Ok(cases.iter().find(|(value, _)| *value == is).map(|(_, label)| *label));
            }
            Op::Exit => {
                self.chain(code, id, chain(a), n.into())?;
                return Ok(Some(LabelId(b)));
            }
            Op::Return => {
                let value = self.operand(code, id, Operand::of_bits(a))?;
                // As with rustc, what was to be returned is lost if one of the drops panics.
                self.chain(code, id, chain(b), usize::MAX)?;
                value
            }
            // Nobody here calls a coroutine.
            Op::Un | Op::Repeat | Op::Len | Op::Format | Op::Yield | Op::Unreachable => {
                return mistake(format!("{op:?} is not known here"))
            }
        };
        self.frames.last_mut().expect("it runs").results[at] = Some(value);
        Ok(None)
    }
    /// By value it ends with the call; by reference it is as before.
    fn call_closure(&mut self, mut args: Vec<Option<Value>>) -> Res<Value> {
        let codes = self.codes;
        match args.remove(0) {
            Some(Value::Closure((of, id), captured)) => {
                let (value, left) = self.enter(of, &codes[&of].1, id, args, captured)?;
                match left.into_iter().flatten().find(is_there) {
                    Some(lost) => mistake(format!("{lost:?} is left in a closure and lost")),
                    None => Ok(value),
                }
            }
            Some(Value::Ref(place)) => {
                let Some(Value::Closure((of, id), captured)) = self.take(&place)? else {
                    return mistake("a call of what is no closure".into());
                };
                let (value, left) = self.enter(of, &codes[&of].1, id, args, captured)?;
                self.put(&place, Value::Closure((of, id), left))?;
                Ok(value)
            }
            other => mistake(format!("{other:?} is called")),
        }
    }
}

/// The parts that a drop names, by their way within what it drops.
fn named(code: &Code, id: ClosureId, whole: PlaceId, parts: std::ops::Range<u32>) -> Vec<(Vec<usize>, DropState)> {
    let skip = code.places[whole.index()].len as usize;
    let parts = &code.fns[id.index()].parts[parts.start as usize..parts.end as usize];
    let way = |part: &Part| {
        let derust_body::code::Place { from, len, .. } = code.places[part.place.index()];
        let projs = &code.projs[from as usize..][skip..len as usize];
        let field = |proj: &Proj| match proj {
            Proj::Field { field, .. } => *field as usize,
            other => panic!("{other:?} is no part"),
        };
        (projs.iter().map(field).collect(), part.state)
    };
    parts.iter().map(way).collect()
}
fn part_of<'v>(value: &'v mut Option<Value>, way: &[usize]) -> Option<&'v mut Option<Value>> {
    way.iter().try_fold(value, |now, i| match now {
        Some(Value::Tree { parts, .. } | Value::Closure(_, parts)) => parts.get_mut(*i),
        _ => None,
    })
}
/// Is there something in it whose drop is noted?
fn is_there(value: &Value) -> bool {
    match value {
        Value::Tree { speaks: true, .. } => true,
        Value::Tree { parts, .. } | Value::Closure(_, parts) => parts.iter().flatten().any(is_there),
        Value::Number(_) | Value::Ref(_) => false,
    }
}
/// Is no part of it gone?
fn is_whole(value: &Value) -> bool {
    match value {
        Value::Tree { parts, .. } | Value::Closure(_, parts) => {
            parts.iter().all(|part| part.as_ref().is_some_and(is_whole))
        }
        Value::Number(_) | Value::Ref(_) => true,
    }
}
fn constant(code: &Code, at: ConstIx) -> Value {
    match &code.consts[at.index()].1 {
        Const::Int(n) => Value::Number(*n),
        Const::Tree { variant, parts } => {
            let parts = parts.iter().map(|part| Some(constant(code, *part))).collect();
            Value::Tree { variant: *variant, parts, speaks: false }
        }
        _ => Value::Tree { variant: 0, parts: Vec::new(), speaks: false },
    }
}

/// Compares with `order.txt`, what rustc's programs do: by line `NAME N: 1 2 !`. Prints the counts.
pub fn compare(world: &World, wanted: &str, worker: &mut Worker<World>) -> bool {
    let codes = codes(world, worker);
    let flags: usize = codes.values().flat_map(|(_, code)| &code.fns).map(FnCode::flags).sum();
    let mut programs: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in wanted.lines() {
        let (name, said) = line.split_once(' ').expect("a name");
        let said = said.split_once(':').expect("a step").1.trim();
        match programs.last_mut() {
            Some((last, runs)) if *last == name => runs.push(said),
            _ => programs.push((name, vec![said])),
        }
    }
    let (mut right, mut unknown, mut runs) = (0, 0, 0);
    for (name, wanted) in &programs {
        let path = format!("::drops::{name}");
        let Some(function) = codes.iter().find(|(_, (n, _))| n.ends_with(&path)).map(|(id, _)| *id) else {
            println!("no code: {name}");
            continue;
        };
        let mut wrong = Vec::new();
        for (at, wanted) in wanted.iter().enumerate() {
            match told(world, &codes, function, at as u32) {
                Ok((said, _)) if said == *wanted => {}
                Ok((said, _)) => wrong.push(format!("panic at {at}: {said}; rustc: {wanted}")),
                Err(what) => wrong.push(format!("panic at {at}: {what}; rustc: {wanted}")),
            }
        }
        runs += wanted.len();
        if wrong.is_empty() {
            right += 1
        } else if wrong[0].contains("not known here") || wrong[0].contains("no code of") {
            unknown += 1;
            println!("not known: {name}: {}", wrong[0])
        } else {
            println!("wrong: {name}, {} of {} runs: {}", wrong.len(), wanted.len(), wrong[0])
        }
    }
    println!("{right} of {} programs as rustc's, {unknown} not known; {runs} runs, {flags} flags", programs.len());
    right == programs.len()
}
