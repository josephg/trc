//! Ported to Rust and changed from LLVM 20.1.2, llvm/lib/MCA/InstrBuilder.cpp and X86MCInstrAnalysis::clearsSuperRegisters.
//! Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions, see LICENSE-LLVM.txt and NOTICE.
//! SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//!
//! What an instruction needs and makes on a certain processor.

use crate::decode::{Inst, Operand};
use crate::forms::Encoding;
use crate::model::{Advance, Costs, Fix, Model, Need, Units, WriteKind};
use crate::registers::{Part, Reg, Width};
use crate::sim::loadstore::Access;
use crate::sim::resources::Mask;
use std::ops::Range;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct WriteDescription {
    /// None: a value in memory.
    pub register: Option<Reg>,
    pub latency: u32,
    pub kind: Option<WriteKind>,
    /// It sets the rest of the register to 0 and does not leave it as it was.
    pub clears_wholes: bool,
    pub is_zero: bool,
}

#[derive(Clone, Debug)]
pub struct ReadDescription {
    /// None: a value in memory.
    pub register: Option<Reg>,
    /// Its number among the operands that LLVM counts, if it is one of these.
    pub use_index: Option<usize>,
    /// The result is the same whatever it is, `xor eax, eax`.
    pub is_independent: bool,
    /// It is needed so many cycles after the start, besides what LLVM says.
    pub late: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Usage {
    pub cycles: u32,
    pub units: u32,
    /// The whole group.
    pub reserved: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Description {
    pub writes: Vec<WriteDescription>,
    pub reads: Vec<ReadDescription>,
    pub resources: Vec<(Mask, Usage)>,
    pub buffers: Mask,
    pub groups: Mask,
    pub groups_overlap: bool,
    pub must_issue_at_once: bool,
    pub latency: u32,
    pub uops: u32,
    pub begins_group: bool,
    pub ends_group: bool,
    pub access: Access,
    pub is_move: bool,
    /// A part of an instruction whose operations are counted for another part.
    pub is_rest: bool,
    advances: Rc<Vec<Advance>>,
}

/// LLVM's `-call-latency`.
const CALL_LATENCY: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unsupported {
    /// The processor does not have it.
    Processor,
}

impl Description {
    pub fn new(inst: &Inst, model: &Model) -> Result<Description, Unsupported> {
        let costs = model.costs(inst).ok_or(Unsupported::Processor)?;
        let mut this = Description {
            latency: costs.latencies.iter().map(|x| x.cycles).max().unwrap_or(0),
            uops: costs.uops,
            begins_group: costs.begins_group,
            ends_group: costs.ends_group,
            advances: costs.advances.clone(),
            access: Access {
                loads: inst.form.loads,
                stores: inst.form.stores,
                load_barrier: matches!(&inst.form.name[..], "MFENCE" | "LFENCE"),
                store_barrier: matches!(&inst.form.name[..], "MFENCE" | "SFENCE"),
            },
            ..Description::default()
        };
        if inst.form.is_call {
            this.latency = CALL_LATENCY;
        }
        this.add_resources(&costs, model);
        let idiom = model.idiom(inst);
        this.is_move = idiom.is_move;
        this.add_writes(inst, &costs, idiom.is_zero);
        this.add_reads(inst, |use_index| match &idiom.independent {
            Independent::None => false,
            Independent::Explicit => use_index < inst.explicit_uses(),
            Independent::Only(some) => some.contains(&use_index),
        });
        Ok(this)
    }

    /// Nothing is left to execute.
    pub fn is_nothing(&self) -> bool {
        self.latency == 0 && self.resources.is_empty()
    }

    /// Its result comes earlier.
    pub fn hasten(&mut self, cycles: u32) {
        self.writes
            .iter_mut()
            .for_each(|x| x.latency = x.latency.saturating_sub(cycles));
        self.latency = self.writes.iter().map(|x| x.latency).max().unwrap_or(0).max(1);
    }

    /// All results come after so many cycles.
    pub fn set_latency(&mut self, cycles: u32) {
        self.writes.iter_mut().for_each(|x| x.latency = cycles);
        self.latency = cycles;
    }

    /// Numbers of ours in place of LLVM's. Its number of operations is not touched.
    pub fn apply(&mut self, fix: &Fix, model: &Model) {
        if let Some(last) = fix.latencies.last() {
            for (n, write) in self.writes.iter_mut().filter(|x| x.register.is_some()).enumerate() {
                write.latency = *fix.latencies.get(n).unwrap_or(last);
            }
            self.latency = fix.latencies.iter().copied().max().unwrap_or(0);
        }
        match &fix.units {
            None => {}
            Some(Units::These(needs)) => {
                self.add_resources(&Costs { needs: needs.clone(), ..Costs::default() }, model);
            }
            Some(Units::Half) => self.resources.iter_mut().for_each(|x| x.1.cycles = x.1.cycles.div_ceil(2)),
        }
    }

    /// It takes this unit too, for a cycle.
    pub fn with_unit(mut self, unit: Option<Mask>) -> Description {
        self.resources
            .extend(unit.map(|x| (x, Usage { cycles: 1, units: 1, reserved: false })));
        self
    }

    /// One more result, not in a register. Returns its number.
    pub fn add_value(&mut self, latency: u32) -> usize {
        self.writes.push(WriteDescription {
            register: None,
            latency,
            kind: None,
            clears_wholes: false,
            is_zero: false,
        });
        self.writes.len() - 1
    }

    /// One more operand, not in a register. Returns its number.
    pub fn await_value(&mut self) -> usize {
        self.reads
            .push(ReadDescription { register: None, use_index: None, is_independent: false, late: 0 });
        self.reads.len() - 1
    }

    /// Takes out the load: the registers of the address, the units, the place in the queue. The rest has all other
    /// operands, and needs them when it starts.
    pub fn split_load(&mut self, address: &Range<usize>, needs: &[Need], model: &Model) -> Description {
        let mut load = Description {
            uops: self.uops,
            begins_group: self.begins_group,
            access: Access { loads: true, ..Access::default() },
            ..Description::default()
        };
        let costs = Costs { needs: needs.to_vec(), ..Costs::default() };
        load.add_resources(&costs, model);
        for (mask, usage) in &load.resources {
            for (other, rest) in &mut self.resources {
                if other == mask {
                    rest.cycles = rest.cycles.saturating_sub(usage.cycles);
                }
            }
        }
        self.resources.retain(|x| x.1.cycles > 0);
        let is_address = |x: &ReadDescription| x.use_index.is_some_and(|x| address.contains(&x));
        load.reads = self.reads.iter().filter(|x| is_address(x)).cloned().collect();
        self.reads.retain(|x| !is_address(x));
        self.advances = Rc::default();
        self.uops = 0;
        self.is_rest = true;
        self.begins_group = false;
        self.access.loads = false;
        load
    }

    /// It keeps a part of the register that it writes, so it waits for it.
    pub fn merge(&mut self, reg: Reg) {
        self.is_move = false;
        if self.is_nothing() {
            self.latency = 1;
            self.writes.iter_mut().for_each(|x| x.latency = 1);
        }
        // The two halves come together in the last cycle.
        let late = self.latency as i32 - 1;
        self.reads
            .push(ReadDescription { register: Some(reg.whole()), use_index: None, is_independent: false, late });
    }

    /// How many cycles after the start the value is needed.
    pub fn advance(&self, read: &ReadDescription, kind: Option<WriteKind>) -> i32 {
        let mut of_operand = self.advances.iter().filter(|x| Some(x.operand) == read.use_index);
        read.late + of_operand.find(|x| x.kind.is_none() || x.kind == kind).map_or(0, |x| x.cycles)
    }

    fn add_writes(&mut self, inst: &Inst, costs: &Costs, is_zero: bool) {
        let explicit = inst.explicit_defs();
        let first = inst.form.defs;
        let implicit = inst
            .form
            .implicit_defs
            .iter()
            .enumerate()
            .map(|(n, reg)| (first + n, Some(*reg)));
        let is_vex = matches!(inst.form.encoding, Encoding::Vex | Encoding::Evex);
        for (at, reg) in explicit.chain(implicit) {
            let Some(reg) = reg else { continue };
            let latency = costs.latencies.get(at).filter(|_| !inst.form.is_call);
            let clears_wholes = match reg {
                Reg::Int(_, Part::Double) => true,
                Reg::Vec(_, Width::Xmm | Width::Ymm) => is_vex,
                _ => false,
            };
            self.writes.push(WriteDescription {
                register: Some(reg),
                latency: latency.map_or(self.latency, |x| x.cycles),
                kind: latency.and_then(|x| x.kind),
                clears_wholes,
                is_zero,
            });
        }
    }

    fn add_reads(&mut self, inst: &Inst, is_independent: impl Fn(usize) -> bool) {
        let uses = inst.explicit_uses();
        for (use_index, operand) in inst.numbered_operands() {
            let Some(use_index) = use_index.checked_sub(inst.form.defs) else {
                continue;
            };
            let mut add = |use_index: usize, register: Option<Reg>| {
                if register.is_some() {
                    let is_independent = is_independent(use_index);
                    self.reads
                        .push(ReadDescription { register, use_index: Some(use_index), is_independent, late: 0 });
                }
            };
            match operand {
                Operand::Reg(reg) => add(use_index, Some(*reg)),
                Operand::Memory(place) => {
                    place
                        .registers()
                        .into_iter()
                        .for_each(|(at, reg)| add(use_index + at, Some(reg)));
                }
                Operand::Number(_) => {}
            }
        }
        for (n, reg) in inst.form.implicit_uses.iter().enumerate() {
            let use_index = uses + n;
            let is_independent = is_independent(use_index);
            self.reads.push(ReadDescription {
                register: Some(*reg),
                use_index: Some(use_index),
                is_independent,
                late: 0,
            });
        }
    }

    /// `initializeUsedResources`.
    pub fn add_resources(&mut self, costs: &Costs, model: &Model) {
        /// A resource whose units are used by name too.
        struct Parent {
            mask: Mask,
            cycles: u32,
        }
        let masks = model.masks();
        let mut parents: Vec<Parent> = vec![];
        let mut work: Vec<(Mask, Usage)> = vec![];
        let (mut all_in_order, mut any_hazard) = (true, false);
        self.resources.clear();
        self.buffers = Mask::EMPTY;
        for need in costs.needs.iter().filter(|x| x.cycles > 0) {
            let resource = &model.resources[need.resource.0];
            let mask = masks[need.resource.0];
            match resource.buffer {
                None => all_in_order = false,
                Some(size) => {
                    self.buffers |= Mask::bit(mask.top());
                    any_hazard |= size == 0;
                    all_in_order &= size <= 1;
                }
            }
            work.push((mask, Usage { cycles: need.cycles, units: 1, reserved: false }));
            if let Some(parent) = resource.parent {
                let mask = masks[parent.0];
                match parents.iter_mut().find(|x| x.mask == mask) {
                    Some(parent) => parent.cycles += need.cycles,
                    None => parents.push(Parent { mask, cycles: need.cycles }),
                }
            }
        }
        self.must_issue_at_once = all_in_order && any_hazard;
        // Units before groups, and small groups before large ones, which count what is within them.
        work.sort_by_key(|(mask, _)| (mask.count(), *mask));
        let mut units_of_groups = Mask::EMPTY;
        self.groups = Mask::EMPTY;
        self.groups_overlap = false;
        for n in 0..work.len() {
            let (mask, usage) = work[n];
            if usage.cycles == 0 {
                self.groups |= Mask::bit(mask.top());
                continue;
            }
            self.resources.push((mask, usage));
            let members = mask.members();
            if mask.is_group() {
                self.groups_overlap |= !(units_of_groups & members).is_empty();
                units_of_groups |= members;
                self.groups |= mask ^ members;
            }
            let of_parent = parents.iter().find(|x| x.mask == mask).map_or(0, |x| x.cycles);
            for (other, usage_of_other) in &mut work[n + 1..] {
                if members & *other == members {
                    let counted = usage.cycles.saturating_sub(of_parent);
                    usage_of_other.cycles = usage_of_other.cycles.saturating_sub(counted);
                    if other.is_group() {
                        usage_of_other.units += 1;
                    }
                }
            }
        }
        for (mask, usage) in &mut self.resources {
            let members = mask.members().count();
            if mask.is_group() && usage.units > members {
                usage.reserved = true;
                usage.units = members;
            }
        }
        for parent in parents {
            for (mask, resource) in masks.iter().zip(&model.resources) {
                if resource.buffer.is_some() && *mask != parent.mask && *mask & parent.mask == parent.mask {
                    self.buffers |= Mask::bit(mask.top());
                }
            }
        }
    }
}

/// Which of the operands do not matter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Independent {
    None,
    Explicit,
    /// These, as `Advance` counts them.
    Only(Vec<usize>),
}

/// What the renamer sees in an instruction.
#[derive(Clone, Debug)]
pub struct Idiom {
    pub is_zero: bool,
    pub is_move: bool,
    pub independent: Independent,
}
