//! Ported to Rust and changed from LLVM 20.1.2, llvm/lib/MCA/HardwareUnits/Scheduler.cpp and Scheduler.h.
//! Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions, see LICENSE-LLVM.txt and NOTICE.
//! SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//!
//! Decides which instructions start in each cycle.

use crate::model::Model;
use crate::sim::describe::Description;
use crate::sim::instruction::{Seq, Stage, Window};
use crate::sim::loadstore::{LoadStore, QueueFull};
use crate::sim::resources::{Mask, Resources, Room, Unit};

/// Why an instruction cannot be taken in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Stall {
    ReorderBuffer,
    Registers,
    Scheduler,
    DispatchGroup,
    LoadQueue,
    StoreQueue,
}

pub struct Scheduler {
    pub resources: Resources,
    pub memory: LoadStore,
    /// For something that has not started.
    waiting: Vec<Seq>,
    /// For something that has started.
    pending: Vec<Seq>,
    ready: Vec<Seq>,
    running: Vec<Seq>,
    just_pending: usize,
    in_the_way: Mask,
}

/// What an instruction got when it started.
pub struct Issued {
    pub units: Vec<(Unit, u32)>,
    pub is_executed: bool,
}

/// What holds up instructions at the end of a cycle.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pressure {
    pub units: Mask,
    pub registers: bool,
    pub memory: bool,
}

/// Takes those out for which `is_done` says so. The order of the others changes as in LLVM, where it decides ties.
fn take_out(set: &mut Vec<Seq>, mut is_done: impl FnMut(Seq) -> bool) -> Vec<Seq> {
    let (mut at, mut taken) = (0, vec![]);
    let mut end = set.len();
    while at < end {
        if is_done(set[at]) {
            taken.push(set[at]);
            end -= 1;
            set.swap(at, end);
        } else {
            at += 1;
        }
    }
    set.truncate(end);
    taken
}

impl Scheduler {
    pub fn new(model: &Model, stores_in_order: bool) -> Scheduler {
        Scheduler {
            resources: Resources::new(model),
            memory: LoadStore::new(model.loads, model.stores, stores_in_order),
            waiting: vec![],
            pending: vec![],
            ready: vec![],
            running: vec![],
            just_pending: 0,
            in_the_way: Mask::EMPTY,
        }
    }

    pub fn stall(&self, what: &Description) -> Option<Stall> {
        match self.resources.room(what.buffers) {
            Room::Full => Some(Stall::Scheduler),
            Room::Reserved => Some(Stall::DispatchGroup),
            Room::Yes => self.memory.full(what.access).map(|full| match full {
                QueueFull::Loads => Stall::LoadQueue,
                QueueFull::Stores => Stall::StoreQueue,
            }),
        }
    }

    /// True if it has to be issued now.
    pub fn dispatch(&mut self, window: &mut Window, seq: Seq) -> bool {
        let instruction = window.get_mut(seq);
        let what = instruction.what.clone();
        self.resources.reserve_buffers(what.buffers);
        if what.access.any() {
            instruction.memory = Some(self.memory.dispatch(what.access));
        }
        let (stage, group) = (instruction.stage, instruction.memory);
        if stage == Stage::Dispatched || group.is_some_and(|x| self.memory.is_waiting(x)) {
            self.waiting.push(seq);
        } else if stage == Stage::Pending || group.is_some_and(|x| self.memory.is_pending(x)) {
            self.pending.push(seq);
            self.just_pending += 1;
        } else if what.is_nothing() || what.must_issue_at_once {
            return true;
        } else {
            self.ready.push(seq);
        }
        false
    }

    /// The next that can start: the older, and the one that more wait for, first.
    pub fn select(&mut self, window: &mut Window) -> Option<Seq> {
        let rank = |window: &Window, seq: Seq| (seq.0 as i32 - window.get(seq).number_of_users() as i32, seq);
        let mut best: Option<usize> = None;
        for at in 0..self.ready.len() {
            let seq = self.ready[at];
            if best.is_some_and(|best| rank(window, seq) >= rank(window, self.ready[best])) {
                continue;
            }
            let in_the_way = self.resources.in_the_way(&window.get(seq).what);
            self.in_the_way |= in_the_way;
            if in_the_way.is_empty() {
                best = Some(at);
            }
        }
        best.map(|at| self.ready.swap_remove(at))
    }

    pub fn issue(&mut self, window: &mut Window, seq: Seq) -> Issued {
        let instruction = window.get(seq);
        let group = instruction.memory;
        let has_users = instruction.number_of_users() > 0 || group.is_some_and(|x| self.memory.has_users(x));
        let what = instruction.what.clone();
        self.resources.release_buffers(what.buffers);
        let units = self.resources.issue(&what);
        window.execute(seq);
        if let Some(group) = group {
            self.memory.issued(group);
        }
        let is_executed = window.get(seq).stage == Stage::Executed;
        if !is_executed {
            self.running.push(seq);
        } else if let Some(group) = group {
            self.memory.executed(group);
        }
        // What starts now may let others start in the same cycle, if they need its result later than they start.
        if has_users && self.wake_waiting(window) {
            self.wake_pending(window);
        }
        Issued { units, is_executed }
    }

    fn wake_waiting(&mut self, window: &mut Window) -> bool {
        let memory = &self.memory;
        let woken = take_out(&mut self.waiting, |seq| {
            let instruction = window.get_mut(seq);
            (instruction.stage != Stage::Dispatched || instruction.update_dispatched())
                && !instruction.memory.is_some_and(|x| memory.is_waiting(x))
        });
        let any = !woken.is_empty();
        self.pending.extend(woken);
        any
    }

    fn wake_pending(&mut self, window: &mut Window) {
        let memory = &self.memory;
        let woken = take_out(&mut self.pending, |seq| {
            let instruction = window.get_mut(seq);
            (instruction.stage == Stage::Ready || instruction.update_pending())
                && instruction.memory.is_none_or(|x| memory.is_ready(x))
        });
        self.ready.extend(woken);
    }

    /// A new cycle begins. Returns what is done.
    pub fn cycle(&mut self, window: &mut Window) -> Vec<Seq> {
        self.resources.cycle();
        self.running.iter().for_each(|seq| window.get_mut(*seq).cycle());
        let executed = take_out(&mut self.running, |seq| window.get(seq).stage == Stage::Executed);
        for seq in &executed {
            if let Some(group) = window.get(*seq).memory {
                self.memory.executed(group);
            }
        }
        self.pending
            .iter()
            .chain(&self.waiting)
            .for_each(|seq| window.get_mut(*seq).cycle());
        self.wake_waiting(window);
        self.wake_pending(window);
        self.just_pending = 0;
        self.in_the_way = Mask::EMPTY;
        executed
    }

    pub fn pressure(&self, window: &Window) -> Pressure {
        let mut pressure = Pressure { units: self.in_the_way, ..Pressure::default() };
        for seq in &self.pending[..self.pending.len() - self.just_pending] {
            let instruction = window.get(*seq);
            if self.resources.in_the_way(&instruction.what).is_empty() {
                pressure.registers |= instruction.stage == Stage::Pending;
                pressure.memory |= instruction.memory.is_some_and(|x| self.memory.is_pending(x));
            }
        }
        pressure
    }
}
