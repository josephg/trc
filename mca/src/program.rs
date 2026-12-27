//! Turns decoded instructions into what enters the pipeline, round after round, and notes what costs more than it looks.

use crate::decode::{Inst, Operand, Place};
use crate::extra::{CacheWrites, Data, Dirty, Extra};
use crate::forms::{Encoding, OperandForm};
use crate::memory::{Found, Span, Touched, Values, Writes};
use crate::model::{Model, Need, ResourceId};
use crate::registers::{Part, Reg, Width};
use crate::sim::describe::{Description, Unsupported};
use crate::sim::instruction::{Seq, WriteId};
use crate::sim::pipeline::{Arrival, FromMemory, Way};
use crate::sim::resources::Mask;
use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

/// One entry of the pipeline: an instruction, two that the processor joins, or a part of one.
#[derive(Clone)]
pub struct Item {
    pub insts: Range<usize>,
    pub part: Piece,
    pub what: Rc<Description>,
    /// Which of its reads waits for memory, or for the load before it.
    from_memory: Option<usize>,
    /// Which of its results goes to memory, or is what it loaded.
    to_memory: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Whole,
    /// It gets a value from memory for the next item. llvm-mca has both as one, which cannot start before the other operands
    /// are nearly there.
    Load,
    /// It uses the value.
    Operation,
    /// A nop that goes with the next instruction.
    Absorbed,
}

/// Something in the code that costs more than llvm-mca would say. The numbers are those of instructions.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Finding {
    /// A read of bytes that are not all in one of the writes that are still on their way.
    BlockedRead {
        read: usize,
        bytes: i64,
        writes: Vec<usize>,
    },
    /// An old form of SSE that keeps a high half, and so waits for whoever made it.
    Merge { inst: usize, dirty_by: usize },
    /// The processor saves or restores all high halves here.
    Transition { inst: usize, dirty_by: usize },
}

impl Finding {
    pub fn inst(&self) -> usize {
        match self {
            Finding::BlockedRead { read, .. } => *read,
            Finding::Merge { inst, .. } | Finding::Transition { inst, .. } => *inst,
        }
    }
}

/// Which instruction of the code a processor does not have.
#[derive(Debug, PartialEq, Eq)]
pub struct NotThere {
    pub inst: usize,
}

pub struct Program<'a> {
    pub insts: &'a [Inst],
    pub items: Vec<Item>,
    extra: Option<&'static Extra>,
    stores: usize,
    /// The unit that writes into the cache, where that is a limit of its own.
    cache_write: Option<Mask>,
}

impl<'a> Program<'a> {
    /// Without `extra` it is what llvm-mca makes of the code.
    pub fn new(insts: &'a [Inst], model: &Model, extra: Option<&'static Extra>) -> Result<Program<'a>, NotThere> {
        let mut items: Vec<Item> = vec![];
        let mut at = 0;
        while at < insts.len() {
            let inst = &insts[at];
            let missing = |Unsupported::Processor| NotThere { inst: at };
            let Some(extra) = extra else {
                let what = Rc::new(Description::new(inst, model).map_err(missing)?);
                items.push(Item { insts: at..at + 1, part: Piece::Whole, what, from_memory: None, to_memory: None });
                at += 1;
                continue;
            };
            if let Some(what) = insts.get(at + 1).and_then(|next| absorbed(inst, next, &items, model, extra)) {
                items.push(Item {
                    insts: at..at + 1,
                    part: Piece::Absorbed,
                    what: Rc::new(what),
                    from_memory: None,
                    to_memory: None,
                });
                at += 1;
                continue;
            }
            let jump = insts.get(at + 1).filter(|x| extra.fusion.joins(inst, x));
            let mut what = match jump {
                Some(jump) => join(inst, jump, model, extra),
                None => corrected(inst, model),
            };
            if let Ok(what) = &mut what {
                if jump.is_some() || inst.form.is_branch {
                    *what = what.clone().with_unit(model.unit(Extra::JUMPS));
                }
                let jumps_back =
                    |x: &Inst| x.form.is_branch && (!x.is_conditional_jump() || x.target() == Some(insts[0].address));
                if jump.into_iter().chain([inst]).any(jumps_back) {
                    *what = what.clone().with_unit(model.unit(Extra::TAKEN_JUMPS));
                }
                adjust(what, inst, extra);
            }
            let end = at + 1 + jump.is_some() as usize;
            pieces(what.map_err(missing)?, inst, model, extra, at..end, &mut items);
            at = end;
        }
        let cache_write = model.unit(Extra::CACHE_WRITE);
        Ok(Program { insts, items, extra, stores: model.stores.unwrap_or(64) as usize, cache_write })
    }

    pub fn arrivals(&self, rounds: u32) -> Arrivals<'_> {
        Arrivals {
            program: self,
            rounds,
            round: 0,
            item: 0,
            seq: 0,
            values: Values::default(),
            touched: Touched::default(),
            writes: Writes::new(self.stores),
            open: None,
            vectors: Vectors::default(),
            findings: BTreeSet::new(),
        }
    }
}

/// [Zen 4] 2.9.5: a nop is one with the next instruction for integers, if that is no jump, or with another nop.
fn absorbed(inst: &Inst, next: &Inst, before: &[Item], model: &Model, extra: &Extra) -> Option<Description> {
    let is_nop = |x: &Inst| x.form.name.starts_with("NOOP");
    let is_for_vectors = |x: &Inst| x.registers().iter().any(|x| matches!(x, Reg::Vec(..)));
    let is_taken = before.last().is_some_and(|x| x.part == Piece::Absorbed);
    if !extra.joins_nops || !is_nop(inst) || is_taken || next.form.is_branch || is_for_vectors(next) {
        return None;
    }
    Description::new(inst, model).ok()?;
    let mut what = Description::default();
    what.is_rest = true;
    Some(what)
}

/// With LLVM's numbers, but where tools/micro.py has found others.
fn corrected(inst: &Inst, model: &Model) -> Result<Description, Unsupported> {
    let mut what = Description::new(inst, model)?;
    if let Some(fix) = model.fix(inst) {
        what.uops = fix.uops.unwrap_or(what.uops);
    }
    Ok(what)
}

/// A comparison and the jump behind it, as one operation of a unit for jumps, with the load of the comparison.
fn join(first: &Inst, jump: &Inst, model: &Model, extra: &Extra) -> Result<Description, Unsupported> {
    let mut what = corrected(first, model)?;
    let mut costs = (**model.costs(first).ok_or(Unsupported::Processor)?).clone();
    let of_jump = model.costs(jump).ok_or(Unsupported::Processor)?;
    let units = |x: &Need| model.masks()[x.resource.0].members();
    let smallest = |all: &[Need], within: Mask| {
        let some = all.iter().map(units).filter(|x| !(*x & within).is_empty());
        some.min_by_key(|x| x.count())
    };
    // The comparison itself is what has a unit in common with the jump: it goes, and the load stays.
    let jumps = smallest(&of_jump.needs, !Mask::EMPTY);
    let compares = jumps.and_then(|jumps| smallest(&costs.needs, jumps));
    if let Some(compares) = compares {
        let has_it = |x: &Need| units(x) & compares == compares;
        costs
            .needs
            .iter_mut()
            .filter(|x| has_it(x))
            .for_each(|x| x.cycles = x.cycles.saturating_sub(1));
    }
    for need in &of_jump.needs {
        match costs.needs.iter_mut().find(|x| x.resource == need.resource) {
            Some(same) => same.cycles += need.cycles,
            None => costs.needs.push(*need),
        }
    }
    if let (Some(name), 1..) = (extra.jumps_with_result, first.form.defs) {
        // What also writes a register needs a unit that does both, and not the one for jumps alone.
        let resource = ResourceId(model.resources.iter().position(|x| x.name == name).expect("it is in data/"));
        costs.needs.retain(|x| Some(units(x)) != jumps);
        costs.needs.push(Need { resource, cycles: 1 });
    }
    what.add_resources(&costs, model);
    Ok(what)
}

fn adjust(what: &mut Description, inst: &Inst, extra: &Extra) {
    let name = &inst.form.name[..];
    if extra.front_end.is_some() {
        // An operation and its load are taken in as one, and so are the two of a store ([Agner] 10.5, 11.5, 12.5).
        // Not known here: some with an index are taken apart again.
        let joined = inst.form.loads as u32 + inst.form.stores as u32;
        what.uops = what.uops.saturating_sub(joined).max(1);
    }
    what.is_move |= extra.is_free_move(inst);
    if ["PUSH64", "POP64", "CALL64", "RET64"].iter().any(|x| name.starts_with(x)) {
        // The stack pointer is counted on where instructions are taken in ([Agner] 9.8, 22.7, 23.7, 24.7).
        what.reads.retain(|x| x.register != Some(Reg::RSP));
        what.writes.retain(|x| x.register != Some(Reg::RSP));
    }
    if inst.place().is_some_and(|x| x.bytes == Some(64)) && extra.name == "znver4" {
        // It moves 512 bits in two halves ([Zen 4] 2.12), so everything for the memory twice.
        what.resources.iter_mut().for_each(|x| x.1.cycles *= 2);
    }
    if name == "VZEROUPPER" && extra.name == "znver4" {
        what.ends_group = true; // [measured], tests/snippets.s, mixed-cleaned; not so on Zen 3
    }
    // Which flags: the processors keep the carry apart ([Agner] 24.13).
    let starts = |some: &[&str]| some.iter().any(|x| name.starts_with(x));
    let written = match () {
        _ if starts(&["INC", "DEC", "ADOX"]) => Reg::OtherFlags,
        _ if starts(&["BT16", "BT32", "BT64", "BTS", "BTR", "BTC", "ROL", "ROR", "ADCX"]) => Reg::Carry,
        _ => Reg::Flags,
    };
    let read = match inst.condition().map(|x| x >> 1) {
        Some(1) => Reg::Carry,
        Some(3) => Reg::Flags,
        Some(_) => Reg::OtherFlags,
        None if starts(&["ADC", "SBB", "RCL", "RCR", "CMC"]) => Reg::Carry,
        None => Reg::Flags,
    };
    what.reads
        .iter_mut()
        .filter(|x| x.register == Some(Reg::Flags))
        .for_each(|x| x.register = Some(read));
    what.writes
        .iter_mut()
        .filter(|x| x.register == Some(Reg::Flags))
        .for_each(|x| x.register = Some(written));
}

/// The items of an instruction: one, or if it does something with what it loads, two.
fn pieces(
    mut what: Description,
    inst: &Inst,
    model: &Model,
    extra: &Extra,
    insts: Range<usize>,
    items: &mut Vec<Item>,
) {
    let fix = model.fix(inst);
    let is_pop = inst.form.name.starts_with("POP64");
    let is_one = !inst.form.lock && !inst.form.is_call && !inst.form.is_return && what.uops <= 4;
    if !(what.access.loads && is_one && (is_pop || inst.place().is_some_and(|x| x.is_one_place()))) {
        if let Some(fix) = fix {
            what.apply(fix, model);
        }
        let to_memory = what
            .access
            .stores
            .then(|| what.add_value(if what.access.loads { what.latency } else { 0 }));
        let from_memory = what.access.loads.then(|| what.await_value());
        items.push(Item { insts, part: Piece::Whole, what: Rc::new(what), from_memory, to_memory });
        return;
    }
    let data = Data::of(inst);
    let complex = if inst.place().is_some_and(|x| x.is_complex()) {
        extra.complex_address
    } else {
        0
    };
    let latency = model.load_latency(data) + complex;
    // Within the instruction the numbers of the registers of the address.
    let at = inst
        .numbered_operands()
        .find(|x| matches!(x.1, Operand::Memory(_)))
        .map(|x| x.0);
    let address = at.map_or(0..0, |x| x.saturating_sub(inst.form.defs)..x.saturating_sub(inst.form.defs) + 5);
    let mut load = what.split_load(&address, model.load_needs(data), model);
    let writes_part = what
        .writes
        .iter()
        .any(|x| matches!(x.register, Some(Reg::Int(_, Part::Word | Part::Low | Part::High))));
    let rest = match () {
        _ if what.access.stores => 1, // LLVM's number has the way back into memory in it.
        _ => what.latency.saturating_sub(model.load_latency(data)),
    };
    load = load.with_unit(model.unit(Extra::LOADS));
    let is_pure = what.resources.is_empty() && !what.access.stores && !writes_part && fix.is_none();
    // If high halves are in use it keeps that of its register, and there is something to do after the load.
    let may_merge = is_pure
        && extra.dirty == Dirty::Merge
        && inst.form.encoding == Encoding::Legacy
        && what.writes.iter().any(|x| matches!(x.register, Some(Reg::Vec(..))));
    if is_pure && !may_merge {
        load.writes = what.writes;
        load.writes.iter_mut().for_each(|x| x.latency = latency);
        load.latency = latency;
        load.reads.extend(what.reads);
        let from_memory = Some(load.await_value());
        items.push(Item { insts, part: Piece::Whole, what: Rc::new(load), from_memory, to_memory: None });
        return;
    }
    load.latency = latency;
    let to_memory = Some(load.add_value(latency));
    let from_memory = Some(load.await_value());
    items.push(Item {
        insts: insts.clone(),
        part: Piece::Load,
        what: Rc::new(load),
        from_memory,
        to_memory,
    });
    what.set_latency(if may_merge { 0 } else { rest.max(1) });
    if let Some(fix) = fix {
        what.apply(fix, model);
    }
    let from_memory = Some(what.await_value());
    let to_memory = what.access.stores.then(|| what.add_value(what.latency));
    items.push(Item { insts, part: Piece::Operation, what: Rc::new(what), from_memory, to_memory });
}

/// Which vector registers have something in their high halves.
#[derive(Default)]
struct Vectors {
    dirty: [Option<Dirtier>; 32],
    /// On processors that save them all: they are saved.
    are_saved: bool,
}

#[derive(Clone, Copy)]
struct Dirtier {
    inst: usize,
}

/// Whether the renamer sees that a read is from where a write was. With an index only if both are written in the same way;
/// without one it has more ways to know ([measured], tests/snippets.s: forward-other-base, sliding-window).
fn look_the_same(write: Option<&Place>, read: Option<&Place>) -> bool {
    let has_index = |x: Option<&Place>| x.is_some_and(|x| x.index.is_some());
    let form = |x: &Place| (x.base, x.index, x.scale, x.offset);
    !has_index(write) && !has_index(read) || write.map(form) == read.map(form)
}

impl Open {
    fn takes(&self, other: &Open, extra: &Extra) -> bool {
        let has_integer = self.data == Data::Integer || other.data == Data::Integer;
        let are_numbers = self.is_number && other.is_number;
        extra.writes != CacheWrites::One
            && has_integer
            && !(are_numbers && extra.writes == CacheWrites::PairsButNumbers)
            && self.span.is_near(&other.span, SIDE_BY_SIDE)
    }
}

/// How far a write is from the last one for both to go into the cache in one cycle. That it begins right behind it is not needed:
/// measured with loops of real programs on Zen 3 and Zen 4.
const SIDE_BY_SIDE: i64 = 32;

/// The entries of the pipeline, in the order of the program.
pub struct Arrivals<'a> {
    program: &'a Program<'a>,
    rounds: u32,
    round: u32,
    item: usize,
    seq: u32,
    values: Values,
    /// By the instruction that is entering.
    touched: Touched,
    writes: Writes<Writer>,
    /// The last write, if another one can go into the cache together with it.
    open: Option<Open>,
    vectors: Vectors,
    /// Of the second round and later, and of the first if there is only one.
    pub findings: BTreeSet<Finding>,
}

#[derive(Clone, Copy)]
struct Writer {
    inst: usize,
    id: WriteId,
    data: Data,
    place: Option<Place>,
}

/// A write that another one may join on the way into the cache.
struct Open {
    span: Span,
    data: Data,
    is_number: bool,
}

impl Iterator for Arrivals<'_> {
    type Item = Arrival;

    fn next(&mut self) -> Option<Arrival> {
        if self.round == self.rounds || self.program.items.is_empty() {
            return None;
        }
        let program = self.program;
        let item = &program.items[self.item];
        let seq = Seq(self.seq);
        let mut arrival = Arrival { what: item.what.clone(), from_memory: vec![], blocks: 0 };
        if let Some(extra) = program.extra {
            let inst = &program.insts[item.insts.start];
            if item.part != Piece::Operation {
                self.touched = self.values.step(inst);
            }
            self.memory(extra, item, seq, inst, &mut arrival);
            if item.part != Piece::Load {
                self.vectors(extra, item.insts.start, inst, &mut arrival);
            }
        }
        self.seq += 1;
        self.item += 1;
        if self.item == program.items.len() {
            self.item = 0;
            self.round += 1;
        }
        Some(arrival)
    }
}

impl Arrivals<'_> {
    fn note(&mut self, finding: Finding) {
        if self.round > 0 || self.rounds == 1 {
            self.findings.insert(finding);
        }
    }

    fn memory(&mut self, extra: &Extra, item: &Item, seq: Seq, inst: &Inst, arrival: &mut Arrival) {
        match (item.from_memory, item.part) {
            (None, _) => {}
            (Some(read), Piece::Operation) => {
                // The load is the entry before this one, and has nothing but this result.
                let write = WriteId { seq: Seq(seq.0 - 1), index: 0 };
                arrival
                    .from_memory
                    .push(FromMemory { write, read, way: Way::Forwarded { late: 0 } });
            }
            (Some(read), _) => self.read(extra, item, read, inst, arrival),
        }
        let Some(index) = item.to_memory.filter(|_| item.what.access.stores) else {
            return;
        };
        if let Some(span) = self.touched.written.take() {
            let data = Data::of(inst);
            if extra.writes != CacheWrites::AsInLlvm {
                let is_number = inst.form.operands.iter().any(|x| matches!(x, OperandForm::Immediate { .. }));
                let new = Open { span: span.clone(), data, is_number };
                let is_second = self.open.take().is_some_and(|x| x.takes(&new, extra));
                if !is_second {
                    arrival.what = Rc::new((*arrival.what).clone().with_unit(self.program.cache_write));
                    self.open = Some(new);
                }
            }
            self.writes.add(
                span,
                Writer {
                    inst: item.insts.start,
                    id: WriteId { seq, index },
                    data,
                    place: inst.place().copied(),
                },
            );
        }
    }

    fn read(&mut self, extra: &Extra, item: &Item, read: usize, inst: &Inst, arrival: &mut Arrival) {
        let Some(span) = self.touched.read.take() else { return };
        let to = Data::of(inst);
        let own = item.what.latency;
        let forwarding = &extra.forwarding;
        match self.writes.find(&span) {
            Found::Nothing => {}
            Found::Forwarded { by, same_start } => {
                let is_mirrored = same_start
                    && (by.data, to) == (Data::Integer, Data::Integer)
                    && matches!(span.bytes(), 4 | 8)
                    && look_the_same(by.place.as_ref(), inst.place())
                    && forwarding.mirrors;
                if is_mirrored {
                    arrival
                        .from_memory
                        .push(FromMemory { write: by.id, read, way: Way::Forwarded { late: 0 } });
                    let mut what = (*arrival.what).clone();
                    what.hasten(own);
                    arrival.what = Rc::new(what);
                } else {
                    let late = forwarding.latency(by.data, to).saturating_sub(own);
                    arrival
                        .from_memory
                        .push(FromMemory { write: by.id, read, way: Way::Forwarded { late } });
                }
            }
            Found::Blocked { by } => {
                let way = Way::Cache { late: forwarding.blocked };
                arrival
                    .from_memory
                    .extend(by.iter().map(|x| FromMemory { write: x.id, read, way }));
                let writes = by.iter().map(|x| x.inst).collect();
                self.note(Finding::BlockedRead { read: item.insts.start, bytes: span.bytes(), writes });
            }
        }
    }

    fn vectors(&mut self, extra: &Extra, at: usize, inst: &Inst, arrival: &mut Arrival) {
        let form = &inst.form;
        if form.name == "VZEROUPPER" || form.name == "VZEROALL" {
            self.vectors = Vectors::default();
            return;
        }
        let is_new = matches!(form.encoding, Encoding::Vex | Encoding::Evex);
        let touches = || inst.registers().into_iter().any(|x| matches!(x, Reg::Vec(..)));
        let any = self.vectors.dirty.iter().flatten().next().copied();
        if let (Dirty::Transition { cycles, by_stores }, Some(dirtier), true) = (extra.dirty, any, touches()) {
            let writes = || inst.explicit_defs().any(|x| matches!(x.1, Some(Reg::Vec(..))));
            if is_new == self.vectors.are_saved && (is_new || by_stores || writes()) {
                self.vectors.are_saved = !is_new;
                arrival.blocks = cycles;
                self.note(Finding::Transition { inst: at, dirty_by: dirtier.inst });
            }
        }
        for reg in inst.explicit_defs().filter_map(|x| x.1) {
            let Reg::Vec(n, width) = reg else { continue };
            if is_new {
                let is_dirty = width != Width::Xmm && !arrival.what.writes.iter().any(|x| x.is_zero);
                self.vectors.dirty[n as usize] = is_dirty.then_some(Dirtier { inst: at });
                continue;
            }
            let (Dirty::Merge, Some(dirtier)) = (extra.dirty, any) else {
                continue;
            };
            let reads_it = arrival
                .what
                .reads
                .iter()
                .any(|x| x.register.is_some_and(|x| x.whole() == reg.whole()));
            if !reads_it {
                let mut what = (*arrival.what).clone();
                what.merge(reg);
                arrival.what = Rc::new(what);
                self.note(Finding::Merge { inst: at, dirty_by: dirtier.inst });
            }
        }
    }
}
