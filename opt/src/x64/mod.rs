//! x86-64: the instructions that we use, and which of their operands the allocator has to find places for.
use crate::{
    allocate::*,
    entity::Table,
    func::{Note, Slot, Symbol, Trap, VectorOp},
};

pub mod encode;
pub mod select;

pub const RAX: Register = Register(0);
pub const RCX: Register = Register(1);
pub const RDX: Register = Register(2);
pub const RBX: Register = Register(3);
pub const RSP: Register = Register(4);
pub const RBP: Register = Register(5);
pub const RSI: Register = Register(6);
pub const RDI: Register = Register(7);
pub const R8: Register = Register(8);
pub const R9: Register = Register(9);
pub const R10: Register = Register(10);
/// Nobody has a value here: moves between places in the frame go through it.
pub const R11: Register = Register(11);
pub const R12: Register = Register(12);
pub const R13: Register = Register(13);
pub const R14: Register = Register(14);
pub const R15: Register = Register(15);
pub const fn xmm(n: u8) -> Register {
    Register(16 + n)
}
/// As `R11`, for floats.
pub const FLOAT_SPARE: Register = xmm(15);
/// The convention of derust: numbers and floats alike go in these, then on the stack; results come in rax and rdx.
pub const ARGUMENTS: [Register; 6] = [RDI, RSI, RDX, RCX, R8, R9];
pub const RESULTS: [Register; 2] = [RAX, RDX];
pub const KEPT: [Register; 6] = [RBX, RBP, R12, R13, R14, R15];
const GENERAL: [Register; 14] = [RAX, RCX, RDX, RSI, RDI, R8, R9, R10, RBX, R12, R13, R14, R15, RBP];
const FLOATS: [Register; 15] = {
    let mut l = [Register(0); 15];
    let mut i = 0;
    while i < 15 {
        l[i] = xmm(i as u8);
        i += 1;
    }
    l
};
const LOST: [Register; 25] = {
    let mut l = [R11; 25];
    let mut i = 0;
    while i < 8 {
        l[i] = GENERAL[i];
        i += 1;
    }
    while i < 24 {
        l[i] = xmm(i as u8 - 8);
        i += 1;
    }
    l
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Base {
    Value(Virtual),
    Slot(Slot),
    Symbol(Symbol),
    /// What is passed on the stack: to this fn, by its number there.
    Incoming(u32),
    /// By this fn to another.
    Outgoing(u32),
}
/// An operand in memory: base + index * scale + offset.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Memory {
    pub base: Base,
    /// The scale as the power of two that it is.
    pub index: Option<(Virtual, u8)>,
    pub offset: i32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Value(Virtual),
    Memory(Memory),
    Constant(i32),
}
/// The width that an instruction works on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    B1,
    B2,
    B4,
    B8,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alu {
    Add = 0,
    Or = 1,
    And = 4,
    Sub = 5,
    Xor = 6,
    /// Writes nothing but the flags.
    Compare = 7,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shift {
    RotateRight = 1,
    Left = 4,
    RightUnsigned = 5,
    RightSigned = 7,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FloatAlu {
    Add = 0x58,
    Mul = 0x59,
    Sub = 0x5c,
    Div = 0x5e,
    Sqrt = 0x51,
    /// Of all bits.
    And = 0x54,
    Xor = 0x57,
}
/// How much of a vector register.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Real {
    Single,
    Double,
    /// 16 bytes.
    Whole,
    /// 32 bytes.
    Long,
}
/// By the numbers in the instructions; an odd one is the opposite of the even one before.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Condition {
    Below = 2,
    AboveEqual = 3,
    Equal = 4,
    NotEqual = 5,
    BelowEqual = 6,
    Above = 7,
    Parity = 10,
    NoParity = 11,
    Less = 12,
    GreaterEqual = 13,
    LessEqual = 14,
    Greater = 15,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Count {
    Leading,
    Trailing,
    Ones,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Target {
    Symbol(Symbol),
    Value(Virtual),
}
/// Where a branch goes: a block of `Code`, by its number there.
pub type Goal = usize;
#[derive(Clone, PartialEq, Debug)]
pub enum Instruction {
    /// All of a register.
    Move {
        to: Virtual,
        from: Virtual,
    },
    Constant {
        to: Virtual,
        bits: u64,
    },
    Address {
        /// Else of 32 bits, with nothing above.
        wide: bool,
        to: Virtual,
        at: Memory,
    },
    /// A number, with nothing or its sign in front.
    Load {
        to: Virtual,
        at: Memory,
        width: Width,
        signed: Option<Width>,
    },
    Store {
        at: Memory,
        from: Virtual,
        width: Width,
    },
    StoreConstant {
        at: Memory,
        value: i32,
        width: Width,
    },
    LoadFloat {
        to: Virtual,
        at: Memory,
        real: Real,
    },
    StoreFloat {
        at: Memory,
        from: Virtual,
        real: Real,
    },
    /// `to` changed by `by`.
    Alu {
        op: Alu,
        wide: bool,
        to: Virtual,
        by: Source,
    },
    /// Only the flags.
    Compare {
        width: Width,
        left: Virtual,
        right: Source,
    },
    Test {
        width: Width,
        left: Virtual,
        right: Source,
    },
    Multiply {
        wide: bool,
        to: Virtual,
        by: Source,
    },
    /// rdx = the high half of rax * by.
    MultiplyHigh {
        wide: bool,
        to: Virtual,
        left: Virtual,
        by: Virtual,
    },
    Divide {
        wide: bool,
        signed: bool,
        to: Virtual,
        rest: bool,
        left: Virtual,
        by: Virtual,
    },
    ShiftBy {
        op: Shift,
        width: Width,
        to: Virtual,
        by: u8,
    },
    /// Into another register, by any one: the forms of BMI2. Not to the right as a rotation.
    ShiftFrom {
        op: Shift,
        wide: bool,
        to: Virtual,
        from: Virtual,
        by: Virtual,
    },
    /// To the right, into another register.
    RotateFrom {
        wide: bool,
        to: Virtual,
        from: Virtual,
        by: u8,
    },
    /// By cl.
    ShiftVariable {
        op: Shift,
        width: Width,
        to: Virtual,
        by: Virtual,
    },
    Negate {
        wide: bool,
        to: Virtual,
    },
    Extend {
        to: Virtual,
        from: Virtual,
        width: Width,
        signed: Option<Width>,
    },
    Count {
        op: Count,
        wide: bool,
        to: Virtual,
        from: Virtual,
    },
    SwapBytes {
        wide: bool,
        to: Virtual,
    },
    SetIf {
        to: Virtual,
        when: Condition,
    },
    MoveIf {
        to: Virtual,
        from: Virtual,
        when: Condition,
    },
    /// `to` = `a` op `b`; of a root there is only `b`.
    Float {
        op: FloatAlu,
        double: bool,
        to: Virtual,
        a: Virtual,
        b: Source,
    },
    /// All ones in `to` if it is equal to `by`, or if it is not; else 0.
    MaskFloat {
        equal: bool,
        double: bool,
        to: Virtual,
        by: Virtual,
    },
    /// `how`: 8 to the nearest, 9 down, 10 up, 11 towards 0.
    Round {
        how: u8,
        double: bool,
        to: Virtual,
        from: Virtual,
    },
    CompareFloat {
        double: bool,
        left: Virtual,
        right: Virtual,
    },
    /// Between the two kinds of registers, as bits.
    ToFloat {
        wide: bool,
        to: Virtual,
        from: Virtual,
    },
    FromFloat {
        wide: bool,
        to: Virtual,
        from: Virtual,
    },
    ConvertToFloat {
        double: bool,
        wide: bool,
        to: Virtual,
        from: Virtual,
    },
    /// Towards 0; what does not fit gives the smallest number.
    ConvertFromFloat {
        double: bool,
        wide: bool,
        to: Virtual,
        from: Virtual,
    },
    ConvertFloat {
        to_double: bool,
        to: Virtual,
        from: Virtual,
    },
    ThreadAddress {
        to: Virtual,
        of: Symbol,
    },
    Zero {
        to: Virtual,
    },
    Vector {
        op: VectorOp,
        to: Virtual,
        a: Option<Virtual>,
        b: Source,
        c: Option<Virtual>,
    },
    /// `count` bytes, by `rep movsb`.
    CopyMany {
        to: Virtual,
        from: Virtual,
        count: Virtual,
    },
    /// Results come by `ARGUMENTS` and `RESULTS`; what does not fit there was stored before.
    Call {
        target: Target,
        arguments: Vec<Virtual>,
        /// The address for a large result, in rax.
        room: Option<Virtual>,
        results: Vec<Virtual>,
        note: Option<Note>,
    },
    /// What the fn is given.
    Enter {
        arguments: Vec<Virtual>,
        room: Option<Virtual>,
    },
    /// Writes `to` to memory, or adds it there, and gives what was there before.
    Swap {
        add: bool,
        width: Width,
        to: Virtual,
        at: Memory,
    },
    /// Writes `new` if `old` is there. Gives what was there.
    Exchange {
        width: Width,
        to: Virtual,
        old: Virtual,
        new: Virtual,
        at: Memory,
    },
    Jump(Goal),
    /// To the first if so, else to the second.
    Branch {
        when: Condition,
        yes: Goal,
        no: Goal,
    },
    /// To the goal with the number in this register, which it destroys.
    JumpTo {
        number: Virtual,
        goals: Vec<Goal>,
    },
    Return {
        results: Vec<Virtual>,
    },
    Trap(Trap),
    Unreachable,
}
/// A body in instructions.
#[derive(Debug, Default)]
pub struct Code {
    pub instructions: Vec<Instruction>,
    pub blocks: Vec<Span>,
    pub classes: Table<Virtual, Class>,
    /// Bytes for what is passed to others on the stack.
    pub outgoing: u32,
    /// Registers of 32 bytes are used.
    pub is_long: bool,
}

fn read(value: Virtual, needs: Needs) -> Operand {
    Operand { value, role: Role::Read, needs }
}
impl Memory {
    fn operands(&self) -> impl Iterator<Item = Operand> {
        let base = match self.base {
            Base::Value(v) => Some(v),
            _ => None,
        };
        base.into_iter()
            .chain(self.index.map(|i| i.0))
            .map(|v| read(v, Needs::Register))
    }
}
impl Source {
    /// One in the frame is read there.
    fn operands(&self) -> Vec<Operand> {
        match self {
            Source::Value(v) => vec![read(*v, Needs::Any)],
            Source::Memory(m) => m.operands().collect(),
            Source::Constant(_) => vec![],
        }
    }
}
impl Code {
    /// How many operands `s` is.
    pub fn operands_of(&self, s: &Source) -> usize {
        s.operands().len()
    }
}
impl Machine for Code {
    fn blocks(&self) -> &[Span] {
        &self.blocks
    }
    fn operands(&self, i: usize) -> Vec<Operand> {
        use {Instruction::*, Needs::*, Role::*};
        let o = |value: Virtual, role, needs| Operand { value, role, needs };
        match &self.instructions[i] {
            Move { to, from } => vec![o(*to, Write, Register), o(*from, Read, Any)],
            Vector { op, to, a, b, c } => {
                let role = if op.keeps { Change } else { Write };
                let first = [o(*to, role, Register)].into_iter().chain(a.map(|v| o(v, Read, Register)));
                let b = b.operands().into_iter().map(|b| o(b.value, Read, Register));
                first
                    .chain(b)
                    .chain(c.filter(|_| !op.keeps).map(|v| o(v, Read, Register)))
                    .collect()
            }
            Zero { to } | ThreadAddress { to, .. } | Constant { to, .. } | SetIf { to, .. } => {
                vec![o(*to, Write, Register)]
            }
            Address { to, at, .. } | Load { to, at, .. } | LoadFloat { to, at, .. } => {
                [o(*to, Write, Register)].into_iter().chain(at.operands()).collect()
            }
            Store { at, from, .. } | StoreFloat { at, from, .. } => {
                [o(*from, Read, Register)].into_iter().chain(at.operands()).collect()
            }
            StoreConstant { at, .. } => at.operands().collect(),
            Alu { op, to, by, .. } => {
                let role = if *op == self::Alu::Compare { Read } else { Change };
                [o(*to, role, Register)].into_iter().chain(by.operands()).collect()
            }
            Multiply { to, by, .. } => [o(*to, Change, Register)].into_iter().chain(by.operands()).collect(),
            Compare { left, right, .. } | Test { left, right, .. } => {
                [o(*left, Read, Register)].into_iter().chain(right.operands()).collect()
            }
            MultiplyHigh { to, left, by, .. } => {
                vec![o(*to, Write, Fixed(RDX)), o(*left, Read, Fixed(RAX)), o(*by, Read, Any)]
            }
            Divide { to, rest, left, by, .. } => {
                vec![o(*to, Write, Fixed(if *rest { RDX } else { RAX })), o(*left, Read, Fixed(RAX)), o(*by, Read, Any)]
            }
            ShiftBy { to, .. } | Negate { to, .. } | SwapBytes { to, .. } => vec![o(*to, Change, Register)],
            ShiftFrom { to, from, by, .. } => {
                vec![o(*to, Write, Register), o(*from, Read, Register), o(*by, Read, Register)]
            }
            RotateFrom { to, from, .. } => vec![o(*to, Write, Register), o(*from, Read, Register)],
            ShiftVariable { to, by, .. } => vec![o(*to, Change, Register), o(*by, Read, Fixed(RCX))],
            Extend { to, from, .. } | Count { to, from, .. } => vec![o(*to, Write, Register), o(*from, Read, Register)],
            MoveIf { to, from, .. } => vec![o(*to, Change, Register), o(*from, Read, Any)],
            Float { op, to, a, b, .. } => {
                let a = (*op != FloatAlu::Sqrt).then(|| o(*a, Read, Register));
                let b = b.operands().into_iter().map(|b| o(b.value, Read, Register));
                [o(*to, Write, Register)].into_iter().chain(a).chain(b).collect()
            }
            MaskFloat { to, by, .. } => vec![o(*to, Change, Register), o(*by, Read, Register)],
            CopyMany { to, from, count } => {
                vec![o(*to, Read, Fixed(RDI)), o(*from, Read, Fixed(RSI)), o(*count, Read, Fixed(RCX))]
            }
            CompareFloat { left, right, .. } => vec![o(*left, Read, Register), o(*right, Read, Register)],
            ToFloat { to, from, .. }
            | FromFloat { to, from, .. }
            | ConvertToFloat { to, from, .. }
            | ConvertFromFloat { to, from, .. }
            | Round { to, from, .. }
            | ConvertFloat { to, from, .. } => vec![o(*to, Write, Register), o(*from, Read, Register)],
            Call { target, arguments, room, results, .. } => {
                let target = match target {
                    // In none of those that are written before it is read.
                    Target::Value(v) => Some(o(*v, Read, Fixed(R10))),
                    Target::Symbol(_) => None,
                };
                let given = arguments.iter().zip(ARGUMENTS).map(|(v, r)| o(*v, Read, Fixed(r)));
                let made = results.iter().zip(RESULTS).map(|(v, r)| o(*v, Write, Fixed(r)));
                let room = room.map(|v| o(v, Read, Fixed(RAX)));
                target.into_iter().chain(given).chain(made).chain(room).collect()
            }
            Enter { arguments, room } => {
                let l = arguments.iter().zip(ARGUMENTS).map(|(v, r)| o(*v, Write, Fixed(r)));
                l.chain(room.map(|v| o(v, Write, Fixed(RAX)))).collect()
            }
            Swap { to, at, .. } => [o(*to, Change, Register)].into_iter().chain(at.operands()).collect(),
            Exchange { to, old, new, at, .. } => {
                let l = [o(*to, Write, Fixed(RAX)), o(*old, Read, Fixed(RAX)), o(*new, Read, Register)];
                l.into_iter().chain(at.operands()).collect()
            }
            Return { results } => results.iter().zip(RESULTS).map(|(v, r)| o(*v, Read, Fixed(r))).collect(),
            JumpTo { number, .. } => vec![o(*number, Change, Register)],
            Jump(_) | Branch { .. } | Trap(_) | Unreachable => vec![],
        }
    }
    fn lost(&self, i: usize) -> &[Register] {
        match self.instructions[i] {
            Instruction::Call { .. } => &LOST,
            _ => &[],
        }
    }
    fn lost_early(&self, i: usize) -> &[Register] {
        match self.instructions[i] {
            Instruction::CopyMany { .. } => &[RDI, RSI, RCX],
            Instruction::MultiplyHigh { .. } | Instruction::Divide { .. } => &[RAX, RDX],
            _ => &[],
        }
    }
    fn moves(&self, i: usize) -> Option<(Virtual, Virtual)> {
        match self.instructions[i] {
            Instruction::Move { to, from } => Some((from, to)),
            _ => None,
        }
    }
    fn class(&self, value: Virtual) -> Class {
        self.classes[value]
    }
    fn values(&self) -> usize {
        self.classes.len()
    }
    fn registers(&self, class: Class) -> &[Register] {
        match class {
            Class::General => &GENERAL,
            Class::Float => &FLOATS,
        }
    }
}
/// All of the last stage.
pub fn compile(f: &crate::func::Func) -> encode::Output {
    let placed = crate::place::place(f);
    let code = select::select(f, &placed);
    let allocation = allocate(&code);
    debug_assert!(crate::allocated::check(&code, &allocation).is_empty());
    encode::encode(f, &code, &allocation)
}
