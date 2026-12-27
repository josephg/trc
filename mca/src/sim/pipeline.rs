//! Ported to Rust and changed from LLVM 20.1.2, llvm/lib/MCA/Pipeline.cpp, llvm/lib/MCA/Stages/{Entry,Dispatch,Execute,Retire}Stage.cpp and llvm/lib/MCA/HardwareUnits/RetireControlUnit.cpp.
//! Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions, see LICENSE-LLVM.txt and NOTICE.
//! SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//!
//! The stages: instructions are dispatched in order, executed when their operands are there, and retired in order.

use crate::model::{Model, ResourceId};
use crate::sim::describe::Description;
use crate::sim::instruction::{Instruction, ReadId, Seq, Stage, Window, WriteId};
use crate::sim::registerfile::{Moves, RegisterFile};
use crate::sim::resources::Mask;
use crate::sim::scheduler::{Scheduler, Stall};
use std::collections::BTreeMap;
use std::rc::Rc;

/// A value that is read from memory and was written there by an earlier instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FromMemory {
    pub write: WriteId,
    /// Which of the reads of the instruction it is.
    pub read: usize,
    pub way: Way,
}

/// How a value gets from a write to a read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// So much later than the read itself, once the write has started.
    Forwarded { late: u32 },
    /// The read has to wait until the write is retired and in the cache, and then so long.
    Cache { late: u32 },
}

/// One instruction as it enters the pipeline.
pub struct Arrival {
    pub what: Rc<Description>,
    pub from_memory: Vec<FromMemory>,
    /// Nothing is taken in for so long after it.
    pub blocks: u32,
}

/// When what happened to an instruction, in cycles from the start.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Times {
    pub dispatched: u32,
    pub ready: Option<u32>,
    pub issued: u32,
    pub executed: u32,
    pub retired: u32,
}

/// One unit of a resource, for counting.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Port {
    pub resource: ResourceId,
    pub unit: u32,
}

#[derive(Default, Debug)]
pub struct Trace {
    pub cycles: u32,
    pub instructions: u32,
    pub uops: u32,
    pub times: Vec<Times>,
    /// How long each instruction had each unit.
    pub usage: Vec<Vec<(Port, u32)>>,
    /// In how many cycles instructions waited for units, for registers, for memory, or for any of these.
    pub waits_for_units: u32,
    pub waits_for_registers: u32,
    pub waits_for_memory: u32,
    pub waits: u32,
    pub busy_units: BTreeMap<ResourceId, u32>,
    pub stalls: BTreeMap<Stall, u32>,
}

impl Trace {
    fn times_of(&mut self, seq: Seq) -> &mut Times {
        &mut self.times[seq.index()]
    }

    fn usage_of(&mut self, seq: Seq) -> &mut Vec<(Port, u32)> {
        &mut self.usage[seq.index()]
    }
}

/// An instruction that has more operations than are taken in per cycle.
struct Rest {
    uops: u32,
}

/// No instruction takes so long.
const STUCK: u32 = 100_000;

pub struct Pipeline<'a> {
    model: &'a Model,
    window: Window,
    registers: RegisterFile,
    scheduler: Scheduler,
    reorder_free: u32,
    slots: u32,
    rest: Option<Rest>,
    last_retired: u32,
    blocked_until: u32,
    dispatched_uops: u32,
    issued_uops: u32,
    was_stalled: bool,
    trace: Trace,
}

impl<'a> Pipeline<'a> {
    pub fn new(model: &'a Model, as_llvm: bool) -> Pipeline<'a> {
        Pipeline {
            model,
            window: Window::default(),
            registers: RegisterFile::new(
                model,
                if as_llvm {
                    Moves::AsInLlvm
                } else {
                    Moves::Copied(vec![])
                },
            ),
            scheduler: Scheduler::new(model, as_llvm),
            reorder_free: model.reorder_buffer,
            slots: 0,
            rest: None,
            last_retired: 0,
            blocked_until: 0,
            dispatched_uops: 0,
            issued_uops: 0,
            was_stalled: false,
            trace: Trace::default(),
        }
    }

    pub fn run(mut self, mut program: impl Iterator<Item = Arrival>) -> Trace {
        let mut next = program.next();
        while next.is_some() || self.rest.is_some() || self.window.oldest().is_some() {
            self.start_cycle();
            while let Some(arrival) = next.take() {
                if let Err(arrival) = self.dispatch(arrival) {
                    next = Some(arrival);
                    break;
                }
                next = program.next();
            }
            self.end_cycle();
            let idle = self.trace.cycles - self.last_retired;
            assert!(idle < STUCK, "nothing retired for {idle} cycles: a mistake in the simulation");
        }
        self.trace
    }

    /// How much it takes of the reorder buffer: at least one entry, and never more than there are.
    fn entries(&self, what: &Description) -> u32 {
        what.uops.min(self.model.reorder_buffer).max(!what.is_rest as u32)
    }

    fn start_cycle(&mut self) {
        self.retire();
        self.dispatched_uops = 0;
        self.issued_uops = 0;
        self.was_stalled = false;
        for seq in self.scheduler.cycle(&mut self.window) {
            self.executed(seq);
        }
        while let Some(seq) = self.scheduler.select(&mut self.window) {
            self.issue(seq);
        }
        let width = self.model.dispatch;
        let rest = self.rest.take().map_or(0, |x| x.uops);
        self.slots = width - rest.min(width);
        if rest > width {
            self.rest = Some(Rest { uops: rest - width });
        }
    }

    fn end_cycle(&mut self) {
        if self.was_stalled || self.dispatched_uops > self.issued_uops {
            self.count_pressure();
        }
        self.registers.cycle_end();
        self.trace.cycles += 1;
    }

    fn count_pressure(&mut self) {
        let pressure = self.scheduler.pressure(&self.window);
        let units = !pressure.units.is_empty();
        self.trace.waits_for_units += units as u32;
        self.trace.waits_for_registers += pressure.registers as u32;
        self.trace.waits_for_memory += pressure.memory as u32;
        self.trace.waits += (units || pressure.registers || pressure.memory) as u32;
        for unit in pressure.units.bits() {
            *self.trace.busy_units.entry(self.scheduler.resources.id(unit)).or_default() += 1;
        }
    }

    fn retire(&mut self) {
        self.registers.cycle_start();
        let mut retired = 0;
        while let Some((seq, instruction)) = self.window.oldest() {
            if instruction.stage != Stage::Executed || self.model.retire.is_some_and(|x| retired >= x) {
                break;
            }
            let what = instruction.what.clone();
            self.scheduler.memory.retired(what.access);
            for index in 0..what.writes.len() {
                self.registers.retire_write(&self.window, WriteId { seq, index });
            }
            self.reorder_free += self.entries(&what);
            self.window.retire();
            self.trace.times_of(seq).retired = self.trace.cycles;
            self.last_retired = self.trace.cycles;
            retired += 1;
        }
    }

    /// Why it cannot be taken in in this cycle, if there were slots for it.
    fn stall(&self, what: &Description) -> Option<Stall> {
        if self.reorder_free < self.entries(what) {
            Some(Stall::ReorderBuffer)
        } else if !self.registers.has_room(what.writes.iter().filter_map(|x| x.register)) {
            Some(Stall::Registers)
        } else {
            self.scheduler.stall(what)
        }
    }

    /// Gives it back if there is no room for it in this cycle.
    fn dispatch(&mut self, arrival: Arrival) -> Result<(), Arrival> {
        let what = &arrival.what;
        let width = self.model.dispatch;
        let is_open = (self.slots > 0 || what.is_rest)
            && self.slots >= what.uops.min(width)
            && (!what.begins_group || self.slots == width)
            && self.blocked_until <= self.trace.cycles;
        if !is_open {
            return Err(arrival);
        }
        if let Some(stall) = self.stall(what) {
            *self.trace.stalls.entry(stall).or_default() += 1;
            self.was_stalled |= !matches!(stall, Stall::ReorderBuffer | Stall::Registers);
            return Err(arrival);
        }
        if what.uops > width {
            self.slots = 0;
            self.rest = Some(Rest { uops: what.uops - width });
        } else {
            self.slots -= what.uops;
        }
        if what.ends_group {
            self.slots = 0;
        }
        if arrival.blocks > 0 {
            self.slots = 0;
            self.blocked_until = self.trace.cycles + arrival.blocks;
        }
        self.enter(arrival);
        Ok(())
    }

    fn enter(&mut self, arrival: Arrival) {
        let what = arrival.what;
        let seq = self.window.push(Instruction::new(what.clone()));
        self.trace
            .times
            .push(Times { dispatched: self.trace.cycles, ..Times::default() });
        self.trace.usage.push(vec![]);
        self.trace.instructions += 1;
        self.trace.uops += what.uops;
        let is_eliminated = what.is_move && self.registers.eliminate(&mut self.window, seq);
        self.window.get_mut(seq).is_eliminated = is_eliminated;
        if !is_eliminated {
            for index in 0..what.reads.len() {
                self.registers.add_read(&mut self.window, ReadId { seq, index });
            }
            self.add_memory(seq, &arrival.from_memory);
        }
        for index in 0..what.writes.len() {
            self.registers.add_write(&mut self.window, WriteId { seq, index });
        }
        self.reorder_free -= self.entries(&what);
        self.window.get_mut(seq).dispatch();
        if is_eliminated {
            let instruction = self.window.get_mut(seq);
            instruction.stage = Stage::Executed;
            self.trace.times_of(seq).issued = self.trace.cycles;
            self.executed(seq);
            return;
        }
        self.dispatched_uops += what.uops;
        if self.scheduler.dispatch(&mut self.window, seq) {
            self.issue(seq);
        }
    }

    /// Writes that have retired are in the cache.
    fn add_memory(&mut self, seq: Seq, all: &[FromMemory]) {
        let Some((oldest, _)) = self.window.oldest() else {
            return;
        };
        let in_flight = || all.iter().filter(|x| x.write.seq >= oldest);
        for from in in_flight() {
            let writes = in_flight().filter(|x| x.read == from.read).count();
            self.window.get_mut(seq).reads[from.read].depends_on(writes);
        }
        for from in in_flight() {
            let read = ReadId { seq, index: from.read };
            match from.way {
                Way::Forwarded { late } => self.window.add_reader(from.write, read, -(late as i32)),
                Way::Cache { late } => self.window.add_cache_reader(from.write, read, late),
            }
        }
    }

    fn issue(&mut self, seq: Seq) {
        let issued = self.scheduler.issue(&mut self.window, seq);
        self.issued_uops += self.window.get(seq).what.uops;
        self.trace.times_of(seq).issued = self.trace.cycles;
        for (unit, cycles) in issued.units {
            let resource = self.scheduler.resources.id(unit.resource);
            self.trace
                .usage_of(seq)
                .push((Port { resource, unit: Mask::top(unit.unit) as u32 }, cycles));
        }
        if issued.is_executed {
            self.executed(seq);
        }
    }

    fn executed(&mut self, seq: Seq) {
        self.registers.executed(&self.window, seq);
        self.trace.times_of(seq).executed = self.trace.cycles;
    }
}
