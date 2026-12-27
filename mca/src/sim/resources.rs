//! Ported to Rust and changed from LLVM 20.1.2, llvm/lib/MCA/HardwareUnits/ResourceManager.cpp and llvm/lib/MCA/Support.cpp.
//! Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions, see LICENSE-LLVM.txt and NOTICE.
//! SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//!
//! The ports of a processor, groups of ports, and the schedulers in front of them.

use crate::model::{Model, ResourceId};
use crate::sim::describe::{Description, Usage};
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};

/// A set of resources, or of the units of one. In the mask of a group the highest bit is the group itself, and the others
/// are its members.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug, Hash)]
pub struct Mask(pub u64);

impl Mask {
    pub const EMPTY: Mask = Mask(0);

    pub fn bit(n: usize) -> Mask {
        Mask(1 << n)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// The number of the highest bit. There has to be one.
    pub fn top(self) -> usize {
        self.0.ilog2() as usize
    }

    pub fn is_group(self) -> bool {
        self.count() > 1
    }

    /// Of a group its members, of a single resource itself.
    pub fn members(self) -> Mask {
        if self.is_group() {
            self ^ Mask::bit(self.top())
        } else {
            self
        }
    }

    pub fn bits(self) -> impl Iterator<Item = Mask> {
        let mut rest = self.0;
        std::iter::from_fn(move || {
            let lowest = rest & rest.wrapping_neg();
            rest ^= lowest;
            (lowest != 0).then_some(Mask(lowest))
        })
    }
}

impl BitAnd for Mask {
    type Output = Mask;
    fn bitand(self, other: Mask) -> Mask {
        Mask(self.0 & other.0)
    }
}
impl BitOr for Mask {
    type Output = Mask;
    fn bitor(self, other: Mask) -> Mask {
        Mask(self.0 | other.0)
    }
}
impl BitXor for Mask {
    type Output = Mask;
    fn bitxor(self, other: Mask) -> Mask {
        Mask(self.0 ^ other.0)
    }
}
impl Not for Mask {
    type Output = Mask;
    fn not(self) -> Mask {
        Mask(!self.0)
    }
}
impl BitOrAssign for Mask {
    fn bitor_assign(&mut self, other: Mask) {
        self.0 |= other.0;
    }
}
impl BitAndAssign for Mask {
    fn bitand_assign(&mut self, other: Mask) {
        self.0 &= other.0;
    }
}
impl BitXorAssign for Mask {
    fn bitxor_assign(&mut self, other: Mask) {
        self.0 ^= other.0;
    }
}

/// The mask of each resource of a model: first the units, then the groups (`computeProcResourceMasks`).
pub fn masks(model: &Model) -> Vec<Mask> {
    let mut masks = vec![Mask::EMPTY; model.resources.len()];
    let mut next = 0;
    for (mask, resource) in masks.iter_mut().zip(&model.resources) {
        if resource.members.is_empty() {
            *mask = Mask::bit(next);
            next += 1;
        }
    }
    for (n, resource) in model.resources.iter().enumerate() {
        if !resource.members.is_empty() {
            let members = resource.members.iter().fold(Mask::EMPTY, |all, member| all | masks[member.0]);
            masks[n] = Mask::bit(next) | members;
            next += 1;
        }
    }
    masks
}

/// Which unit of a resource: the resource, and one bit for the unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unit {
    pub resource: Mask,
    pub unit: Mask,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Room {
    Yes,
    Full,
    /// Something that is issued in order holds it.
    Reserved,
}

/// Takes the units in turn, from the highest one down (`DefaultResourceStrategy`).
struct Turn {
    all: Mask,
    next: Mask,
    /// Used out of turn, and left out in the next round.
    skipped: Mask,
}

impl Turn {
    fn new(all: Mask) -> Turn {
        Turn { all, next: all, skipped: Mask::EMPTY }
    }

    fn select(&mut self, ready: Mask) -> Mask {
        if (ready & self.next).is_empty() {
            self.next = self.all ^ std::mem::take(&mut self.skipped);
            if (ready & self.next).is_empty() {
                self.next = self.all;
            }
        }
        let chosen = Mask::bit((ready & self.next).top());
        self.next &= Mask(chosen.0 | (chosen.0 - 1));
        chosen
    }

    fn used(&mut self, unit: Mask) {
        if unit > self.next {
            self.skipped |= unit;
            return;
        }
        self.next &= !unit;
        if self.next.is_empty() {
            self.next = self.all ^ std::mem::take(&mut self.skipped);
        }
    }
}

struct Resource {
    id: ResourceId,
    is_group: bool,
    /// The units, or the members of a group, that are free.
    ready: Mask,
    units: u32,
    buffer: Option<u32>,
    slots: u32,
    reserved: bool,
    turn: Option<Turn>,
}

impl Resource {
    /// It has no scheduler in front of it: an instruction waits before it is taken in.
    fn is_hazard(&self) -> bool {
        self.buffer == Some(0)
    }

    fn is_ready(&self, units: u32) -> bool {
        (!self.reserved || self.is_hazard()) && self.ready.count() >= units
    }

    /// False if that was the last place.
    fn take_slot(&mut self) -> bool {
        if self.buffer.unwrap_or(0) == 0 {
            return true;
        }
        self.slots -= 1;
        self.slots > 0
    }

    fn free_slot(&mut self) {
        if self.buffer.unwrap_or(0) > 0 {
            self.slots += 1;
        }
    }
}

pub struct Resources {
    /// By the highest bit of their masks.
    all: Vec<Resource>,
    /// The groups that each is a member of.
    groups_of: Vec<Mask>,
    busy: Vec<(Unit, u32)>,
    units: Mask,
    reserved_groups: Mask,
    free_buffers: Mask,
    reserved_buffers: Mask,
}

impl Resources {
    pub fn new(model: &Model) -> Resources {
        let masks = model.masks();
        let mut all: Vec<(usize, Resource)> = vec![];
        let mut groups_of = vec![Mask::EMPTY; masks.len()];
        let mut units = Mask::EMPTY;
        for (n, (resource, &mask)) in model.resources.iter().zip(masks).enumerate() {
            let is_group = mask.is_group();
            let ready = if is_group {
                mask.members()
            } else {
                Mask((1 << resource.units) - 1)
            };
            let count = if is_group { 1 } else { resource.units };
            all.push((
                mask.top(),
                Resource {
                    id: ResourceId(n),
                    is_group,
                    ready,
                    units: count,
                    buffer: resource.buffer,
                    slots: resource.buffer.unwrap_or(0),
                    reserved: false,
                    turn: (is_group || count > 1).then(|| Turn::new(ready)),
                },
            ));
            if is_group {
                mask.members()
                    .bits()
                    .for_each(|member| groups_of[member.top()] |= Mask::bit(mask.top()));
            } else {
                units |= mask;
            }
        }
        all.sort_by_key(|x| x.0);
        Resources {
            all: all.into_iter().map(|x| x.1).collect(),
            groups_of,
            busy: vec![],
            units,
            reserved_groups: Mask::EMPTY,
            free_buffers: !Mask::EMPTY,
            reserved_buffers: Mask::EMPTY,
        }
    }

    pub fn id(&self, mask: Mask) -> ResourceId {
        self.all[mask.top()].id
    }

    fn select(&mut self, mask: Mask) -> Unit {
        let resource = &mut self.all[mask.top()];
        let Some(turn) = &mut resource.turn else {
            return Unit { resource: mask, unit: resource.ready };
        };
        let chosen = turn.select(resource.ready);
        if resource.is_group {
            // A member that is a group itself is known here by its highest bit alone, as in LLVM.
            self.select(chosen)
        } else {
            Unit { resource: mask, unit: chosen }
        }
    }

    fn take(&mut self, unit: Unit) {
        let at = unit.resource.top();
        let resource = &mut self.all[at];
        resource.ready ^= unit.unit;
        if resource.units > 1 {
            resource.turn.as_mut().expect("it has several units").used(unit.unit);
        }
        if resource.is_ready(1) {
            return;
        }
        for group in self.groups_of[at].bits() {
            let group = &mut self.all[group.top()];
            group.ready ^= unit.resource;
            group.turn.as_mut().expect("a group has one").used(unit.resource);
        }
    }

    fn release(&mut self, unit: Unit) {
        let at = unit.resource.top();
        let was_used_up = !self.all[at].is_ready(1);
        self.all[at].ready ^= unit.unit;
        if was_used_up {
            self.groups_of[at]
                .bits()
                .for_each(|group| self.all[group.top()].ready ^= unit.resource);
        }
    }

    pub fn room(&self, buffers: Mask) -> Room {
        if !(buffers & self.reserved_buffers).is_empty() {
            Room::Reserved
        } else if !(buffers & !self.free_buffers).is_empty() {
            Room::Full
        } else {
            Room::Yes
        }
    }

    pub fn reserve_buffers(&mut self, buffers: Mask) {
        for buffer in buffers.bits() {
            let resource = &mut self.all[buffer.top()];
            if !resource.take_slot() {
                self.free_buffers ^= buffer;
            }
            if resource.is_hazard() {
                self.reserved_buffers ^= buffer;
            }
        }
    }

    pub fn release_buffers(&mut self, buffers: Mask) {
        self.free_buffers |= buffers;
        buffers.bits().for_each(|buffer| self.all[buffer.top()].free_slot());
    }

    /// What is in the way of issuing it now (`checkAvailability`).
    pub fn in_the_way(&self, what: &Description) -> Mask {
        let mut busy = Mask::EMPTY;
        let mut consumed = Mask::EMPTY;
        let mut left: Vec<(Mask, u32)> = vec![];
        for (mask, usage) in &what.resources {
            let units = if usage.reserved { 0 } else { usage.units };
            let resource = &self.all[mask.top()];
            if !resource.is_ready(units) {
                busy |= *mask;
            } else if what.groups_overlap && !resource.is_group {
                let rest = resource.ready.count() - units;
                left.push((*mask, rest));
                if rest == 0 {
                    consumed |= *mask;
                }
            }
        }
        busy &= self.units;
        if !busy.is_empty() {
            return busy;
        }
        busy = what.groups & self.reserved_groups;
        if !what.groups_overlap || !busy.is_empty() {
            return busy;
        }
        // Where groups overlap, there has to be a unit for each of them.
        for (mask, usage) in &what.resources {
            let resource = &self.all[mask.top()];
            if usage.reserved || !resource.is_group {
                continue;
            }
            let ready = resource.ready & !consumed;
            if ready.is_empty() {
                busy |= resource.ready;
                continue;
            }
            let chosen = Mask::bit(ready.top());
            let at = left.iter().position(|x| x.0 == chosen).unwrap_or_else(|| {
                left.push((chosen, self.all[chosen.top()].ready.count()));
                left.len() - 1
            });
            match &mut left[at].1 {
                0 => busy |= chosen,
                rest => {
                    *rest -= 1;
                    if *rest == 0 {
                        consumed |= chosen;
                    }
                }
            }
        }
        busy
    }

    fn start(&mut self, mask: Mask, cycles: u32, pipes: &mut Vec<(Unit, u32)>) {
        let unit = self.select(mask);
        self.take(unit);
        self.hold(unit, cycles);
        pipes.push((unit, cycles));
    }

    fn hold(&mut self, unit: Unit, cycles: u32) {
        match self.busy.iter_mut().find(|x| x.0 == unit) {
            Some((_, rest)) => *rest += cycles,
            None => self.busy.push((unit, cycles)),
        }
    }

    /// The units that it takes, and for how long.
    pub fn issue(&mut self, what: &Description) -> Vec<(Unit, u32)> {
        let mut pipes = vec![];
        let mut later: Vec<(Mask, Usage)> = vec![];
        for (mask, usage) in &what.resources {
            if usage.reserved {
                self.reserve_group(*mask);
                self.hold(Unit { resource: *mask, unit: *mask }, usage.cycles);
            } else if what.groups_overlap && mask.is_group() && self.all[mask.top()].ready.count() > 1 {
                later.push((*mask, *usage));
            } else {
                self.start(*mask, usage.cycles, &mut pipes);
            }
        }
        // First the groups that have fewer units left.
        while !later.is_empty() {
            later.sort_by_key(|(mask, _)| (self.all[mask.top()].ready.count(), *mask));
            let mut is_first = true;
            later.retain(|(mask, usage)| {
                let now = std::mem::take(&mut is_first) || self.all[mask.top()].ready.count() == 1;
                if now {
                    self.start(*mask, usage.cycles, &mut pipes);
                }
                !now
            });
        }
        pipes
    }

    pub fn cycle(&mut self) {
        let mut freed = vec![];
        self.busy.retain_mut(|(unit, rest)| {
            *rest = rest.saturating_sub(1);
            if *rest == 0 {
                freed.push(*unit);
            }
            *rest > 0
        });
        for unit in freed {
            if !unit.resource.is_group() {
                self.release(unit);
            }
            self.free_group(unit.resource);
        }
    }

    fn reserve_group(&mut self, mask: Mask) {
        self.all[mask.top()].reserved = true;
        self.reserved_groups ^= Mask::bit(mask.top());
    }

    fn free_group(&mut self, mask: Mask) {
        let bit = Mask::bit(mask.top());
        let resource = &mut self.all[mask.top()];
        resource.reserved = false;
        if resource.is_group {
            self.reserved_groups ^= bit;
        }
        if resource.is_hazard() {
            self.reserved_buffers ^= bit;
        }
    }
}
