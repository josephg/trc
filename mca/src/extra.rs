//! What LLVM's models leave out, for each processor, with the source of each number:
//! - [Agner] Agner Fog, microarchitecture.pdf; [Tables] his instruction_tables.pdf: https://www.agner.org/optimize/
//! - [Intel] Optimization Reference Manual, vol. 1, 248966-051
//! - [Zen 4], [Zen 5] AMD's Software Optimization Guides 57647 and 58455
//! - [measured] on leaf, a Zen 4, with tools/measure.py, December 2026
//! - [Zen 3 measured] the same on simbox, a Ryzen 7 5800X

use crate::decode::{Inst, Operand};
use crate::forms::OperandForm;
use crate::model::{Class, Costs, File, FileClass, Model, Need, RegisterKind, Resource, ResourceId};
use crate::registers::{Part, Reg, Width};
use crate::tables::{add_fixes, llvm_model};
use std::rc::Rc;

/// What a load or store moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Data {
    Integer,
    Vector,
    /// 32 bytes and more.
    Wide,
}

impl Data {
    pub fn of(inst: &Inst) -> Data {
        let is_vector = inst
            .operands
            .iter()
            .any(|x| matches!(x, Operand::Reg(Reg::Vec(..) | Reg::Mmx(_))));
        match inst.place().and_then(|x| x.bytes) {
            Some(32..) if is_vector => Data::Wide,
            _ if is_vector => Data::Vector,
            _ => Data::Integer,
        }
    }
}

/// Cycles by what is moved.
#[derive(Clone, Copy, Debug)]
pub struct Cycles {
    pub integer: u32,
    pub vector: u32,
    pub wide: u32,
}

impl Cycles {
    fn of(self, data: Data) -> u32 {
        match data {
            Data::Integer => self.integer,
            Data::Vector => self.vector,
            Data::Wide => self.wide,
        }
    }
}

/// Reading what is not in the cache yet.
#[derive(Clone, Copy, Debug)]
pub struct Forwarding {
    /// From the start of the write until the read has it is a part by the write and one by the read.
    pub write: Cycles,
    pub read: Cycles,
    /// If the bytes are not all in one write: from when the last of them is retired until the read starts.
    pub blocked: u32,
    /// An integer of 4 or 8 bytes that is read as it was written takes no time: the renamer sees it.
    pub mirrors: bool,
}

impl Forwarding {
    pub fn latency(&self, from: Data, to: Data) -> u32 {
        self.write.of(from) + self.read.of(to)
    }
}

/// What an instruction in the old form of SSE costs while the high half of any register is in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dirty {
    /// Nothing.
    Free,
    /// It keeps the high half, so it waits for what was in the register.
    Merge,
    /// The high halves are saved, and restored before the next instruction with VEX.
    Transition {
        cycles: u32,
        /// Also by an instruction of SSE that only reads vectors.
        by_stores: bool,
    },
}

/// Which pairs of an instruction and a conditional jump are one operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fusion {
    /// [Agner] 10.6 and table 9.2: `cmp`, `add`, `sub`, `inc`, `dec` with some, `test`, `and` with all.
    Intel { with_memory: bool },
    /// Zen 1 and 2: `cmp` and `test` only, with all.
    CompareOnly,
    /// [Zen 4] 2.9.3: also `add`, `sub`, `inc`, `dec`, `and`, `or`, `xor`.
    Zen,
}

/// Which moves between registers take no time.
#[derive(Clone, Copy, Debug)]
pub struct Moves {
    pub integer: bool,
    pub vector: bool,
}

#[derive(Clone, Debug)]
pub struct Extra {
    pub name: &'static str,
    /// LLVM's model that is the base.
    pub model: &'static str,
    pub forwarding: Forwarding,
    pub dirty: Dirty,
    pub fusion: Fusion,
    pub moves: Moves,
    /// Of base, index and offset, or of a scaled index.
    pub complex_address: u32,
    /// Operations per cycle, if LLVM counts others than the front end does: an operation with its load or store is one.
    pub front_end: Option<u32>,
    /// Besides what LLVM says: how many loads may start per cycle.
    pub loads: Option<u32>,
    /// And how many writes go into the cache.
    pub writes: CacheWrites,
    /// [Zen 4] 2.9.5: a nop and what follows it are one operation.
    pub joins_nops: bool,
    /// The units for a joined jump whose first instruction also writes a register, if these are others than for jumps.
    pub jumps_with_result: Option<&'static str>,
    /// Physical registers, where LLVM's model has none.
    pub files: Option<Files>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheWrites {
    AsInLlvm,
    One,
    /// One, or two that are side by side, at most one of them a vector.
    Pairs,
    /// The same, but not two that write numbers that are in the instructions.
    PairsButNumbers,
}

#[derive(Clone, Copy, Debug)]
pub struct Files {
    pub integer: u32,
    pub vector: u32,
}

/// From [Tables]: the latency of a write and of the read behind it together; [Agner] on failed forwarding.
pub static PROCESSORS: [Extra; 8] = [
    Extra {
        name: "haswell",
        model: "haswell",
        // [Tables] mov m,r 3 and r,m 2; movdqa 3 and 3; ymm 4 and 3. [Agner] 10.12: 10 more if it fails.
        forwarding: Forwarding {
            write: Cycles { integer: 3, vector: 3, wide: 4 },
            read: Cycles { integer: 2, vector: 3, wide: 3 },
            blocked: 9,
            mirrors: false,
        },
        // [Agner] 10 and 9.12, [Intel] table 15-3.
        dirty: Dirty::Transition { cycles: 70, by_stores: true },
        fusion: Fusion::Intel { with_memory: true },
        moves: Moves { integer: true, vector: true }, // [Agner] 10.8
        complex_address: 0,
        front_end: Some(4), // [Agner] 10.7
        loads: None,
        writes: CacheWrites::AsInLlvm,
        joins_nops: false,
        jumps_with_result: None,
        files: Some(Files { integer: 168, vector: 168 }),
    },
    Extra {
        name: "skylake",
        model: "skylake",
        // [Agner] 11.13: 4 for 32 and 64 bits, 5 for others, 11 more if it fails.
        forwarding: Forwarding {
            write: Cycles { integer: 2, vector: 3, wide: 3 },
            read: Cycles { integer: 2, vector: 2, wide: 3 },
            blocked: 9,
            mirrors: false,
        },
        dirty: Dirty::Merge, // [Agner] 11.10, [Intel] 15.3
        fusion: Fusion::Intel { with_memory: true },
        moves: Moves { integer: true, vector: true }, // [Agner] 11.8
        complex_address: 0,
        front_end: Some(4),
        loads: None,
        writes: CacheWrites::AsInLlvm,
        joins_nops: false,
        jumps_with_result: None,
        files: Some(Files { integer: 180, vector: 168 }),
    },
    Extra {
        name: "icelake-client",
        model: "icelake-client",
        // [Agner] 12.13: 5 up to 128 bits, 7 above; 19 to 20 if it fails.
        forwarding: Forwarding {
            write: Cycles { integer: 2, vector: 2, wide: 3 },
            read: Cycles { integer: 3, vector: 3, wide: 4 },
            blocked: 12,
            mirrors: true,
        },
        dirty: Dirty::Merge, // [Agner] 12.10; [Intel] table 15-3 says as Haswell.
        fusion: Fusion::Intel { with_memory: false }, // [Agner] 12.6
        moves: Moves { integer: false, vector: true }, // [Agner] 12.8
        complex_address: 0,
        front_end: Some(5),
        loads: None,
        writes: CacheWrites::AsInLlvm,
        joins_nops: false,
        jumps_with_result: None,
        files: Some(Files { integer: 280, vector: 224 }),
    },
    Extra {
        name: "alderlake",
        model: "alderlake",
        // [Agner] 13: "mostly the same as for Ice Lake".
        forwarding: Forwarding {
            write: Cycles { integer: 2, vector: 2, wide: 3 },
            read: Cycles { integer: 3, vector: 3, wide: 4 },
            blocked: 12,
            mirrors: true,
        },
        dirty: Dirty::Merge,
        fusion: Fusion::Intel { with_memory: false },
        moves: Moves { integer: true, vector: true },
        complex_address: 0,
        front_end: Some(6),
        loads: None,
        writes: CacheWrites::AsInLlvm,
        joins_nops: false,
        jumps_with_result: None,
        files: Some(Files { integer: 280, vector: 332 }),
    },
    Extra {
        name: "znver2",
        model: "znver2",
        // [Tables] mov 3 and 4; vectors 4 and 4. [Agner] 22.17: 6 to 7 more on a partial overlap; 22.18.
        forwarding: Forwarding {
            write: Cycles { integer: 3, vector: 4, wide: 4 },
            read: Cycles { integer: 4, vector: 4, wide: 4 },
            blocked: 5,
            mirrors: true,
        },
        dirty: Dirty::Free, // [Agner] 22.11
        fusion: Fusion::CompareOnly,
        moves: Moves { integer: true, vector: true }, // [Agner] 22.13
        complex_address: 1,
        front_end: None,
        loads: Some(2), // [Agner] 22.9
        writes: CacheWrites::One,
        joins_nops: false,
        jumps_with_result: None,
        files: None,
    },
    Extra {
        name: "znver3",
        model: "znver3",
        // [Tables] mov 3 and 3 to 4; xmm 5 and 4; ymm 5 and 5. [Zen 3 measured]: 12 more if it is not in one write, and integers
        // are mirrored, although [Agner] 23.18 says that Zen 3 does not.
        forwarding: Forwarding {
            write: Cycles { integer: 3, vector: 5, wide: 5 },
            read: Cycles { integer: 4, vector: 4, wide: 5 },
            blocked: 13,
            mirrors: true,
        },
        dirty: Dirty::Transition { cycles: 130, by_stores: false }, // [Agner] 23.11; [Zen 3 measured]: 130.5
        fusion: Fusion::Zen,
        moves: Moves { integer: true, vector: true },
        complex_address: 1,
        front_end: None,
        loads: None,
        writes: CacheWrites::Pairs, // [Zen 3 measured]
        joins_nops: false,
        jumps_with_result: Some("Zn3ALU03"),
        files: None,
    },
    Extra {
        name: "znver4",
        model: "znver4",
        // [Agner] 24.17: 8 and 9, 11 more if it fails; 24.18.
        forwarding: Forwarding {
            write: Cycles { integer: 3, vector: 4, wide: 5 },
            read: Cycles { integer: 4, vector: 5, wide: 5 },
            blocked: 13,
            mirrors: true,
        },
        dirty: Dirty::Merge, // [Zen 4] 2.11.6, [Agner] 24.11
        fusion: Fusion::Zen,
        moves: Moves { integer: true, vector: true },
        complex_address: 1, // [Zen 4] 2.12
        front_end: None,
        loads: None,
        writes: CacheWrites::PairsButNumbers, // [measured], tests/snippets.s: store-wide and others
        joins_nops: true,
        jumps_with_result: Some("Zn4ALU03"), // [measured], tests/snippets.s: fuse-add-jump, wide-alu
        files: None,
    },
    Extra {
        name: "znver5",
        model: "znver4",
        // [Agner] 25.17: 9 for vectors, 11 for 512 bits, 12 more if it fails; 25.18.
        forwarding: Forwarding {
            write: Cycles { integer: 4, vector: 4, wide: 4 },
            read: Cycles { integer: 4, vector: 5, wide: 5 },
            blocked: 12,
            mirrors: true,
        },
        dirty: Dirty::Merge, // [Zen 5] 2.11.6, [Agner] 25.11
        fusion: Fusion::Zen,
        moves: Moves { integer: true, vector: true },
        complex_address: 1,
        front_end: None,
        loads: None,
        writes: CacheWrites::AsInLlvm,
        joins_nops: false,
        jumps_with_result: Some("Zn4ALU03"),
        files: None,
    },
];

impl Extra {
    /// The unit that all jumps need.
    pub const JUMPS: &'static str = "jumps";
    /// The one that they need besides if they are taken.
    pub const TAKEN_JUMPS: &'static str = "taken jumps";
    pub const VECTOR_LOADS: &'static str = "vector-loads";
    pub const LOADS: &'static str = "loads";
    pub const CACHE_WRITE: &'static str = "writes to the cache";

    /// A copy of a whole register, which the renamer can do.
    pub fn is_free_move(&self, inst: &Inst) -> bool {
        let [Operand::Reg(to), Operand::Reg(from)] = inst.operands[..] else {
            return false;
        };
        let name = inst.form.name.trim_start_matches('V');
        match (to, from) {
            (Reg::Int(..), Reg::Int(..)) => {
                self.moves.integer && matches!(name, "MOV32rr" | "MOV64rr" | "MOV32rr_REV" | "MOV64rr_REV")
            }
            (Reg::Vec(..), Reg::Vec(..)) => {
                let moves = ["MOVAPS", "MOVAPD", "MOVUPS", "MOVUPD", "MOVDQA", "MOVDQU"];
                self.moves.vector && moves.iter().any(|x| name.starts_with(x)) && inst.explicit_uses() == 1
            }
            _ => false,
        }
    }

    /// LLVM's model, corrected.
    pub fn model(&self) -> Model {
        let mut model = llvm_model(self.model).expect("all of them are in data/");
        model.name = self.name.to_string();
        model.dispatch = self.front_end.unwrap_or(model.dispatch);
        if let Some(files) = &self.files {
            let class = |kind, moves| FileClass { kind, cost: 1, can_eliminate_moves: moves };
            let file = |size, classes| File { size, moves_per_cycle: None, only_zeros_moved: false, classes };
            model.register_files = vec![
                file(files.integer, vec![class(RegisterKind::Int(Part::Quad), self.moves.integer)]),
                file(files.vector, vec![class(RegisterKind::Vector(Width::Zmm), self.moves.vector)]),
            ];
        }
        if self.name == "znver5" {
            become_zen5(&mut model);
        }
        if self.name.starts_with("znver") && self.name != "znver2" {
            load_beside_stores(&mut model);
        }
        // [Agner] 11.12, 12.9, 24.15 and 25.15: one per cycle, and two on Zen 5.
        let units = if self.name == "znver5" { 2 } else { 1 };
        let loads = self.loads.map(|x| (Extra::LOADS, x));
        // [Agner] 10.7, 24.15 and 25.15: two per cycle in all, and three on Zen 5.
        for (name, units) in [(Extra::JUMPS, units + 1), (Extra::TAKEN_JUMPS, units), (Extra::CACHE_WRITE, 1)]
            .into_iter()
            .chain(loads)
        {
            let name = name.to_string();
            model
                .resources
                .push(Resource { name, units, parent: None, buffer: None, members: vec![] });
        }
        add_fixes(&mut model, self.name);
        model
    }
}

/// LLVM has loads of vectors in the units that vectors are stored with, so that both together are slow. They have ways of their
/// own, two of them ([Zen 4] 2.12, [Zen 5] 2.12; measured: tests/snippets.s, two loads and a store per cycle).
fn load_beside_stores(model: &mut Model) {
    let id = ResourceId(model.resources.len());
    let name = Extra::VECTOR_LOADS.to_string();
    model
        .resources
        .push(Resource { name, units: 2, parent: None, buffer: None, members: vec![] });
    let is_shared = |x: &Need| {
        ["FP45", "FPLd", "FPOpMask4"]
            .iter()
            .any(|y| model.resources[x.resource.0].name.ends_with(y))
    };
    let shared: Vec<ResourceId> = model
        .classes
        .values()
        .filter_map(|x| if let Class::Plain(costs) = x { Some(costs) } else { None })
        .flat_map(|x| x.needs.iter().filter(|x| is_shared(x)).map(|x| x.resource))
        .collect();
    let has_load = |costs: &Costs| costs.needs.iter().any(|x| model.resources[x.resource.0].name.ends_with("Load"));
    for class in model.classes.values_mut() {
        let Class::Plain(costs) = class else { continue };
        if !has_load(costs) || !costs.needs.iter().any(|x| shared.contains(&x.resource)) {
            continue;
        }
        let costs = Rc::make_mut(costs);
        costs.needs.retain(|x| !shared.contains(&x.resource));
        costs.needs.push(Need { resource: id, cycles: 1 });
    }
}

/// LLVM 20 takes Zen 4 for Zen 5. What is known of the difference: wider everywhere, and quicker additions.
/// What this does not have: `lea` of three parts as two operations, the shared third operand of the vector units.
fn become_zen5(model: &mut Model) {
    model.dispatch = 8; // [Zen 5] 2.10
    model.reorder_buffer = 448; // [Zen 5] 2.10.3
    model.retire = Some(8); // [Zen 5] 2.10.3
    model.stores = Some(104); // [Zen 5] 2.12
    model.register_files[0].size = 384; // [Zen 5] 2.11
    model.register_files[1].size = 240; // [Zen 5] 2.10.3
    let named = |model: &Model, name: &str| {
        ResourceId(model.resources.iter().position(|x| x.name == name).expect("Zen 4 has it"))
    };
    let mut add = |name: &str, groups: &[&str]| {
        let id = ResourceId(model.resources.len());
        let parent = None;
        model
            .resources
            .push(Resource { name: name.to_string(), units: 1, parent, buffer: None, members: vec![] });
        for group in groups {
            let group = named(model, group);
            model.resources[group.0].members.push(id);
        }
    };
    // [Zen 5] 2.10.2: six units for integers, three of them multiply, three shift; four for addresses.
    add("Zn5ALU4", &["Zn4ALU0123", "Zn4ALU12", "Zn4Int"]);
    add("Zn5ALU5", &["Zn4ALU0123", "Zn4Int"]);
    add("Zn5AGU3", &["Zn4AGU012", "Zn4Int"]);
    // [Zen 5] 2.12: four loads per cycle, at most two of them vectors.
    for name in ["Zn4LSU", "Zn4Load"] {
        let at = named(model, name);
        model.resources[at.0].units = 4;
    }
    // The manual does not say how much the schedulers for integers hold, so that is as in Zen 4.
    let vectors = named(model, "Zn4FP");
    model.resources[vectors.0].buffer = Some(3 * 38); // [Zen 5] 2.11
    let adders = named(model, "Zn4FPFAdd01");
    for class in model.classes.values_mut() {
        let Class::Plain(costs) = class else { continue };
        if costs.needs.iter().any(|x| x.resource == adders) {
            // [Agner] 25.9: 2 cycles, and 3 on Zen 4.
            let costs = Rc::make_mut(costs);
            costs
                .latencies
                .iter_mut()
                .filter(|x| matches!(x.cycles, 3 | 10 | 11))
                .for_each(|x| x.cycles -= 1);
        }
    }
}

pub fn extra(name: &str) -> Option<&'static Extra> {
    PROCESSORS.iter().find(|x| x.name == name)
}

/// The numbers of conditions as the processor has them: `o b e be s p l le`, each followed by its opposite.
fn is_one_of(condition: i64, pairs: &[i64]) -> bool {
    pairs.contains(&(condition >> 1))
}

impl Fusion {
    pub fn joins(self, first: &Inst, jump: &Inst) -> bool {
        let Some(condition) = jump.condition().filter(|_| jump.is_conditional_jump()) else {
            return false;
        };
        let form = &first.form;
        // The names in LLVM end with the size and the operands, `CMP32ri8`.
        let what = form.name.trim_start_matches(|x: char| x.is_ascii_uppercase());
        let what = &form.name[..form.name.len() - what.len()];
        let has_number = form.operands.iter().any(|x| matches!(x, OperandForm::Immediate { .. }));
        let place = first.place();
        let has_rip = place.is_some_and(|x| x.base == Some(Reg::Rip));
        if form.stores || has_rip || form.lock {
            return false;
        }
        const CARRY: [i64; 2] = [1, 3];
        const SIGNED: [i64; 3] = [2, 6, 7];
        match self {
            Fusion::Intel { with_memory } => {
                let fits = match what {
                    "TEST" | "AND" => true,
                    "CMP" | "ADD" | "SUB" => is_one_of(condition, &CARRY) || is_one_of(condition, &SIGNED),
                    "INC" | "DEC" => is_one_of(condition, &SIGNED),
                    _ => false,
                };
                fits && (place.is_none() || with_memory && !has_number)
            }
            Fusion::CompareOnly => matches!(what, "CMP" | "TEST") && !(place.is_some() && has_number),
            Fusion::Zen => {
                let fits = match what {
                    "CMP" | "TEST" | "ADD" | "SUB" | "AND" | "OR" | "XOR" => true,
                    "INC" | "DEC" => !is_one_of(condition, &CARRY),
                    _ => false,
                };
                // [Zen 4] 2.9.3: not with both a number and an offset, and not above 15 bytes.
                let has_both = has_number && place.is_some_and(|x| x.offset != 0);
                fits && !has_both && first.length + jump.length <= 15
            }
        }
    }
}
