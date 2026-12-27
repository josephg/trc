//! What a processor can do at once, and what each class of instructions needs of it. The numbers are LLVM's, read from
//! data/ (see NOTICE); extra.rs has what LLVM leaves out.

use crate::decode::{Inst, Slot};
use crate::extra::Data;
use crate::registers::{Part, Reg, Width};
use crate::sim::describe::{Idiom, Independent};
use crate::sim::resources::{masks, Mask};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct ResourceId(pub usize);

/// A class of instructions that need the same. The numbers are LLVM's and the same for all processors.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct ClassId(pub u16);

/// What sort of result it is, as LLVM numbers them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct WriteKind(pub u16);

/// Several equal units, or a group of others.
#[derive(Clone, Debug)]
pub struct Resource {
    pub name: String,
    pub units: u32,
    pub parent: Option<ResourceId>,
    /// How many instructions wait in front of it. None: no scheduler of its own.
    pub buffer: Option<u32>,
    /// Empty if it is not a group.
    pub members: Vec<ResourceId>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegisterKind {
    Int(Part),
    Vector(Width),
    Mask,
    Mmx,
    X87,
    Flags,
}

impl RegisterKind {
    pub fn registers(self) -> Vec<Reg> {
        match self {
            RegisterKind::Int(part) => (0..16).map(|n| Reg::Int(n, part)).collect(),
            RegisterKind::Vector(width) => (0..32).map(|n| Reg::Vec(n, width)).collect(),
            RegisterKind::Mask => (0..8).map(Reg::Mask).collect(),
            RegisterKind::Mmx => (0..8).map(Reg::Mmx).collect(),
            RegisterKind::X87 => (0..8).map(Reg::X87).collect(),
            RegisterKind::Flags => vec![Reg::Flags],
        }
    }

    /// By the name of the class in LLVM. None: registers that this crate does not know, or tuples of them.
    pub fn from_llvm(name: &str) -> Option<RegisterKind> {
        Some(match name {
            "GR64" => RegisterKind::Int(Part::Quad),
            "GR32" => RegisterKind::Int(Part::Double),
            "GR16" => RegisterKind::Int(Part::Word),
            "GR8" => RegisterKind::Int(Part::Low),
            "VR512" => RegisterKind::Vector(Width::Zmm),
            "VR256" | "VR256X" => RegisterKind::Vector(Width::Ymm),
            "VR128" | "VR128X" => RegisterKind::Vector(Width::Xmm),
            "VK1" | "VK2" | "VK4" | "VK8" | "VK16" | "VK32" | "VK64" => RegisterKind::Mask,
            "VR64" => RegisterKind::Mmx,
            "RST" | "RFP32" | "RFP64" | "RFP80" => RegisterKind::X87,
            "CCR" => RegisterKind::Flags,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct FileClass {
    pub kind: RegisterKind,
    pub cost: u32,
    pub can_eliminate_moves: bool,
}

/// Physical registers.
#[derive(Clone, Debug)]
pub struct File {
    pub size: u32,
    /// None: no limit.
    pub moves_per_cycle: Option<u32>,
    pub only_zeros_moved: bool,
    pub classes: Vec<FileClass>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Need {
    pub resource: ResourceId,
    pub cycles: u32,
}

/// Of one result of an instruction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Latency {
    pub cycles: u32,
    /// The kind of write, for `Advance`.
    pub kind: Option<WriteKind>,
}

/// An operand is needed later than the instruction starts, or earlier.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Advance {
    pub operand: usize,
    /// None: whatever made the value.
    pub kind: Option<WriteKind>,
    pub cycles: i32,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Costs {
    pub uops: u32,
    pub begins_group: bool,
    pub ends_group: bool,
    pub needs: Vec<Need>,
    pub latencies: Vec<Latency>,
    pub advances: Rc<Vec<Advance>>,
}

/// What we know better than LLVM about an instruction. Of one with a load, about what it does after that.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Fix {
    pub uops: Option<u32>,
    pub units: Option<Units>,
    /// Of each result; the last one counts for all others.
    pub latencies: Vec<u32>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Units {
    These(Vec<Need>),
    /// Those of LLVM, for half as long.
    Half,
}

/// What has to hold for an instruction to be in a class that depends on its operands. Operands have LLVM's numbers.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Condition {
    Always,
    /// Two operands are the same register.
    Same(usize, usize),
    IsRegister(usize),
    NoRegister(usize),
    Is(usize, i64),
    /// The operand is this register.
    Named(usize, Reg),
    Not(Box<Condition>),
    All(Vec<Condition>),
    Any(Vec<Condition>),
}

impl Condition {
    pub fn holds(&self, inst: &Inst) -> bool {
        let operand = |n: &usize| inst.llvm_operand(*n);
        match self {
            Condition::Always => true,
            Condition::Same(a, b) => operand(a) == operand(b),
            Condition::IsRegister(n) => matches!(operand(n), Some(Slot::Reg(_) | Slot::NoReg)),
            Condition::NoRegister(n) => operand(n) == Some(Slot::NoReg),
            Condition::Is(n, number) => operand(n) == Some(Slot::Number(*number)),
            Condition::Named(n, reg) => operand(n) == Some(Slot::Reg(*reg)),
            Condition::Not(x) => !x.holds(inst),
            Condition::All(all) => all.iter().all(|x| x.holds(inst)),
            Condition::Any(all) => all.iter().any(|x| x.holds(inst)),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Choice {
    pub when: Condition,
    pub class: ClassId,
}

#[derive(Clone, Debug)]
pub enum Class {
    Plain(Rc<Costs>),
    /// The first choice that holds.
    Depends(Vec<Choice>),
}

#[derive(Clone, Debug)]
pub struct Model {
    pub name: String,
    pub dispatch: u32,
    pub reorder_buffer: u32,
    /// None: no limit.
    pub retire: Option<u32>,
    pub loads: Option<u32>,
    pub stores: Option<u32>,
    pub resources: Vec<Resource>,
    pub register_files: Vec<File>,
    pub classes: HashMap<ClassId, Class>,
    /// By the name of the instruction, in the order of LLVM's rules.
    pub idioms: HashMap<String, Vec<IdiomRule>>,
    /// The classes of some instructions by name, to learn from them what a load costs.
    pub named: HashMap<String, ClassId>,
    /// By the name of the instruction. Empty in LLVM's models.
    pub fixes: HashMap<String, Fix>,
    /// Of `resources`, once they are asked for: from then on these do not change.
    pub masks: OnceCell<Vec<Mask>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IdiomKind {
    /// The result is 0.
    Zero,
    /// The result does not depend on what is read.
    Breaking,
    /// It may be done by renaming.
    Move,
}

#[derive(Clone, Debug)]
pub struct IdiomRule {
    pub kind: IdiomKind,
    pub when: Condition,
    /// Which operands do not matter, if not all that are given.
    pub operands: Vec<usize>,
}

impl Model {
    pub fn masks(&self) -> &[Mask] {
        self.masks.get_or_init(|| masks(self))
    }

    /// None: this processor does not have the instruction.
    pub fn costs(&self, inst: &Inst) -> Option<&Rc<Costs>> {
        let mut class = self.classes.get(&inst.form.class)?;
        loop {
            match class {
                Class::Plain(costs) => return Some(costs),
                Class::Depends(choices) => {
                    let choice = choices.iter().find(|x| x.when.holds(inst))?;
                    class = self.classes.get(&choice.class)?;
                }
            }
        }
    }

    pub fn unit(&self, name: &str) -> Option<Mask> {
        self.resources.iter().position(|x| x.name == name).map(|n| self.masks()[n])
    }

    /// `lea` of three parts is another operation than the others with its name.
    pub fn fix(&self, inst: &Inst) -> Option<&Fix> {
        let place = inst.place().filter(|_| inst.form.name.starts_with("LEA"));
        let has_three = place.is_some_and(|x| x.base.is_some() && x.index.is_some() && x.offset != 0);
        self.fixes.get(&inst.form.name).filter(|_| !has_three)
    }

    fn named_costs(&self, name: &str) -> &Costs {
        match &self.classes[&self.named[name]] {
            Class::Plain(costs) => costs,
            Class::Depends(_) => unreachable!("data/ names none that depend on operands"),
        }
    }

    /// How much later LLVM needs the other operand of an addition with memory: the load alone takes so long.
    pub fn load_latency(&self, data: Data) -> u32 {
        let name = match data {
            Data::Integer => "ADD64rm",
            Data::Vector => "VPADDDrm",
            Data::Wide => "VPADDDYrm",
        };
        self.named_costs(name)
            .advances
            .iter()
            .map(|x| x.cycles.max(0) as u32)
            .max()
            .unwrap_or(0)
    }

    pub fn load_needs(&self, data: Data) -> &[Need] {
        let name = match data {
            Data::Integer => "MOV64rm",
            Data::Vector => "VMOVUPSrm",
            Data::Wide => "VMOVUPSYrm",
        };
        &self.named_costs(name).needs
    }

    pub fn idiom(&self, inst: &Inst) -> Idiom {
        let mut idiom = Idiom { is_zero: false, is_move: false, independent: Independent::None };
        for rule in self
            .idioms
            .get(&inst.form.name)
            .into_iter()
            .flatten()
            .filter(|x| x.when.holds(inst))
        {
            match rule.kind {
                IdiomKind::Zero => idiom.is_zero = true,
                IdiomKind::Move => idiom.is_move = true,
                IdiomKind::Breaking => {}
            }
            if rule.kind != IdiomKind::Move && idiom.independent == Independent::None {
                let all = rule.operands.is_empty();
                idiom.independent = if all {
                    Independent::Explicit
                } else {
                    Independent::Only(rule.operands.clone())
                };
            }
        }
        idiom
    }
}
