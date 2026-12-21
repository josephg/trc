//! The intermediate representation: a linear list of instructions per fn, operating on memory.
//! Every local and temporary has a frame slot; frame offsets are assigned during lowering.
use crate::types::Scalar;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Base {
    /// The frame of the current fn.
    Frame,
    /// Through the pointer stored at this frame offset.
    Ptr(u32),
    /// Read-only data, `static mut` data.
    Rodata,
    Data,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mem {
    pub base: Base,
    pub off: u32,
}
impl Mem {
    pub fn frame(off: u32) -> Mem {
        Mem { base: Base::Frame, off }
    }
    pub fn add(self, n: u32) -> Mem {
        Mem { base: self.base, off: self.off + n }
    }
}
/// A scalar operand. Immediates are normalised to their type.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opd {
    Imm(i64),
    Mem(Mem),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Add, Sub, Mul, Div, Rem, And, Or, Xor,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cc {
    Eq, Ne, Lt, Le, Gt, Ge,
}
impl Cc {
    pub fn negate(self) -> Cc {
        match self {
            Cc::Eq => Cc::Ne,
            Cc::Ne => Cc::Eq,
            Cc::Lt => Cc::Ge,
            Cc::Ge => Cc::Lt,
            Cc::Gt => Cc::Le,
            Cc::Le => Cc::Gt,
        }
    }
}

/// Why a panic happened; packed with the source position into the argument of the panic routine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Reason {
    Overflow, DivZero, Shift, Bounds, Slice,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Site(pub u32);
impl Site {
    pub fn new(reason: Reason, pos: u32) -> Site {
        Site(pos << 3 | reason as u32)
    }
}

pub type Label = u32;

#[derive(Clone, Copy, Debug)]
pub enum Callee {
    Fn(u32),
    /// Index into the program's import list.
    Extern(u32),
}
/// An argument: a scalar, or an aggregate of the given size in memory. Aggregates of up to 16 bytes are read
/// in units of 8, so they are in the frame unless their size is a multiple of 8.
#[derive(Clone, Copy, Debug)]
pub enum Arg {
    Scalar(Opd, Scalar),
    Agg(Mem, u32),
}

#[derive(Clone, Copy, Debug)]
pub enum Inst {
    /// Loads as `from`, stores as `to`: copies and integer conversions.
    Mov { dst: Mem, src: Opd, from: Scalar, to: Scalar },
    Copy { dst: Mem, src: Mem, size: u32 },
    /// Repeats the first `elem` bytes at `dst` `count` times in total.
    Repeat { dst: Mem, elem: u32, count: u32 },
    Zero { dst: Mem, size: u32 },
    Lea { dst: Mem, src: Mem },
    /// Panics on overflow if there is a site.
    Bin { op: Op, ty: Scalar, dst: Mem, a: Opd, b: Opd, site: Option<Site> },
    Shift { left: bool, ty: Scalar, dst: Mem, a: Opd, b: Opd, amount: Scalar, site: Site },
    Not { ty: Scalar, dst: Mem, a: Opd },
    Cmp { cc: Cc, ty: Scalar, dst: Mem, a: Opd, b: Opd },
    /// `dst = base + index * scale`
    PtrAdd { dst: Mem, base: Opd, index: Opd, scale: u32 },
    PanicIf { cc: Cc, ty: Scalar, a: Opd, b: Opd, site: Site },
    BranchIf { cc: Cc, ty: Scalar, a: Opd, b: Opd, target: Label },
    Jump(Label),
    Label(Label),
    /// Arguments are a range of `IrFn::args`. A result of more than 16 bytes is written by the callee.
    Call { callee: Callee, args: (u32, u32), dst: Mem, size: u32 },
    Ret,
    /// Not reachable in a valid program.
    Trap,
}

/// One lowered fn; reused as a buffer.
#[derive(Default)]
pub struct IrFn {
    pub insts: Vec<Inst>,
    pub args: Vec<Arg>,
    /// Frame offset and size of each parameter that has a size.
    pub params: Vec<(u32, u32)>,
    /// Frame offset of the result, or of the pointer to it if larger than 16 bytes.
    pub ret: (u32, u32),
    pub frame_size: u32,
    pub labels: u32,
}

/// Initialised data with pointers in it.
#[derive(Default)]
pub struct DataSection {
    pub bytes: Vec<u8>,
    /// (offset of the pointer, offset in rodata it points to), in arbitrary order.
    pub relocs: Vec<(u32, u32)>,
    /// Extra zero bytes after `bytes`.
    pub zeroed: u32,
}
