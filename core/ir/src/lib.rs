//! The instructions of a body, 16 bytes each. Operands are numbers with a kind, so locals, constants and addresses need
//! no instructions of their own.
pub mod op;

use derust_traits::erased::{t, Ty};
pub use op::{Op, OpByte};

/// Kinds of messages. Up to `EXPLICIT` they are in `TEXTS`, from `INDEX` on with operands.
pub mod pn {
    /// By the operator.
    pub const OP: u32 = 0;
    pub const ADD: u32 = 1;
    pub const SUB: u32 = 2;
    pub const MUL: u32 = 3;
    pub const NEG: u32 = 4;
    pub const SHL: u32 = 5;
    pub const SHR: u32 = 6;
    /// `ZERO` more: by zero.
    pub const DIV: u32 = 7;
    pub const REM: u32 = 8;
    pub const ZERO: u32 = 2;
    pub const EXPLICIT: u32 = 11;
    pub const INDEX: u32 = 12;
    pub const ORDER: u32 = 15;
    /// The text stands there: all of it | what `assert!` was given.
    pub const TEXT: u32 = 18;
    pub const COND: u32 = 19;
    /// See `ubchk.rs`: these end the program, and nobody can catch them. The operands of `ALIGN` are the address,
    /// rotated right by the lowest bits, which have to be 0, and 1 less, which makes the largest number of null; and
    /// the largest that it may be: this is even, or 1 more and odd if it was to be a reference.
    pub const NULL: u32 = 20;
    pub const NULLREF: u32 = 21;
    pub const ALIGN: u32 = 22;
    pub const ENUM: u32 = 23;
    /// No panic: a call of a fn with `#[track_caller]`, whose panics tell this place.
    pub const CALL: u32 = 24;
    /// The same if that is what the fn turns out to be: it is known by its trait. Not in the table.
    pub const MAY: u32 = 25;
    /// In place of a type: the operand is told in hexadecimal | those of `ALIGN`.
    pub const HEX: u32 = 64;
    pub const ROT: u32 = 65;
}
/// With a kind: although the fn has `#[track_caller]`, this tells its own place and not that of its caller, as it is
/// from a fn without that was taken in.
pub const HERE: u32 = 1 << 8;
pub type Ref = u32;
pub const NOREF: Ref = u32::MAX;
pub const TMP: u32 = 0;
pub const LOC: u32 = 1;
pub const IMM: u32 = 2;
pub const BIG: u32 = 3;
pub const ADDR: u32 = 4;
pub const OBJ: u32 = 5;
#[inline]
pub fn rk(r: Ref) -> u32 {
    r >> 29
}
#[inline]
pub fn ri(r: Ref) -> usize {
    (r & 0x1fff_ffff) as usize
}
#[inline]
pub fn mk(k: u32, i: u32) -> Ref {
    k << 29 | i
}

/// What `UN` does. In the order of `glob::intr`, from `CTPOP` on.
pub mod un {
    pub const CTPOP: u32 = 0;
    pub const CLZ: u32 = 1;
    pub const CTZ: u32 = 2;
    pub const BSWAP: u32 = 3;
    pub const BITREV: u32 = 4;
    pub const SQRT: u32 = 5;
    pub const ABS: u32 = 6;
    pub const FLOOR: u32 = 7;
    pub const CEIL: u32 = 8;
    pub const TRUNC: u32 = 9;
    pub const RINT: u32 = 10;
    pub const ROUND: u32 = 11;
}
/// `Inst::x` of a `DROP`, and `Node::x`.
pub mod left {
    /// Unless `ty` is a closure that is only `FnOnce`, whose call has done it.
    pub const OF_CALLEE: u16 = 1;
    /// `b` is the flag that decides.
    pub const IF_FLAG: u16 = 2;
    /// `extra[b..]` says what is left: a count, then per path, parents first, the path and `ST_*` or a flag local.
    pub const PARTS: u16 = 4;
    /// It may be at an address that is not aligned.
    pub const UNALIGNED: u16 = 8;
}
pub const ST_DEAD: u32 = u32::MAX;
pub const ST_LIVE: u32 = u32::MAX - 1;
/// What a `NOP` tells those that look for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Note {
    Nothing,
    /// Here begins a branch that is not taken, in a generic body. Constants named in it must have a value all the same.
    DeadBranch,
    /// In such a branch a value of the type of the `NOP` is dropped.
    DeadDrop,
    /// For `ceval`: `a` plus `b` elements of type `ty` must stay in the object.
    Within,
    /// For `ceval`: nobody may write through the pointer that `a`, a `TMP`, is from here on.
    Unwritable,
}
/// Why a `TRAP` is there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Trap {
    Stop,
    /// Nothing gets here.
    Never,
    /// A value of a type without values would be read.
    NoValue,
}
/// Whether a `SET` behind a `WHEN` happens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum OnlyIf {
    /// It is behind none.
    Always,
    True,
    False,
}
/// What an instruction has besides its operands. What it means depends on `op`, so it is made and read only by fns
/// that say which meaning they want.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
#[repr(transparent)]
pub struct Mode(u16);
impl Mode {
    pub const NONE: Mode = Mode(0);
    /// For a `COPY` of 16 bytes: in one piece, either a vector or `memmove`.
    pub const WHOLE: Mode = Mode(1);
    /// For a `FILL`: the value is the address of one.
    pub const FROM_ADDRESS: Mode = Mode(1);
    pub const UNALIGNED: Mode = Mode(left::UNALIGNED);
    /// As `core/lower` has it.
    #[inline(always)]
    pub const fn of_bits(bits: u16) -> Mode {
        Mode(bits)
    }
    #[inline(always)]
    pub const fn bits(self) -> u16 {
        self.0
    }
    /// For a `STORE` or `SETVAR` at so many bytes behind its address: whoever makes one adds what is more to that.
    #[inline(always)]
    #[track_caller]
    pub fn at_offset(n: u32) -> Mode {
        assert!(n <= Inst::FAR, "an offset of {n} does not fit in an instruction");
        Mode(n as u16)
    }
    /// For a `DSET`: what the flags become.
    pub fn flag(on: bool) -> Mode {
        Mode(on.into())
    }
}
impl From<Note> for Mode {
    fn from(x: Note) -> Mode {
        Mode(x as u16)
    }
}
impl From<Trap> for Mode {
    fn from(x: Trap) -> Mode {
        Mode(x as u16)
    }
}
impl From<OnlyIf> for Mode {
    fn from(x: OnlyIf) -> Mode {
        Mode(x as u16)
    }
}
derust_rows::plain_keys! {
    Mode: u16;
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Inst {
    /// Ask `op()`.
    pub op: OpByte,
    pub uses: u8,
    pub x: Mode,
    pub ty: Ty,
    pub a: u32,
    pub b: u32,
}
/// What a `DROP` or a `Node` drops of its value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Left {
    /// All of it.
    All,
    /// All, if this flag, a local, is set.
    IfFlag(u32),
    /// Some parts: `parts_left` at this place of `extra`.
    Parts(u32),
}
impl Left {
    fn of(x: u32, b: u32) -> Left {
        if x & left::PARTS as u32 != 0 {
            Left::Parts(b)
        } else if x & left::IF_FLAG as u32 != 0 {
            Left::IfFlag(b)
        } else {
            Left::All
        }
    }
}
/// The paths of which something is left, parents first, each with `ST_*` or its flag.
pub fn parts_left(extra: &[u32], at: u32) -> Vec<(u32, u32)> {
    let at = at as usize;
    extra[at + 1..][..2 * extra[at] as usize]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| (c[0], c[1]))
        .collect()
}
/// Where the value of an instruction goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goes {
    /// Nobody has said.
    Open,
    /// Nowhere: the branch right after this comparison (or `ISVAR`) takes it.
    Branch,
    /// If that is free, into the register for this argument, the first is 0.
    Arg(u32),
    /// If that has a register, into the one of this local, which gets the value next.
    Near(u32),
    /// It is needed after its register is: it lives in this local.
    Local(u32),
    /// The same, for a number that is too large for `Inst`: `bigcross` has it.
    FarLocal,
}
/// How `Inst::x` says that.
/// `Inst::x` of what gives a value: where that goes.
pub mod goes {
    pub const LOCAL: u16 = 1 << 15;
    pub const BRANCH: u16 = 1 << 14;
    /// For one behind these there is no room.
    pub const MOST: u16 = BRANCH - 1;
    pub const ARG: u16 = 1;
    pub const NEAR: u16 = 16;
}
impl Inst {
    /// Nothing.
    pub const NOP: Inst = Inst { op: OpByte::of(op::NOP), uses: 0, x: Mode::NONE, ty: t::UNIT, a: 0, b: 0 };
    pub const fn new(op: Op, ty: Ty, a: u32, b: u32) -> Inst {
        Inst { op: OpByte::of(op), uses: 0, x: Mode::NONE, ty, a, b }
    }
    /// What it is.
    #[inline(always)]
    pub fn op(&self) -> Op {
        self.op.get()
    }
    /// What this `NOP` says.
    pub fn note(&self) -> Note {
        debug_assert!(self.op() == op::NOP);
        match self.x.0 {
            1 => Note::DeadBranch,
            2 => Note::DeadDrop,
            3 => Note::Within,
            4 => Note::Unwritable,
            _ => Note::Nothing,
        }
    }
    pub fn trap(&self) -> Trap {
        debug_assert!(self.op() == op::TRAP);
        match self.x.0 {
            1 => Trap::Never,
            2 => Trap::NoValue,
            _ => Trap::Stop,
        }
    }
    /// Is it a `TRAP` that nothing gets to?
    pub fn is_never(&self) -> bool {
        self.op() == op::TRAP && self.trap() == Trap::Never
    }
    /// When this `SET` happens.
    pub fn only_if(&self) -> OnlyIf {
        debug_assert!(self.op() == op::SET);
        match self.x.0 {
            1 => OnlyIf::True,
            2 => OnlyIf::False,
            _ => OnlyIf::Always,
        }
    }
    /// Is it a `SET` that a `WHEN` is about?
    pub fn is_arm(&self) -> bool {
        self.op() == op::SET && self.only_if() != OnlyIf::Always
    }
    /// What this `DSET` makes of its flags.
    pub fn flag_value(&self) -> bool {
        debug_assert!(self.op() == op::DSET);
        self.x.0 != 0
    }
    /// See `Mode::WHOLE`.
    pub fn is_whole(&self) -> bool {
        debug_assert!(self.op() == op::COPY);
        self.x == Mode::WHOLE
    }
    /// See `Mode::FROM_ADDRESS`.
    pub fn is_from_address(&self) -> bool {
        debug_assert!(self.op() == op::FILL);
        self.x == Mode::FROM_ADDRESS
    }
    /// The same `DROP`, but whatever was called: it is known that it has to be dropped.
    pub fn without_callee(&self) -> Mode {
        Mode(self.drop_bits() & !left::OF_CALLEE)
    }
    /// The largest offset.
    pub const FAR: u32 = u16::MAX as u32;
    /// So many bytes behind its address a `STORE` or `SETVAR` writes.
    #[inline(always)]
    pub fn offset(&self) -> u32 {
        debug_assert!(matches!(self.op(), op::STORE | op::SETVAR), "op {:?} has no offset", self.op());
        self.x.0 as u32
    }
    fn drop_bits(&self) -> u16 {
        debug_assert!(self.op() == op::DROP, "op {:?} drops nothing", self.op());
        self.x.0
    }
    /// What this `DROP` drops. Before `elab` always `All`, and then `b` is a path.
    pub fn left(&self) -> Left {
        Left::of(self.drop_bits() as u32, self.b)
    }
    /// This `DROP` is of what was called, which a closure that is only `FnOnce` has done itself.
    pub fn is_of_callee(&self) -> bool {
        self.drop_bits() & left::OF_CALLEE != 0
    }
    /// The value of this `DROP` may be at an address that is not aligned.
    pub fn may_be_unaligned(&self) -> bool {
        self.drop_bits() & left::UNALIGNED != 0
    }
    /// Does `x` say something else than where a value goes?
    #[inline(always)]
    fn has_own_x(&self) -> bool {
        use op::*;
        matches!(self.op(), STORE | SETVAR | DROP | NOP | TRAP | COPY | FILL | SET | DSET)
    }
    /// Where its value goes. What gives none is `Open`.
    #[inline]
    pub fn goes(&self) -> Goes {
        if self.x == Mode::NONE || self.has_own_x() {
            return Goes::Open;
        }
        let n = self.x.0 & goes::MOST;
        if self.x.0 & goes::LOCAL != 0 {
            if n == goes::MOST {
                Goes::FarLocal
            } else {
                Goes::Local(n as u32)
            }
        } else if self.x.0 == goes::BRANCH {
            Goes::Branch
        } else if n < goes::NEAR {
            Goes::Arg((n - goes::ARG) as u32)
        } else {
            Goes::Near((n - goes::NEAR) as u32)
        }
    }
    pub fn set_goes(&mut self, to: Goes) {
        let small = |n: u32, below: u16| u16::try_from(n).ok().filter(|n| *n < below);
        debug_assert!(!self.has_own_x(), "op {:?} gives no value", self.op());
        self.x = Mode(match to {
            Goes::Open => 0,
            Goes::Branch => goes::BRANCH,
            Goes::Arg(n) => goes::ARG + small(n, goes::NEAR - goes::ARG).expect("no register for that argument"),
            Goes::Near(l) => goes::NEAR + small(l, goes::MOST - goes::NEAR).expect("`can_go_near` says no"),
            Goes::Local(l) => goes::LOCAL | small(l, goes::MOST).unwrap_or(goes::MOST),
            Goes::FarLocal => goes::LOCAL | goes::MOST,
        });
    }
    /// Can `Goes::Near` name local `l`?
    #[inline]
    pub fn can_go_near(l: u32) -> bool {
        l < (goes::MOST - goes::NEAR) as u32
    }
    /// Does its value live in a local?
    #[inline(always)]
    pub fn crosses(&self) -> bool {
        self.x.0 & goes::LOCAL != 0 && !self.has_own_x()
    }
    /// That local. It is instruction `i`, `far`: see `Goes::FarLocal`.
    #[inline]
    pub fn crossing_local(&self, i: usize, far: &[(u32, u32)]) -> Option<u32> {
        match self.goes() {
            Goes::Local(l) => Some(l),
            Goes::FarLocal => far.binary_search_by_key(&(i as u32), |c| c.0).ok().map(|at| far[at].1),
            _ => None,
        }
    }
    /// It lives in local `l` from now on.
    pub fn cross(&mut self, i: u32, l: u32, far: &mut Vec<(u32, u32)>) {
        self.set_goes(Goes::Local(l));
        if self.goes() == Goes::FarLocal {
            // In the order of the instructions. Hardly any comes much later than those behind it.
            far.insert(far.partition_point(|c| c.0 < i), (i, l));
        }
    }
}
/// The instruction that wrote to the local in memory whose address is `place`, if it is one of the last few in
/// `before`, with only such behind it as surely write elsewhere: no label, no call, no write through a pointer.
pub fn writer_before<'a>(before: &'a [Inst], extra: &[u32], place: Ref) -> Option<&'a Inst> {
    const NEAR: usize = 16;
    let target = |i: &Inst| match i.op() {
        op::STORE => Some(i.a),
        op::COPY => Some(extra[i.a as usize]),
        _ => None,
    };
    let elsewhere = |i: &&Inst| match target(i) {
        Some(t) => rk(t) == ADDR && t != place,
        None => matches!(i.op(), op::NOP | op::ACADDR),
    };
    before
        .iter()
        .rev()
        .take(NEAR)
        .find(|i| !elsewhere(i))
        .filter(|i| target(i) == Some(place))
}

pub const MEM: u8 = 1; // must live in memory (aggregate or address taken)
                       // was read, then used after a store or call
pub const PAIR: u8 = 2; // the following local must be adjacent in memory
pub const NAMED: u8 = 16; // in a constant: has a name, so it is gone when the constant has its value
                          // in a constant: a temporary that nothing extends. It is gone then too if it has a cell in it
                          // or, with `NAMED`, in any case, unless it is of size 0
pub const BRIEF: u8 = 64;
// drop flag of a value of type `ty`: nothing at all if that needs no drop. Without a type it is there in any case. See
// `Local::starts`
pub const DFLAG: u8 = 8;
pub const OWNED: u8 = 32; // the address of an argument, which is the callee's
/// How a drop flag is at the beginning of the body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Starts(u8);
impl Starts {
    /// Nobody asks before something has set it. The same for what is no flag.
    pub const UNASKED: Starts = Starts(0);
    pub const OFF: Starts = Starts(1);
    pub const ON: Starts = Starts(2);
    /// As `core/lower` has it.
    pub const fn of_bits(bits: u8) -> Starts {
        Starts(bits)
    }
    pub const fn bits(self) -> u8 {
        self.0
    }
}
derust_rows::plain_keys! {
    Starts: u8;
}
/// `Local::end` of one that is there until the end, as all that must live in memory.
pub const TO_THE_END: u32 = u32::MAX;
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Local {
    pub ty: Ty,
    pub start: u32,
    pub end: u32,
    pub weight: u32,
    pub call_s: u32,
    pub call_e: u32,
    pub last_mod: u32,
    pub loopid: u32,
    /// In how many loops it is.
    pub depth: u8,
    pub flags: u8,
    /// Of a `DFLAG`.
    pub starts: Starts,
    /// Values that were read from it and wait to be used: only `core/lower` looks at it while it writes, else 0.
    pub held: u8,
}
/// Flag in `CALLG`'s nargs: the result has parameter type and is expected at `sret` whatever its class.
pub const GRET: u32 = 1 << 31;
/// There too: the callee is a certain `extern "C"` fn. `NARGS`: the number itself.
pub const CCALL: u32 = 1 << 30;
/// A constant calls the next one of `gcalls` instead, see `Fx::choice`.
pub const CHOICE: u32 = 1 << 23;
pub const NARGS: u32 = CHOICE - 1;
/// There too: an intrinsic for which `Emit::simd` may have code.
pub const SIMDC: u32 = 1 << 29;
/// `b` of a `COPY` or `FILL`: a pointer of the program leads past the end of a local. `transmute_copy` and the like
/// have such branches for values of other sizes, which are never taken. Only the verifier looks at it: what the
/// compiler copies by itself has to fit.
pub const PAST: u32 = 1;
/// Five bits from here on, on x86-64: which vector instructions the fn may use that calls an intrinsic. See
/// `Fx::level`.
pub const LEVEL: u32 = 24;
pub const TUPLE: u32 = u32::MAX;
/// `CALL`: the callee is generic, see `Body::gcalls`.
pub const GENF: u32 = 1 << 29;
/// `Body::params`: a value that travels as the instance says, kept in memory local `p & !PARAMT`.
pub const PARAMT: u32 = 3 << 30;
/// `Body::params` after instantiation, or where it is known before: how incoming register `i` reaches the local (top 2
/// bits). The body before says `PARAMT` instead of `PM_PTR`. `REST`: the last one of a variadic C fn, for what comes
/// behind its parameters.
pub const REST: u32 = 2 << 30;
pub const PM_REG: u32 = 0;
pub const PM_LO: u32 = 1;
pub const PM_HI: u32 = 2;
pub const PM_PTR: u32 = 3;
#[derive(Clone, Copy)]
pub struct LoopRange {
    pub start: u32,
    pub end: u32,
    pub calls: u32,
}
pub const NOWAY: u32 = 1 << 31;
#[derive(Clone, Copy)]
pub struct Lab {
    /// With `NOWAY`: behind the last arm of a `match`, where no value gets to.
    pub refs: u32,
}

/// A value whose moves are tracked: a variable or temporary, or field `fld` (numbered as in `FIELD`) of `par`.
#[derive(Clone, Copy)]
pub struct Path {
    pub par: u32,
    pub fld: u32,
    pub ty: Ty,
}

/// What message a panic of instruction `i` has (`crate::places::k`), and the token whose place it tells.
#[derive(Clone, Copy)]
pub struct At {
    pub i: u32,
    pub tok: u32,
    pub kind: u32,
}
impl At {
    pub fn what(&self) -> u32 {
        self.kind & !HERE
    }
    pub fn here(&self) -> bool {
        self.kind & HERE != 0
    }
}

/// Something to do when a panic goes through a call: drop the value of type `ty` at `p + off`, then what `up` says.
/// `x`: 0 or `left::IF_FLAG` or `left::PARTS`, with `b` as in `DROP` (before `elab` its path); or `left::OF_CALLEE`; or `N_FROM`: this
/// value goes to the place of the next one, `N_TO`, whose path is `b`; or `N_REST`: the first of a run of which this
/// one drops, where it came out, is gone; `p` of the next one, `N_TO`, is how many there are with it. In a coroutine
/// with these besides: `N_ENV`: the value is at `off` in field `x >> 16` of it (local 0 points to it), or that field
/// says where, with `N_VIA`. `N_STATE`, always the last: that field, its state, becomes `PANICKED`.
#[derive(Clone, Copy, PartialEq)]
pub struct Node {
    pub ty: Ty,
    pub p: Ref,
    pub off: u32,
    pub x: u32,
    pub b: u32,
    pub up: u32,
}
impl Node {
    pub fn is_of_callee(&self) -> bool {
        self.x == left::OF_CALLEE as u32
    }
    /// `x` without what says that.
    pub fn other_bits(&self) -> u32 {
        self.x & !(left::OF_CALLEE as u32 | N_AT)
    }
    /// What is dropped of the value, if this is a drop.
    pub fn left(&self) -> Left {
        Left::of(self.x, self.b)
    }
}
pub const N_REST: u32 = 32;
pub const N_FROM: u32 = 64;
pub const N_TO: u32 = 128;
pub const N_ENV: u32 = 256;
pub const N_VIA: u32 = 512;
pub const N_STATE: u32 = 1024;
/// Made by `inline.rs`: local `p` holds the address, to which `off` is added.
pub const N_AT: u32 = 2048;
derust_rows::plain! {
    Inst { op uses x ty a b }
    Local { ty start end weight call_s call_e last_mod loopid depth flags starts held }
    LoopRange { start end calls }
    Lab { refs }
    Path { par fld ty }
    At { i tok kind }
    Node { ty p off x b up }
}
