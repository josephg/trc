//! Turns decoded instructions into what enters the pipeline, round after round, and notes what costs more than it looks.

use crate::decode::Inst;
use crate::extra::{Dirty, Extra, Whose};
use crate::forms::Encoding;
use crate::memory::{Found, Values, Writes};
use crate::model::Model;
use crate::registers::{Reg, Width};
use crate::sim::describe::{Description, ReadDescription, Unsupported, WriteDescription};
use crate::sim::instruction::{Seq, WriteId};
use crate::sim::pipeline::{Arrival, FromMemory};
use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

/// One entry of the pipeline: an instruction, or two that the processor joins.
#[derive(Clone)]
pub struct Item {
    pub insts: Range<usize>,
    pub what: Rc<Description>,
    memory: Option<MemoryParts>,
}

/// The parts of a description that stand for values in memory.
#[derive(Clone, Copy)]
struct MemoryParts {
    read: usize,
    write: usize,
}

/// Something in the code that costs more than llvm-mca would say. The numbers are those of instructions.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Finding {
    /// A read of bytes that are not all in one of the writes that are still on their way.
    BlockedRead { read: usize, bytes: i64, writes: Vec<usize> },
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
}

impl<'a> Program<'a> {
    /// Without `extra` it is what llvm-mca makes of the code.
    pub fn new(insts: &'a [Inst], model: &Model, extra: Option<&'static Extra>) -> Result<Program<'a>, NotThere> {
        let mut items: Vec<Item> = vec![];
        for (n, inst) in insts.iter().enumerate() {
            let unsupported = |Unsupported::Processor| NotThere { inst: n };
            if let Some((extra, last)) = extra.zip(items.last_mut()) {
                if last.insts == (n - 1..n) && extra.fusion.joins(&insts[n - 1], inst) {
                    let joined = join(&insts[n - 1], inst, model).map_err(unsupported)?;
                    *last = with_memory(n - 1..n + 1, joined, &insts[n - 1], extra);
                    continue;
                }
            }
            let what = Description::new(inst, model).map_err(unsupported)?;
            items.push(match extra {
                Some(extra) => with_memory(n..n + 1, adjusted(what, inst, extra), inst, extra),
                None => Item { insts: n..n + 1, what: Rc::new(what), memory: None },
            });
        }
        Ok(Program { insts, items, extra, stores: model.stores.unwrap_or(64) as usize })
    }

    pub fn arrivals(&self, rounds: u32) -> Arrivals<'_> {
        Arrivals {
            program: self,
            rounds,
            round: 0,
            item: 0,
            seq: 0,
            values: Values::default(),
            writes: Writes::new(self.stores),
            vectors: Vectors::default(),
            findings: BTreeSet::new(),
        }
    }

    /// The item that an entry of the pipeline came from.
    pub fn item_of(&self, seq: Seq) -> usize {
        seq.0 as usize % self.items.len()
    }
}

/// A comparison and the jump behind it, as one operation of the unit for jumps, with the load of the comparison.
fn join(first: &Inst, jump: &Inst, model: &Model) -> Result<Description, Unsupported> {
    let mut what = Description::new(first, model)?;
    let costs = model.costs(first).ok_or(Unsupported::Processor)?;
    let of_jump = model.costs(jump).ok_or(Unsupported::Processor)?;
    let mut costs = (**costs).clone();
    if first.form.loads {
        // Of a comparison with memory, what is not the load is the comparison itself, one operation of one cycle.
        let is_load = |x: &crate::model::Need| {
            let name = &model.resources[x.resource.0].name;
            ["AGU", "Load", "Port23", "Port02_03_11"].iter().any(|part| name.contains(part))
        };
        costs.needs.retain(is_load);
    } else {
        costs.needs.clear();
    }
    costs.needs.extend(of_jump.needs.iter().copied());
    what.add_resources(&costs, model);
    Ok(what)
}

fn adjusted(mut what: Description, inst: &Inst, extra: &Extra) -> Description {
    if extra.complex_address > 0 && inst.form.loads && inst.place().is_some_and(|x| x.is_complex()) {
        what.delay(extra.complex_address);
    }
    if extra.is_free_move(inst) {
        what.is_move = true;
    }
    what
}

fn with_memory(insts: Range<usize>, mut what: Description, inst: &Inst, extra: &Extra) -> Item {
    let memory = MemoryParts { read: what.reads.len(), write: what.writes.len() };
    if !what.access.any() {
        return Item { insts, what: Rc::new(what), memory: None };
    }
    if what.access.loads {
        what.reads.push(ReadDescription { register: None, use_index: usize::MAX, is_independent: false, late: 0 });
    }
    if what.access.stores {
        // If it changes what is in memory, the value comes after the read and the change.
        let latency = if inst.form.loads { extra.load_latency(false) + 1 } else { 0 };
        what.writes.push(WriteDescription {
            register: None,
            latency,
            kind: None,
            clears_wholes: false,
            is_zero: false,
        });
    }
    Item { insts, what: Rc::new(what), memory: Some(memory) }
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

/// The entries of the pipeline, in the order of the program.
pub struct Arrivals<'a> {
    program: &'a Program<'a>,
    rounds: u32,
    round: u32,
    item: usize,
    seq: u32,
    values: Values,
    writes: Writes<Writer>,
    vectors: Vectors,
    /// Of the second round and later, and of the first if there is only one.
    pub findings: BTreeSet<Finding>,
}

#[derive(Clone, Copy)]
struct Writer {
    inst: usize,
    id: WriteId,
    is_simple: bool,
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
            self.memory(extra, item, seq, inst, &mut arrival);
            self.vectors(extra, item.insts.start, inst, &mut arrival);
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
        let touched = self.values.step(inst);
        let Some(parts) = item.memory else { return };
        let forwarding = &extra.forwarding;
        let is_vector = is_vector(inst);
        let is_simple = !is_vector && inst.place().is_none_or(|x| !x.is_complex());
        if let Some(read) = touched.read.filter(|_| item.what.access.loads) {
            let own = extra.load_latency(is_vector);
            let mut add = |write: WriteId, total: u32| {
                arrival.from_memory.push(FromMemory { write, read: parts.read, late: total.saturating_sub(own) });
            };
            match self.writes.find(&read) {
                Found::Nothing => {}
                Found::Forwarded { by, same_start } => {
                    let mirrored = forwarding.mirrored.filter(|_| {
                        same_start && is_simple && by.is_simple && matches!(read.bytes(), 4 | 8)
                    });
                    let total = match (is_vector, read.bytes()) {
                        (false, _) => forwarding.integer,
                        (true, ..=16) => forwarding.vector,
                        (true, _) => forwarding.wide,
                    };
                    match mirrored {
                        Some(cycles) => {
                            add(by.id, 0);
                            let mut what = (*arrival.what).clone();
                            what.hasten(own.saturating_sub(cycles));
                            arrival.what = Rc::new(what);
                        }
                        None => add(by.id, total + if same_start { 0 } else { forwarding.offset }),
                    }
                }
                Found::Blocked { by } => {
                    by.iter().for_each(|x| add(x.id, forwarding.blocked));
                    let writes = by.iter().map(|x| x.inst).collect();
                    self.note(Finding::BlockedRead { read: item.insts.start, bytes: read.bytes(), writes });
                }
            }
        }
        if let Some(written) = touched.written.filter(|_| item.what.access.stores) {
            let id = WriteId { seq, index: parts.write };
            self.writes.add(written, Writer { inst: item.insts.start, id, is_simple });
        }
    }

    fn vectors(&mut self, extra: &Extra, at: usize, inst: &Inst, arrival: &mut Arrival) {
        let form = &inst.form;
        if form.name == "VZEROUPPER" || form.name == "VZEROALL" {
            self.vectors = Vectors::default();
            return;
        }
        let is_new = matches!(form.encoding, Encoding::Vex | Encoding::Evex);
        let touched = || inst.registers().into_iter().filter(|x| matches!(x, Reg::Vec(..)));
        let any = self.vectors.dirty.iter().flatten().next().copied();
        if let (Dirty::Transition { cycles }, Some(dirtier), true) = (extra.dirty, any, touched().next().is_some()) {
            if is_new == self.vectors.are_saved {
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
            let Dirty::Merge { whose } = extra.dirty else { continue };
            let dirtier = match whose {
                Whose::Any => any,
                Whose::Own => self.vectors.dirty[n as usize],
            };
            let Some(dirtier) = dirtier else { continue };
            let reads_it = arrival.what.reads.iter().any(|x| x.register.is_some_and(|x| x.whole() == reg.whole()));
            if !reads_it {
                let mut what = (*arrival.what).clone();
                what.merge(reg);
                arrival.what = Rc::new(what);
                self.note(Finding::Merge { inst: at, dirty_by: dirtier.inst });
            }
        }
    }
}

fn is_vector(inst: &Inst) -> bool {
    inst.registers().iter().any(|x| matches!(x, Reg::Vec(..)))
}
