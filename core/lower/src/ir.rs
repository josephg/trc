//! The form of the instructions, as `ir.rs` and `op.rs` of the compiler have it: `ir.rs` compares the two when it is
//! compiled, and `op.rs` in a test. What each word means is said there.

/// A type of the compiler, by its number. Only `Target` looks into it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Ty(pub u32);
impl Ty {
    pub const NONE: Ty = Ty(u32::MAX);
}

/// What an instruction reads: the result of an earlier one, a local, a number, an address.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ref(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Result,
    Local,
    /// A number of 29 bits, with its sign.
    Small,
    /// One of `Body::bigs`.
    Big,
    /// The address of a local in memory.
    Address,
    Object,
}

impl Ref {
    pub const NONE: Ref = Ref(u32::MAX);
    const fn new(kind: Kind, n: u32) -> Ref {
        Ref((kind as u32) << 29 | n)
    }
    pub fn result(inst: u32) -> Ref {
        Ref::new(Kind::Result, inst)
    }
    pub fn local(n: u32) -> Ref {
        Ref::new(Kind::Local, n)
    }
    pub fn address(local: u32) -> Ref {
        Ref::new(Kind::Address, local)
    }
    pub fn object(n: u32) -> Ref {
        Ref::new(Kind::Object, n)
    }
    pub fn big(n: u32) -> Ref {
        Ref::new(Kind::Big, n)
    }
    pub fn small(n: i64) -> Option<Ref> {
        (-(1 << 28)..1 << 28)
            .contains(&n)
            .then(|| Ref::new(Kind::Small, n as u32 & 0x1fff_ffff))
    }
    #[inline]
    pub fn kind(self) -> Kind {
        match self.0 >> 29 {
            0 => Kind::Result,
            1 => Kind::Local,
            2 => Kind::Small,
            3 => Kind::Big,
            4 => Kind::Address,
            _ => Kind::Object,
        }
    }
    #[inline]
    pub fn n(self) -> u32 {
        self.0 & 0x1fff_ffff
    }
}

macro_rules! ops {
    ($($op:ident $does:ident)*) => {
        /// In the order of the compiler's `op.rs`.
        #[allow(clippy::upper_case_acronyms)]
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Op { $($op),* }
        impl Op {
            pub const ALL: &[Op] = &[$(Op::$op),*];
            /// What `op.rs` says that it does besides giving a value.
            pub const DOES: &[&str] = &[$(stringify!($does)),*];
        }
    };
}
ops! {
    MUL Checks DIV Checks REM Checks ADD Checks SUB Checks SHL Checks SHR Checks
    AND Little XOR Little OR Little WMUL Little WADD Little WSUB Little
    EQ Little NE Little LT Little GT Little LE Little GE Little
    NEG Checks NOT Little WNEG Little CAST Little SET Sets LOAD Loads STORE Writes PADD Little FIELD Computes ELEM Little
    COPY Writes FILL Writes CHKIDX Checks CHKLE Checks CHKNE Checks CALL Calls CALLG Calls RET2 Says
    LABEL Leads JMP Leads BRT Leads BRF Leads RET Returns RETG Returns ISVAR Loads DISC Loads SETVAR Writes
    SIZEOF Computes ACONST Evaluates ACADDR Evaluates FNADDR Computes TRAP Stops NOP Says FCONST Computes
    UMULH Computes PICK Copies UN Computes ROR Computes BITS Computes
    ALOAD Syncs ASTORE Syncs AXCHG Syncs AADD Syncs AAND Syncs AOR Syncs AXOR Syncs AMAX Syncs AMIN Syncs
    ACAS Syncs FENCE Syncs HIDE Syncs INITP Early MOVEP Early VARP Early DROP Calls DSET Writes YIELD Early WHEN Says
    THREAD Computes
}
impl Op {
    #[inline]
    pub fn is_comparison(self) -> bool {
        matches!(self, Op::EQ | Op::NE | Op::LT | Op::GT | Op::LE | Op::GE)
    }
    pub fn negated(self) -> Op {
        match self {
            Op::EQ => Op::NE,
            Op::NE => Op::EQ,
            Op::LT => Op::GE,
            Op::GT => Op::LE,
            Op::LE => Op::GT,
            Op::GE => Op::LT,
            other => other,
        }
    }
    /// Is `ty` the type of its value, for those that this pass writes? Calls that the instance decides about and late
    /// constants are kept as integers.
    pub fn gives_its_type(self) -> bool {
        self as u8 <= Op::WSUB as u8 || matches!(self, Op::NEG | Op::NOT | Op::CAST | Op::LOAD | Op::CALL)
    }
    /// Is it an operator that panics if the result does not fit?
    #[inline]
    pub fn is_checked(self) -> bool {
        matches!(self, Op::MUL | Op::DIV | Op::REM | Op::ADD | Op::SUB | Op::SHL | Op::SHR)
    }
}

/// An `Op` as it lies in an instruction.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct OpByte(pub u8);
impl OpByte {
    #[inline]
    pub fn get(self) -> Op {
        Op::ALL[self.0 as usize]
    }
    #[inline]
    pub fn is(self, op: Op) -> bool {
        self.0 == op as u8
    }
}
impl From<Op> for OpByte {
    #[inline]
    fn from(op: Op) -> OpByte {
        OpByte(op as u8)
    }
}
impl std::fmt::Debug for OpByte {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.get().fmt(f)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Inst {
    pub op: OpByte,
    pub uses: u8,
    /// What it means depends on `op`: a `goes` where there is a value.
    pub x: u16,
    pub ty: Ty,
    pub a: u32,
    pub b: u32,
}
const _: () = assert!(size_of::<Inst>() == 16);

/// `Inst::x` of what gives a value: where that goes.
pub mod goes {
    pub const OPEN: u16 = 0;
    pub const LOCAL: u16 = 1 << 15;
    /// The branch right behind takes it.
    pub const BRANCH: u16 = 1 << 14;
    pub const MOST: u16 = BRANCH - 1;
    /// Into the register of this argument, the first is 0.
    pub const ARG: u16 = 1;
    /// Into the register of this local, if it has one.
    pub const NEAR: u16 = 16;
}
/// `Inst::x` of a `DROP`, and `Node::x`.
pub mod left {
    /// Unless what was called has done it.
    pub const OF_CALLEE: u16 = 1;
    /// `b` is the flag that decides.
    pub const IF_FLAG: u16 = 2;
    /// `extra[b..]` says it for each path.
    pub const PARTS: u16 = 4;
    /// It may be at an address that is not aligned.
    pub const UNALIGNED: u16 = 8;
    pub const DEAD: u32 = u32::MAX;
    pub const LIVE: u32 = u32::MAX - 1;
}
/// `Inst::x` of a `TRAP` where nobody gets to.
pub const NEVER: u16 = 1;
/// `Inst::x` of a `FILL` with what is at an address.
pub const FROM_ADDRESS: u16 = 1;
/// `Inst::a` of an `FNADDR`: not the address of a fn, but of the table that the first type of `b`, a tuple, has for the
/// second.
pub const TABLE: u32 = 1;
/// The largest offset in a `STORE`.
pub const FAR: u32 = u16::MAX as u32;

/// What a `NOP` says to the interpreter of constants, in `Inst::x`.
pub mod note {
    pub const WITHIN: u16 = 3;
    pub const UNWRITABLE: u16 = 4;
}
/// Flags of a local.
pub mod local {
    /// It lies in memory.
    pub const MEMORY: u8 = 1;
    /// A drop flag.
    pub const DROP_FLAG: u8 = 8;
    /// For the interpreter: it has a name, so it is gone at the end of a constant.
    pub const NAMED: u8 = 16;
    /// The address of an argument that is the callee's.
    pub const OWNED: u8 = 32;
    /// `Local::starts`
    pub const OFF: u8 = 1;
    pub const ON: u8 = 2;
    pub const TO_THE_END: u32 = u32::MAX;
}
#[derive(Clone, Copy, Debug)]
pub struct Local {
    pub ty: Ty,
    pub start: u32,
    pub end: u32,
    pub weight: u32,
    pub call_s: u32,
    pub call_e: u32,
    pub last_mod: u32,
    pub loopid: u32,
    pub depth: u8,
    pub flags: u8,
    pub starts: u8,
    /// Values that were read from it and wait to be used: only this pass looks at it.
    pub held: u8,
}

/// In the first word of a call: the result is expected at an address whatever its class.
pub const RESULT_AT_ADDRESS: u32 = 1 << 31;
/// In the same word: the callee is a C fn.
pub const FOREIGN: u32 = 1 << 30;
/// `CALL`: the callee is one of `Body::gcalls`.
pub const GENERIC: u32 = 1 << 29;
/// How a parameter reaches its local, in the top bits of `Body::params`.
pub mod param {
    pub const LOW: u32 = 1 << 30;
    pub const HIGH: u32 = 2 << 30;
    pub const BY_INSTANCE: u32 = 3 << 30;
    /// The last one of a variadic C fn: what its prologue leaves for the arguments behind the parameters.
    pub const REST: u32 = 2 << 30;
}

#[derive(Clone, Copy, Debug)]
pub struct Loop {
    pub start: u32,
    pub end: u32,
    pub calls: u32,
}
/// A value whose parts are dropped one by one: field `field` of `parent`.
#[derive(Clone, Copy, Debug)]
pub struct Path {
    pub parent: u32,
    pub field: u32,
    pub ty: Ty,
}
/// What message a panic of instruction `inst` has, and the token whose place it tells.
#[derive(Clone, Copy, Debug)]
pub struct Told {
    pub inst: u32,
    pub token: u32,
    pub kind: u32,
}
/// As in `places::pn`.
pub mod told {
    pub const OPERATOR: u32 = 0;
    pub const ADD: u32 = 1;
    pub const SUB: u32 = 2;
    pub const MULTIPLY: u32 = 3;
    pub const NEGATE: u32 = 4;
    pub const SHIFT_LEFT: u32 = 5;
    pub const SHIFT_RIGHT: u32 = 6;
    pub const DIVIDE_BY_ZERO: u32 = 9;
    pub const REMAINDER_BY_ZERO: u32 = 10;
    pub const INDEX: u32 = 12;
    pub const NULL: u32 = 20;
    pub const NULL_LENT: u32 = 21;
    pub const MISALIGNED: u32 = 22;
    pub const NO_VARIANT: u32 = 23;
    /// No panic: a fn with `#[track_caller]` is called; or it may be one.
    pub const CALL: u32 = 24;
    pub const MAYBE_CALL: u32 = 25;
}
/// What a panic drops, then what `up` says. `x` and `b` as in a `DROP`; or `FROM`: this value goes to the place of the
/// next one, `TO`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Node {
    pub ty: Ty,
    pub at: Ref,
    pub offset: u32,
    pub x: u32,
    pub b: u32,
    pub up: u32,
}
impl Node {
    /// The first of a run of values, which is gone where it came out. `at` of the next one, `TO`, is how many there
    /// are with it.
    pub const REST: u32 = 32;
    pub const FROM: u32 = 64;
    pub const TO: u32 = 128;
}
pub const NONE: u32 = u32::MAX;

/// How whoever wants the instructions keeps them: these are written in that form at once, so that nobody has to copy
/// them. Both types have the same words as those here, so to turn one into the other takes nothing.
pub trait Shape {
    type Inst: Copy + From<Inst> + Into<Inst>;
    type Local: Copy + From<Local> + Into<Local>;
}
/// As they are here.
pub struct Plain;
impl Shape for Plain {
    type Inst = Inst;
    type Local = Local;
}

/// The instructions of a fn or closure, and what goes with them.
pub struct Body<S: Shape> {
    pub insts: Vec<S::Inst>,
    pub extra: Vec<u32>,
    pub locals: Vec<S::Local>,
    /// How many jumps lead to each label. The first is none.
    pub labels: Vec<u32>,
    /// The first is none.
    pub loops: Vec<Loop>,
    pub bigs: Vec<i64>,
    pub params: Vec<u32>,
    /// Values in locals whose number has no room in the instruction.
    pub far: Vec<(u32, u32)>,
    /// Generic callees: which, and their arguments in `gargs`.
    pub gcalls: Vec<(u32, u32, u32)>,
    pub gargs: Vec<Ty>,
    pub told: Vec<Told>,
    /// From which instruction on the code comes from which token, if `Wanted::notes_lines`.
    pub lines: Vec<(u32, u32)>,
    pub due: Vec<(u32, u32)>,
    pub nodes: Vec<Node>,
    pub paths: Vec<Path>,
    /// The local that says where the result goes, or `Ref::NONE`.
    pub result_at: Option<Ref>,
    pub ret: Ty,
    pub calls: u32,
    pub drops: u32,
    pub most_args: u32,
    /// Locals do not stand in the order in which they begin.
    pub unsorted: bool,
}
impl<S: Shape> Default for Body<S> {
    fn default() -> Self {
        Body {
            insts: Vec::new(),
            extra: Vec::new(),
            locals: Vec::new(),
            labels: Vec::new(),
            loops: Vec::new(),
            bigs: Vec::new(),
            params: Vec::new(),
            far: Vec::new(),
            gcalls: Vec::new(),
            gargs: Vec::new(),
            told: Vec::new(),
            lines: Vec::new(),
            due: Vec::new(),
            nodes: Vec::new(),
            paths: Vec::new(),
            result_at: None,
            ret: Ty::NONE,
            calls: 0,
            drops: 0,
            most_args: 0,
            unsorted: false,
        }
    }
}
impl<S: Shape> Body<S> {
    #[inline]
    pub fn inst(&self, n: u32) -> Inst {
        self.insts[n as usize].into()
    }
    /// Changes instruction `n`.
    #[inline]
    pub fn at_inst<X>(&mut self, n: u32, change: impl FnOnce(&mut Inst) -> X) -> X {
        let place = &mut self.insts[n as usize];
        let mut inst: Inst = (*place).into();
        let result = change(&mut inst);
        *place = inst.into();
        result
    }
    /// Changes local `n`.
    #[inline]
    pub fn at_local<X>(&mut self, n: u32, change: impl FnOnce(&mut Local) -> X) -> X {
        let place = &mut self.locals[n as usize];
        let mut local: Local = (*place).into();
        let result = change(&mut local);
        *place = local.into();
        result
    }
    /// As new, but the lists keep their memory.
    pub(crate) fn clear(&mut self) {
        let Body {
            insts,
            extra,
            locals,
            labels,
            loops,
            bigs,
            params,
            far,
            gcalls,
            gargs,
            told,
            lines,
            due,
            nodes,
            paths,
            result_at,
            ret,
            calls,
            drops,
            most_args,
            unsorted,
        } = self;
        insts.clear();
        extra.clear();
        locals.clear();
        labels.clear();
        loops.clear();
        bigs.clear();
        params.clear();
        far.clear();
        gcalls.clear();
        gargs.clear();
        told.clear();
        lines.clear();
        due.clear();
        nodes.clear();
        paths.clear();
        (*result_at, *ret, *calls, *drops, *most_args, *unsorted) = (None, Ty::NONE, 0, 0, 0, false);
        labels.push(0);
        loops.push(Loop { start: 0, end: 0, calls: 0 });
    }
}
