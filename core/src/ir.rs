//! Per-function linear IR. 16-byte instructions; operands are tagged refs so locals, constants and
//! addresses never need instructions of their own.
use crate::plain::{bytes, bytes_of, list, read, Plain};
use crate::{
    glob::{t, Ty, FL, KF16, KF32},
    keys::CallableBits,
    lines::{Notes, NO_NOTES},
};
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
macro_rules! ops {
    ($($n:ident)*) => {
        #[allow(clippy::upper_case_acronyms, non_camel_case_types)] #[repr(u8)] enum O_ {
            $($n),*
        } pub const OPS: &[&str] = &[$(stringify!($n)),*];
        pub mod op { use super::O_; $(pub const $n: u8 = O_::$n as u8;)* }
    }
}
ops! {
  MUL DIV REM ADD SUB SHL SHR AND XOR OR // checked; token order
  WMUL WADD WSUB                         // wrapping
  EQ NE LT GT LE GE                      // token order; ty = operand type
  NEG NOT WNEG
  CAST      // a: value, b: source type, ty: target
  SET       // local a = b
  LOAD      // ty, a = ptr, b = offset
  STORE     // ty, a = ptr, b = value, x = offset
  PADD      // a = ptr, b = byte offset (constant)
  FIELD     // a = ptr, b = field index, ty = aggregate type (layout not yet known)
  ELEM      // a = ptr, b = index ref, ty = element type
  COPY FILL // extra[a..]: dst, doff, src, soff | dst, doff, val, count (FILL with x = 1: val is an address)
  CHKIDX    // trap unless a < b (unsigned)
  CHKLE     // trap unless a <= b
  CHKNE // trap unless a != b; ty = operand type
  CALL      // ty = ret, a = fn or GENF | gcalls index, b = extra[nargs, sret, args..]
  CALLG     // call in a generic body with operands whose register class depends on the instance:
            // extra[nargs, sret, args.., types..]; an argument with a type (!= NONE) is the address of the value
  RET2      // second result register of the preceding call
  LABEL JMP BRT BRF // a = label | a = label | a = cond, b = label
  RET       // a, b = values or NOREF
  RETG      // ty = generic return type, a = address of the value, b = saved sret pointer
  // Of the enum of type ty at address a: is it of variant b (of all) | its discriminant, as 64 bits | says that it is
  // of variant b, at a + x
  ISVAR DISC SETVAR
  SIZEOF    // size of ty
  ACONST ACADDR // value (a scalar) | address of the value of const a for its arguments b (a tuple type)
  FNADDR    // address of the code of b, a fn item or closure type
  // x: a `Trap`; a = data object with the text | a, b = tokens of the condition | 0, 0. Which:
  // `At::kind`. 0, 1: `intrinsics::abort`
  TRAP
  NOP
  FCONST    // a float literal: a = as f64, b = as f32 (constants with the bits)
  UMULH     // the high half of the product of two u64
  PICK      // address: a, an ACADDR, or if the value there has a cell in it or needs drop b, that of a copy
  UN        // `un` b of a, of 32 or 64 bits
  ROR       // a rotated right by b, which is of the same type
  BITS      // the bits of a as a value of ty: from an integer to a float, or back
  // Atomic, on arm64 and x86-64: load from a, b = 1: an ordinary one will do; store b (sequentially consistent on
  // x86-64, at least release on arm64). Then those that give the old value, sequentially consistent: *a changed by b;
  // `AMAX` and `AMIN` by the sign of ty; AAND to AMIN only on arm64.
  ALOAD ASTORE AXCHG AADD AAND AOR AXOR AMAX AMIN
  ACAS      // *a = extra[b + 1] if it is extra[b]; gives the old value
  FENCE     // a = 1: only loads before it
  HIDE      // nobody knows what now happens to the memory at a; no instruction, see `black_box`
  // For `Fx::elab` only: the value at path a (see `Path`) is there | was moved away, or is not there yet (b = token) |
  // is of variant b, or not if b has the top bit
  INITP MOVEP VARP
  DROP      // drops the value of type ty at address a. Before `elab`: b = path or NONE; after: see DF_*
  DSET      // drop flag (a local) a = x, or b flags at extra[a..]
  YIELD     // for `Fx::states` only: an async body stops here, and goes on at label a
  WHEN      // the `SET`s behind it that say `OnlyIf::True` happen only if a is true, those with `OnlyIf::False` if not
  // the address of the copy that this thread has of the `#[thread_local]` static a, an `OBJ`; not for wasm, where there
  // is one thread
  THREAD
            // Only computes, and one is enough for a body, before its loops: a thread runs a call to its end. That
            // holds for a coroutine too: `Fx::states` has made one body for a single poll of it, which returns at each
            // `YIELD`, before any body is taken in or `values` sees it. What the program itself keeps across an
            // `.await` is in the state, as with rustc.
}
/// `DROP`: unless ty is a closure that is only `FnOnce`, whose call has done it | b is the flag that decides |
/// extra[b..] says what is left: count, then per path, parents first, (path, `ST_*` or flag local).
const DF_ONCE: u16 = 1;
const DF_FLAG: u16 = 2;
const DF_OPEN: u16 = 4;
/// It may be at an address that is not aligned.
const DF_PACK: u16 = 8;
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
    /// For a `DROP` before `elab`.
    pub const OF_CALLEE: Mode = Mode(DF_ONCE);
    pub const UNALIGNED: Mode = Mode(DF_PACK);
    /// For a `STORE` or `SETVAR` at so many bytes behind its address: whoever makes one adds what is more to that.
    #[inline(always)]
    #[track_caller]
    pub fn at_offset(n: u32) -> Mode {
        assert!(n <= Inst::FAR, "an offset of {n} does not fit in an instruction");
        Mode(n as u16)
    }
    /// For a `DSET`: what the flags become.
    pub fn flag(on: bool) -> Mode {
        Mode(on as u16)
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
crate::plain_keys! {
    Mode: u16;
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Inst {
    pub op: u8,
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
        if x & DF_OPEN as u32 != 0 {
            Left::Parts(b)
        } else if x & DF_FLAG as u32 != 0 {
            Left::IfFlag(b)
        } else {
            Left::All
        }
    }
    /// How `x` and `b` say it.
    fn bits(self) -> (u16, u32) {
        match self {
            Left::All => (0, crate::glob::NONE),
            Left::IfFlag(flag) => (DF_FLAG, flag),
            Left::Parts(at) => (DF_OPEN, at),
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
mod says {
    pub const LOCAL: u16 = 1 << 15;
    pub const BRANCH: u16 = 1 << 14;
    /// For one behind these there is no room.
    pub const MOST: u16 = BRANCH - 1;
    pub const ARG: u16 = 1;
    pub const NEAR: u16 = 16;
}
impl Inst {
    /// Nothing.
    pub const NOP: Inst = Inst { op: op::NOP, uses: 0, x: Mode::NONE, ty: t::UNIT, a: 0, b: 0 };
    pub const fn new(op: u8, ty: Ty, a: u32, b: u32) -> Inst {
        Inst { op, uses: 0, x: Mode::NONE, ty, a, b }
    }
    /// What this `NOP` says.
    pub fn note(&self) -> Note {
        debug_assert!(self.op == op::NOP);
        match self.x.0 {
            1 => Note::DeadBranch,
            2 => Note::DeadDrop,
            3 => Note::Within,
            4 => Note::Unwritable,
            _ => Note::Nothing,
        }
    }
    pub fn trap(&self) -> Trap {
        debug_assert!(self.op == op::TRAP);
        match self.x.0 {
            1 => Trap::Never,
            2 => Trap::NoValue,
            _ => Trap::Stop,
        }
    }
    /// Is it a `TRAP` that nothing gets to?
    pub fn is_never(&self) -> bool {
        self.op == op::TRAP && self.trap() == Trap::Never
    }
    /// When this `SET` happens.
    pub fn only_if(&self) -> OnlyIf {
        debug_assert!(self.op == op::SET);
        match self.x.0 {
            1 => OnlyIf::True,
            2 => OnlyIf::False,
            _ => OnlyIf::Always,
        }
    }
    /// Is it a `SET` that a `WHEN` is about?
    pub fn is_arm(&self) -> bool {
        self.op == op::SET && self.only_if() != OnlyIf::Always
    }
    /// What this `DSET` makes of its flags.
    pub fn flag_value(&self) -> bool {
        debug_assert!(self.op == op::DSET);
        self.x.0 != 0
    }
    /// See `Mode::WHOLE`.
    pub fn is_whole(&self) -> bool {
        debug_assert!(self.op == op::COPY);
        self.x == Mode::WHOLE
    }
    /// See `Mode::FROM_ADDRESS`.
    pub fn is_from_address(&self) -> bool {
        debug_assert!(self.op == op::FILL);
        self.x == Mode::FROM_ADDRESS
    }
    /// This `DROP` drops this instead.
    pub fn set_left(&mut self, left: Left) {
        let kept = self.drop_bits() & !(DF_FLAG | DF_OPEN);
        let (x, b) = left.bits();
        (self.x, self.b) = (Mode(kept | x), b);
    }
    /// The same `DROP`, but whatever was called: it is known that it has to be dropped.
    pub fn without_callee(&self) -> Mode {
        Mode(self.drop_bits() & !DF_ONCE)
    }
    /// The largest offset.
    pub const FAR: u32 = u16::MAX as u32;
    /// So many bytes behind its address a `STORE` or `SETVAR` writes.
    #[inline(always)]
    pub fn offset(&self) -> u32 {
        debug_assert!(matches!(self.op, op::STORE | op::SETVAR), "op {} has no offset", self.op);
        self.x.0 as u32
    }
    fn drop_bits(&self) -> u16 {
        debug_assert!(self.op == op::DROP, "op {} drops nothing", self.op);
        self.x.0
    }
    /// What this `DROP` drops. Before `elab` always `All`, and then `b` is a path.
    pub fn left(&self) -> Left {
        Left::of(self.drop_bits() as u32, self.b)
    }
    /// This `DROP` is of what was called, which a closure that is only `FnOnce` has done itself.
    pub fn is_of_callee(&self) -> bool {
        self.drop_bits() & DF_ONCE != 0
    }
    /// The value of this `DROP` may be at an address that is not aligned.
    pub fn may_be_unaligned(&self) -> bool {
        self.drop_bits() & DF_PACK != 0
    }
    /// Does `x` say something else than where a value goes?
    #[inline(always)]
    fn has_own_x(&self) -> bool {
        use op::*;
        matches!(self.op, STORE | SETVAR | DROP | NOP | TRAP | COPY | FILL | SET | DSET)
    }
    /// Where its value goes. What gives none is `Open`.
    #[inline]
    pub fn goes(&self) -> Goes {
        if self.x == Mode::NONE || self.has_own_x() {
            return Goes::Open;
        }
        let n = self.x.0 & says::MOST;
        if self.x.0 & says::LOCAL != 0 {
            if n == says::MOST {
                Goes::FarLocal
            } else {
                Goes::Local(n as u32)
            }
        } else if self.x.0 == says::BRANCH {
            Goes::Branch
        } else if n < says::NEAR {
            Goes::Arg((n - says::ARG) as u32)
        } else {
            Goes::Near((n - says::NEAR) as u32)
        }
    }
    pub fn set_goes(&mut self, to: Goes) {
        debug_assert!(!self.has_own_x(), "op {} gives no value", self.op);
        self.x = Mode(match to {
            Goes::Open => 0,
            Goes::Branch => says::BRANCH,
            Goes::Arg(n) => says::ARG + n as u16,
            Goes::Near(l) => says::NEAR + l as u16,
            Goes::Local(l) if l < says::MOST as u32 => says::LOCAL | l as u16,
            Goes::Local(_) | Goes::FarLocal => says::LOCAL | says::MOST,
        });
    }
    /// Can `Goes::Near` name local `l`?
    #[inline]
    pub fn can_go_near(l: u32) -> bool {
        l < (says::MOST - says::NEAR) as u32
    }
    /// Does its value live in a local?
    #[inline(always)]
    pub fn crosses(&self) -> bool {
        self.x.0 & says::LOCAL != 0 && !self.has_own_x()
    }
    /// That local. It is instruction `i`, `far`: see `Goes::FarLocal`.
    #[inline]
    pub fn crossing_local(&self, i: usize, far: &[(u32, u32)]) -> Option<u32> {
        match self.goes() {
            Goes::Local(l) => Some(l),
            Goes::FarLocal => far.iter().find(|c| c.0 == i as u32).map(|c| c.1),
            _ => None,
        }
    }
    /// The branch behind it takes its value.
    pub fn for_branch(mut self) -> Inst {
        self.set_goes(Goes::Branch);
        self
    }
    /// It lives in local `l` from now on.
    pub fn cross(&mut self, i: u32, l: u32, far: &mut Vec<(u32, u32)>) {
        self.set_goes(Goes::Local(l));
        if self.goes() == Goes::FarLocal {
            far.push((i, l));
        }
    }
}
/// The instruction that wrote to the local in memory whose address is `place`, if it is one of the last few in
/// `before`, with only such behind it as surely write elsewhere: no label, no call, no write through a pointer.
pub fn writer_before<'a>(before: &'a [Inst], extra: &[u32], place: Ref) -> Option<&'a Inst> {
    const NEAR: usize = 16;
    let target = |i: &Inst| match i.op {
        op::STORE => Some(i.a),
        op::COPY => Some(extra[i.a as usize]),
        _ => None,
    };
    let elsewhere = |i: &&Inst| match target(i) {
        Some(t) => rk(t) == ADDR && t != place,
        None => matches!(i.op, op::NOP | op::ACADDR),
    };
    before
        .iter()
        .rev()
        .take(NEAR)
        .find(|i| !elsewhere(i))
        .filter(|i| target(i) == Some(place))
}

pub const MEM: u8 = 1; // must live in memory (aggregate or address taken)
pub const HELD: u8 = 4; // was read, then used after a store or call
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
}
crate::plain_keys! {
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
    /// Nothing: so that all its bytes have a value, for images.
    pub gap: [u8; 1],
}
/// Flag in `CALLG`'s nargs: the result has parameter type and is expected at `sret` whatever its class.
pub const GRET: u32 = 1 << 31;
/// There too: the callee is a certain `extern "C"` fn. `NARGS`: the number itself.
pub const CCALL: u32 = 1 << 30;
/// A constant calls the next one of `gcalls` instead, see `Fx::choice`.
pub const CHOICE: u32 = 1 << 24;
pub const NARGS: u32 = CHOICE - 1;
/// There too: an intrinsic for which `Emit::simd` may have code.
pub const SIMDC: u32 = 1 << 29;
/// `b` of a `COPY` or `FILL`: a pointer of the program leads past the end of a local. `transmute_copy` and the like
/// have such branches for values of other sizes, which are never taken. Only the verifier looks at it: what the
/// compiler copies by itself has to fit.
pub const PAST: u32 = 1;
/// Four bits from here on, on x86-64: which vector instructions the fn may use that calls an intrinsic. See
/// `Fx::level`.
pub const LEVEL: u32 = 25;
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
/// The drops of all `return`s with many values due, written once behind the body: see `tails.rs`.
#[derive(Default)]
pub struct Far {
    /// How they all end, and the locals with what they give.
    pub end: Option<Inst>,
    pub gives: Option<u32>,
    /// Each drop: entry of `Sch`, the number of the one after it or `NONE`, the instruction before which it was asked
    /// for.
    pub drops: Vec<(crate::fx::drops::Sch, u32, u32)>,
    /// Instructions that jump to a drop.
    pub jumps: Vec<(u32, u32)>,
    /// What was due last, the lowest first, with the number of its drop.
    pub last: Vec<(crate::fx::drops::Sch, u32)>,
}
impl Far {
    #[cold]
    fn cut(&mut self, n: u32) {
        while self.jumps.last().is_some_and(|j| j.0 >= n) {
            self.jumps.pop();
        }
        while self.drops.last().is_some_and(|d| d.2 >= n) {
            self.drops.pop();
        }
        self.last.clear();
        if self.jumps.is_empty() {
            *self = Default::default();
        }
    }
}
/// A way out of a body or a loop: its drops are the instructions from `start` to `end`, where it jumps or returns.
#[derive(Clone, Copy)]
pub struct Out {
    pub start: u32,
    pub end: u32,
}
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
    pub alias: u32,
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
        self.kind & !crate::places::HERE
    }
    pub fn here(&self) -> bool {
        self.kind & crate::places::HERE != 0
    }
}

/// Something to do when a panic goes through a call: drop the value of type `ty` at `p + off`, then what `up` says.
/// `x`: 0 or `DF_FLAG` or `DF_OPEN`, with `b` as in `DROP` (before `elab` its path); or `DF_ONCE`; or `N_FROM`: this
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
    /// It drops this.
    pub fn set_left(&mut self, left: Left) {
        let (x, b) = left.bits();
        (self.x, self.b) = (x as u32, b);
    }
    /// A drop of what was called, see `Inst::is_of_callee`.
    pub fn of_callee(ty: Ty, p: Ref) -> Node {
        Node { ty, p, off: 0, x: DF_ONCE as u32, b: crate::glob::NONE, up: 0 }
    }
    pub fn is_of_callee(&self) -> bool {
        self.x == DF_ONCE as u32
    }
    /// `x` without what says that.
    pub fn other_bits(&self) -> u32 {
        self.x & !(DF_ONCE as u32 | N_AT)
    }
    /// The same drop as an instruction, of the value at `p`.
    pub fn as_drop(&self, p: Ref) -> Inst {
        Inst { x: Mode(self.x as u16 & 255), ..Inst::new(op::DROP, self.ty, p, self.b) }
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

/// Everything codegen needs about one function body; buffers are reused between functions.
#[derive(Default)]
pub struct Body {
    pub insts: Vec<Inst>,
    pub extra: Vec<u32>,
    pub locals: Vec<Local>,
    pub labels: Vec<Lab>,
    pub loops: Vec<LoopRange>,
    pub bigs: Vec<i64>,
    pub params: Vec<u32>,
    pub sret: u32,
    pub ret: Ty,
    pub ncalls: u32,
    pub unsorted: bool,
    /// Of a fn with `#[track_caller]`.
    pub track: bool,
    /// Where the fn begins, if `track`.
    pub def: u32,
    /// See `pre::NOCHK`.
    pub lib: u8,
    /// There is a `Note::DeadBranch`.
    pub deadb: bool,
    pub max_args: u32,
    /// See `inline.rs`.
    pub info: u32,
    pub frame: u32,
    pub cost: u32,
    /// Parameters (a bit for each of the first 16) that are compared with constants, and << 16 how often: see
    /// `Kept::least`.
    pub picks: u32,
    /// It has opaque types, which are known when all bodies are checked.
    pub late: bool,
    /// See `Fx::states`: it stops and goes on.
    pub stops: bool,
    /// `unwind::kind`: a panic must not get out of it.
    pub stop: u8,
    /// `Func::win`.
    pub win: bool,
    pub cabi: bool, // `extern "C"`: `params` has the local of each parameter that is not `()`, in memory for aggregates
    pub ltres: Vec<Ty>,
    slots: Vec<Ty>,
    pub bigcross: Vec<(u32, u32)>,
    /// Calls of generic fns: (fn, first type argument in `gargs`, count) or, in a kept body, (fn, tuple type of the
    /// arguments, `TUPLE`).
    pub gcalls: Vec<(CallableBits, u32, u32)>,
    pub gargs: Vec<Ty>,
    /// Where execution continues instead of (.0): from the end of one deferred argument to the next in the order
    /// written.
    pub hops: Vec<(u32, u32)>,
    /// In the order of the instructions; those that may panic and are not in it say nothing.
    pub at: Vec<At>,
    /// With `G::lines`: see `lines.rs`.
    pub notes: Notes,
    /// With unwinding: which of `nodes` is due from an instruction on that may panic, or `NONE`.
    pub due: Vec<(u32, u32)>,
    pub nodes: Vec<Node>,
    /// See `tails.rs`.
    pub outs: Vec<Out>,
    pub far: Far,
    /// See `Ir::open`.
    pub open: std::cell::RefCell<Vec<Ty>>,
    /// Array literals that may be constant, see `arrays.rs`.
    pub arrs: Vec<crate::arrays::Arr>,
    /// Values whose moves are tracked, the path + 1 of each local that is one, and how many of `ncalls` are `DROP`s.
    pub paths: Vec<Path>,
    pub lroot: Vec<u32>,
    /// Temporaries with a const that is not known yet, and its ACADDR.
    pub shared: Vec<(u32, Ref)>,
    pub ndrops: u32,
}
/// A finished body as codegen reads it. That of a generic fn is an exact copy in the shared arena, so that the buffers
/// it was built in stay with the body pass, already grown and mapped; its instances read it in place, with their own
/// `ltres` and `params`.
#[derive(Clone, Copy)]
pub struct Ir<'a> {
    pub insts: &'a [Inst],
    pub extra: &'a [u32],
    pub locals: &'a [Local],
    pub labels: &'a [Lab],
    pub loops: &'a [LoopRange],
    pub bigs: &'a [i64],
    pub params: &'a [u32],
    pub ltres: &'a [Ty],
    pub bigcross: &'a [(u32, u32)],
    pub gcalls: &'a [(CallableBits, u32, u32)],
    pub gargs: &'a [Ty],
    pub paths: &'a [Path],
    pub hops: &'a [(u32, u32)],
    pub at: &'a [At],
    pub notes: &'a Notes,
    pub due: &'a [(u32, u32)],
    pub nodes: &'a [Node],
    /// Associated types to which this body, a first one, has pointers, which it takes for thin: see `Fx::wide`.
    /// In a second body: types of values that it passes on as having no size.
    pub open: &'a [Ty],
    pub sret: u32,
    pub ret: Ty,
    pub ncalls: u32,
    pub max_args: u32,
    pub ndrops: u32,
    pub unsorted: bool,
    pub deadb: bool,
    pub cabi: bool,
    pub win: bool,
    pub track: bool,
    pub stop: u8,
    pub def: u32,
    pub lib: u8,
    pub late: bool,
    pub stops: bool,
    pub info: u32,
    pub frame: u32,
    pub cost: u32,
    pub picks: u32,
}
/// A list of a stored body: its own, or one in the file of an image, which is there for good.
type List<T> = std::borrow::Cow<'static, [T]>;
/// A finished body, which stays: see `slot.rs`. The buffers in which it was built stay with the body pass,
/// already grown, for the next one. Its instances read it with their own `ltres` and `params`, as an `Ir`.
#[derive(Clone)]
pub struct Stored {
    insts: List<Inst>,
    extra: List<u32>,
    locals: List<Local>,
    labels: List<Lab>,
    loops: List<LoopRange>,
    bigs: List<i64>,
    params: List<u32>,
    ltres: List<Ty>,
    bigcross: List<(u32, u32)>,
    gcalls: List<(CallableBits, u32, u32)>,
    paths: List<Path>,
    hops: List<(u32, u32)>,
    at: List<At>,
    due: List<(u32, u32)>,
    nodes: List<Node>,
    open: List<Ty>,
    /// Most have none.
    notes: Option<Box<Notes>>,
    sret: u32,
    ret: Ty,
    ncalls: u32,
    max_args: u32,
    ndrops: u32,
    unsorted: bool,
    deadb: bool,
    cabi: bool,
    win: bool,
    track: bool,
    stop: u8,
    def: u32,
    lib: u8,
    late: bool,
    stops: bool,
    info: u32,
    frame: u32,
    cost: u32,
    picks: u32,
}
impl Stored {
    /// As code generation reads it.
    pub fn ir(&self) -> Ir<'_> {
        Ir {
            insts: &self.insts,
            extra: &self.extra,
            locals: &self.locals,
            labels: &self.labels,
            loops: &self.loops,
            bigs: &self.bigs,
            params: &self.params,
            ltres: &self.ltres,
            bigcross: &self.bigcross,
            gcalls: &self.gcalls,
            paths: &self.paths,
            hops: &self.hops,
            at: &self.at,
            due: &self.due,
            nodes: &self.nodes,
            open: &self.open,
            gargs: &[],
            notes: self.notes.as_deref().unwrap_or(&NO_NOTES),
            sret: self.sret,
            ret: self.ret,
            ncalls: self.ncalls,
            max_args: self.max_args,
            ndrops: self.ndrops,
            unsorted: self.unsorted,
            deadb: self.deadb,
            cabi: self.cabi,
            win: self.win,
            track: self.track,
            stop: self.stop,
            def: self.def,
            lib: self.lib,
            late: self.late,
            stops: self.stops,
            info: self.info,
            frame: self.frame,
            cost: self.cost,
            picks: self.picks,
        }
    }
}
impl Body {
    /// A copy of what is finished here.
    pub fn stored(&self) -> Stored {
        fn own<T: Copy>(l: &[T]) -> List<T> {
            l.to_vec().into()
        }
        Stored {
            insts: own(&self.insts),
            extra: own(&self.extra),
            locals: own(&self.locals),
            labels: own(&self.labels),
            loops: own(&self.loops),
            bigs: own(&self.bigs),
            params: own(&self.params),
            ltres: own(&self.ltres),
            bigcross: own(&self.bigcross),
            gcalls: own(&self.gcalls),
            paths: own(&self.paths),
            hops: own(&self.hops),
            at: own(&self.at),
            due: own(&self.due),
            nodes: own(&self.nodes),
            open: own(&self.open.borrow()),
            notes: (!self.notes.lines.is_empty()).then(|| Box::new(self.notes.clone())),
            sret: self.sret,
            ret: self.ret,
            ncalls: self.ncalls,
            max_args: self.max_args,
            ndrops: self.ndrops,
            unsorted: self.unsorted,
            deadb: self.deadb,
            cabi: self.cabi,
            win: self.win,
            track: self.track,
            stop: self.stop,
            def: self.def,
            lib: self.lib,
            late: self.late,
            stops: self.stops,
            info: self.info,
            frame: self.frame,
            cost: self.cost,
            picks: self.picks,
        }
    }
}
pub type Kept = Ir<'static>;
impl Ir<'_> {
    /// What is about left of `cost` where all parameters that decide something are constants, as the orders of
    /// `atomic_compare_exchange`: one of the ways through it.
    #[inline]
    pub fn least(&self) -> u32 {
        self.cost / ((self.picks >> 16) + 1)
    }
}
crate::plain! {
    Inst { op uses x ty a b }
    Local { ty start end weight call_s call_e last_mod loopid depth flags starts gap }
    LoopRange { start end calls }
    Lab { refs alias }
    Path { par fld ty }
    At { i tok kind }
    Node { ty p off x b up }
    Packed { n sret ret ncalls max_args ndrops def flags flat lines pad }
}
/// Room for what stays, in words, that one thread fills.
#[derive(Default)]
pub struct Shelf(&'static mut [u64]);
impl Shelf {
    pub fn new(room: &'static mut [u64]) -> Shelf {
        Shelf(room)
    }
    fn take(&mut self, words: usize) -> &'static mut [u64] {
        let (taken, rest) = std::mem::take(&mut self.0).split_at_mut(words);
        self.0 = rest;
        taken
    }
    /// A copy of this list there.
    #[inline]
    fn list<T: Copy>(&mut self, l: &[T]) -> &'static [T] {
        const { assert!(std::mem::align_of::<T>() <= 8) };
        let to = self.take(words(l)).as_mut_ptr() as *mut T;
        // SAFETY: so many words are there for it alone, and are aligned to 8.
        unsafe {
            std::ptr::copy_nonoverlapping(l.as_ptr(), to, l.len());
            std::slice::from_raw_parts(to, l.len())
        }
    }
    pub fn one<T: Copy>(&mut self, x: T) -> &'static T {
        &self.list(&[x])[0]
    }
}
#[inline]
fn words<T>(v: &[T]) -> usize {
    std::mem::size_of_val(v).div_ceil(8)
}
/// What an instance has of its own (see `Kept`); reused between instances.
#[derive(Default)]
pub struct Own {
    ltres: Vec<Ty>,
    params: Vec<u32>,
}
impl Body {
    /// Without checks for overflow?
    #[inline]
    pub fn nochk(&self, g: &crate::glob::G) -> bool {
        use crate::pre::*;
        self.lib & NOCHK != 0 || g.opt.has(crate::opt::WRAP) && self.lib & CHECKED == 0
    }
    /// Drops what comes from `n` on. Locals made there stay in the list, and start behind those that are made from now
    /// on; loops stay as empty ones, for the locals that name them.
    pub fn cut(&mut self, n: u32) {
        self.insts.truncate(n as usize);
        while self.at.last().is_some_and(|a| a.i >= n) {
            self.at.pop();
        }
        while self.due.last().is_some_and(|d| d.0 >= n) {
            self.due.pop();
        }
        while self.outs.last().is_some_and(|o| o.end >= n) {
            self.outs.pop();
        }
        if !self.far.jumps.is_empty() {
            self.far.cut(n);
        }
        while self.notes.lines.last().is_some_and(|l| l.i >= n) {
            self.notes.lines.pop();
        }
        while self.arrs.last().is_some_and(|x| x.b > n) {
            self.arrs.pop();
        }
        if self.locals.last().is_some_and(|l| l.start > n) {
            self.unsorted = true;
        }
        for l in self.loops.iter_mut().rev() {
            if l.start >= n && l.start != 0 {
                *l = LoopRange { start: 0, end: 0, calls: 0 };
            } else if l.start != 0 {
                break;
            }
        }
    }
    /// Replaces inferred types by what they are, and moves every type that depends on generic parameters to a new
    /// `ltres`, one entry per distinct type without its outer pointers. So an instance substitutes only what it needs.
    fn slot_types(&mut self, g: &crate::glob::G) {
        use crate::glob::{mods, res, Len, Ty};
        let old = std::mem::take(&mut self.ltres);
        let mut new = std::mem::take(&mut self.slots);
        new.clear();
        let mut memo = [(t::UNIT, 0u32); 32]; // direct-mapped: type -> its entry
        let mut slot = |t: &mut Ty| {
            if *t == Ty::NONE {
                return;
            }
            if t.is_local() {
                *t = res(g, &old, *t);
            }
            // Unresolved is fine where it does not matter.
            if !t.is_local() && !g.hasp(*t) {
                return;
            }
            let b = t.base();
            let m = &mut memo[(b.bits() & 31) as usize];
            if m.0 != b {
                *m = (
                    b,
                    new.iter().position(|x| *x == b).unwrap_or_else(|| {
                        new.push(b);
                        new.len() - 1
                    }) as u32,
                );
            }
            *t = Ty::local(m.1).with_pointer(mods(*t));
        };
        for i in &mut self.insts {
            slot(&mut i.ty);
            if matches!(i.op, op::CAST | op::ACONST | op::ACADDR | op::FNADDR) {
                let mut t = Ty::of_bits(i.b);
                slot(&mut t);
                i.b = t.bits();
            }
            if i.op == op::CALLG {
                let x = i.b as usize;
                let n = (self.extra[x] & NARGS) as usize;
                for x in &mut self.extra[x + 2 + n..x + 2 + 2 * n] {
                    let mut t = Ty::of_bits(*x);
                    slot(&mut t);
                    *x = t.bits();
                }
            }
            if i.op == op::FILL {
                let n = &mut self.extra[i.a as usize + 3];
                if let Some(mut t) = Len::of_bits(*n).ty() {
                    slot(&mut t);
                    *n = Len::of_ty(t).bits();
                }
            }
        }
        slot(&mut self.ret);
        for l in &mut self.locals {
            slot(&mut l.ty);
        }
        for p in &mut self.paths {
            slot(&mut p.ty);
        }
        for n in &mut self.nodes {
            slot(&mut n.ty);
        }
        for x in &mut self.notes.into {
            slot(&mut x.ty);
        }
        for c in &mut self.gcalls {
            let mut t = g.intern_tuple(&self.gargs[c.1 as usize..(c.1 + c.2) as usize]);
            slot(&mut t);
            *c = (c.0, t.bits(), TUPLE);
        }
        (self.ltres, self.slots) = (new, old);
    }
    /// For the body of a closure, whose inferred types are in the table of the fn it is in: makes all types global.
    pub fn settle(&mut self, g: &crate::glob::G) {
        use crate::glob::{res, Len};
        let lt = std::mem::take(&mut self.ltres);
        let f = |t: &mut Ty| {
            if t.is_local() && *t != Ty::NONE {
                *t = res(g, &lt, *t);
            }
        };
        for i in &mut self.insts {
            f(&mut i.ty);
            if matches!(i.op, op::CAST | op::ACONST | op::ACADDR | op::FNADDR) {
                let mut t = Ty::of_bits(i.b);
                f(&mut t);
                i.b = t.bits();
            }
            if i.op == op::CALLG {
                let x = i.b as usize;
                let n = (self.extra[x] & NARGS) as usize;
                for x in &mut self.extra[x + 2 + n..x + 2 + 2 * n] {
                    let mut t = Ty::of_bits(*x);
                    f(&mut t);
                    *x = t.bits();
                }
            }
            if i.op == op::FILL {
                let n = &mut self.extra[i.a as usize + 3];
                if let Some(mut t) = Len::of_bits(*n).ty() {
                    f(&mut t);
                    *n = Len::of_ty(t).bits();
                }
            }
        }
        f(&mut self.ret);
        for l in &mut self.locals {
            f(&mut l.ty);
        }
        for p in &mut self.paths {
            f(&mut p.ty);
        }
        for n in &mut self.nodes {
            f(&mut n.ty);
        }
        self.ltres = lt;
    }
    pub fn keep(&mut self, g: &crate::glob::G) -> &'static Kept {
        self.slot_types(g);
        self.store(g)
    }
    pub fn store(&mut self, g: &crate::glob::G) -> &'static Kept {
        let head = std::mem::size_of::<Kept>() / 8;
        let n = head
            + words(&self.insts)
            + words(&self.extra)
            + words(&self.locals)
            + words(&self.labels)
            + words(&self.loops)
            + words(&self.bigs)
            + words(&self.params)
            + words(&self.ltres)
            + words(&self.bigcross)
            + words(&self.gcalls)
            + words(&self.paths)
            + words(&self.hops)
            + words(&self.at)
            + words(&self.due)
            + words(&self.nodes)
            + words(&self.open.borrow());
        // Each thread fills a part of its own, so that their page faults do not meet.
        const PART: usize = 16 << 10;
        // In which arena, for which compilation: a thread may go from one to another.
        thread_local!(static ROOM: std::cell::RefCell<(usize, Shelf)> = const {
            std::cell::RefCell::new((0, Shelf(&mut [])))
        });
        let whose = if g.win.no == 0 { g.id } else { usize::MAX };
        ROOM.with_borrow_mut(|(of, shelf)| {
            if *of != whose || shelf.0.len() < n {
                let n = n.max(PART);
                let room = g.arena.room(n);
                crate::memory::soon_written(bytes(room));
                (*of, *shelf) = (whose, Shelf(room));
            }
            self.put_on(shelf)
        })
    }
    fn put_on(&self, p: &mut Shelf) -> &'static Kept {
        let r = Kept {
            insts: p.list(&self.insts),
            extra: p.list(&self.extra),
            locals: p.list(&self.locals),
            labels: p.list(&self.labels),
            loops: p.list(&self.loops),
            bigs: p.list(&self.bigs),
            params: p.list(&self.params),
            ltres: p.list(&self.ltres),
            bigcross: p.list(&self.bigcross),
            gcalls: p.list(&self.gcalls),
            gargs: &[],
            paths: p.list(&self.paths),
            hops: p.list(&self.hops),
            at: p.list(&self.at),
            notes: if self.notes.lines.is_empty() {
                &NO_NOTES
            } else {
                self.notes.kept()
            },
            due: p.list(&self.due),
            nodes: p.list(&self.nodes),
            open: p.list(&self.open.borrow()),
            ndrops: self.ndrops,
            sret: self.sret,
            ret: self.ret,
            ncalls: self.ncalls,
            max_args: self.max_args,
            unsorted: self.unsorted,
            deadb: self.deadb,
            cabi: self.cabi,
            win: self.win,
            track: self.track,
            stop: self.stop,
            def: self.def,
            lib: self.lib,
            late: self.late,
            stops: self.stops,
            info: self.info,
            frame: self.frame,
            cost: self.cost,
            picks: self.picks,
        };
        p.one(r)
    }
    pub fn clear(&mut self) {
        self.stops = false;
        self.outs.clear();
        if !self.far.jumps.is_empty() {
            self.far = Default::default();
        }
        self.insts.clear();
        self.extra.clear();
        self.locals.clear();
        self.labels.clear();
        self.loops.clear();
        self.bigs.clear();
        self.params.clear();
        self.bigcross.clear();
        self.gcalls.clear();
        self.gargs.clear();
        self.hops.clear();
        self.at.clear();
        self.notes.lines.clear();
        self.notes.into.clear();
        self.due.clear();
        self.nodes.clear();
        self.open.get_mut().clear();
        if self.ndrops != 0 || !self.paths.is_empty() {
            self.paths.clear();
            self.lroot.clear();
            self.ndrops = 0;
        }
        self.shared.clear();
        self.arrs.clear();
        self.sret = NOREF;
        self.ret = t::UNIT;
        self.ncalls = 0;
        self.unsorted = false;
        self.deadb = false;
        (self.cabi, self.win) = (false, false);
        self.track = false;
        self.stop = 0;
        self.def = 0;
        self.lib = 0;
        self.max_args = 0;
        self.labels.push(Lab { refs: 0, alias: 0 });
        self.loops.push(LoopRange { start: 0, end: 0, calls: 0 });
    }
    /// Forgets the instructions from `n` on.
    #[inline]
    pub fn ir(&self) -> Ir<'_> {
        Ir {
            insts: &self.insts,
            extra: &self.extra,
            locals: &self.locals,
            labels: &self.labels,
            loops: &self.loops,
            bigs: &self.bigs,
            params: &self.params,
            ltres: &self.ltres,
            bigcross: &self.bigcross,
            gcalls: &self.gcalls,
            gargs: &self.gargs,
            paths: &self.paths,
            hops: &self.hops,
            at: &self.at,
            notes: &self.notes,
            due: &self.due,
            nodes: &self.nodes,
            open: &[],
            ndrops: self.ndrops,
            sret: self.sret,
            ret: self.ret,
            ncalls: self.ncalls,
            max_args: self.max_args,
            unsorted: self.unsorted,
            deadb: self.deadb,
            cabi: self.cabi,
            win: self.win,
            track: self.track,
            stop: self.stop,
            def: self.def,
            lib: self.lib,
            late: self.late,
            stops: self.stops,
            info: self.info,
            frame: self.frame,
            cost: self.cost,
            picks: self.picks,
        }
    }
    #[inline]
    pub fn cval(&self, r: Ref) -> Option<i64> {
        cval(&self.bigs, r)
    }
}
/// The mark that all instances have whose code is for a crate with other checks for overflow than the program. One with
/// `NOCHK` still has none, but can take in what has them.
fn other_overflow(g: &crate::glob::G) -> u8 {
    if !crate::pre::other().overflow {
        0
    } else if g.checks_overflow() {
        crate::pre::CHECKED
    } else {
        crate::pre::NOCHK
    }
}
/// How a `Kept` lies in an image: how long its lists are, and the rest of it. The lists follow, in this order, each
/// from a new word on.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Packed {
    n: [u32; 16],
    sret: u32,
    ret: Ty,
    ncalls: u32,
    max_args: u32,
    ndrops: u32,
    def: u32,
    // one bit each, `lib` from bit 8 on, `stop` from bit 16 on
    flags: u32,
    // how far before it the one with small callees in it is (`flat.rs`), or 0
    flat: u32,
    // where `lines` and `into` are in a list of their own, which only `-g` reads, or 0
    lines: u32,
    pad: u32,
}
impl Ir<'_> {
    /// `st` is what is left of a value, see `DF_OPEN`: paths from the root down with their states. The parts of path
    /// `q` of it: field and place in `st`, in the order of the fields.
    pub fn parts_of(&self, st: &[(u32, u32)], q: usize) -> Vec<(u32, usize)> {
        let par = |k: usize| self.paths[st[k].0 as usize].par;
        // They come right behind it.
        if q + 1 == st.len() || par(q + 1) != st[q].0 {
            return vec![];
        }
        let mut l: Vec<_> = (q + 1..st.len())
            .filter(|&k| par(k) == st[q].0)
            .map(|k| (self.paths[st[k].0 as usize].fld, k))
            .collect();
        l.sort();
        l
    }
    /// Without checks for overflow?
    #[inline]
    pub fn nochk(&self, g: &crate::glob::G) -> bool {
        use crate::pre::*;
        self.lib & NOCHK != 0 || g.opt.has(crate::opt::WRAP) && self.lib & CHECKED == 0
    }
    /// Appends it to `out`, for an image. The place where it is.
    pub fn pack(&self, out: &mut Vec<u64>, told: &mut Vec<u64>, flat: u32) -> u32 {
        fn put<T: Plain>(out: &mut Vec<u64>, l: &[T]) -> u32 {
            const { assert!(std::mem::align_of::<T>() <= 8) };
            let (whole, rest) = bytes(l).as_chunks::<8>();
            out.extend(whole.iter().map(|w| u64::from_le_bytes(*w)));
            if !rest.is_empty() {
                let mut last = [0; 8];
                last[..rest.len()].copy_from_slice(rest);
                out.push(u64::from_le_bytes(last));
            }
            l.len() as u32
        }
        const HEAD: usize = std::mem::size_of::<Packed>() / 8;
        // Every field is named, so that a new one is not forgotten.
        let Ir {
            insts,
            extra,
            locals,
            labels,
            loops,
            bigs,
            params,
            ltres,
            bigcross,
            gcalls,
            gargs: _,
            paths,
            hops,
            at,
            notes,
            due,
            nodes,
            open,
            sret,
            ret,
            ncalls,
            max_args,
            ndrops,
            unsorted,
            deadb,
            cabi,
            win,
            track,
            stop,
            def,
            lib,
            late,
            stops,
            // only of finished bodies, which are not kept
            info: _,
            frame: _,
            cost: _,
            picks: _,
        } = *self;
        let start = out.len();
        out.resize(start + HEAD, 0);
        let flags = unsorted as u32
            | (deadb as u32) << 1
            | (cabi as u32) << 2
            | (track as u32) << 3
            | (late as u32) << 4
            | (stops as u32) << 5
            | (win as u32) << 6
            | (stop as u32) << 16
            | (lib as u32) << 8;
        let mut h = Packed {
            sret,
            ret,
            ncalls,
            max_args,
            ndrops,
            def,
            flags,
            flat: if flat != 0 { start as u32 - flat } else { 0 },
            lines: 0,
            pad: 0,
            n: [0; 16],
        };
        if !notes.lines.is_empty() {
            h.lines = told.len() as u32;
            told.push((notes.lines.len() as u64) << 32 | notes.into.len() as u64);
            put(told, &notes.lines);
            put(told, &notes.into);
        }
        h.n[0] = put(out, insts);
        h.n[1] = put(out, extra);
        h.n[2] = put(out, locals);
        h.n[3] = put(out, labels);
        h.n[4] = put(out, loops);
        h.n[5] = put(out, bigs);
        h.n[6] = put(out, params);
        h.n[7] = put(out, ltres);
        h.n[8] = put(out, bigcross);
        h.n[9] = put(out, gcalls);
        h.n[10] = put(out, paths);
        h.n[11] = put(out, hops);
        h.n[12] = put(out, at);
        h.n[13] = put(out, open);
        h.n[14] = put(out, due);
        h.n[15] = put(out, nodes);
        for (to, word) in out[start..start + HEAD].iter_mut().zip(bytes_of(&h).as_chunks::<8>().0) {
            *to = u64::from_le_bytes(*word);
        }
        start as u32
    }
    /// See `Packed::flat`.
    pub fn flat_of(b: &[u64]) -> usize {
        read::<Packed>(bytes(b)).flat as usize
    }
    /// The one that `pack` has put at the beginning of `b`.
    pub fn unpack(b: &'static [u64], told: Option<&'static [u64]>) -> Kept {
        fn get<T: Plain>(b: &mut &'static [u64], n: u32) -> &'static [T] {
            let l = list(&bytes(b)[..n as usize * std::mem::size_of::<T>()]);
            *b = &b[words(l)..];
            l
        }
        let h: Packed = read(bytes(b));
        let (mut b, n) = (&b[std::mem::size_of::<Packed>() / 8..], h.n);
        let notes: &'static Notes = match told {
            Some(l) if h.lines != 0 => {
                let mut l = &l[h.lines as usize..];
                let n = l[0];
                l = &l[1..];
                let lines = get(&mut l, (n >> 32) as u32);
                Box::leak(Box::new(Notes { lines: lines.to_vec(), into: get(&mut l, n as u32).to_vec() }))
            }
            _ => &NO_NOTES,
        };
        let b = &mut b;
        Kept {
            insts: get(b, n[0]),
            extra: get(b, n[1]),
            locals: get(b, n[2]),
            labels: get(b, n[3]),
            loops: get(b, n[4]),
            bigs: get(b, n[5]),
            params: get(b, n[6]),
            ltres: get(b, n[7]),
            bigcross: get(b, n[8]),
            gcalls: get(b, n[9]),
            gargs: &[],
            paths: get(b, n[10]),
            hops: get(b, n[11]),
            at: get(b, n[12]),
            notes,
            open: get(b, n[13]),
            due: get(b, n[14]),
            nodes: get(b, n[15]),
            sret: h.sret,
            ret: h.ret,
            ncalls: h.ncalls,
            max_args: h.max_args,
            ndrops: h.ndrops,
            def: h.def,
            unsorted: h.flags & 1 != 0,
            deadb: h.flags & 2 != 0,
            cabi: h.flags & 4 != 0,
            win: h.flags & 64 != 0,
            track: h.flags & 8 != 0,
            late: h.flags & 16 != 0,
            stops: h.flags & 32 != 0,
            info: 0,
            frame: 0,
            cost: 0,
            picks: 0,
            stop: (h.flags >> 16) as u8,
            lib: (h.flags >> 8) as u8,
        }
    }
}
#[inline]
fn cval(bigs: &[i64], r: Ref) -> Option<i64> {
    match rk(r) {
        IMM => Some(((r << 3) as i32 >> 3) as i64),
        BIG => Some(bigs[ri(r)]),
        _ => None,
    }
}
impl<'a> Ir<'a> {
    /// Prints the body, for looking at what is made (env `DUMP`).
    #[cold]
    pub fn dump(&self, g: &crate::glob::G, name: &str) {
        use crate::glob::{res, Tk};
        let _ = |t: Tk| t;
        let r = |r: Ref| {
            if r == NOREF {
                "-".to_string()
            } else {
                match rk(r) {
                    TMP => format!("%{}", ri(r)),
                    LOC => format!("l{}", ri(r)),
                    IMM | BIG => format!("{}", self.cval(r).unwrap()),
                    ADDR => format!("&l{}", ri(r)),
                    _ => format!("obj{}", ri(r)),
                }
            }
        };
        let ty = |t: Ty| {
            if t == Ty::NONE {
                "?".into()
            } else {
                let t = res(g, self.ltres, t);
                if t.is_local() {
                    format!("?{:x}", t.bits())
                } else {
                    g.tyname(t)
                }
            }
        };
        let mut s = format!("fn {name} -> {} params {:?} sret {}\n", ty(self.ret), self.params, r(self.sret));
        for (i, l) in self.locals.iter().enumerate() {
            s += &format!("  l{i}: {} {}..{} w{} f{}\n", ty(l.ty), l.start, l.end as i32, l.weight, l.flags);
        }
        for (i, x) in self.insts.iter().enumerate() {
            let n = OPS[x.op as usize];
            s += &format!("  %{i} {n}.{} {}", x.uses, ty(x.ty));
            s += &match x.op {
                op::CALL | op::CALLG => {
                    let e = &self.extra[x.b as usize..];
                    let k = (e[0] & NARGS) as usize;
                    let f = if x.a & GENF != 0 {
                        let c = self.gcalls[(x.a & !GENF) as usize];
                        format!(
                            "{}<{}>",
                            if c.0.is_closure() {
                                "closure".into()
                            } else {
                                g.name(g.fns[c.0.expect_fn()].name).to_string()
                            },
                            if c.2 == TUPLE {
                                ty(Ty::of_bits(c.1))
                            } else {
                                self.gargs[c.1 as usize..(c.1 + c.2) as usize]
                                    .iter()
                                    .map(|t| ty(*t))
                                    .collect::<Vec<_>>()
                                    .join(",")
                            }
                        )
                    } else {
                        g.name(g.fns[crate::keys::FnId::at(x.a)].name).to_string()
                    };
                    format!(
                        " {f}({}) sret {}{}",
                        e[2..2 + k]
                            .iter()
                            .enumerate()
                            .map(|(j, a)| if x.op == op::CALLG && e[2 + k + j] != u32::MAX {
                                format!("{}:{}", r(*a), ty(Ty::of_bits(e[2 + k + j])))
                            } else {
                                r(*a)
                            })
                            .collect::<Vec<_>>()
                            .join(", "),
                        r(e[1]),
                        if e[0] & GRET != 0 { " gret" } else { "" }
                    )
                }
                op::LABEL | op::JMP => format!(" L{}", x.a),
                op::BRT | op::BRF => format!(" {} L{}", r(x.a), x.b),
                op::WHEN => format!(" {}", r(x.a)),
                op::LOAD => format!(" [{} + {}]", r(x.a), x.b),
                op::STORE => format!(" [{} + {}] = {}", r(x.a), x.offset(), r(x.b)),
                op::PADD => format!(" {} + {}", r(x.a), x.b),
                op::ISVAR | op::DISC | op::SETVAR => format!(" {} v{}", r(x.a), x.b),
                op::FIELD => format!(" {} .{}", r(x.a), x.b),
                op::CAST => format!(" {} from {}", r(x.a), ty(Ty::of_bits(x.b))),
                op::SET => format!(" l{} = {}", x.a, r(x.b)),
                op::COPY => {
                    let e = &self.extra[x.a as usize..];
                    format!(" [{} + {}] = [{} + {}]", r(e[0]), e[1], r(e[2]), e[3])
                }
                op::RET | op::RETG => format!(" {} {}", r(x.a), r(x.b)),
                _ if x.op <= op::GE || x.op == op::ELEM || (op::CHKIDX..=op::CHKNE).contains(&x.op) => {
                    format!(" {} {}", r(x.a), r(x.b))
                }
                _ => format!(" {:x} {:x}", x.a, x.b),
            };
            if x.x != Mode::NONE && x.op != op::STORE {
                s += &format!("   x{:x}", x.x.0);
            }
            s += "\n";
        }
        eprint!("{s}");
    }
    #[inline]
    pub fn cval(&self, r: Ref) -> Option<i64> {
        cval(self.bigs, r)
    }
    /// Is `r` surely below `n`, a power of two: the outcome of an `&` with a constant below it?
    pub fn below(&self, r: Ref, n: u32) -> bool {
        rk(r) == TMP && r != NOREF && {
            let i = self.insts[ri(r)];
            i.op == op::AND && self.cval(i.b).is_some_and(|v| (0..n as i64).contains(&v))
        }
    }
    /// Evaluates what follows a `Note::DeadBranch`: that may fail.
    #[cold]
    #[inline(never)]
    pub fn required(&self, g: &crate::glob::G) {
        if g.strict.peek() {
            crate::mention::note(g, self);
        }
        let mut on = false;
        for i in self.insts {
            match i.op {
                op::NOP if i.note() == Note::DeadBranch => on = true,
                op::LABEL | op::JMP | op::RET | op::RETG | op::TRAP => on = false,
                op::ACONST | op::ACADDR if on => {
                    crate::ceval::inst(
                        g,
                        crate::keys::ConstId::at(i.a),
                        crate::glob::res(g, self.ltres, Ty::of_bits(i.b)),
                    );
                }
                _ => {}
            }
        }
    }
    /// Is there anything to drop, given what its types are?
    #[inline(never)]
    pub fn drops(&self, g: &crate::glob::G) -> bool {
        self.insts
            .iter()
            .any(|i| i.op == op::DROP && g.needs_drop(crate::glob::res(g, self.ltres, i.ty)))
    }
    /// The instance that `instance` has put in `own`, but for the number of calls.
    pub fn with<'b>(&self, own: &'b Own) -> Ir<'b>
    where
        'a: 'b,
    {
        Ir { ltres: &own.ltres, params: &own.params, ..*self }
    }
    /// The instance of this generic body for `args`. All types that depend on parameters sit in `ltres` (see `keep`),
    /// so nothing else needs a look: codegen resolves them as it does inferred types.
    pub fn instance(&self, g: &crate::glob::G, targs: Ty, own: &'a mut Own) -> Ir<'a> {
        use crate::glob::{mods, res, Tk};
        let Some(Tk::Tuple(a)) = g.itself(targs) else {
            unreachable!()
        };
        let args = g.list(a);
        // Passing on all of one's own arguments is common: the other methods of an impl.
        let own_args = |t| g.canon(t) && matches!(g.itself(t), Some(Tk::Tuple(k)) if k.len() == a.len());
        own.ltres.clear();
        own.params.clear();
        for &t in self.ltres {
            own.ltres.push(if t.is_local() {
                t
            } else if own_args(t) {
                targs
            } else {
                g.subst(t, args)
            });
        }
        let b = Ir { ltres: &own.ltres, lib: self.lib | other_overflow(g), ..*self };
        for &p in self.params {
            if p >> 30 != PM_PTR {
                own.params.push(p);
                continue;
            }
            let l = p & !PARAMT;
            let t = g.inner(res(g, b.ltres, b.locals[l as usize].ty));
            let y = g.layout(t);
            if mods(t) != 0 && g.is_fat(t) {
                own.params.extend([l | PM_LO << 30, l | PM_HI << 30]);
            } else if y.kind != 0 {
                own.params.push(l | PM_LO << 30);
            } else if !g.is_unit(t) {
                own.params.push(l | PM_PTR << 30);
            }
        }
        // If nothing it drops needs that, and it calls nothing else, it is a leaf.
        let still = self.ndrops != 0 && self.ndrops == self.ncalls && !b.drops(g);
        Ir { params: &own.params, ncalls: if still { 0 } else { b.ncalls }, ..b }
    }
}
/// Truncates `v` to scalar kind `k` and re-extends: the canonical constant form.
#[inline]
pub fn wrap(v: i64, k: u8) -> i64 {
    let sh = 64 - (8 << (k & 3));
    if k & 4 != 0 {
        v << sh >> sh
    } else {
        ((v as u64) << sh >> sh) as i64
    }
}
/// The bits of a float. Arithmetic makes one NaN only: which one is up to the machine, and the output must not depend
/// on the host.
pub fn bits(v: f64, k: u8) -> i64 {
    if k == KF16 {
        return crate::fx::soft::half_of(v);
    }
    (if k == KF32 {
        (if v.is_nan() { f32::NAN } else { v as f32 }).to_bits() as u64
    } else {
        if v.is_nan() { f64::NAN } else { v }.to_bits()
    }) as i64
}
fn value(v: i64, k: u8) -> f64 {
    if k == KF16 {
        crate::fx::soft::half(v)
    } else if k == KF32 {
        f32::from_bits(v as u32) as f64
    } else {
        f64::from_bits(v as u64)
    }
}
/// Folds an operation on floats. That of `f32` may be done in `f64` and rounded once more: for these five that is
/// exact.
#[cold]
fn ffold(o: u8, a: i64, b: i64, k: u8) -> Option<i64> {
    let (x, y) = (value(a, k), value(b, k));
    let r = match o {
        op::MUL => x * y,
        op::ADD => x + y,
        op::SUB => x - y,
        op::DIV => x / y,
        op::REM => x % y,
        op::EQ => return Some((x == y) as i64),
        op::NE => return Some((x != y) as i64),
        op::LT => return Some((x < y) as i64),
        op::GT => return Some((x > y) as i64),
        op::LE => return Some((x <= y) as i64),
        op::GE => return Some((x >= y) as i64),
        _ => return None,
    };
    Some(bits(r, k))
}
/// `v`, of kind `from`, as kind `to`.
pub fn fcast(v: i64, from: u8, to: u8) -> i64 {
    if (from | to) & FL == 0 {
        return wrap(v, to);
    }
    if from & FL == 0 {
        return if to == KF32 {
            (if from & 4 != 0 { v as f32 } else { v as u64 as f32 }).to_bits() as i64
        } else {
            bits(if from & 4 != 0 { v as f64 } else { v as u64 as f64 }, to)
        };
    }
    let x = value(v, from);
    if to & FL != 0 {
        return bits(x, to);
    }
    match to & 7 {
        0 => x as u8 as i64,
        1 => x as u16 as i64,
        2 => x as u32 as i64,
        3 => x as u64 as i64,
        4 => x as i8 as i64,
        5 => x as i16 as i64,
        6 => x as i32 as i64,
        _ => x as i64,
    }
}
/// Why `fold` gives nothing for these operands of type `ty`, in the words of rustc.
#[cold]
pub fn unfolded(o: u8, a: i64, b: i64, k: u8, ty: &str) -> String {
    let signed = k & 4 != 0;
    let bits = 8u32 << (k & 3);
    let value = |v: i64| {
        let v = if signed {
            v as i128
        } else {
            v as u64 as i128 & ((1i128 << bits) - 1)
        };
        let (min, max) = if signed {
            (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
        } else {
            (0, (1i128 << bits) - 1)
        };
        if v == max {
            format!("`{ty}::MAX`")
        } else if signed && v == min {
            format!("`{ty}::MIN`")
        } else {
            format!("`{v}_{ty}`")
        }
    };
    let is_negated = o == op::NEG || o == op::SUB && signed && a == 0 && b < 0;
    failure(o, b == 0, is_negated, (value(a), value(b)), b)
}
/// The same for operands of 128 bits.
#[cold]
pub fn unfolded128(o: u8, a: u128, b: u128, signed: bool) -> String {
    let value = |v: u128| match (signed, v) {
        (true, v) if v as i128 == i128::MAX => "`i128::MAX`".into(),
        (true, v) if v as i128 == i128::MIN => "`i128::MIN`".into(),
        (true, v) => format!("`{}_i128`", v as i128),
        (false, u128::MAX) => "`u128::MAX`".into(),
        (false, v) => format!("`{v}_u128`"),
    };
    let is_negated = o == op::SUB && signed && a == 0 && (b as i128) < 0;
    failure(o, b == 0, is_negated, (value(a), value(b)), b as i64)
}
/// Why operation `o` of `x` and `y` fails. `by_zero`: `y` is 0. `shift`: how far is shifted, if it is.
#[cold]
fn failure(o: u8, by_zero: bool, is_negated: bool, (x, y): (String, String), shift: i64) -> String {
    match o {
        op::DIV if by_zero => format!("attempt to divide {x} by zero"),
        op::REM if by_zero => format!("attempt to calculate the remainder of {x} with a divisor of zero"),
        op::NEG => format!("attempt to negate {x}, which would overflow"),
        _ if is_negated => format!("attempt to negate {y}, which would overflow"),
        op::SHL => format!("attempt to shift left by `{shift}`, which would overflow"),
        op::SHR => format!("attempt to shift right by `{shift}`, which would overflow"),
        _ => {
            let sign = match o {
                op::MUL => "*",
                op::ADD => "+",
                op::SUB => "-",
                op::DIV => "/",
                op::REM => "%",
                _ => return "constant evaluation overflows or panics".into(),
            };
            format!("attempt to compute `{} {sign} {}`, which would overflow", x.trim_matches('`'), y.trim_matches('`'))
        }
    }
}
/// Folds a checked integer operation, or one on floats; None if it would panic.
pub fn fold(o: u8, a: i64, b: i64, k: u8) -> Option<i64> {
    if k & FL != 0 {
        return ffold(o, a, b, k);
    }
    let ext = |v: i64| if k & 4 != 0 { v as i128 } else { v as u64 as i128 };
    let (x, y) = (ext(a), ext(b));
    let bits = 8i64 << (k & 3);
    let r = match o {
        op::MUL => x * y,
        op::ADD => x + y,
        op::SUB => x - y,
        op::DIV => x.checked_div(y)?,
        op::REM => {
            if y == 0 || (y == -1 && x == -(1i128 << (bits - 1))) {
                return None;
            }
            x % y
        }
        op::SHL | op::SHR => {
            if !(0..bits).contains(&b) {
                return None;
            }
            return Some(if o == op::SHL {
                wrap(a.wrapping_shl(b as u32), k)
            } else {
                wrap((x >> b) as i64, k)
            });
        }
        op::AND => return Some(a & b),
        op::OR => return Some(a | b),
        op::XOR => return Some(a ^ b),
        op::WMUL => return Some(wrap(a.wrapping_mul(b), k)),
        op::WADD => return Some(wrap(a.wrapping_add(b), k)),
        op::WSUB => return Some(wrap(a.wrapping_sub(b), k)),
        op::EQ => (x == y) as i128,
        op::NE => (x != y) as i128,
        op::LT => (x < y) as i128,
        op::GT => (x > y) as i128,
        op::LE => (x <= y) as i128,
        op::GE => (x >= y) as i128,
        _ => return None,
    };
    if (op::EQ..=op::GE).contains(&o) {
        return Some(r as i64);
    }
    let v = r as i64;
    if ext(wrap(v, k)) == r {
        Some(v)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_body() -> Body {
        let mut b = Body {
            bigs: vec![1 << 40, 7],
            params: vec![3, 4],
            sret: 5,
            stop: 2,
            late: true,
            ..Body::default()
        };
        b.open.get_mut().push(Ty::at(9));
        b.hops.push((1, 2));
        b
    }
    #[test]
    fn a_stored_body_is_what_was_built() {
        let mut b = a_body();
        let stored = b.stored();
        // The buffers go on to the next body.
        b.clear();
        let k = stored.ir();
        assert_eq!(
            (k.bigs, k.params, k.open, k.hops),
            (&[1 << 40, 7][..], &[3, 4][..], &[Ty::at(9)][..], &[(1, 2)][..])
        );
        assert_eq!((k.sret, k.stop, k.late, k.insts.len(), k.notes.lines.len()), (5, 2, true, 0, 0));
    }
    #[test]
    fn it_lies_in_an_image_as_it_is() {
        let (mut out, mut told) = (vec![], vec![]);
        let at = a_body().stored().ir().pack(&mut out, &mut told, 0) as usize;
        let k = Ir::unpack(&out.leak()[at..], None);
        assert_eq!(
            (k.bigs, k.params, k.open, k.hops),
            (&[1 << 40, 7][..], &[3, 4][..], &[Ty::at(9)][..], &[(1, 2)][..])
        );
        assert_eq!((k.sret, k.stop, k.late), (5, 2, true));
    }
}
