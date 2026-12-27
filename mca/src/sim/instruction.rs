//! Ported to Rust and changed from LLVM 20.1.2, llvm/lib/MCA/Instruction.cpp and llvm/include/llvm/MCA/Instruction.h.
//! Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions, see LICENSE-LLVM.txt and NOTICE.
//! SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//!
//! An instruction on its way through the processor, with the values that it waits for and those that it makes.

use crate::registers::Reg;
use crate::sim::describe::Description;
use crate::sim::loadstore::GroupId;
use std::collections::VecDeque;
use std::rc::Rc;

/// The number of an instruction in the order of the program, over all rounds of a loop.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Seq(pub u32);

impl Seq {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// One of the results of an instruction.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub struct WriteId {
    pub seq: Seq,
    pub index: usize,
}

/// One of the values that an instruction reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ReadId {
    pub seq: Seq,
    pub index: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    New,
    /// It waits for instructions that have not started.
    Dispatched,
    /// All that it waits for has started.
    Pending,
    Ready,
    Executing,
    Executed,
}

#[derive(Debug, Default)]
pub struct WriteState {
    /// Until it is written, below 0 after that. None: the instruction has not started.
    pub cycles_left: Option<i32>,
    pub is_zero: bool,
    pub is_eliminated: bool,
    /// It changes a part of a register, whose last write has not started.
    waits_for_whole: bool,
    whole_cycles_left: u32,
    /// Later writes to a part of the register. After a move that is not executed there may be several.
    partials: Vec<WriteId>,
    /// Who reads it, and how many cycles before the end they need it.
    users: Vec<(ReadId, i32)>,
    /// Who reads it from the cache, and so waits until it is retired, and how many cycles more.
    users_of_cache: Vec<(ReadId, u32)>,
}

impl WriteState {
    pub fn eliminate(&mut self) {
        self.cycles_left = Some(0);
        self.is_eliminated = true;
    }

    pub fn is_executed(&self) -> bool {
        self.cycles_left.is_some_and(|x| x <= 0)
    }

    fn is_ready(&self, latency: u32) -> bool {
        !self.waits_for_whole && (self.whole_cycles_left == 0 || self.whole_cycles_left < latency)
    }

    fn whole_started(&mut self, cycles: u32) {
        self.waits_for_whole = false;
        self.whole_cycles_left = cycles;
    }

    fn cycle(&mut self) {
        if let Some(left) = &mut self.cycles_left {
            *left -= 1;
        }
        self.whole_cycles_left = self.whole_cycles_left.saturating_sub(1);
    }

    fn number_of_users(&self) -> usize {
        self.users.len() + self.partials.len()
    }
}

#[derive(Debug)]
pub struct ReadState {
    /// How many writes it depends on that have not started.
    unknown: usize,
    /// None: at least one of them has not started, or there are none.
    cycles_left: Option<u32>,
    longest: u32,
    is_ready: bool,
}

impl ReadState {
    fn new() -> ReadState {
        ReadState { unknown: 0, cycles_left: None, longest: 0, is_ready: true }
    }

    pub fn depends_on(&mut self, writes: usize) {
        self.unknown = writes;
        self.is_ready = writes == 0;
    }

    fn started(&mut self, cycles: u32) {
        self.unknown -= 1;
        self.longest = self.longest.max(cycles);
        if self.unknown == 0 {
            self.cycles_left = Some(self.longest);
            self.is_ready = self.longest == 0;
        }
    }

    fn cycle(&mut self) {
        if self.unknown > 0 && self.longest > 0 {
            self.longest -= 1;
        } else if let Some(left @ 1..) = &mut self.cycles_left {
            *left -= 1;
            self.is_ready = *left == 0;
        }
    }

    fn is_known(&self) -> bool {
        self.is_ready || self.cycles_left.is_some_and(|x| x > 0)
    }
}

pub struct Instruction {
    pub what: Rc<Description>,
    pub stage: Stage,
    pub cycles_left: u32,
    pub writes: Vec<WriteState>,
    pub reads: Vec<ReadState>,
    pub is_eliminated: bool,
    pub memory: Option<GroupId>,
}

impl Instruction {
    pub fn new(what: Rc<Description>) -> Instruction {
        let writes = what
            .writes
            .iter()
            .map(|x| WriteState { is_zero: x.is_zero, ..WriteState::default() })
            .collect();
        let reads = what.reads.iter().map(|_| ReadState::new()).collect();
        let is_eliminated = false;
        Instruction {
            what,
            stage: Stage::New,
            cycles_left: 0,
            writes,
            reads,
            is_eliminated,
            memory: None,
        }
    }

    pub fn number_of_users(&self) -> usize {
        self.writes.iter().map(WriteState::number_of_users).sum()
    }

    pub fn dispatch(&mut self) {
        self.stage = Stage::Dispatched;
        if self.update_dispatched() {
            self.update_pending();
        }
    }

    pub fn update_dispatched(&mut self) -> bool {
        let known = self.reads.iter().all(ReadState::is_known) && self.writes.iter().all(|x| !x.waits_for_whole);
        if known {
            self.stage = Stage::Pending;
        }
        known
    }

    pub fn update_pending(&mut self) -> bool {
        let latencies = self.what.writes.iter().map(|x| x.latency);
        let ready = self.reads.iter().all(|x| x.is_ready)
            && self
                .writes
                .iter()
                .zip(latencies)
                .all(|(write, latency)| write.is_ready(latency));
        if ready {
            self.stage = Stage::Ready;
        }
        ready
    }

    pub fn cycle(&mut self) {
        match self.stage {
            Stage::Dispatched | Stage::Pending => {
                self.reads.iter_mut().for_each(ReadState::cycle);
                self.writes.iter_mut().for_each(WriteState::cycle);
                if self.stage == Stage::Dispatched {
                    self.update_dispatched();
                }
                if self.stage == Stage::Pending {
                    self.update_pending();
                }
            }
            Stage::Executing => {
                self.writes.iter_mut().for_each(WriteState::cycle);
                self.cycles_left -= 1;
                if self.cycles_left == 0 {
                    self.stage = Stage::Executed;
                }
            }
            Stage::New | Stage::Ready | Stage::Executed => {}
        }
    }
}

/// The instructions that have been dispatched and not retired, in the order of the program.
#[derive(Default)]
pub struct Window {
    first: usize,
    all: VecDeque<Instruction>,
}

impl Window {
    pub fn push(&mut self, instruction: Instruction) -> Seq {
        self.all.push_back(instruction);
        Seq((self.first + self.all.len()) as u32 - 1)
    }

    pub fn retire(&mut self) {
        let Some(retired) = self.all.pop_front() else { return };
        self.first += 1;
        for (read, late) in retired.writes.into_iter().flat_map(|x| x.users_of_cache) {
            self.reader_started(read, late);
        }
    }

    pub fn oldest(&self) -> Option<(Seq, &Instruction)> {
        self.all.front().map(|x| (Seq(self.first as u32), x))
    }

    pub fn get(&self, seq: Seq) -> &Instruction {
        &self.all[seq.index() - self.first]
    }

    pub fn get_mut(&mut self, seq: Seq) -> &mut Instruction {
        &mut self.all[seq.index() - self.first]
    }

    pub fn write(&self, id: WriteId) -> &WriteState {
        &self.get(id.seq).writes[id.index]
    }

    pub fn write_mut(&mut self, id: WriteId) -> &mut WriteState {
        &mut self.get_mut(id.seq).writes[id.index]
    }

    pub fn register(&self, id: WriteId) -> Option<Reg> {
        self.get(id.seq).what.writes[id.index].register
    }

    /// `read` needs what `write` makes, `advance` cycles before it is written.
    pub fn add_reader(&mut self, write: WriteId, read: ReadId, advance: i32) {
        let state = self.write_mut(write);
        match state.cycles_left {
            Some(left) => self.reader_started(read, (left - advance).max(0) as u32),
            None => state.users.push((read, advance)),
        }
    }

    /// `read` gets what `write` makes from the cache.
    pub fn add_cache_reader(&mut self, write: WriteId, read: ReadId, late: u32) {
        self.write_mut(write).users_of_cache.push((read, late));
    }

    pub fn reader_started(&mut self, read: ReadId, cycles: u32) {
        self.get_mut(read.seq).reads[read.index].started(cycles);
    }

    /// `partial` changes a part of the register that `write` makes.
    pub fn add_partial(&mut self, write: WriteId, partial: WriteId) {
        let state = self.write_mut(write);
        match state.cycles_left {
            Some(left) => self.write_mut(partial).whole_started(left.max(0) as u32),
            None => {
                state.partials.push(partial);
                self.write_mut(partial).waits_for_whole = true;
            }
        }
    }

    pub fn execute(&mut self, seq: Seq) {
        let instruction = self.get_mut(seq);
        instruction.cycles_left = instruction.what.latency;
        instruction.stage = if instruction.what.latency == 0 {
            Stage::Executed
        } else {
            Stage::Executing
        };
        for index in 0..instruction.writes.len() {
            let instruction = self.get_mut(seq);
            let latency = instruction.what.writes[index].latency as i32;
            let state = &mut instruction.writes[index];
            state.cycles_left = Some(latency);
            let partials = std::mem::take(&mut state.partials);
            for (read, advance) in std::mem::take(&mut state.users) {
                self.reader_started(read, (latency - advance).max(0) as u32);
            }
            for partial in partials {
                self.write_mut(partial).whole_started(latency as u32);
            }
        }
    }
}
