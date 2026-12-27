//! The form of a body. Blocks have parameters. A value is made in one place and never changes. What only computes belongs to no
//! block, and is there once however often it is asked for ([`Func::pure`]); what has an effect stays in its block, in order.
use crate::entity::{keys, Table};
use crate::map::HashMap;
use std::sync::Arc;

keys! {
    Block "b";
    Value "v";
    /// A place in the frame.
    Slot "s";
    /// Something with an address outside of the body, by a number that only the caller knows.
    Symbol "sym";
    /// Where a panic is told to come from, by a number that only the caller knows.
    Trap "trap";
    /// Something that the caller wants to know about a call: where the code behind it is.
    Note "note";
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Type {
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    /// 16 and 32 bytes, whatever is in them. The only constant is 0.
    V128,
    V256,
}
impl Type {
    /// Addresses are numbers.
    pub const PTR: Type = Type::I64;
    /// What a comparison gives: 0 or 1.
    pub const BOOL: Type = Type::I8;
    pub fn bytes(self) -> u32 {
        match self {
            Type::I8 => 1,
            Type::I16 => 2,
            Type::I32 | Type::F32 => 4,
            Type::I64 | Type::F64 => 8,
            Type::V128 => 16,
            Type::V256 => 32,
        }
    }
    pub fn bits(self) -> u32 {
        self.bytes() * 8
    }
    pub fn is_float(self) -> bool {
        matches!(self, Type::F32 | Type::F64)
    }
    pub fn is_vector(self) -> bool {
        matches!(self, Type::V128 | Type::V256)
    }
    /// Floats and vectors have registers of their own.
    pub fn is_general(self) -> bool {
        !self.is_float() && !self.is_vector()
    }
    /// The bits that a value of this type may have as a constant.
    pub fn mask(self) -> u64 {
        if self.is_vector() {
            return 0;
        }
        u64::MAX >> (64 - self.bits())
    }
}

/// None of these can fail, so they may be computed early, late, or not at all. Amounts of shifts are taken modulo the width.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Binary {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    ShrUnsigned,
    ShrSigned,
    RotateRight,
    MulHighUnsigned,
    FloatAdd,
    FloatSub,
    FloatMul,
    FloatDiv,
}
impl Binary {
    pub fn commutes(self) -> bool {
        use Binary::*;
        matches!(self, Add | Mul | And | Or | Xor | MulHighUnsigned | FloatAdd | FloatMul)
    }
    pub fn is_float(self) -> bool {
        use Binary::*;
        matches!(self, FloatAdd | FloatSub | FloatMul | FloatDiv)
    }
}
/// These fail if the second is 0, or the result too large: they stay behind the check for that.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Division {
    Unsigned,
    Signed,
    RemUnsigned,
    RemSigned,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Compare {
    Equal,
    NotEqual,
    LessUnsigned,
    LessEqualUnsigned,
    LessSigned,
    LessEqualSigned,
    FloatEqual,
    FloatNotEqual,
    FloatLess,
    FloatLessEqual,
}
impl Compare {
    pub fn is_float(self) -> bool {
        use Compare::*;
        matches!(self, FloatEqual | FloatNotEqual | FloatLess | FloatLessEqual)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Unary {
    LeadingZeros,
    TrailingZeros,
    CountOnes,
    SwapBytes,
    FloatNeg,
    FloatAbs,
    Sqrt,
    Floor,
    Ceil,
    /// Towards 0.
    CutOff,
    /// To the nearest, and if there are two to the even one.
    Nearest,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Convert {
    /// To a smaller integer.
    Truncate,
    ZeroExtend,
    SignExtend,
    /// The same bits as another type of that size.
    Bits,
    SignedToFloat,
    UnsignedToFloat,
    /// As `as` does it: what is too large becomes the largest, and NaN 0.
    FloatToSigned,
    FloatToUnsigned,
    FloatToFloat,
    /// The first bytes of a vector as something shorter: a float, or a vector.
    Low,
    /// The other way round. What is in the rest, nobody may ask.
    Widen,
}
/// An instruction of the processor for vectors that only computes, by the fields of its VEX form.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct VectorOp {
    /// 1, 2, 3: behind 0f, 0f38, 0f3a.
    pub map: u8,
    /// 0 to 3: none, 66, f3, f2.
    pub prefix: u8,
    pub op: u8,
    pub wide: bool,
    /// Works on 32 bytes.
    pub long: bool,
    pub number: Option<u8>,
    /// What stands in the place of the first register: then the result is where the second operand would be.
    pub digit: Option<u8>,
    /// The result is where the last operand would be, and that in the place of the result.
    pub reversed: bool,
    /// The third operand is where the result will be, as for `a * b + c`; else it is named by the number.
    pub keeps: bool,
    pub gives: Type,
}

impl VectorOp {
    /// Is its last operand all of a register? Then it may be in memory; others read less there.
    pub fn reads_all(&self) -> bool {
        match (self.map, self.prefix, self.op) {
            (1, 0 | 1, 0x54..=0x59 | 0x5c..=0x5f | 0x51 | 0x14 | 0x15 | 0xc6) => true,
            (1, 1, 0x60..=0x6d | 0x74..=0x76 | 0xd4 | 0xd5 | 0xd8..=0xdf | 0xe0 | 0xe3..=0xe5 | 0xe8..=0xef) => true,
            (1, 1, 0xf4..=0xf6 | 0xf8..=0xfe | 0x70) | (1, 2 | 3, 0x70) | (1, 0 | 1, 0xc2) => true,
            (2, 1, 0x00..=0x0b | 0x1c..=0x1e | 0x28 | 0x29 | 0x37..=0x40) => true,
            _ => false,
        }
    }
}
/// What only computes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Pure {
    /// The bits, of a float too; none above the width of the type.
    Const(Type, u64),
    Unary(Unary, Value),
    Binary(Binary, Value, Value),
    /// Gives a `Type::BOOL`.
    Compare(Compare, Value, Value),
    /// The second if the first is not 0, else the third.
    Select(Value, Value, Value),
    Convert(Convert, Type, Value),
    SlotAddress(Slot, i32),
    SymbolAddress(Symbol, i32),
    /// Of the copy that this thread has. A thread runs a body to its end, so it is the same all the time.
    ThreadAddress(Symbol),
    /// Its operands: the one that is named in the prefix, the one at the end, and a third one.
    Vector(VectorOp, [Option<Value>; 3]),
}
impl Pure {
    pub fn operands(&self) -> impl Iterator<Item = Value> {
        let l = match *self {
            Pure::Const(..) | Pure::SlotAddress(..) | Pure::SymbolAddress(..) | Pure::ThreadAddress(_) => [None; 3],
            Pure::Unary(_, a) | Pure::Convert(_, _, a) => [Some(a), None, None],
            Pure::Binary(_, a, b) | Pure::Compare(_, a, b) => [Some(a), Some(b), None],
            Pure::Select(a, b, c) => [Some(a), Some(b), Some(c)],
            Pure::Vector(_, l) => l,
        };
        l.into_iter().flatten()
    }
    #[must_use]
    pub fn map(self, mut f: impl FnMut(Value) -> Value) -> Pure {
        match self {
            Pure::Const(..) | Pure::SlotAddress(..) | Pure::SymbolAddress(..) | Pure::ThreadAddress(_) => self,
            Pure::Unary(o, a) => Pure::Unary(o, f(a)),
            Pure::Convert(o, t, a) => Pure::Convert(o, t, f(a)),
            Pure::Binary(o, a, b) => Pure::Binary(o, f(a), f(b)),
            Pure::Compare(o, a, b) => Pure::Compare(o, f(a), f(b)),
            Pure::Select(a, b, c) => Pure::Select(f(a), f(b), f(c)),
            Pure::Vector(o, l) => Pure::Vector(o, l.map(|v| v.map(&mut f))),
        }
    }
}

/// `offset` bytes behind the address `base`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub base: Value,
    pub offset: i32,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Atomic {
    Load,
    Store(Value),
    /// Writes it, and gives what was there.
    Swap(Value),
    /// The same with the sum.
    Add(Value),
    /// Writes the second if the first is there, and gives what was there.
    Exchange(Value, Value),
}
#[derive(Clone, PartialEq, Debug)]
pub enum Callee {
    Symbol(Symbol),
    Address(Value),
}
/// What has an effect, or may only be done where it stands.
#[derive(Clone, PartialEq, Debug)]
pub enum Effect {
    Load(Type, Place),
    Store(Place, Value),
    /// `bytes` of them; both are the same place, or do not overlap.
    Copy {
        to: Place,
        from: Place,
        bytes: u32,
    },
    Divide(Division, Value, Value),
    /// Nothing moves across it. For x86-64, where the strongest order costs no more than the others.
    Atomic(Type, Place, Atomic),
    /// From here on nobody knows what is in memory at this address, or whether somebody has kept it. No instruction.
    Hide(Value),
    Call {
        callee: Callee,
        arguments: Vec<Value>,
        /// Where the callee is to write a result that is too large for registers.
        room: Option<Value>,
        results: Vec<Type>,
        note: Option<Note>,
        /// If it panics, somebody reads what is in these, in the frame. Nobody else gets their addresses by that.
        seen: Vec<Slot>,
        /// It writes nothing that was there before it, but its result.
        is_quiet: bool,
    },
}
impl Effect {
    pub fn operands_mut(&mut self) -> Vec<&mut Value> {
        match self {
            Effect::Load(_, p) => vec![&mut p.base],
            Effect::Store(p, v) => vec![&mut p.base, v],
            Effect::Copy { to, from, .. } => vec![&mut to.base, &mut from.base],
            Effect::Divide(_, a, b) => vec![a, b],
            Effect::Hide(v) => vec![v],
            Effect::Atomic(_, p, o) => {
                let l = match o {
                    Atomic::Load => vec![],
                    Atomic::Store(v) | Atomic::Swap(v) | Atomic::Add(v) => vec![v],
                    Atomic::Exchange(old, new) => vec![old, new],
                };
                std::iter::once(&mut p.base).chain(l).collect()
            }
            Effect::Call { callee, arguments, room, .. } => {
                let target = match callee {
                    Callee::Address(v) => Some(v),
                    Callee::Symbol(_) => None,
                };
                target.into_iter().chain(arguments).chain(room).collect()
            }
        }
    }
    pub fn operands(&self) -> Vec<Value> {
        self.clone().operands_mut().into_iter().map(|v| *v).collect()
    }
    /// Can it go if nobody wants its result? A load can: that its address is good, the program has shown by coming here.
    pub fn is_idle(&self) -> bool {
        matches!(self, Effect::Load(..) | Effect::Divide(..))
    }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    pub effect: Effect,
    pub results: Vec<Value>,
}
/// Where a block goes on, and what the parameters there become.
#[derive(Clone, PartialEq, Debug)]
pub struct Edge {
    pub to: Block,
    pub arguments: Vec<Value>,
}
#[derive(Clone, PartialEq, Debug)]
pub enum End {
    Jump(Edge),
    /// The first if the value is not 0.
    Branch(Value, Edge, Edge),
    /// To the one with this number, or if there are not so many, to the last.
    Switch(Value, Vec<Edge>, Edge),
    Return(Vec<Value>),
    Trap(Trap),
    /// Nobody gets here.
    Unreachable,
}
impl End {
    pub fn edges(&self) -> impl Iterator<Item = &Edge> {
        let (l, a, b): (&[Edge], _, _) = match self {
            End::Jump(a) => (&[], Some(a), None),
            End::Branch(_, a, b) => (&[], Some(a), Some(b)),
            End::Switch(_, l, b) => (l, None, Some(b)),
            End::Return(_) | End::Trap(_) | End::Unreachable => (&[], None, None),
        };
        l.iter().chain(a).chain(b)
    }
    pub fn edges_mut(&mut self) -> impl Iterator<Item = &mut Edge> {
        let (l, a, b): (&mut [Edge], _, _) = match self {
            End::Jump(a) => (&mut [], Some(a), None),
            End::Branch(_, a, b) => (&mut [], Some(a), Some(b)),
            End::Switch(_, l, b) => (l, None, Some(b)),
            End::Return(_) | End::Trap(_) | End::Unreachable => (&mut [], None, None),
        };
        l.iter_mut().chain(a).chain(b)
    }
    /// All that it reads, what it passes on included.
    pub fn operands(&self) -> Vec<Value> {
        let own = match self {
            End::Branch(v, ..) | End::Switch(v, ..) => std::slice::from_ref(v),
            End::Return(l) => &l[..],
            End::Jump(_) | End::Trap(_) | End::Unreachable => &[],
        };
        own.iter().chain(self.edges().flat_map(|e| &e.arguments)).copied().collect()
    }
}
#[derive(Clone, Debug)]
pub struct BlockData {
    pub parameters: Vec<Value>,
    pub steps: Vec<Step>,
    pub end: End,
}
/// How a value is made.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Def {
    Pure(Pure),
    /// By whoever comes to this block.
    Parameter(Block),
    /// By a step of this block.
    Result(Block),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ValueData {
    pub ty: Type,
    pub def: Def,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SlotData {
    pub bytes: u32,
    pub align: u32,
    /// It is part of another one, from that byte on.
    pub lies: Option<(Slot, u32)>,
}
impl SlotData {
    pub fn new(bytes: u32, align: u32) -> Self {
        SlotData { bytes, align, lies: None }
    }
}

/// What is in memory at a symbol, and stays so.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Data {
    pub bytes: Vec<u8>,
    /// From, to: these are not known here, as they are addresses or were never set.
    pub holes: Vec<(u32, u32)>,
}
impl Data {
    /// The number of type `t` at `at`.
    pub fn number(&self, at: i64, t: Type) -> Option<u64> {
        let (from, to) = (u32::try_from(at).ok()?, u32::try_from(at + t.bytes() as i64).ok()?);
        if t.is_vector() || self.holes.iter().any(|h| h.0 < to && from < h.1) {
            return None;
        }
        let bytes = self.bytes.get(from as usize..to as usize)?;
        Some(bytes.iter().rev().fold(0, |n, b| n << 8 | *b as u64))
    }
}
/// What holds of the memory that a parameter leads to, as long as the fn runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Promise {
    #[default]
    None,
    /// `&mut`: nobody gets there but by an address that is made of this one.
    Alone,
    /// `&` to something without a cell: nobody writes to its first so many bytes, or `ALL` of it.
    Fixed(u32),
}
pub const ALL: u32 = u32::MAX;
/// The first block is the entry; its parameters are those of the fn, and nobody jumps there.
#[derive(Clone, Debug, Default)]
pub struct Func {
    pub blocks: Table<Block, BlockData>,
    pub values: Table<Value, ValueData>,
    pub slots: Table<Slot, SlotData>,
    /// The last parameter is the address for a result that is too large for registers.
    pub has_room: bool,
    pub data: HashMap<Symbol, Arc<Data>>,
    /// How it is called itself.
    pub own: Option<Symbol>,
    /// What is known of the memory that each parameter of the fn leads to. May be shorter than those.
    pub promises: Vec<Promise>,
    known: HashMap<Pure, Value>,
}
impl Func {
    pub fn entry(&self) -> Block {
        self.blocks.keys().next().expect("a body has a block")
    }
    pub fn block(&mut self) -> Block {
        self.blocks
            .push(BlockData { parameters: vec![], steps: vec![], end: End::Unreachable })
    }
    pub fn parameter(&mut self, block: Block, ty: Type) -> Value {
        let v = self.values.push(ValueData { ty, def: Def::Parameter(block) });
        self.blocks[block].parameters.push(v);
        v
    }
    pub fn type_of(&self, v: Value) -> Type {
        self.values[v].ty
    }
    /// The bits, if it is a constant.
    pub fn constant(&self, v: Value) -> Option<u64> {
        match self.values[v].def {
            Def::Pure(Pure::Const(_, bits)) => Some(bits),
            _ => None,
        }
    }
    /// The type that `p` gives.
    pub fn result_of(&self, p: &Pure) -> Type {
        match *p {
            Pure::Const(t, _) | Pure::Convert(_, t, _) => t,
            Pure::Unary(_, a) | Pure::Binary(_, a, _) | Pure::Select(_, a, _) => self.type_of(a),
            Pure::Compare(..) => Type::BOOL,
            Pure::Vector(o, _) => o.gives,
            Pure::SlotAddress(..) | Pure::SymbolAddress(..) | Pure::ThreadAddress(_) => Type::PTR,
        }
    }
    /// The value that `p` is, the same for the same `p`. As it stands: `values::Rewriter` looks for something simpler first.
    pub fn pure(&mut self, p: Pure) -> Value {
        if let Some(&v) = self.known.get(&p) {
            return v;
        }
        let v = self.values.push(ValueData { ty: self.result_of(&p), def: Def::Pure(p) });
        self.known.insert(p, v);
        v
    }
    pub fn number(&mut self, ty: Type, n: i64) -> Value {
        self.pure(Pure::Const(ty, n as u64 & ty.mask()))
    }
    /// Adds a step, and gives what it makes.
    pub fn step(&mut self, block: Block, effect: Effect) -> Vec<Value> {
        let types = match &effect {
            Effect::Load(t, _) => vec![*t],
            Effect::Divide(_, a, _) => vec![self.type_of(*a)],
            Effect::Call { results, .. } => results.clone(),
            Effect::Atomic(_, _, Atomic::Store(_)) => vec![],
            Effect::Atomic(t, ..) => vec![*t],
            Effect::Store(..) | Effect::Copy { .. } | Effect::Hide(_) => vec![],
        };
        let results: Vec<Value> = types
            .into_iter()
            .map(|ty| self.values.push(ValueData { ty, def: Def::Result(block) }))
            .collect();
        self.blocks[block].steps.push(Step { effect, results: results.clone() });
        results
    }
}
