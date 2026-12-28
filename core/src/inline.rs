//! Puts the bodies of small fns in place of calls (docs/SPEC.md 8.5; the design is in docs/design/inline.md). Works on
//! the finished IR of a fn just before code is made of it:
//! 1. `expand` copies the body, and in place of a call the finished body of the callee (`callee`), with what is passed
//!    in place of its parameters.
//!    Constants are folded on the way, and addresses stay a base and an offset until something needs them as a value.
//! 2. `finish` drops what nobody needs and writes the result by the rules of `ir.rs`: uses, ranges, what crosses calls
//!    and labels, hints. The finished body of a small fn is made once, by whoever asks first. Nobody takes in one that
//!    calls itself, also through others, so it is the same whoever makes it (`callee1`).
use crate::{
    finished::{Finished, Packed, Place},
    glob::*,
    ir::*,
    lines::{Into, Line, Spot},
};
use std::sync::atomic::Ordering::*;
#[path = "large.rs"]
mod large;
#[path = "select.rs"]
pub mod select;

/// Marks where a loop starts and ends: `a` = 1 or 2.
const MARK: u8 = op::NOP;
/// How many places `values` leaves before a loop without another in it, and how many of them it may use for what is
/// computed there; `finish` takes all or none.
const ROOM: usize = 8;
const LIFTED: u32 = 6;
/// So few elements are copied one after the other. (With `memset` that made the shortest fills 1 ns faster and those of
/// seven 1.5 ns slower, for more code.)
const SHORT_COPY: u32 = 16;
/// Limits: of the body of a callee of core, a closure or a derived one, or with `#[inline]`; of what a fn may grow by;
/// of calls in calls; of the memory that a callee brings to the frame, and four times that for all of them.
pub const HINTED: usize = 100;
/// The same where the program has no `-O`: programs are as fast, and it is less work.
const FEW: usize = 40;
/// The same on wasm: `HINTED` makes programs a tenth larger there and not faster.
const WASM: usize = 60;
/// The same with `#[inline(always)]`, and how much memory such a one may bring. Generic code on vectors, as that of
/// memchr and aho-corasick, is made of these, and has its vectors in registers only if it is one fn.
const EAGER: usize = 500;
const EAGER_FRAME: u32 = 4096;
/// No limit is above it, but for `EAGER`.
const MOST: usize = 128;
const LARGE: usize = 4000;
const DEEP: u32 = 12;
/// The `drop` of a type that is longer is called, except in loops.
const GLUE: u32 = 12;
const FRAME: u32 = 256;
/// Values of more bytes are not copied where one place will do, see `Inl::one_place`.
const SMALL: u32 = 64;
/// `Func::inl`.
pub const HINT_: u8 = 1;
pub const NEVER: u8 = 2;
/// The linker knows its name.
pub const OUT: u8 = 4;
/// Of core: a lint is about its calls, see denied.rs.
pub const LOOK: u8 = 8;
/// With `HINT_`: `#[inline(always)]`. (16 is `collect::NEWFN`.)
pub const ALWAYS: u8 = 32;
/// Has `f` limits of its own for `#[inline(always)]`? Not on wasm, where programs are to be small.
fn has_always(g: &G, f: CallableBits) -> bool {
    g.pw == 8 && f.as_fn().is_some_and(|f| f >= NBF && g.fns[f].inl & ALWAYS != 0)
}
/// `Ir::info`: its only `RET` is at its end.
pub const SINGLE: u32 = 1;
/// It may write to memory that is not its own, or what it calls.
const WRITES: u32 = 2;
/// It writes its result through `sret`.
const PUTS: u32 = 4;
/// `Local::flags`: in memory, and nothing writes to it or has its address.
const READ: u8 = 32;
/// The finished bodies, by fn and arguments.
pub struct Done {
    maps: [std::sync::Mutex<
        std::collections::HashMap<(CallableBits, Ty), &'static Place, std::hash::BuildHasherDefault<Mix>>,
    >; 64],
    /// Those that were given up because of an error.
    given_up: std::sync::Mutex<Vec<CallableBits>>,
}
impl Done {
    /// What was made of these is not right any more.
    pub fn forget(&self, stale: &std::collections::HashSet<CallableBits>) {
        self.maps
            .iter()
            .for_each(|m| m.lock().unwrap().retain(|k, _| !stale.contains(&k.0)));
    }
    /// Those that were given up since this was asked.
    pub fn given_up(&self) -> Vec<CallableBits> {
        std::mem::take(&mut self.given_up.lock().unwrap())
    }
    pub fn slot(&self, f: CallableBits, t: Ty) -> &'static Place {
        self.maps[(f.bits() ^ t.bits().wrapping_mul(7)) as usize & 63]
            .lock()
            .unwrap()
            .entry((f, t))
            .or_insert_with(|| Box::leak(Box::default()))
    }
}
impl Default for Done {
    fn default() -> Self {
        Done { maps: std::array::from_fn(|_| Default::default()), given_up: Default::default() }
    }
}
#[derive(Default)]
pub struct Mix(u64);
impl std::hash::Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!()
    }
    fn write_u32(&mut self, x: u32) {
        self.0 = (self.0.rotate_left(23) ^ x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// What reads: 1: `a`, 2: `b`, 4: more in `extra`; 8: only computes.
static READS: [u8; 256] = {
    let mut t = [0; 256];
    let mut o = 0;
    while o < 256 {
        let i = o as u8;
        t[o] = has_a(i) as u8
            | has_b(i) as u8 * 2
            | matches!(i, op::COPY | op::FILL | op::CALL | op::CALLG | op::ACAS) as u8 * 4
            | pure_(i) as u8 * 8;
        o += 1;
    }
    t
};
/// See `READS`.
#[inline]
pub fn reads(o: u8) -> u8 {
    READS[o as usize]
}
const fn pure_(o: u8) -> bool {
    matches!(o, op::UMULH | op::UN | op::ROR | op::BITS | op::LOAD | op::PADD | op::FIELD | op::ELEM | op::CAST
        | op::WMUL..=op::GE | op::AND..=op::OR | op::NOT | op::WNEG | op::SIZEOF | op::ACONST | op::ACADDR | op::FNADDR
            | op::THREAD | op::FCONST | op::ISVAR | op::DISC | op::PICK)
}
const fn has_b(o: u8) -> bool {
    matches!(o, op::MUL..=op::GE | op::STORE | op::ELEM | op::CHKIDX..=op::CHKNE | op::SET | op::RET | op::RETG
        | op::UMULH | op::ROR | op::PICK | op::ASTORE..=op::AMIN)
}
const fn has_a(o: u8) -> bool {
    !matches!(
        o,
        op::LABEL
            | op::JMP
            | op::CALL
            | op::CALLG
            | op::SET
            | op::COPY
            | op::FILL
            | op::SIZEOF
            | op::ACONST
            | op::ACADDR
            | op::FNADDR
            | op::THREAD
            | op::TRAP
            | op::NOP
            | op::FENCE
            | op::FCONST
            | op::RET2
            | op::INITP
            | op::MOVEP
            | op::VARP
            | op::DSET
    )
}
fn is_ref(t: Ty) -> bool {
    let m = mods(t);
    t != Ty::NONE && matches!(if m >> 3 != 0 { m >> 3 } else { m }, 1..=2)
}
/// Are values of these types the same bits in a register? Not those smaller than a word, which are extended by their
/// sign.
fn alike(g: &G, s: Ty, t: Ty) -> bool {
    let k = |t: Ty| {
        if t == Ty::NONE {
            0
        } else if mods(t) != 0 {
            if g.is_fat(t) {
                0
            } else {
                g.pk
            }
        } else {
            g.layout(t).kind
        }
    };
    let (x, y) = (k(s), k(t));
    // A body may be taken in where the value is known, and a number of 32 bits is kept by its sign.
    (x | y) & FL == 0 && x & 3 == y & 3 && 1 << (x & 3) >= g.pw && (x & 3 == 3 || (x ^ y) & 4 == 0) && x != 0 && y != 0
}
/// A part of a value may have the type of a reference though it is 0 (`None`): as an integer that is copied.
fn plain(t: Ty) -> Ty {
    if is_ref(t) {
        t::USIZE
    } else {
        t
    }
}
/// `G::inner`, but not the type of a reference for what only has one in it, such as an `Option`: that may be 0.
fn word(g: &G, t: Ty) -> Ty {
    let i = g.inner(t);
    if i == t || !is_ref(i) || g.is_fat(i) {
        i
    } else {
        t::USIZE
    }
}
/// Takes a copy out.
fn nop(s: &mut State, n: usize) {
    s.ins[n] = Inst::NOP;
}
/// Is it a vector of 16 bytes, maybe in structs?
fn g_vec(g: &G, t: Ty) -> bool {
    let l = g.layout(t);
    l.kind == 0
        && (l.size == 16 && l.align() == 16
            || l.size == 32 && l.align() == 32 && g.target.arch == crate::target::Arch::X64)
}
/// Is there something to drop in `b`, or on the way of a panic through it?
pub fn busy(g: &G, b: &Ir) -> bool {
    b.ndrops != 0 && b.drops(g)
        || b.nodes
            .iter()
            .any(|n| n.x & N_STATE != 0 || n.x & N_TO == 0 && g.needs_drop(res(g, b.ltres, n.ty)))
}
/// May a panic come out of it?
fn throws(o: u8) -> bool {
    READS[o as usize] & 8 == 0
        && !matches!(
            o,
            op::STORE
                | op::SET
                | op::WHEN
                | op::COPY
                | op::FILL
                | op::LABEL
                | op::JMP
                | op::BRT
                | op::BRF
                | op::RET
                | op::RETG
                | op::RET2
                | op::NOP
                | op::DSET
                | op::SETVAR
                | op::FENCE
                | op::HIDE
                | op::ALOAD..=op::ACAS
        )
}
/// Not of `STORE` and `COPY`: may it write to memory?
pub fn writes(o: u8) -> bool {
    matches!(
        o,
        op::FILL | op::CALL | op::CALLG | op::DSET | op::SETVAR | op::PICK | op::DROP | op::FENCE | op::HIDE | op::ALOAD
            ..=op::ACAS
    )
}
#[inline(always)]
pub fn each_ref(ins: &mut Inst, extra: &mut [u32], mut f: impl FnMut(&mut Ref)) {
    let m = READS[ins.op as usize];
    if m & 1 != 0 && ins.a != NOREF {
        f(&mut ins.a);
    }
    if m & 2 != 0 && ins.b != NOREF {
        f(&mut ins.b);
    }
    if m & 4 != 0 {
        match ins.op {
            op::COPY | op::FILL => {
                let e = &mut extra[ins.a as usize..];
                f(&mut e[0]);
                f(&mut e[2]);
            }
            op::ACAS => {
                let e = &mut extra[ins.b as usize..];
                f(&mut e[0]);
                f(&mut e[1]);
            }
            _ => {
                let e = &mut extra[ins.b as usize..];
                let n = (e[0] & NARGS) as usize;
                for r in &mut e[1..2 + n] {
                    if *r != NOREF {
                        f(r);
                    }
                }
            }
        }
    }
}

/// `z` bytes at `a` + `o` are the value `v` of type `ty`; versions of `a` and `v`.
#[derive(Clone, Copy)]
struct Cell {
    a: Ref,
    o: u32,
    z: u32,
    ty: Ty,
    v: Ref,
    va: u32,
    vv: u32,
}
#[derive(Clone, Copy)]
struct Loc {
    ty: Ty,
    flags: u8,
    /// In how many loops it is made.
    depth: u8,
    /// Of a drop flag.
    starts: Starts,
    /// Its address is a value somewhere.
    esc: bool,
    reads: u32,
}
/// What stands for a local of the body that is copied: a value; or with `mem` the place `r` + `off` that holds one of
/// type `ty`.
#[derive(Clone, Copy)]
struct Sub {
    r: Ref,
    off: u32,
    ty: Ty,
    mem: bool,
}
/// What is passed for a register of the callee.
#[derive(Clone, Copy)]
enum Arg {
    Val(Ref, u32),
    Mem((Ref, u32), u32, Ty),
}
/// Where the result of a callee goes: its `sret`, is that where a scalar goes too, the locals for up to two words, and
/// the label at the end.
#[derive(Clone, Copy)]
struct Ret {
    sret: (Ref, u32),
    gret: bool,
    l: (u32, u32),
    end: u32,
    single: bool,
}

#[derive(Default)]
struct State {
    /// What a local had was stored where it was to be copied to: see `unread`.
    maybe: bool,
    readers: Vec<u32>,
    /// Something in it says that nothing gets there.
    nots: bool,
    /// The branches that `values` made, in order.
    brs: Vec<u32>,
    /// The last branch that `values` made.
    behind: Behind,
    /// See `select.rs`: arithmetic has no checks.
    wraps: bool,
    snaps: Vec<(u32, Ref)>,
    /// What is in memory, of this block: see `cell`.
    cells: Vec<Cell>,
    /// It has calls with `SIMDC`, see `merge`.
    vecs: bool,
    /// It copies something larger from a local to another, see `chain`.
    large: bool,
    /// The same of more than `SMALL` bytes, see `one_place`.
    huge: bool,
    ins: Vec<Inst>,
    /// `at` has places of what went before a loop, out of order.
    moved: bool,
    extra: Vec<u32>,
    locals: Vec<Loc>,
    bigs: Vec<i64>,
    gcalls: Vec<(CallableBits, u32, u32)>,
    refs: Vec<u32>,
    map: Vec<(Ref, u32)>,
    subs: Vec<Sub>,
    stack: Vec<(u32, Ty)>,
    /// Per loop around here with a test that comes at its end: where that is in `old`, and the label of the body.
    /// `ends`: where loops end.
    tops: Vec<(u32, u32, u32)>,
    ends: Vec<u32>,
    /// Loops that `finish` turns, and those of them around here.
    turns: Vec<Turn>,
    turned: Vec<Turn>,
    args: Vec<Arg>,
    dead: bool,
    /// The last code was `nowhere`: what is known at its end is not so where it jumped to.
    lost: bool,
    took: u32,
    calls: u32,
    /// What callees brought to it.
    frame: u32,
    out: Body,
    to: Vec<u32>,
    /// Of an instruction of the result: calls before it << 8 | loops around it.
    deep: Vec<u32>,
    open: Vec<u32>,
    /// See `home`: a local of the body that is copied, and what it is here.
    homes: Vec<(u32, u32)>,
    // See `split` and `values`.
    acc: Vec<Acc>,
    cops: Vec<Cop>,
    /// What is written, in order: a local, and if that is in memory where in it and as what type, or `NONE`: anywhere.
    sets: Vec<(u32, u32, Ty)>,
    lsets: Vec<(u32, u32)>,
    pos: Vec<u32>,
    parts: Vec<Part>,
    first: Vec<u32>,
    /// When a local got a part last, or stayed whole.
    when: Vec<u32>,
    split: bool,

    /// Where `ins` has `LABEL`s, before `values`.
    labs: Vec<u32>,
    /// Is one of `locals` a drop flag?
    flags: bool,
    old: Vec<Inst>,
    left: Vec<u32>,
    vals: Vec<Ref>,
    kn: Vec<Ref>,
    log: Vec<(u32, Ref, u32)>,
    grave: Vec<u32>,
    jumps: Vec<Jump>,
    cps: Vec<(u32, u32)>,
    cph: Vec<u32>,
    als: Vec<Alias>,
    alh: Vec<u32>,
    after: Vec<(u32, u32)>,
    /// The next place in it.
    aft: u32,
    facts: Vec<Fact>,
    runs: Vec<Run>,
    /// The last write to memory in this run, and in all of the code so far; + 1.
    mem: u32,
    memory: u32,
    had: Vec<Had>,
    /// The last of `had` in each slot; of an earlier body unless `had` says the same slot (the upper 8 bits of the
    /// hash).
    heads: Vec<u32>,
    /// How often locals changed.
    ver: Vec<u32>,
    cse: bool,
    jump: bool,
    lift: bool,
    /// Parameters whose memory nobody writes to, by size.
    still: Vec<u32>,
    /// The free places before the loop.
    free: std::ops::Range<u32>,
    /// Nothing has happened in the loop yet.
    sure: bool,
    /// In which loop a local changes.
    inl: Vec<u32>,
    loops: u32,
    quiet: bool,
    now: u32,
    /// Counts jumps: the time for `log`.
    tick: u32,
    block: u32,
    /// Loops around the body that is copied.
    base: usize,
    known: bool,
    /// `Ir::at` of the code so far, by its instructions, and of `old`; the next one there. `place`: the token that
    /// panics of the callee being copied tell instead of their own, or 0. What is due in a panic, as in `Ir`: of the
    /// code so far, and of `old`; the nodes, with the paths of all bodies, and the node that is due now. `ndrops`:
    /// `DROP`s.
    due: Vec<(u32, u32)>,
    due0: Vec<(u32, u32)>,
    nodes: Vec<Node>,
    paths: Vec<Path>,
    up: u32,
    nmap: Vec<u32>,
    /// Addresses that nodes need, by operand of the body that is copied, and the local each is kept in.
    kept: Vec<(Ref, u32)>,
    ndrops: u32,
    /// `Ir::lines` likewise, and `Ir::into`; the last note; the callee that is copied, as in `Line::into`.
    lines: Vec<Line>,
    lines0: Vec<Line>,
    into: Vec<Into>,
    line: Option<(Spot, u32)>,
    within: u32,
    at: Vec<At>,
    at0: Vec<At>,
    ac: usize,
    place: u32,
    /// `place`, or else where a panic is, is not told in place of the caller of the fn that all goes into: see
    /// `places::HERE`.
    here: bool,
    /// The fn has `#[track_caller]`.
    track: bool,
    /// `Ir::lib` of all that is in it.
    lib: u8,
}
/// A read or write of what a local in memory holds; `w`: a write.
#[derive(Clone, Copy)]
struct Acc {
    l: u32,
    off: u32,
    ty: Ty,
    w: bool,
}
/// A copy with such a local on one side at least; the other may be `NONE`.
#[derive(Clone, Copy)]
struct Cop {
    d: u32,
    doff: u32,
    s: u32,
    soff: u32,
    ty: Ty,
    /// When it was looked at, see `State::when`.
    at: u32,
}
/// A part of a local that is split, in a list per local (`first`, `next`: + 1), and the local that it becomes.
#[derive(Clone, Copy)]
struct Part {
    off: u32,
    size: u32,
    ty: Ty,
    loc: u32,
    sets: u32,
    next: u32,
}
/// A loop whose test, from label `lab` to branch `br`, comes to its end, where `jmp` leads back; `at`: its `MARK`,
/// `body`: the label behind the test.
#[derive(Clone, Copy)]
struct Turn {
    at: u32,
    lab: u32,
    br: u32,
    jmp: u32,
    body: u32,
}
/// How many instructions such a test may have.
const HEAD: usize = 6;
/// See `nowhere`: how many instructions such a fn has.
const SHORT: usize = 12;
/// Where a jump leads: to `to`, or behind instruction `behind` of the old code; with a `test`: to the first if its
/// outcome is `yes`, else to the other.
struct Way {
    to: u32,
    behind: u32,
    test: Ref,
    yes: bool,
}
/// A stretch of the new code in which each instruction is behind the one before, from `start` on. It comes behind
/// instruction `end` of stretch `up`; the last write to memory before that is `mem`, + 1.
#[derive(Clone, Copy, Default)]
struct Run {
    start: u32,
    up: u32,
    end: u32,
    mem: u32,
    /// How many are above it, and one of those further up, see `meet`.
    depth: u32,
    far: u32,
}
/// So many instructions with the same hash are looked at. Loads from data all have the same one: a `match` with
/// thousands of strings would look at all of them for each arm. The other ones in the slot do not count, as which these
/// are depends on the numbers of the operands.
const ALIKE: u32 = 64;
/// The last place that both `x` and `y` are behind, each a stretch and an instruction in it.
fn meet(runs: &[Run], mut x: (u32, u32), mut y: (u32, u32)) -> (u32, u32) {
    while x.0 != y.0 {
        // A stretch has a higher number than those above it.
        let (low, high) = if x.0 > y.0 { (&mut x, y.0) } else { (&mut y, x.0) };
        let run = runs[low.0 as usize];
        // Not as far as the other one, where it counts at which instruction one comes in.
        *low = if run.far > high {
            (run.far, 0)
        } else {
            (run.up, run.end)
        };
    }
    (x.0, x.1.min(y.1))
}
/// Something computed before: instruction `at`, whose value is `v`; `a` and `b`: how often its operands had changed.
#[derive(Clone, Copy, Default)]
struct Had {
    /// See `hash`; the one before it in its slot.
    hash: u32,
    next: u32,
    at: u32,
    v: Ref,
    a: u32,
    b: u32,
}
/// The first jump to a label: when (`tick`), how long `grave` was, and how many there are. `run`: behind what all of
/// them are.
#[derive(Clone, Copy, Default)]
struct Jump {
    at: u32,
    grave: u32,
    n: u32,
    run: u32,
    end: u32,
    mem: u32,
    /// With one: what is known there, as in `facts`.
    fact: Fact,
    /// The same of the last locals that were set, in `snaps`, and of the last fact.
    snap: (u32, u32),
    last: Fact,
}
/// `r` is `v`, or `not` that, from `at` (`tick`) on.
#[derive(Clone, Copy)]
struct Fact {
    r: Ref,
    v: i64,
    not: bool,
    at: u32,
}
/// `facts` of them were there before the branch at `branch`, and hold on both of its ways.
#[derive(Clone, Copy, Default)]
struct Behind {
    branch: u32,
    facts: usize,
}
impl Default for Fact {
    fn default() -> Self {
        Fact { r: NOREF, v: 0, not: false, at: 0 }
    }
}
/// `t` stands for what a local held at `slot`; `next`: + 1.
#[derive(Clone, Copy)]
struct Alias {
    t: u32,
    slot: u32,
    next: u32,
}

/// The opposite of each from `EQ` on.
const NOT: [u8; 6] = {
    let mut t = [0; 6];
    let l = [(op::EQ, op::NE), (op::LT, op::GE), (op::GT, op::LE)];
    let mut i = 0;
    while i < 3 {
        t[(l[i].0 - op::EQ) as usize] = l[i].1;
        t[(l[i].1 - op::EQ) as usize] = l[i].0;
        i += 1;
    }
    t
};

impl Sub {
    fn at(self, l: &mut Loc, depth: u8) -> Sub {
        l.depth = depth;
        self
    }
}
/// Does the result of the call with `extra` and the type `ty` come in registers, though the call has a place for it?
/// The body did not know its type. That place has to be a local.
pub fn kept_from_registers(g: &G, extra: &[u32], ty: Ty) -> bool {
    if extra[0] & GRET == 0 || ty == t::NEVER {
        return false;
    }
    // A `Box` or an `Option<&T>` travels as the pointer that it is.
    let ty = g.inner(ty);
    mods(ty) != 0 && g.is_fat(ty) || g.layout(ty).kind != 0
}
/// See `Inl::sort`.
pub const SORTS: usize = 8;
pub struct Inl<'g> {
    pub g: &'g G,
    /// What `gains` found.
    gain: std::collections::HashMap<(CallableBits, Ty), bool, std::hash::BuildHasherDefault<Mix>>,
    /// See `flat.rs`.
    pub flats: bool,
    pub flatter: Option<crate::flat::Flat>,
    /// Those of the program, or if it has the usual ones those of the library, which are the same with `-O`.
    opt: crate::opt::Opt,
    s: Box<State>,
    pool: Vec<Box<State>>,
    /// The parts of types that are copied: where they are in `leafs`, and how many; `NONE`: it has none.

    /// Of a type and `few`: a range of `leafs`.
    leaf: std::collections::HashMap<(Ty, u32), (u32, u32), std::hash::BuildHasherDefault<Mix>>,
    leafs: Vec<(u32, u32, Ty)>,
    own: Vec<Own>,
    /// What `callee` found last, by fn and arguments: 0: nothing, 1: a body that comes later than this one in the
    /// order, 2: none, else a body.
    seen: [Vec<(CallableBits, Ty, Packed)>; SORTS],
    /// Which of these: 1 and 4 for what `pre::other` says, 2 with `few`.
    sort: usize,
    /// The limit is `FEW`.
    pub few: bool,
    /// What is made for itself: see `pre::BIG`.
    alone: Option<(CallableBits, Ty)>,
    /// The fn that is made.
    root: Option<CallableBits>,
    path: Vec<(CallableBits, Ty, u32, bool)>,
    ring: Vec<(CallableBits, Ty, u32)>,
    /// A fn calls itself with other types each time. Until `path` is empty nothing more is taken in, and nobody takes
    /// in what is on it.
    endless: bool,
    volatile: [u32; 2],
    /// The real library's fns that ask `ub_checks()`, and whether there are any.
    ub: [u32; 2],
    memcmp: u32,
    asks: bool,
    /// The instance that is made, while the image is; nothing once it has `CHECKS`.
    pub inst: u32,
    limit: usize,
    empty: Ty,
    /// See `takes`.
    said: Box<[Option<(CallableBits, CallableBits)>; 1024]>,
    /// Makes the IR of a fn of another crate.
    first: Option<crate::fx::Fx<'g>>,
}

impl<'g> Inl<'g> {
    pub fn new(g: &'g G) -> Self {
        let opt = if g.libopt {
            crate::opt::Opt::level(crate::opt::Level::Quick)
        } else {
            g.opt
        };
        let ub = ["check_language_ub", "check_library_ub"].map(|n| g.syms.find(n).unwrap_or(NONE));
        Inl {
            g,
            gain: Default::default(),
            flats: g.libopt,
            flatter: None,
            opt,
            root: None,
            s: Default::default(),
            pool: vec![],
            leaf: Default::default(),
            leafs: vec![],
            own: vec![],
            seen: [const { vec![] }; SORTS],
            alone: None,
            sort: 0,
            few: false,
            ub,
            memcmp: g.syms.find("memcmp").unwrap_or(NONE),
            asks: ub[0] != NONE,
            path: vec![],
            ring: vec![],
            endless: false,
            volatile: ["read_volatile", "write_volatile"].map(|n| g.syms.find(n).unwrap_or(NONE)),
            inst: NONE,
            limit: opt.limit as usize,
            empty: g.intern_tuple(&[]),
            said: Box::new([None; 1024]),
            first: None,
        }
    }

    // ------------------------------------------------------------ the callee
    /// The first body of fn or closure `f`, if it has one and may be taken in at all.
    pub fn first(&mut self, f: CallableBits) -> Option<&'static Kept> {
        let g = self.g;
        self.takes(f);
        let p = if let Some(c) = f.as_closure() {
            g.clo_ir(c, &mut self.first)?
        } else {
            let of = f;
            let f = f.expect_fn();
            let x = &g.fns[f];
            // With a global allocator these have another body, also in the code of the image, which knows nothing of
            // it.
            if x.code.is_of_alloc() {
                return None;
            }
            // These look at who calls them, or are something else than what is written there.
            if x.intr == intr::CALLER || g.of_linker(x.intr) {
                return None;
            }
            // `cold_path` is never inlined, too, but has nothing in it.
            if f < NBF
                || !x.has_body()
                || x.cabi
                || x.vari
                || x.opaques.is_some() && !self.known(of)
                || x.inl & NEVER != 0 && g.tok(x.body()) >> 6 > 1
                || self.volatile.contains(&x.name)
            {
                return None;
            }
            if !x.derived() && g.tok(x.body()) >> 6 > 8 * self.limit(of).max(HINTED) as u32 {
                return None;
            }
            if let Some(k) = g.body(f.into()).filter(|_| !crate::instances::is_of_allocator(g, f)) {
                k
            } else {
                if crate::instances::is_of_allocator(g, f) {
                    let fx = self.first.get_or_insert_with(|| crate::fx::Fx::new(g));
                    return Some(crate::instances::dep_body(g, f, fx));
                }
                if let Some(k) = g.old_ir(crate::pre::FNIR, f.bits()) {
                    crate::instances::body_slot(g, f.into()).put(k);
                    return Some(k);
                }
                // Code of a project is the same whichever program is the first to need it.
                if g.win.no == 0 && f >= g.base.fns && f < g.dfn0.peek() {
                    return None;
                }
                let fx = self.first.get_or_insert_with(|| crate::fx::Fx::new(g));
                crate::instances::dep_body(g, f, fx)
            }
        };
        // The text of a naked fn is all of its code.
        Some(p).filter(|p| p.lib & crate::pre::NAKED == 0)
    }
    /// Without what is only done if `ub_checks()`: else what checks its arguments, such as `ptr::copy_nonoverlapping`,
    /// would be too long.
    fn len(&self, b: &Kept) -> usize {
        let (l, mut n) = (b.insts, b.insts.len());
        if !self.asks || n > 512 {
            return n;
        }
        for (p, i) in l.iter().enumerate() {
            if i.op != op::BRF || rk(i.a) != TMP {
                continue;
            }
            let c = l[ri(i.a)];
            if !(c.op == op::SIZEOF && c.a == intr::UB as u32
                || c.op == op::CALL
                    && c.a & GENF == 0
                    && FnId::at(c.a) >= NBF
                    && self.ub.contains(&self.g.fns[FnId::at(c.a)].name))
            {
                continue;
            }
            if let Some(q) = l[p..].iter().position(|x| x.op == op::LABEL && x.b == i.b) {
                n -= q;
            }
        }
        n
    }
    /// Is it known what is behind an `impl Trait` in `f`? For a library it is, and the code that is made for its image
    /// has to be that which a program would make.
    fn known(&self, f: CallableBits) -> bool {
        let g = self.g;
        f.as_fn()
            .is_some_and(|f| g.old.making || g.win.no != 0 || f < g.base.fns && g.seen.load(Relaxed))
    }
    /// What `f` makes; nothing if it cannot, which who asks for code of it will tell.
    pub fn with(&mut self, f: impl FnOnce(&'g G, &mut crate::fx::Fx<'g>) -> &'static Kept) -> Option<&'static Kept> {
        let g = self.g;
        let fx = self.first.get_or_insert_with(|| crate::fx::Fx::new(g));
        match crate::guard(|| f(g, fx)) {
            Ok(k) => Some(k),
            Err(_) => {
                self.first = None;
                None
            }
        }
    }
    /// See `Fx::relaxed_of`.
    pub fn relaxed(&mut self, f: FnId) -> u64 {
        let g = self.g;
        self.first.get_or_insert_with(|| crate::fx::Fx::new(g)).relaxed_of(f)
    }
    /// Has `f` `#[inline(always)]`, and is it to be done here?
    fn eager(&self, f: CallableBits) -> bool {
        !self.few && has_always(self.g, f)
    }
    fn limit(&self, f: CallableBits) -> usize {
        let g = self.g;
        if self.eager(f) {
            return EAGER.max(self.limit);
        }
        let hinted = |f: FnId| g.fns[f].inl & HINT_ != 0;
        if f.as_fn()
            .is_none_or(|f| g.win.no != 0 || f < g.base.fns || f >= g.dfn0.peek() || hinted(f.into()))
        {
            let h = if g.pw != 4 {
                HINTED
            } else if g.opt.has(crate::opt::SMALL) {
                if f.as_fn().is_none_or(hinted) {
                    FEW
                } else {
                    self.limit
                }
            } else {
                WASM
            };
            if self.few { FEW.min(h) } else { h }.max(self.limit)
        } else {
            self.limit
        }
    }
    /// The finished body of `f` for arguments `t` (a tuple type), if it is small enough to be made and calls itself
    /// nowhere, not through others either.
    pub fn callee(&mut self, f: CallableBits, t: Ty) -> Option<&'static Kept> {
        let k = self.callee0(f, t);
        // Also who does not take it in depends on what it depends on: with other checks it might be small enough.
        if self.g.old.making {
            let lib = k.or_else(|| self.first(f)).map_or(0, |k| k.lib) & crate::pre::DEPENDS;
            self.s.lib |= lib;
            if lib != 0 && self.path.is_empty() && self.inst != NONE {
                self.g.note_inst(self.inst, crate::pre::CHECKS);
                self.inst = NONE;
            }
        }
        // Only a body with checks of its own can take in others that have them.
        k.filter(|k| k.lib & crate::pre::CHECKED & !self.s.lib == 0)
    }
    /// Notes that the body being made depends on that of `f`.
    #[inline]
    fn takes(&mut self, f: CallableBits) {
        if self.g.win.no == 0 {
            return;
        }
        let Some(by) = self.path.last().map(|x| x.0).or(self.root).filter(|by| *by != f) else {
            return;
        };
        // Mostly it has said so before.
        let at = &mut self.said
            [(f.bits().wrapping_mul(0x9E37_79B1) ^ by.bits().wrapping_mul(0x85EB_CA77)) as usize >> 13 & 1023];
        if *at != Some((f, by)) {
            *at = Some((f, by));
            self.g.taken.note(f, by);
        }
    }
    fn callee0(&mut self, f: CallableBits, t: Ty) -> Option<&'static Kept> {
        self.takes(f);
        let t = if t == self.empty { t::UNIT } else { t };
        // What it calls of the library has the checks of `ub_checks()` or not, as its own crate wants.
        if !self.g.old.odd.is_empty() && self.is_apart(f) {
            return None;
        }
        let c = (f.bits().wrapping_mul(0x9E37_79B1) ^ t.bits().wrapping_mul(0x85EB_CA77)) as usize >> 13 & 4095;
        let e = self.seen[self.sort][c];
        if e.2 == Packed::default() || (e.0, e.1) != (f, t) {
            // One that is being made, or was found to be in a circle with one that is.
            if let Some(n) = self
                .path
                .iter()
                .position(|x| (x.0, x.1) == (f, t))
                .map(|n| n as u32)
                .or_else(|| self.ring.iter().find(|x| (x.0, x.1) == (f, t)).map(|x| x.2))
            {
                let x = self.path.last_mut().unwrap();
                x.2 = x.2.min(n);
                self.path[n as usize].3 = true;
                return None;
            }
            if self.alone != Some((f, t)) {
                let n = self.g.noted(f, t);
                if n & crate::pre::BIG != 0 || n & crate::pre::OWN != 0 && !self.at_home() {
                    return None;
                }
            }
            let r = self.callee1(f, t);
            // While a circle is not all seen, each call into it counts.
            if !matches!(r, Finished::NotYet) && (!matches!(r, Finished::Ring) || self.ring.is_empty()) {
                self.seen[self.sort][c] = (f, t, r.into());
            }
            return self.there(r);
        }
        let k = self.there(e.2.into())?;
        if f < self.g.base.fns.into()
            && self.own_fn(f)
            && self.alone != Some((f, t))
            && !self.at_home()
            && self.g.noted(f, t) & crate::pre::OWN != 0
        {
            return None;
        }
        Some(k)
    }
    /// The body that `r` has. Whether `r` is endless this thread may only know from another one, which came first.
    #[inline]
    fn there(&mut self, r: Finished) -> Option<&'static Kept> {
        match r {
            Finished::There(k) => Some(k),
            Finished::Endless => {
                self.endless |= !self.path.is_empty();
                None
            }
            _ => None,
        }
    }
    /// Has the code of `f`, a fn of a crate of the program, other checks than what it would be put into?
    #[cold]
    fn is_apart(&self, f: CallableBits) -> bool {
        let here = crate::pre::other();
        self.g
            .fn_of(f)
            .is_some_and(|f| f >= NBF && !self.g.in_lib(self.g.fns[f].module))
            && self.g.checks_of(f, here) != here
    }
    /// The result may not depend on who asks first. So nobody takes in a fn of a circle, and what is in one is found
    /// by Tarjan's algorithm: `path` has the fns being made here, each with the first of them that it reaches. Another
    /// thread may be at the same fn. It would have to wait for one that this thread is at, so waits only if there is
    /// none; otherwise both make it.
    fn callee1(&mut self, f: CallableBits, t: Ty) -> Finished {
        let g = self.g;
        // Many are there already, made by who may.
        let slot = g.done[self.sort].slot(f, t);
        if let p @ (Finished::Circle | Finished::There(_)) = slot.now() {
            return p;
        }
        let made = f.as_fn().is_some_and(|f| matches!(f, FSPREAD | FSHIM));
        let Some(mut k) = (if made {
            self.with(|_, fx| {
                let l = g.tuple_of(t);
                if f == FSPREAD {
                    fx.spread(l)
                } else {
                    fx.shim(false, l)
                }
                fx.b.keep(g)
            })
        } else {
            self.first(f)
        }) else {
            return Finished::Never;
        };
        if k.stop != 0
            || k.cabi
            || !k.hops.is_empty()
            || k.insts.len() > 4 * self.limit(f) && self.len(k) > 4 * self.limit(f)
        {
            return Finished::Never;
        }
        let done = self.known(f);
        if k.late && !done {
            return Finished::Never;
        }
        if self.path.len() > 300 {
            // Each fn on the path would go a dozen calls further than what it takes in, and `path` has room for more on
            // the way back: that never ends, and nothing is made whose depth `push_inst` could see.
            self.endless |= self.path.iter().filter(|x| x.0 == f).count() >= 30;
            return Finished::NotYet;
        }
        let (mut patience, mut tired) = (None, 0);
        loop {
            match slot.now() {
                Finished::NotYet => {
                    if slot.change(Finished::NotYet, Finished::Making).is_ok() {
                        break;
                    }
                }
                Finished::Making => {
                    if self.path.is_empty() {
                        crate::par::wait(&mut tired);
                        let since = patience.get_or_insert_with(crate::waits::Patience::new);
                        since.spent(|| "the finished body of a fn".into());
                    } else {
                        break;
                    }
                }
                // Who else is in the circle has to be seen here.
                Finished::Ring => break,
                p => return p,
            }
        }
        struct Fail<'g>(&'static Place, &'g Done, CallableBits);
        impl Drop for Fail<'_> {
            fn drop(&mut self) {
                if std::thread::panicking() {
                    self.1.given_up.lock().unwrap().push(self.2);
                }
                let _ = self.0.change(Finished::Making, Finished::Never);
            }
        }
        let _f = Fail(slot, &g.done[self.sort], f);
        let mut r = Finished::Never;
        // The others of a circle that ends here.
        let mut others = vec![];
        let raw = (!made).then_some(k);
        // One for arguments without a size is read in another way.
        let mut ok = true;
        if !made && t != t::UNIT && (g.tuple_of(t).iter().any(|t| g.no_size(*t)) || crate::instances::is_open(g, k, t))
        {
            match if f.is_closure() {
                None
            } else {
                self.with(|_, fx| crate::instances::wide_body(g, f.expect_fn(), Some(t), fx))
            } {
                Some(w)
                    if w.open.iter().all(|x| g.no_size(g.subst(*x, g.tuple_of(t))))
                        && w.insts.len() <= 4 * self.limit(f)
                        && w.stop == 0
                        && (!w.late || done)
                        && w.hops.is_empty() =>
                {
                    k = w
                }
                _ => ok = false,
            }
        }
        if ok {
            let me = self.path.len() as u32;
            self.path.push((f, t, me, false));
            let mut own = self.own.pop().unwrap_or_default();
            let new = self.pool.pop().unwrap_or_default();
            let old = std::mem::replace(&mut self.s, new);
            let k0 = k;
            let k = if made {
                k
            } else {
                let wide = raw.is_some_and(|r| !std::ptr::eq(r, k));
                self.flat(f, k, wide)
                    .filter(|k| wide || !crate::instances::is_open(g, k, t))
                    .unwrap_or(k)
            };
            let args = if t == t::UNIT { self.empty } else { t };
            let mut b = k.instance(g, args, &mut own);
            // `flat` keeps nothing of what is dropped when.
            if !std::ptr::eq(k0, k) && busy(g, &b) {
                b = k0.instance(g, args, &mut own);
            }
            let ok = !self.skips(&b);
            if ok {
                if b.deadb {
                    b.required(g);
                }
                self.run(&b);
            }
            let (_, _, low, hit) = self.path.pop().unwrap();
            if low < me {
                r = Finished::Ring;
                // Those that reached no further than this one, which leaves `path`, reach as far as it does.
                for x in &mut self.ring {
                    if x.2 >= me {
                        x.2 = low;
                    }
                }
                self.ring.push((f, t, low));
                let x = self.path.last_mut().unwrap();
                x.2 = x.2.min(low);
            } else {
                if hit {
                    r = Finished::Ring;
                }
                others.extend(self.ring.extract_if(.., |x| x.2 >= me));
                if ok && !matches!(r, Finished::Ring) {
                    r = if self.endless {
                        Finished::Endless
                    } else {
                        Finished::There(self.s.out.store(g))
                    };
                }
                self.endless &= !self.path.is_empty();
            }
            let used = std::mem::replace(&mut self.s, old);
            self.pool.push(used);
            self.own.push(own);
        }
        // The first result counts.
        let r = match slot.change(Finished::Making, r) {
            Ok(()) => r,
            Err(p) => p,
        };
        if !matches!(r, Finished::Ring) || others.is_empty() {
            return r;
        }
        // Without this each of them would go around the circle again when it is asked for. Another thread that is at
        // one of them and does not go on here has a result already: its slot is at `Ring`.
        for (f, t, _) in others {
            let _ = g.done[self.sort].slot(f, t).change(Finished::Ring, Finished::Circle);
        }
        let _ = slot.change(Finished::Ring, Finished::Circle);
        Finished::Circle
    }
    /// See `pre::BIG`.
    pub fn is_big(g: &G, f: CallableBits, k: &Kept) -> bool {
        let (most, frame) = if has_always(g, f) {
            (EAGER.max(MOST), EAGER_FRAME)
        } else {
            (MOST, FRAME)
        };
        k.least() as usize > most || k.frame > frame
    }
    /// See `pre::OWN`.
    pub fn is_own(&self, f: CallableBits, k: &Kept) -> bool {
        k.ncalls > 0 && self.own_fn(f)
    }
    fn own_fn(&self, f: CallableBits) -> bool {
        f.as_fn().is_some_and(|f| {
            let x = &self.g.fns[f];
            x.np == 0 && x.inl & HINT_ == 0
        })
    }
    /// Is what asks for a body itself written in the library?
    fn at_home(&self) -> bool {
        let Some(f) = self.path.last().map(|x| x.0).or(self.root) else {
            return false;
        };
        // In a project all crates are away from home.
        let end = if self.g.win.no == 0 {
            self.g.base.fns
        } else {
            FnId::at(self.g.win.first_row())
        };
        if f.is_closure() {
            let c = f.expect_closure();
            c < self.g.base.clos || self.g.fn_of(f).is_some_and(|f| f < end)
        } else {
            f < end.into()
        }
    }
    /// May the pass gain more by body `f` of the library, an instance of which the program needs, than it takes? With a
    /// loop, or with a call of something that may be small.
    pub fn gains(&mut self, f: CallableBits) -> bool {
        if let Some(r) = self.gain.get(&(f, t::UNIT)) {
            return *r;
        }
        let g = self.g;
        let r = self.first(f).is_none_or(|k| {
            k.loops.len() > 1
                || k.insts.iter().any(|i| {
                    matches!(i.op, op::CALL | op::CALLG) && {
                        let c = if i.a & GENF != 0 {
                            k.gcalls[(i.a & !GENF) as usize].0
                        } else {
                            FnId::at(i.a).into()
                        };
                        match c.get() {
                            Callable::Closure(_) | Callable::Fn(FCALL | FCLONE | FSPREAD) => true,
                            Callable::Fn(f) => {
                                f >= NBF
                                    && (g.fns[f].of_trait().is_some()
                                        || self.first(c).is_some_and(|x| x.insts.len() <= 4 * self.limit(c)))
                            }
                        }
                    }
                })
        });
        self.gain.insert((f, t::UNIT), r);
        r
    }
    /// The body for code of its own, where a call of it is left.
    pub fn alone(&mut self, f: CallableBits, t: Ty) -> Option<&'static Kept> {
        self.start(f);
        self.alone = Some((f, if t == self.empty { t::UNIT } else { t }));
        // Not `callee`: nothing takes it in here, so what `s` still knows of the body before does not matter.
        self.callee0(f, t)
    }
    fn start(&mut self, root: CallableBits) {
        self.begin_other();
        self.root = Some(root);
    }
    /// For what is no body of one fn.
    fn begin_other(&mut self) {
        self.root = None;
        self.alone = None;
        self.path.clear();
        self.ring.clear();
        self.endless = false;
        let other = crate::pre::other();
        self.sort = other.ub as usize | (self.few as usize) << 1 | (other.overflow as usize) << 2;
        if self.seen[self.sort].is_empty() {
            self.seen[self.sort] = vec![(FCLONE.into(), t::UNIT, Packed::default()); 4096];
        }
    }

    // ------------------------------------------------------------ making instructions
    fn put(&mut self, op: u8, x: Mode, ty: Ty, a: u32, b: u32) -> Ref {
        let s = &mut self.s;
        s.ins.push(Inst { op, uses: 0, x, ty, a, b });
        s.to.push(0);
        mk(TMP, s.ins.len() as u32 - 1)
    }
    /// The last instruction panics as `a` says.
    #[inline(always)]
    fn say(&mut self, a: Option<At>) {
        if let Some(a) = a {
            let i = self.s.ins.len() as u32 - 1;
            let a = self.told(a);
            self.s.at.push(At { i, ..a });
        }
    }
    /// What `a` of the body that is copied is in the fn that all goes into.
    fn told(&self, a: At) -> At {
        let s = &self.s;
        let here = s.track && (a.here() || s.here);
        At {
            tok: if s.place != 0 && !a.here() { s.place } else { a.tok },
            kind: a.what() | if here { crate::places::HERE } else { 0 },
            i: a.i,
        }
    }
    /// The same for one in place of the instruction of `old` that is looked at.
    #[inline(always)]
    fn say_old(&mut self) {
        let s = &mut *self.s;
        while s.ac < s.at0.len() && s.at0[s.ac].i < s.now {
            s.ac += 1;
        }
        if let Some(a) = s.at0.get(s.ac) {
            if a.i == s.now {
                s.at.push(At { i: s.ins.len() as u32 - 1, ..*a });
            }
        }
    }
    /// An amount to shift by, modulo `bits`.
    fn within(&mut self, y: Ref, bits: i64) -> Ref {
        if let Some(v) = self.cval(y) {
            return self.imm(v & (bits - 1));
        }
        let t = arg_ty(&self.s.ins, |l| self.s.locals[l].ty, y);
        let t = if t == Ty::NONE || mods(t) != 0 { t::USIZE } else { t };
        let m = self.imm(bits - 1);
        self.u(y);
        self.put(op::AND, Mode::NONE, t, y, m)
    }
    /// Counts a use.
    #[inline(always)]
    fn u(&mut self, r: Ref) -> Ref {
        if r != NOREF {
            match rk(r) {
                TMP => self.s.to[ri(r)] += 1,
                LOC => self.s.locals[ri(r)].reads += 1,
                ADDR => self.s.locals[ri(r)].esc = true,
                _ => {}
            }
        }
        r
    }
    fn local(&mut self, ty: Ty, flags: u8) -> u32 {
        let depth = self.s.open.len() as u8;
        self.s
            .locals
            .push(Loc { ty, flags, depth, starts: Starts::UNASKED, esc: false, reads: 0 });
        self.s.locals.len() as u32 - 1
    }
    fn label(&mut self) -> u32 {
        self.s.refs.push(0);
        self.s.refs.len() as u32 - 1
    }
    fn imm(&mut self, v: i64) -> Ref {
        if (-(1 << 28)..1 << 28).contains(&v) {
            mk(IMM, v as u32 & 0x1fff_ffff)
        } else {
            self.s.bigs.push(v);
            mk(BIG, self.s.bigs.len() as u32 - 1)
        }
    }
    #[inline]
    fn cval(&self, r: Ref) -> Option<i64> {
        match rk(r) {
            IMM => Some(((r << 3) as i32 >> 3) as i64),
            BIG => Some(self.s.bigs[ri(r)]),
            _ => None,
        }
    }
    /// The address as a value.
    #[inline(always)]
    fn solid(&mut self, a: (Ref, u32)) -> Ref {
        if a.1 == 0 {
            a.0
        } else {
            self.u(a.0);
            self.put(op::PADD, Mode::NONE, t::UNIT, a.0, a.1)
        }
    }
    fn load(&mut self, a: (Ref, u32), o: u32, t: Ty) -> Ref {
        if let Some(v) = self.of_const(a.0, a.1.wrapping_add(o), t) {
            return v;
        }
        if rk(a.0) == ADDR {
            self.s
                .acc
                .push(Acc { l: ri(a.0) as u32, off: a.1.wrapping_add(o), ty: t, w: false });
        } else {
            self.u(a.0);
        }
        self.put(op::LOAD, Mode::NONE, t, a.0, a.1.wrapping_add(o))
    }
    /// What is at `a` + `o`, if that is within the value of a const: a `const { .. }` in a fn with parameters is such.
    #[inline(always)]
    fn of_const(&mut self, a: Ref, o: u32, t: Ty) -> Option<Ref> {
        if a != NOREF && (rk(a) == TMP && self.s.ins[ri(a)].op == op::ACADDR || rk(a) == OBJ) && t != Ty::NONE {
            self.of_const1(a, o, t)
        } else {
            None
        }
    }
    #[cold]
    #[inline(never)]
    fn of_const1(&mut self, a: Ref, o: u32, t: Ty) -> Option<Ref> {
        let (g, k) = (self.g, kind(self.g, t));
        if mods(t) != 0 || k == 0 || k & FL != 0 || !(t::BOOL..t::STR).contains(&t) {
            return None;
        }
        let ob = if rk(a) == OBJ {
            let ob = g.ob(ri(a));
            if !ob.cst {
                return None;
            }
            ob
        } else {
            let i = self.s.ins[ri(a)];
            let v = crate::ceval::inst(g, ConstId::at(i.a), Ty::of_bits(i.b));
            if g.kinsts[v as usize].holds != 0 {
                return None;
            }
            g.ob(crate::ceval::obj(g, v) as usize)
        };
        let v = ob.number(o, 1 << (k & 3))?;
        Some(self.imm(wrap(v as i64, k)))
    }
    /// The outcome of `x o 1`, `EQ` or `NE`, if `x` is how many bits of a number are set, as in `is_power_of_two`:
    /// counting them takes long, and this is `n ^ n - 1 > n - 1`. What is counted has just been read, so a local is
    /// still the same.
    #[cold]
    #[inline(never)]
    fn one_bit(&mut self, x: Ref, o: u8) -> Option<Ref> {
        if x == NOREF || rk(x) != TMP || self.g.pw != 8 {
            return None;
        }
        let i = self.s.ins[ri(x)];
        let at = if i.op == op::CAST && i.a != NOREF && rk(i.a) == TMP {
            ri(i.a)
        } else {
            ri(x)
        };
        if at + 2 < self.s.ins.len() {
            return None;
        }
        let i = self.s.ins[at];
        let k = kind(self.g, i.ty);
        if !matches!(k, 10 | 11) {
            return None;
        }
        if i.op != op::UN || i.b != un::CTPOP {
            return None;
        }
        self.u(i.a);
        let less = self.put(op::WSUB, Mode::NONE, i.ty, i.a, mk(IMM, 1));
        self.u(i.a);
        self.u(less);
        let bits = self.put(op::XOR, Mode::NONE, i.ty, i.a, less);
        self.u(bits);
        self.u(less);
        Some(self.put(if o == op::EQ { op::GT } else { op::LE }, Mode::NONE, i.ty, bits, less))
    }
    /// The outcome of `x o y`, if `y` alone tells it: `x` itself or 0.
    #[inline(always)]
    fn neutral(&self, o: u8, t: Ty, x: Ref, y: Ref) -> Option<Ref> {
        if y != NOREF && rk(y) == IMM && ri(y) <= 1 {
            self.neutral1(o, t, x, ri(y))
        } else {
            None
        }
    }
    #[inline(never)]
    fn neutral1(&self, o: u8, t: Ty, x: Ref, c: usize) -> Option<Ref> {
        if x == NOREF || !matches!(rk(x), TMP | LOC) || kind(self.g, t) & FL != 0 {
            return None;
        }
        match (o, c) {
            (op::REM, 1) | (op::WMUL | op::MUL | op::AND, 0) => Some(mk(IMM, 0)),
            (op::MUL | op::WMUL | op::DIV, 1)
            | (op::ADD | op::SUB | op::WADD | op::WSUB | op::OR | op::XOR | op::SHL | op::SHR, 0) => Some(x),
            _ => None,
        }
    }
    fn store(&mut self, a: (Ref, u32), t: Ty, v: Ref) {
        let a = if a.1 > Inst::FAR { (self.solid(a), 0) } else { a };
        if rk(a.0) == ADDR {
            self.s.acc.push(Acc { l: ri(a.0) as u32, off: a.1, ty: t, w: true });
            self.s.sets.push((ri(a.0) as u32, a.1, t));
        } else {
            self.u(a.0);
            self.wild();
        }
        self.u(v);
        self.put(op::STORE, Mode::at_offset(a.1), t, a.0, v);
    }
    /// Notes for the loops around it that something that is no local may be written.
    fn wild(&mut self) {
        if self.s.sets.last().is_none_or(|x| x.0 != NONE) {
            self.s.sets.push((NONE, 0, Ty::NONE));
        }
    }
    fn set(&mut self, l: u32, v: Ref) {
        self.u(v);
        self.s.sets.push((l, 0, Ty::NONE));
        self.put(op::SET, Mode::NONE, t::UNIT, l, v);
    }
    fn copy(&mut self, op: u8, x: Mode, t: Ty, d: (Ref, u32), s: (Ref, u32)) {
        if op == op::COPY && (rk(d.0) == ADDR || rk(s.0) == ADDR) {
            let l = |r: Ref| if rk(r) == ADDR { ri(r) as u32 } else { NONE };
            self.s
                .cops
                .push(Cop { d: l(d.0), doff: d.1, s: l(s.0), soff: s.1, ty: t, at: 0 });
            if rk(d.0) == ADDR {
                self.s.sets.push((ri(d.0) as u32, d.1, t));
            } else {
                self.u(d.0);
                self.wild();
            }
            if rk(d.0) == ADDR && rk(s.0) == ADDR && !(self.s.large && self.s.huge) {
                let n = self.g.layout(t).size;
                if !self.s.large && d.1 | s.1 == 0 && n > 8 {
                    self.s.large = self.leaves(t).is_none();
                }
                if n > SMALL {
                    self.s.huge = true;
                }
            } else if rk(s.0) == ADDR && !self.s.huge {
                self.s.huge = self.g.layout(t).size > SMALL;
            }
            if rk(s.0) != ADDR {
                self.u(s.0);
            } else if s.0 == d.0 {
                self.u(s.0);
            }
        } else {
            if op == op::FILL && rk(d.0) == ADDR && !self.s.huge {
                self.s.huge = self.g.layout(t).size as u64 * s.1 as u64 > SMALL as u64;
            }
            self.u(d.0);
            self.u(s.0);
            self.wild();
        }
        let e = self.s.extra.len() as u32;
        self.s.extra.extend([d.0, d.1, s.0, s.1]);
        self.put(op, x, t, e, 0);
    }
    /// Is the pointer `p` of the program known to lead to `off` in `to`, a local without room for `n` bytes there?
    fn past(&self, p: Ref, to: Ref, off: u32, n: u64) -> bool {
        if rk(p) == ADDR || rk(to) != ADDR {
            return false;
        }
        let ty = self.s.locals[ri(to)].ty;
        ty != Ty::NONE && off as u64 + n > self.g.layout(ty).size as u64
    }
    /// A loop starts (`a` = 1) or ends (2). `lsets`: the part of `sets` that is in it; its number goes with the start.
    fn mark(&mut self, a: u32) {
        if a == 1 {
            self.s.sets.push((NONE - 1, 0, Ty::NONE));
        }
        let n = self.s.sets.len() as u32;
        if a == 1 {
            self.s.lsets.push((n, NONE));
            let b = self.s.lsets.len() as u32 - 1;
            self.put(MARK, Mode::NONE, t::UNIT, 1, b);
        } else {
            if let Some(x) = self.s.lsets.iter_mut().rev().find(|x| x.1 == NONE) {
                x.1 = n;
            }
            self.put(MARK, Mode::NONE, t::UNIT, 2, 0);
        }
    }
    /// `LABEL` in the first walk, for `values` to find.
    fn mark_label(&mut self, l: u32) -> Ref {
        let k = self.s.ins.len() as u32;
        self.s.labs.push(k);
        self.put(op::LABEL, Mode::NONE, t::UNIT, l, 0)
    }
    fn jmp(&mut self, l: u32) {
        self.s.refs[l as usize] += 1;
        self.put(op::JMP, Mode::NONE, t::UNIT, l, 0);
        self.s.dead = true;
    }
    fn val(&mut self, a: Arg) -> (Ref, u32) {
        match a {
            Arg::Val(r, o) => (r, o),
            Arg::Mem(a, o, t) => (self.load(a, o, t), 0),
        }
    }

    // ------------------------------------------------------------ the first walk
    /// Local `l` of `b`.
    #[inline(always)]
    fn sub(&mut self, b: &Ir, s0: usize, l: usize) -> Sub {
        let x = self.s.subs[s0 + l];
        if x.r != NOREF {
            x
        } else {
            self.sub1(b, s0, l)
        }
    }
    #[inline(never)]
    fn sub1(&mut self, b: &Ir, s0: usize, l: usize) -> Sub {
        let g = self.g;
        // Two next to each other are one here.
        let x = if l > 0 && b.locals[l - 1].flags & PAIR != 0 {
            let y = self.sub(b, s0, l - 1);
            Sub { off: g.pw, ..y }
        } else {
            let y = b.locals[l];
            let depth = (self.s.base + y.depth as usize).min(self.s.open.len()) as u8;
            let n0 = self.s.locals.len();
            let ty = if y.ty == Ty::NONE { y.ty } else { res(g, b.ltres, y.ty) };
            if y.flags & PAIR != 0 {
                let n = self.local(g.intern_tuple(&[t::USIZE, t::USIZE]), MEM);
                Sub { r: mk(ADDR, n), off: 0, ty: t::USIZE, mem: true }
            } else if y.flags & MEM != 0 {
                let n = self.local(ty, MEM);
                let t = if ty == Ty::NONE || mods(ty) == 0 && g.layout(ty).kind == 0 {
                    t::USIZE
                } else {
                    ty
                };
                Sub { r: mk(ADDR, n), off: 0, ty: t, mem: true }
            } else {
                let n = self.local(ty, 0);
                Sub { r: mk(LOC, n), off: 0, ty, mem: false }
            }
            .at(&mut self.s.locals[n0], depth)
        };
        self.s.subs[s0 + l] = x;
        x
    }
    /// Operand `r` of `b` as base and offset; only an address has one that is not 0.
    #[inline(always)]
    fn at(&mut self, b: &Ir, w: &Walk, r: Ref) -> (Ref, u32) {
        match rk(r) {
            TMP => {
                if r == NOREF {
                    (r, 0)
                } else {
                    self.s.map[w.m0 + ri(r)]
                }
            }
            LOC => {
                if r == NOREF {
                    (r, 0)
                } else {
                    let x = self.sub(b, w.s0, ri(r));
                    if x.mem {
                        (self.load((x.r, x.off), 0, x.ty), 0)
                    } else {
                        (x.r, x.off)
                    }
                }
            }
            ADDR => {
                let x = self.sub(b, w.s0, ri(r));
                if !x.mem {
                    fail(0, "internal: address of a value");
                }
                (x.r, x.off)
            }
            BIG => {
                let v = b.bigs[ri(r)];
                (self.imm(v), 0)
            }
            _ => (r, 0),
        }
    }
    #[inline(always)]
    fn m(&mut self, b: &Ir, w: &Walk, r: Ref) -> Ref {
        if r == NOREF {
            return r;
        }
        let a = self.at(b, w, r);
        self.solid(a)
    }
    /// Does the variable behind `r`, an operand of `b`, change after `n`?
    fn moves(b: &Ir, r: Ref, n: usize) -> bool {
        r != NOREF && rk(r) == LOC && b.locals[ri(r)].last_mod as usize > n
    }

    /// The drop flag `l` of `b`.
    fn dflag(&mut self, b: &Ir, w: &Walk, l: u32) -> u32 {
        let x = self.s.subs[w.s0 + l as usize];
        if x.r != NOREF {
            return ri(x.r) as u32;
        }
        debug_assert!(b.locals[l as usize].flags & DFLAG != 0);
        self.s.flags = true;
        let n = self.local(Ty::NONE, MEM | DFLAG);
        let y = &mut self.s.locals[n as usize];
        (y.depth, y.esc) = (0, true);
        self.s.subs[w.s0 + l as usize] = Sub { r: mk(ADDR, n), off: 0, ty: Ty::NONE, mem: true };
        n
    }
    /// What is left at `x` of `extra`, see `Left::Parts`.
    fn left(&mut self, b: &Ir, w: &Walk, x: u32) -> u32 {
        let x = x as usize;
        let n = b.extra[x] as usize;
        let g = self.g;
        let l: Vec<u32> = b.extra[x + 1..x + 1 + 2 * n]
            .chunks(2)
            .flat_map(|c| {
                [
                    c[0] + w.p0,
                    if c[1] == ST_DEAD || c[1] == ST_LIVE {
                        c[1]
                    } else {
                        // Without drop glue for these parameters there is no flag.
                        let y = b.locals[c[1] as usize];
                        if y.ty != Ty::NONE && !g.needs_drop(res(g, b.ltres, y.ty)) {
                            ST_DEAD
                        } else {
                            self.dflag(b, w, c[1])
                        }
                    },
                ]
            })
            .collect();
        let e = self.s.extra.len() as u32;
        self.s.extra.push(n as u32);
        self.s.extra.extend(l);
        e
    }
    /// Before a body with something to drop is copied: its paths, its flags, and room for the addresses that its nodes
    /// need.
    #[inline(never)]
    fn owing(&mut self, b: &Ir, w: &Walk, own: bool) {
        let g = self.g;
        self.s.paths.extend(
            b.paths
                .iter()
                .map(|p| Path { par: if p.par == NONE { NONE } else { p.par + w.p0 }, ..*p }),
        );
        // A flag of the fn itself has its value from the beginning.
        if own {
            for l in 0..b.locals.len() {
                let y = b.locals[l];
                if y.flags & DFLAG != 0
                    && y.starts != Starts::UNASKED
                    && (y.ty == Ty::NONE || g.needs_drop(res(g, b.ltres, y.ty)))
                {
                    let l = self.dflag(b, w, l as u32);
                    self.put(op::DSET, Mode::flag(y.starts == Starts::ON), t::UNIT, l, 0);
                }
            }
        }
        if !g.unwinds {
            return;
        }
        for n in b.nodes {
            if rk(n.p) != ADDR && g.needs_drop(res(g, b.ltres, n.ty)) && !self.s.kept[w.k0..].iter().any(|k| k.0 == n.p)
            {
                let l = self.local(t::USIZE, MEM);
                let y = &mut self.s.locals[l as usize];
                (y.depth, y.esc) = (0, true);
                self.s.kept.push((n.p, l));
                if rk(n.p) == LOC
                    && self.s.subs[w.s0 + ri(n.p)].r != NOREF
                    && (own || b.sret == n.p || b.params.iter().any(|p| p & 0x3fff_ffff == ri(n.p) as u32))
                {
                    self.hold(b, w, n.p);
                }
            }
        }
    }
    /// The address `r` of `b` was made: is it one that a node needs?
    #[inline(never)]
    fn hold(&mut self, b: &Ir, w: &Walk, r: Ref) {
        let Some(&(_, l)) = self.s.kept[w.k0..].iter().find(|k| k.0 == r) else {
            return;
        };
        if rk(r) == TMP && rk(self.s.map[w.m0 + ri(r)].0) == ADDR {
            return;
        }
        let v = self.m(b, w, r);
        self.store((mk(ADDR, l), 0), t::USIZE, v);
    }
    /// Where the value of a node is: the place, and `N_AT` if that has its address.
    fn seat(&mut self, b: &Ir, w: &Walk, p: Ref, off: u32) -> (Ref, u32, u32) {
        let x = match rk(p) {
            ADDR => self.at(b, w, p),
            TMP => self.s.map[w.m0 + ri(p)],
            _ => (NOREF, 0),
        };
        if x.0 != NOREF && rk(x.0) == ADDR {
            self.s.locals[ri(x.0)].esc = true;
            return (x.0, x.1.wrapping_add(off), 0);
        }
        let Some(&(_, l)) = self.s.kept[w.k0..].iter().find(|k| k.0 == p) else {
            fail(0, "internal: a panic does not find what to drop")
        };
        (mk(ADDR, l), off, N_AT)
    }
    /// Node `i` of `b`, or what is due where `b` is taken in.
    #[inline(never)]
    fn node(&mut self, b: &Ir, w: &Walk, i: u32) -> u32 {
        let g = self.g;
        let (mut l, mut i, mut up) = (vec![], i, w.up);
        while i != NONE {
            let x = self.s.nmap[w.n0 + i as usize];
            if x != NONE - 1 {
                up = x;
                break;
            }
            l.push(i);
            i = b.nodes[i as usize].up;
        }
        for i in l.into_iter().rev() {
            let n = b.nodes[i as usize];
            let ty = res(g, b.ltres, n.ty);
            if g.needs_drop(ty) && !self.idle(ty, 0) && !(n.is_of_callee() && g.consumed(ty)) {
                let (p, off, at) = if n.x & N_AT != 0 {
                    let x = self.seat(b, w, n.p, 0);
                    if x.1 != 0 || x.2 != 0 {
                        fail(0, "internal: a panic does not find what to drop");
                    }
                    (x.0, n.off, N_AT)
                } else {
                    self.seat(b, w, n.p, n.off)
                };
                let x = n.other_bits();
                let y = match n.left() {
                    Left::IfFlag(flag) => self.dflag(b, w, flag),
                    Left::Parts(at) => self.left(b, w, at),
                    Left::All => NONE,
                };
                self.s.nodes.push(Node { ty, p, off, x: x | at, b: y, up });
                up = self.s.nodes.len() as u32 - 1;
            }
            self.s.nmap[w.n0 + i as usize] = up;
        }
        up
    }
    /// From here on `up` is due.
    fn owe(&mut self, up: u32) {
        let s = &mut *self.s;
        s.up = up;
        let n = s.ins.len() as u32;
        if s.due.last().map_or(NONE, |d| d.1) != up {
            if s.due.last().is_some_and(|d| d.0 == n) {
                s.due.pop();
            }
            s.due.push((n, up));
        }
    }

    /// An async body that goes on sets the home of a temporary that was made before it stopped. Then that is a
    /// variable: `homes` has it from `h0` on.
    #[cold]
    fn home(&mut self, b: &Ir, w: &Walk, n: usize, h0: usize) {
        let i = b.insts[n];
        if !i.crosses() {
            return;
        }
        let l = crate::cg::cross(b, n) as u32;
        let Some(&(_, l)) = self.s.homes[h0..].iter().find(|h| h.0 == l) else {
            return;
        };
        let v = self.m(b, w, mk(TMP, n as u32));
        self.set(l, v);
        self.s.map[w.m0 + n] = (mk(LOC, l), 0);
    }
    /// Copies `b`. `own`: for a callee, where its result goes; its parameters are in `subs` by now. Gives the result of
    /// one with a single `RET`.
    fn expand(&mut self, b: &Ir, own: Option<Ret>, s0: usize, depth: u32) -> ((Ref, u32), (Ref, u32)) {
        let g = self.g;
        let w = Walk {
            m0: self.s.map.len(),
            s0,
            l0: self.s.refs.len() as u32,
            n0: self.s.nmap.len(),
            k0: self.s.kept.len(),
            p0: self.s.paths.len() as u32,
            up: self.s.up,
        };
        let none = (NOREF, 0);
        let mut result = (none, none);
        self.s.map.resize(w.m0 + b.insts.len(), (mk(IMM, 0), 0));
        self.s.refs.resize(w.l0 as usize + b.labels.len(), 0);
        let lt = b.ltres;
        let rt = |t: Ty| {
            if !t.is_local() || t == Ty::NONE {
                t
            } else {
                res(g, lt, t)
            }
        };
        let lab = |l: u32| {
            let mut l = l;
            while b.labels[l as usize].alias != 0 {
                l = b.labels[l as usize].alias;
            }
            w.l0 + l
        };
        let o0 = self.s.open.len();
        let base = std::mem::replace(&mut self.s.base, o0);
        let never = |l: u32| b.labels[(l - w.l0) as usize].refs & NOWAY != 0;
        let mut li = 1; // loops are in the order of their starts
                        // The next one of `lines`, and the first of the callees in `b`.
        let mut nl = 0;
        let i0 = if b.notes.into.is_empty() {
            0
        } else {
            self.s.hold_into(b, rt)
        };
        let mut lend = u32::MAX; // the end of the innermost open one
        let h0 = self.s.homes.len();
        let mut ac = 0; // the next one of `at`
                        // What is due: the next one of `due`, the node that holds in `b`, and the one that is told so
                        // far.
        let (mut nd, mut top, mut said) = (0, NONE, NONE);
        let due: &[(u32, u32)] = if g.unwinds { b.due } else { &[] };
        if b.ndrops != 0 || !due.is_empty() {
            self.s.nmap.resize(w.n0 + b.nodes.len(), NONE - 1);
            self.owing(b, &w, own.is_some());
        }
        let held = self.s.kept.len() > w.k0;
        // Where something of `due`, `lines` or `at` is next.
        let mut next = 0;
        let (mut when, mut omit) = ((NONE, NONE), OnlyIf::Always);
        for (n, i) in b.insts.iter().enumerate() {
            if when.0 != NONE && !(i.op == op::SET && i.only_if() == OnlyIf::True) {
                when = self.arms(when, i.is_arm());
            }
            if self.s.homes.len() > h0 && !self.s.dead && i.op != op::RET2 && n != 0 {
                if n > 1 && b.insts[n - 1].op == op::RET2 {
                    self.home(b, &w, n - 2, h0);
                }
                self.home(b, &w, n - 1, h0);
            }
            if held && !self.s.dead && i.op != op::RET2 && n != 0 {
                if n > 1 && b.insts[n - 1].op == op::RET2 {
                    self.hold(b, &w, mk(TMP, n as u32 - 2));
                }
                self.hold(b, &w, mk(TMP, n as u32 - 1));
            }
            while n as u32 >= lend {
                self.s.open.pop();
                self.mark(2);
                lend = if self.s.open.len() > o0 {
                    *self.s.open.last().unwrap()
                } else {
                    u32::MAX
                };
            }
            while li < b.loops.len() && b.loops[li].start as usize <= n {
                let l = b.loops[li];
                li += 1;
                if l.end as usize > n && !self.s.dead {
                    self.s.open.push(l.end);
                    lend = l.end;
                    self.mark(1);
                }
            }
            if self.s.dead {
                // Nothing jumps from behind to where nothing got to, except in a loop, which is not reached either.
                if i.op == op::LABEL && self.s.refs[lab(i.a) as usize] != 0 {
                    self.s.dead = false;
                    let l = lab(i.a);
                    self.mark_label(l);
                }
                continue;
            }
            let mut told = None;
            if n as u32 >= next {
                while nd < due.len() && due[nd].0 as usize <= n {
                    top = due[nd].1;
                    nd += 1;
                }
                let lines = &b.notes.lines[..];
                if nl < lines.len() && lines[nl].i as usize <= n {
                    while nl < lines.len() && lines[nl].i as usize <= n {
                        nl += 1;
                    }
                    let l = lines[nl - 1];
                    self.s.line(l.spot, if l.into == 0 { self.s.within } else { i0 + l.into });
                }
                if top != said {
                    said = top;
                    let up = self.node(b, &w, top);
                    self.owe(up);
                }
                while ac < b.at.len() && (b.at[ac].i as usize) < n {
                    ac += 1;
                }
                told = b.at.get(ac).copied().filter(|a| a.i as usize == n);
                next = if told.is_some() {
                    n as u32 + 1
                } else {
                    b.at.get(ac)
                        .map_or(u32::MAX, |a| a.i)
                        .min(due.get(nd).map_or(u32::MAX, |d| d.0))
                        .min(lines.get(nl).map_or(u32::MAX, |l| l.i))
                };
            }
            let ty = rt(i.ty);
            let r: (Ref, u32) = match i.op {
                op::LABEL => {
                    let l = lab(i.a);
                    (self.mark_label(l), 0)
                }
                op::JMP => {
                    let l = lab(i.a);
                    if never(l) {
                        self.s.dead = true;
                    } else {
                        self.jmp(l);
                    }
                    continue;
                }
                op::BRT | op::BRF => {
                    let l = lab(i.b);
                    if never(l) {
                        continue;
                    }
                    let c = self.m(b, &w, i.a);
                    if let Some(v) = self.cval(c) {
                        if (v != 0) == (i.op == op::BRT) {
                            self.jmp(l);
                        }
                        continue;
                    }
                    self.s.refs[l as usize] += 1;
                    self.u(c);
                    self.put(i.op, Mode::NONE, t::UNIT, c, l);
                    continue;
                }
                // A branch again, until all is in place.
                op::WHEN => {
                    let c = self.m(b, &w, i.a);
                    if !b.insts[n + 1].is_arm() {
                        continue;
                    }
                    let first = b.insts[n + 1].only_if();
                    if let Some(v) = self.cval(c) {
                        omit = if v != 0 { OnlyIf::False } else { OnlyIf::True };
                        continue;
                    }
                    // The second one of a pair is the end of both arms, once there is one.
                    omit = OnlyIf::Always;
                    when = self.when(c, first == OnlyIf::True);
                    continue;
                }
                op::SET if omit != OnlyIf::Always && i.only_if() == omit => continue,
                op::SET => {
                    let v = self.m(b, &w, i.b);
                    let x = self.sub(b, s0, i.a as usize);
                    if b.stops && !x.mem && rk(i.b) == TMP && b.insts[ri(i.b)].op == op::LOAD {
                        if b.locals[i.a as usize].ty == Ty::NONE {
                            self.s.locals[ri(x.r)].ty = rt(b.insts[ri(i.b)].ty);
                        }
                        if !self.s.homes[h0..].iter().any(|h| h.0 == i.a) {
                            self.s.homes.push((i.a, ri(x.r) as u32));
                        }
                    }
                    if x.mem {
                        self.store((x.r, x.off), x.ty, v);
                    } else {
                        self.set(ri(x.r) as u32, v);
                    }
                    if held {
                        self.hold(b, &w, mk(LOC, i.a));
                    }
                    continue;
                }
                op::LOAD => {
                    let a = self.at(b, &w, i.a);
                    if ty != Ty::NONE && mods(ty) == 0 && g.is_unit(ty) {
                        continue;
                    }
                    (self.load(a, i.b, ty), 0)
                }
                op::STORE => {
                    let v = self.m(b, &w, i.b);
                    let a = self.at(b, &w, i.a);
                    self.store((a.0, a.1.wrapping_add(i.offset())), ty, v);
                    continue;
                }
                op::PADD | op::FIELD => {
                    let o = if i.op == op::PADD {
                        i.b
                    } else {
                        g.field_off(ty, i.b) as u32
                    };
                    let a = self.at(b, &w, i.a);
                    if Self::moves(b, i.a, n) {
                        self.u(a.0);
                        (self.put(op::PADD, Mode::NONE, t::UNIT, a.0, a.1.wrapping_add(o)), 0)
                    } else {
                        (a.0, a.1.wrapping_add(o))
                    }
                }
                op::ELEM => {
                    let k = self.m(b, &w, i.b);
                    let size = g.layout(ty).size;
                    if let Some(c) = self.cval(k) {
                        let o = c.wrapping_mul(size as i64);
                        if (0..1 << 24).contains(&o) && !Self::moves(b, i.a, n) {
                            let a = self.at(b, &w, i.a);
                            self.s.map[w.m0 + n] = (a.0, a.1.wrapping_add(o as u32));
                            continue;
                        }
                    }
                    let a = self.m(b, &w, i.a);
                    self.u(a);
                    self.u(k);
                    (self.put(op::ELEM, Mode::NONE, ty, a, k), 0)
                }
                op::COPY => {
                    let e = i.a as usize;
                    let (d, s) = (self.at(b, &w, b.extra[e]), self.at(b, &w, b.extra[e + 2]));
                    if g.layout(ty).size != 0 {
                        let d = (d.0, d.1.wrapping_add(b.extra[e + 1]));
                        let s = (s.0, s.1.wrapping_add(b.extra[e + 3]));
                        self.copy(op::COPY, i.x, ty, d, s);
                        let n = g.layout(ty).size as u64;
                        let past = self.past(b.extra[e], d.0, d.1, n) || self.past(b.extra[e + 2], s.0, s.1, n);
                        self.s.ins.last_mut().unwrap().b = if past { PAST } else { i.b };
                    }
                    continue;
                }
                op::FILL => {
                    let e = i.a as usize;
                    let (v, d) = (self.m(b, &w, b.extra[e + 2]), self.at(b, &w, b.extra[e]));
                    let c = g.flen(lt, Len::of_bits(b.extra[e + 3]), g.layout(ty).size);
                    let d = (d.0, d.1.wrapping_add(b.extra[e + 1]));
                    self.copy(op::FILL, i.x, ty, d, (v, c));
                    let past = self.past(b.extra[e], d.0, d.1, g.layout(ty).size as u64 * c as u64);
                    self.s.ins.last_mut().unwrap().b = if past { PAST } else { i.b };
                    continue;
                }
                op::CALL | op::CALLG => {
                    let v = self.call(b, &w, n, ty, depth, told);
                    self.s.map[w.m0 + n] = v.0;
                    if n + 1 < b.insts.len() && b.insts[n + 1].op == op::RET2 && v.1 .0 != NOREF {
                        self.s.map[w.m0 + n + 1] = v.1;
                    }
                    continue;
                }
                // Of a callee that was taken in, the call has put it there.
                op::RET2 => {
                    let c = self.s.map[w.m0 + n - 1].0;
                    if self.s.map[w.m0 + n] != (mk(IMM, 0), 0) {
                        continue;
                    }
                    if rk(c) != TMP || !matches!(self.s.ins[ri(c)].op, op::CALL | op::CALLG) {
                        continue;
                    }
                    (self.put(op::RET2, Mode::NONE, ty, c, 0), 0)
                }
                op::CAST => {
                    let from = rt(Ty::of_bits(i.b));
                    // The address of a variable, as another type.
                    let p = self.at(b, &w, i.a);
                    if rk(p.0) == ADDR && self.s.jump && alike(g, ty, from) {
                        self.s.map[w.m0 + n] = p;
                        continue;
                    }
                    let a = self.solid(p);
                    if let Some(v) = self.cval(a) {
                        let k = kind(g, ty);
                        let v = crate::ir::fcast(v, kind(g, from), k);
                        if !(k & FL != 0 && nan(v, k)) {
                            let v = self.imm(v);
                            self.s.map[w.m0 + n] = (v, 0);
                            continue;
                        }
                    }
                    self.u(a);
                    (self.put(op::CAST, Mode::NONE, ty, a, from.bits()), 0)
                }
                op::ACONST => {
                    let t = rt(Ty::of_bits(i.b));
                    let v = crate::ceval::inst(g, ConstId::at(i.a), t);
                    let v = &g.kinsts[v as usize];
                    if v.over {
                        self.put(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
                        self.s.dead = true;
                        continue;
                    }
                    let v = self.imm(v.val);
                    (v, 0)
                }
                op::ACADDR | op::FNADDR => {
                    let t = rt(Ty::of_bits(i.b));
                    if i.op == op::ACADDR && g.kinsts[crate::ceval::inst(g, ConstId::at(i.a), t) as usize].over {
                        self.put(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
                        self.s.dead = true;
                        continue;
                    }
                    (self.put(i.op, Mode::NONE, ty, i.a, t.bits()), 0)
                }
                op::THREAD => (self.put(op::THREAD, Mode::NONE, ty, i.a, NOREF), 0),
                op::FCONST => {
                    let v = b.cval(if kind(g, ty) == KF32 { i.b } else { i.a }).unwrap();
                    (self.imm(v), 0)
                }
                op::SIZEOF => {
                    if i.uses != 0 {
                        let v = g.about(i.a, ty);
                        (self.imm(v), 0)
                    } else {
                        continue;
                    }
                }
                op::NOP | op::INITP | op::MOVEP | op::VARP => continue,
                op::DROP => {
                    if !g.needs_drop(ty) || i.is_of_callee() && g.consumed(ty) || self.idle(ty, 0) {
                        continue;
                    }
                    if (i.left() == Left::All || matches!(i.left(), Left::IfFlag(_)) && g.pw != 4)
                        && depth < DEEP
                        && self.s.ins.len() <= LARGE
                        && self
                            .cheap(ty, if i.may_be_unaligned() { 0 } else { u8::MAX }, 0)
                            .is_some_and(|n| n < 2)
                    {
                        let end = if let Left::IfFlag(flag) = i.left() {
                            let f = self.dflag(b, &w, flag);
                            let c = self.load((mk(ADDR, f), 0), 0, t::BOOL);
                            let end = self.label();
                            self.s.refs[end as usize] += 1;
                            self.u(c);
                            self.put(op::BRF, Mode::NONE, t::UNIT, c, end);
                            end
                        } else {
                            NONE
                        };
                        let a = self.at(b, &w, i.a);
                        self.dropping(a, ty, depth);
                        if end != NONE {
                            self.s.dead = false;
                            self.mark_label(end);
                        }
                        continue;
                    }
                    let a = self.m(b, &w, i.a);
                    let y = match i.left() {
                        Left::IfFlag(flag) => self.dflag(b, &w, flag),
                        Left::Parts(at) => self.left(b, &w, at),
                        Left::All => NONE,
                    };
                    self.u(a);
                    self.wild();
                    self.s.ndrops += 1;
                    self.put(op::DROP, i.without_callee(), ty, a, y);
                    continue;
                }
                op::DSET => {
                    let l = if i.b == 0 {
                        std::slice::from_ref(&i.a)
                    } else {
                        &b.extra[i.a as usize..(i.a + i.b) as usize]
                    };
                    for &l in l {
                        let t = b.locals[l as usize].ty;
                        if t == Ty::NONE || g.needs_drop(res(g, lt, t)) {
                            let f = self.dflag(b, &w, l);
                            self.wild();
                            self.put(op::DSET, i.x, t::UNIT, f, 0);
                        }
                    }
                    continue;
                }
                op::TRAP => {
                    let k = self.s.ins.len();
                    // Nothing gets here: a branch around it is always taken. `values` can say more of it: see
                    // `nowhere`.
                    if i.is_never()
                        && !(self.s.jump && self.s.known)
                        && k != 0
                        && matches!(self.s.ins[k - 1].op, op::BRT | op::BRF)
                    {
                        let j = self.s.ins[k - 1];
                        if j.a != NOREF && rk(j.a) == TMP {
                            self.s.to[ri(j.a)] -= 1;
                        }
                        self.s.ins[k - 1] = Inst::new(op::JMP, t::UNIT, j.b, 0);
                    } else {
                        self.s.nots |= i.is_never();
                        self.put(op::TRAP, i.x, t::UNIT, i.a, i.b);
                        self.say(told);
                    }
                    self.s.dead = true;
                    continue;
                }
                op::RET | op::RETG => {
                    let all = ty;
                    let ty = if i.op == op::RETG { word(g, ty) } else { ty };
                    let Some(o) = own else {
                        if i.op == op::RETG && self.s.split {
                            let (x, y) = (self.at(b, &w, i.a), self.at(b, &w, i.b));
                            let (x, y) = if mods(ty) != 0 && g.is_fat(ty) {
                                (self.load(x, 0, t::USIZE), self.load(x, g.pw, t::USIZE))
                            } else if g.layout(ty).kind != 0 {
                                (self.load(x, 0, ty), NOREF)
                            } else {
                                if !g.is_unit(ty) {
                                    self.copy(op::COPY, Mode::NONE, ty, y, x);
                                }
                                (NOREF, NOREF)
                            };
                            self.u(x);
                            self.u(y);
                            self.put(op::RET, Mode::NONE, t::UNIT, x, y);
                            self.s.dead = true;
                            continue;
                        }
                        let (x, y) = (self.m(b, &w, i.a), self.m(b, &w, i.b));
                        self.u(x);
                        self.u(y);
                        self.put(i.op, Mode::NONE, all, x, y);
                        self.s.dead = true;
                        continue;
                    };
                    let (x, y) = (self.at(b, &w, i.a), self.at(b, &w, i.b));
                    let (x, y) = if i.op == op::RET {
                        (x, y)
                    } else if mods(ty) != 0 && g.is_fat(ty) {
                        ((self.load(x, 0, t::USIZE), 0), (self.load(x, g.pw, t::USIZE), 0))
                    } else if g.layout(ty).kind != 0 {
                        ((self.load(x, 0, ty), 0), none)
                    } else {
                        if !g.is_unit(ty) {
                            self.copy(op::COPY, Mode::NONE, ty, y, x);
                        }
                        (none, none)
                    };
                    if o.gret {
                        let t = if b.ret == Ty::NONE { b.ret } else { word(g, rt(b.ret)) };
                        let fat = t == Ty::NONE || mods(t) != 0 && g.is_fat(t);
                        for (j, v) in [x, y].into_iter().enumerate() {
                            if v.0 != NOREF {
                                let v = self.solid(v);
                                self.store((o.sret.0, o.sret.1 + j as u32 * g.pw), if fat { t::USIZE } else { t }, v);
                            }
                        }
                    } else if o.single {
                        result = (x, y);
                    } else {
                        for (l, v) in [(o.l.0, x), (o.l.1, y)] {
                            if v.0 != NOREF {
                                let v = self.solid(v);
                                self.set(l, v);
                            }
                        }
                    }
                    // From its end it goes on behind the call.
                    if !o.single && n + 1 < b.insts.len() {
                        self.jmp(o.end);
                    }
                    continue;
                }
                op::FENCE => {
                    self.wild();
                    (self.put(i.op, i.x, ty, i.a, i.b), 0)
                }
                op::ACAS => {
                    let e = i.b as usize;
                    let (a, x, y) = (self.m(b, &w, i.a), self.m(b, &w, b.extra[e]), self.m(b, &w, b.extra[e + 1]));
                    for r in [a, x, y] {
                        self.u(r);
                    }
                    self.wild();
                    let e = self.s.extra.len() as u32;
                    self.s.extra.extend([x, y]);
                    (self.put(i.op, Mode::NONE, ty, a, e), 0)
                }
                // An address: it is not a value for them.
                op::ISVAR | op::DISC | op::SETVAR
                    if {
                        let r = self.variant(b, &w, i, ty);
                        if let Some(r) = r {
                            self.s.map[w.m0 + n] = (r, 0);
                        }
                        r.is_some()
                    } =>
                {
                    continue
                }
                op::PICK => {
                    let k = b.insts[ri(i.a)];
                    let own =
                        g.kinsts[crate::ceval::inst(g, ConstId::at(k.a), rt(Ty::of_bits(k.b))) as usize].holds != 0;
                    self.at(b, &w, if own { i.b } else { i.a })
                }
                op::ISVAR | op::DISC | op::SETVAR => {
                    let a = self.m(b, &w, i.a);
                    self.u(a);
                    if writes(i.op) {
                        self.wild();
                    }
                    (self.put(i.op, if i.op == op::SETVAR { i.x } else { Mode::NONE }, ty, a, i.b), 0)
                }
                o => {
                    let m = READS[o as usize];
                    let x = if m & 1 != 0 { self.m(b, &w, i.a) } else { i.a };
                    let mut y = if m & 2 != 0 { self.m(b, &w, i.b) } else { i.b };
                    let mut o = o;
                    // The checks of a fn go with it.
                    if (b.lib & crate::pre::NOCHK != 0 || self.s.lib & crate::pre::CHECKED != 0 && b.nochk(g))
                        && kind(g, ty) & FL == 0
                    {
                        o = crate::cg::wraps(o);
                        if matches!(o, op::SHL | op::SHR) {
                            y = self.within(y, 8 << (kind(g, ty) & 3));
                        }
                    }
                    if o <= op::GE {
                        if let (Some(p), Some(q)) = (self.cval(x), self.cval(y)) {
                            let k = kind(g, ty);
                            if let Some(v) = fold(o, p, q, k).filter(|v| k & FL == 0 || o >= op::EQ || !nan(*v, k)) {
                                let v = self.imm(v);
                                self.s.map[w.m0 + n] = (v, 0);
                                continue;
                            }
                        }
                    }
                    if matches!(o, op::EQ | op::NE) && self.cval(y) == Some(1) {
                        if let Some(v) = self.one_bit(x, o) {
                            self.s.map[w.m0 + n] = (v, 0);
                            continue;
                        }
                    }
                    if let Some(v) = self.neutral(o, ty, x, y).filter(|v| rk(*v) != LOC) {
                        self.s.map[w.m0 + n] = (v, 0);
                        continue;
                    }
                    if (op::CHKIDX..=op::CHKNE).contains(&o) {
                        if let (Some(p), Some(q)) = (self.cval(x), self.cval(y)) {
                            if holds(o, p, q) {
                                continue;
                            }
                        }
                    }
                    if m & 1 != 0 {
                        self.u(x);
                    }
                    if m & 2 != 0 {
                        self.u(y);
                    }
                    if writes(o) {
                        self.wild();
                    }
                    let r = self.put(o, Mode::NONE, ty, x, y);
                    if m & 8 == 0 {
                        self.say(told);
                    }
                    (r, 0)
                }
            };
            self.s.map[w.m0 + n] = r;
        }
        while self.s.open.len() > o0 {
            self.s.open.pop();
            self.mark(2);
        }
        self.s.map.truncate(w.m0);
        self.s.base = base;
        self.s.homes.truncate(h0);
        if self.s.up != w.up {
            self.owe(w.up);
        }
        self.s.nmap.truncate(w.n0);
        self.s.kept.truncate(w.k0);
        result
    }

    /// A choice by `c` as a branch again: the label behind the first arm, and the one behind both if there is only the
    /// second.
    #[cold]
    #[inline(never)]
    fn when(&mut self, c: Ref, two: bool) -> (u32, u32) {
        let l = self.label();
        self.s.refs[l as usize] += 1;
        self.u(c);
        self.put(if two { op::BRF } else { op::BRT }, Mode::NONE, t::UNIT, c, l);
        (l, if two { NONE } else { l })
    }
    /// The first arm is over, or both unless there is `more`.
    #[cold]
    #[inline(never)]
    fn arms(&mut self, when: (u32, u32), more: bool) -> (u32, u32) {
        if !more {
            self.mark_label(when.0);
            return (NONE, NONE);
        }
        if when.1 != NONE {
            return when;
        }
        let l = self.label();
        self.jmp(l);
        self.mark_label(when.0);
        self.s.dead = false;
        (l, l)
    }
    /// Is the value at `a` of the variant that `is` tells of?
    fn tested(&mut self, a: (Ref, u32), is: Is) -> Ref {
        let (Is::In(o, k, v, n) | Is::Out(o, k, v, n)) = is else {
            return mk(IMM, (is == Is::Always) as u32);
        };
        let inn = matches!(is, Is::In(..));
        let t = t::U8.nth((k & 3) as u32);
        let both = k & BOTHW != 0;
        let k = 8 | k & 3;
        let mut x = self.load(a, o, t);
        let v = wrap(v, k);
        if both {
            let y = self.load(a, o + 8, t);
            self.u(x);
            self.u(y);
            x = self.put(op::OR, Mode::NONE, t, x, y);
        }
        let (x, op, v) = if n == 1 {
            (x, if inn { op::EQ } else { op::NE }, v)
        } else {
            let y = self.imm(v);
            self.u(x);
            (self.put(op::WSUB, Mode::NONE, t, x, y), if inn { op::LT } else { op::GE }, n as i64)
        };
        let y = self.imm(v);
        self.u(x);
        self.put(op, Mode::NONE, t, x, y)
    }
    /// `ISVAR` and the like of a local, as loads, stores and tests; `None`: not for this one.
    fn variant(&mut self, b: &Ir, w: &Walk, i: &Inst, ty: Ty) -> Option<Ref> {
        let g = self.g;
        let ut = |k: u8| t::U8.nth((k & 3) as u32);
        if rk(i.a) != ADDR
            && !(rk(i.a) == TMP && rk(self.s.map[w.m0 + ri(i.a)].0) == ADDR)
            && !(rk(i.a) == LOC && i.a != NOREF)
        {
            return None;
        }
        if !self.s.split || rk(i.a) == LOC && self.sub(b, w.s0, ri(i.a)).mem {
            return None;
        }
        let a = self.at(b, w, i.a);
        if rk(a.0) != ADDR || !g.no_enum(ty) && g.enc(ty).kind & MIXW != 0 {
            return None;
        }
        match i.op {
            op::ISVAR => Some(self.tested(a, g.is_variant(ty, i.b))),
            op::SETVAR => {
                let Some((o, k, v, wide)) = g.says(ty, i.b) else {
                    return Some(mk(IMM, 0));
                };
                if wide.is_some() || a.1 + i.offset() + o > Inst::FAR {
                    return None;
                }
                let v = wrap(v, 8 | k & 3);
                let v = self.imm(v);
                self.store((a.0, a.1 + i.offset() + o), ut(k), v);
                Some(mk(IMM, 0))
            }
            _ => {
                if g.no_enum(ty) {
                    return Some(mk(IMM, 0));
                }
                let e = *g.enc(ty);
                if e.one != NONE {
                    let v = g.disc((g.adt(ty).unwrap().variants + e.one) as usize);
                    return Some(self.imm(v));
                }
                if e.big != NONE {
                    return None;
                }
                let t = if e.kind & 4 != 0 { t::I8 } else { t::U8 }.nth((e.kind & 3) as u32);
                let x = self.load(a, e.off, t);
                self.u(x);
                Some(self.put(op::CAST, Mode::NONE, t::I64, x, t.bits()))
            }
        }
    }

    // ------------------------------------------------------------ calls
    /// The callee of `gcalls` entry `(f, t)`, as `Cg::callee` finds it but without asking for an instance; `None`:
    /// `clone` of the bits, or through a vtable.
    fn target(&self, f: CallableBits, t: Ty) -> Option<(CallableBits, Ty)> {
        let g = self.g;
        let of = f;
        let Some(f) = f.as_fn().filter(|f| g.fns[*f].of_trait().is_some()) else {
            return Some((of, t));
        };
        if g.fn_virt(f.into(), t) {
            return None;
        }
        let (m, l) = g.resolved(f, t);
        // A fn or a closure that gets its arguments in a tuple.
        if m == FSPREAD {
            let t = g.tuple_of(l)[0];
            return (match g.kind(t) {
                Tk::FnDef(h, _) => !g.fns[h].track,
                Tk::Closure(..) => !g.lends(t),
                _ => false,
            } && mods(t) == 0)
                .then_some((m, l));
        }
        if m.as_fn().is_some_and(|m| m < NBF) {
            return None;
        }
        Some((m, if l == Ty::NONE { g.intern_tuple(&[]) } else { l }))
    }
    /// The call at `n`; its result, which has an offset only if it is an address.
    fn call(
        &mut self,
        b: &Ir,
        w: &Walk,
        n: usize,
        ty: Ty,
        depth: u32,
        mut told: Option<At>,
    ) -> ((Ref, u32), (Ref, u32)) {
        let g = self.g;
        let i = b.insts[n];
        let x = i.b as usize;
        let (na, gret, none) = ((b.extra[x] & NARGS) as usize, b.extra[x] & GRET != 0, (NOREF, 0));
        let gc = (i.a & GENF != 0).then(|| {
            let (f, s, n) = b.gcalls[(i.a & !GENF) as usize];
            (
                f,
                if n == TUPLE {
                    res(g, b.ltres, Ty::of_bits(s))
                } else {
                    let l: Vec<Ty> = b.gargs[s as usize..(s + n) as usize]
                        .iter()
                        .map(|t| res(g, b.ltres, *t))
                        .collect();
                    g.intern_tuple(&l)
                },
            )
        });
        let mut meta = false; // its second argument is a vtable that is known
        let mut skip = None; // of a closure: how the environment is found
        let to = if b.extra[x] & (CCALL | SIMDC) != 0 || depth >= DEEP || self.s.ins.len() > LARGE || self.endless {
            None
        } else {
            match gc {
                Some((f, all)) if f == FCALL => {
                    let me = g.tuple_of(all)[0];
                    let mut t = me;
                    let mut d = 0;
                    while mods(t) != 0 {
                        t = g.deref(t).1;
                        d += 1;
                    }
                    match g.tys[t] {
                        // its future takes it along
                        Tk::Closure(..) if d == 0 && g.lends(t) => None,
                        Tk::Closure(c, a) => {
                            skip = Some(if g.clos[c].caps.peek().len() != 0 { d } else { NONE });
                            Some((CallableBits::closure(c), a))
                        }
                        Tk::FnDef(f, a) => {
                            if let (Some(at), true, &[_, _, by]) = (&mut told, g.fns[f].track, g.tuple_of(all)) {
                                at.tok = g.place_of_method(me, CallBy::of_tag(by).unwrap());
                            }
                            skip = Some(NONE);
                            self.target(f.into(), a)
                        }
                        // A type with an impl of its own, see `Cg::call_val`.
                        Tk::FnPtr(_, _) | Tk::Dyn(..) => None,
                        _ if g.tuple_of(all).len() == 3
                            && !g.is_dyn(t)
                            && !g.lends(t)
                            && !(g.is_box(t) && g.callable(me).is_some()) =>
                        {
                            Some((FSHIM.into(), all))
                        }
                        _ => None,
                    }
                }
                // A `dyn Fn` whose vtable is known, as for a closure that a small fn gets as `&mut dyn FnMut`.
                Some((f, t))
                    if f == FCALLM
                        && na > 1
                        && b.extra[x + 3] != NOREF
                        && (i.op == op::CALL || b.extra[x + 3 + na] == NONE) =>
                {
                    let v = self.at(b, w, b.extra[x + 3]).0;
                    match self.behind(v, g.tuple_of(t)[0]) {
                        Some((c, a)) => {
                            meta = true;
                            skip = Some(if g.clos[c].caps.peek().len() != 0 { 0 } else { NONE });
                            Some((CallableBits::closure(c), a))
                        }
                        None => None,
                    }
                }
                // Nothing in it needs that.
                Some((f, t)) if f == FDROPM && !g.needs_drop(g.tuple_of(t)[0]) => return (none, none),
                Some((f, _)) if f < NBF.into() && f != FCLONE => None,
                Some((f, t)) => match self.target(f, t) {
                    None if g.fns[f.expect_fn()].home.as_trait() == Some(CLONE) => {
                        // `clone`
                        let ta = word(g, g.tuple_of(t)[0]);
                        if na == 1 && !g.fn_virt(f.expect_fn(), t) && g.flat(g.tuple_of(t)[0]) && !g.is_fat(ta) {
                            let p = if i.op == op::CALLG && b.extra[x + 3] != NONE {
                                let a = self.at(b, w, b.extra[x + 2]);
                                (self.load(a, 0, t::USIZE), 0)
                            } else {
                                self.at(b, w, b.extra[x + 2])
                            };
                            let sret = if b.extra[x + 1] != NOREF {
                                self.at(b, w, b.extra[x + 1])
                            } else {
                                none
                            };
                            if g.layout(ta).kind != 0 {
                                let v = self.load(p, 0, ta);
                                if gret {
                                    self.store(sret, ta, v);
                                    return (none, none);
                                }
                                return ((v, 0), none);
                            }
                            if !g.is_unit(ta) {
                                self.copy(op::COPY, Mode::NONE, ta, sret, p);
                            }
                            return (none, none);
                        }
                        None
                    }
                    x => x,
                },
                None => Some((FnId::at(i.a).into(), t::UNIT)),
            }
        };
        if b.extra[x] & CCALL != 0 {
            if let Some(d) = self.few(b, w, n).or_else(|| self.set_all(b, w, n)) {
                return (d, none);
            }
        }
        if let Some((f, t)) = to {
            if !self.s.stack.contains(&(f.bits(), t)) {
                if let Some(k) = self.callee(f, t) {
                    if self.fits(
                        f,
                        k,
                        k.picks != 0 && !self.few && self.picked(b, w, n, k),
                        told.is_some() && !gc.is_some_and(|c| c.0 == FCALL || c.0 == FCALLM),
                    ) {
                        self.s.frame += k.frame;
                        if g.old.making && t != t::UNIT && f >= NBF.into() && !f.is_closure() {
                            self.keep_code(f, t);
                        }
                        let was = if g.lines { self.s.shim(g, gc) } else { None };
                        let r = self.take(b, w, n, f, t, k, skip, meta, gret, depth, if k.track { told } else { None });
                        if g.lines {
                            self.s.exit(was);
                        }
                        return r;
                    }
                }
            }
        }
        self.as_it_was(b, w, n, ty, gc, told)
    }
    /// The image has code of its own of what is taken in, too: a program without `-O` calls the same.
    #[cold]
    fn keep_code(&self, f: CallableBits, t: Ty) {
        self.g.instance(f, t, 1);
    }
    /// Are the parameters of `k` that decide something constants in the call at `n`?
    #[inline(never)]
    fn picked(&self, b: &Ir, w: &Walk, n: usize, k: &Kept) -> bool {
        let x = b.insts[n].b as usize;
        // Not if one argument has several registers, or none.
        (b.extra[x] & NARGS) as usize == k.params.len()
            && (0..16).filter(|j| k.picks >> j & 1 != 0).all(|j| match b.extra[x + 2 + j] {
                NOREF => false,
                r => {
                    rk(match rk(r) {
                        TMP => self.s.map[w.m0 + ri(r)].0,
                        LOC => {
                            let y = self.s.subs[w.s0 + ri(r)];
                            if y.mem {
                                NOREF
                            } else {
                                y.r
                            }
                        }
                        _ => r,
                    }) == IMM
                }
            })
    }
    /// May `k` be taken in here? `least`: see `picked`. `told`: this place can be told in its panics.
    fn fits(&self, f: CallableBits, k: &Kept, least: bool, told: bool) -> bool {
        (if least { k.least() } else { k.cost }) as usize <= self.limit(f)
            && (k.at.is_empty() || !k.track || told)
            && (k.frame == 0 || {
                let (one, all) = if self.eager(f) {
                    (EAGER_FRAME, 2 * EAGER_FRAME)
                } else {
                    (FRAME, 4 * FRAME)
                };
                k.frame <= one && self.s.frame + k.frame <= all
            })
    }
    /// The closure that is behind a `dyn` type, if `v` is the vtable of one.
    #[cold]
    #[inline(never)]
    fn behind(&self, v: Ref, d: Ty) -> Option<(CloId, Ty)> {
        let g = self.g;
        if v == NOREF || rk(v) != TMP || !g.is_dyn(d) {
            return None;
        }
        let i = self.s.ins[ri(v)];
        if i.op != op::FNADDR || i.a != 1 {
            return None;
        }
        let (t, o) = g.pair(Ty::of_bits(i.b));
        match g.kind(t) {
            Tk::Closure(c, a) if mods(t) == 0 && o == d && !g.lends(t) => Some((c, a)),
            _ => None,
        }
    }
    /// `memmove` of as many bytes as one register has, which are all read before the first is written.
    #[cold]
    #[inline(never)]
    fn few(&mut self, b: &Ir, w: &Walk, n: usize) -> Option<(Ref, u32)> {
        let g = self.g;
        let i = b.insts[n];
        let x = i.b as usize;
        if i.a & GENF != 0
            || b.extra[x] & NARGS != 3
            || !matches!(g.name(g.fns[FnId::at(i.a)].name), "memmove" | "memcpy" | "__memory_copy")
        {
            return None;
        }
        let c = self.at(b, w, b.extra[x + 4]).0;
        // 32: into or out of a vector.
        let c = self
            .cval(c)
            .filter(|v| matches!(v, 1 | 2 | 4 | 8) || matches!(v, 16 | 32) && g.pw == 8)?;
        if c == 32 {
            let vector = [2, 3].into_iter().any(|n| {
                let r = self.at(b, w, b.extra[x + n]).0;
                rk(r) == ADDR && {
                    let t = self.s.locals[ri(r)].ty;
                    t != Ty::NONE && g_vec(g, t) && g.layout(t).size == 32
                }
            });
            if !vector || !self.opt.has(crate::opt::VECTORS) {
                return None;
            }
        }
        let (d, s) = (self.at(b, w, b.extra[x + 2]), self.at(b, w, b.extra[x + 3]));
        if rk(d.0) == ADDR && d.0 == s.0 {
            return None;
        }
        if c >= 16 {
            self.copy(op::COPY, Mode::WHOLE, g.intern(Tk::Array(t::U8, Len::of(c as u32))), d, s);
        } else {
            let ty = match c {
                1 => t::U8,
                2 => t::U16,
                4 => t::U32,
                _ => t::U64,
            };
            let v = self.load(s, 0, ty);
            self.store(d, ty, v);
        }
        Some(d)
    }
    #[inline(never)]
    fn take(
        &mut self,
        b: &Ir,
        w: &Walk,
        n: usize,
        f: CallableBits,
        t: Ty,
        k: &'static Kept,
        skip: Option<u32>,
        meta: bool,
        gret: bool,
        depth: u32,
        told: Option<At>,
    ) -> ((Ref, u32), (Ref, u32)) {
        let g = self.g;
        let i = b.insts[n];
        let (x, none) = (i.b as usize, (NOREF, 0));
        let na = (b.extra[x] & NARGS) as usize;
        // What is passed, one per register, as `Cg::call` does it.
        let a0 = self.s.args.len();
        for j in 0..na {
            let r = b.extra[x + 2 + j];
            let t = if i.op == op::CALLG {
                b.extra[x + 2 + na + j]
            } else {
                NONE
            };
            if j == 0 && skip == Some(NONE) || j == 1 && meta {
                continue;
            }
            let mut a = self.at(b, w, r);
            // The first argument of the call of a value is where that is.
            if j == 0 {
                if let Some(d) = skip {
                    for _ in 0..d {
                        a = (self.load(a, 0, t::USIZE), 0);
                    }
                    self.s.args.push(Arg::Val(a.0, a.1));
                    continue;
                }
            }
            if t == NONE {
                self.s.args.push(Arg::Val(a.0, a.1));
                continue;
            }
            let t = word(g, res(g, b.ltres, Ty::of_bits(t)));
            if mods(t) != 0 && g.is_fat(t) {
                self.s.args.extend([Arg::Mem(a, 0, t::USIZE), Arg::Mem(a, g.pw, t::USIZE)]);
            } else if g.layout(t).kind != 0 {
                self.s.args.push(Arg::Mem(a, 0, t));
            } else if !g.is_unit(t) {
                self.s.args.push(Arg::Val(a.0, a.1));
            }
        }
        let sret = if b.extra[x + 1] != NOREF {
            self.at(b, w, b.extra[x + 1])
        } else {
            none
        };
        let (r, single) = self.enter(f, t, k, a0, sret, gret, depth, told);
        if !single {
            return r;
        }
        // A parameter that is given back, and changes here before the result is used.
        let own = |s: &State, l: usize| {
            if w.s0 == 0 && l < b.locals.len() {
                b.locals[l].last_mod as usize > n
            } else {
                b.locals
                    .iter()
                    .zip(&s.subs[w.s0..])
                    .any(|(x, y)| y.r == mk(LOC, l as u32) && x.last_mod as usize > n)
            }
        };
        let mut fix = |v: (Ref, u32)| {
            if v.0 != NOREF && rk(v.0) == LOC && own(&self.s, ri(v.0)) {
                let l = self.s.locals[ri(v.0)].ty;
                let l = self.local(l, 0);
                self.set(l, v.0);
                (mk(LOC, l), v.1)
            } else {
                v
            }
        };
        (fix(r.0), fix(r.1))
    }
    /// Copies body `k`, for `args` from `a0` on; what it returns, and whether from a single place.
    #[allow(clippy::too_many_arguments)]
    fn enter(
        &mut self,
        f: CallableBits,
        t: Ty,
        k: &'static Kept,
        a0: usize,
        sret: (Ref, u32),
        gret: bool,
        depth: u32,
        told: Option<At>,
    ) -> (((Ref, u32), (Ref, u32)), bool) {
        let g = self.g;
        let none = (NOREF, 0);
        let single = k.info & SINGLE != 0;
        let c = k.ret;
        let mut l = (NONE, NONE);
        if !single && !gret && c != Ty::NONE {
            if mods(c) != 0 && g.is_fat(c) {
                l = (self.local(t::USIZE, 0), self.local(t::USIZE, 0));
            } else if g.layout(c).kind != 0 {
                l = (self.local(c, 0), NONE);
            }
        }
        let end = if single { 0 } else { self.label() };
        // Parameters: what is passed, unless the callee changes it.
        let s0 = self.s.subs.len();
        self.s
            .subs
            .resize(s0 + k.locals.len(), Sub { r: NOREF, off: 0, ty: Ty::NONE, mem: false });
        if k.sret != NOREF && sret.0 != NOREF {
            self.give(k, s0, ri(k.sret), sret);
        }
        for (j, &p) in k.params.iter().enumerate() {
            let pl = (p & 0x3fff_ffff) as usize;
            let v = self.val(self.s.args[a0 + j]);
            match p >> 30 {
                PM_REG => self.give(k, s0, pl, v),
                PM_PTR
                    if k.locals[pl].flags & READ != 0
                        && k.info & WRITES == 0
                        && (k.info & PUTS == 0 || rk(sret.0) == ADDR && rk(v.0) == ADDR && sret.0 != v.0) =>
                {
                    self.s.subs[s0 + pl] = Sub { r: v.0, off: v.1, ty: t::USIZE, mem: true }
                }
                PM_PTR => {
                    let d = self.sub(k, s0, pl);
                    self.copy(op::COPY, Mode::NONE, k.locals[pl].ty, (d.r, d.off), v);
                }
                h => {
                    let t = word(g, k.locals[pl].ty);
                    let d = self.sub(k, s0, pl);
                    let v = self.solid(v);
                    self.store(
                        (d.r, d.off + if h == PM_HI { g.pw } else { 0 }),
                        if mods(t) != 0 && g.is_fat(t) { t::USIZE } else { t },
                        v,
                    );
                }
            }
        }
        self.s.args.truncate(a0);
        self.s.stack.push((f.bits(), t));
        self.s.took += 1;
        // Its panics tell the place of the call, if it is such a fn.
        self.s.lib |= k.lib;
        let (place, here) = told.filter(|_| k.track).map_or((0, true), |a| {
            let a = self.told(a);
            (a.tok, a.here())
        });
        let place = (std::mem::replace(&mut self.s.place, place), std::mem::replace(&mut self.s.here, here));
        let line = if g.lines && !g.unseen_fn(f, t) {
            self.s.enter(f, t)
        } else {
            None
        };
        let r = self.expand(k, Some(Ret { sret, gret, l, end, single }), s0, depth + 1);
        (self.s.place, self.s.here) = place;
        if g.lines {
            self.s.exit(line);
        }
        self.s.stack.pop();
        self.s.subs.truncate(s0);
        if !single {
            if self.s.refs[end as usize] != 0 {
                self.s.dead = false;
                self.mark_label(end);
            }
            let v = |l: u32| if l == NONE { none } else { (mk(LOC, l), 0) };
            return ((v(l.0), v(l.1)), false);
        }
        (r, true)
    }
    // ---- drops
    /// The `drop` that type `t` has itself, and its arguments.
    fn own_drop(&self, t: Ty) -> Option<(FnId, Ty)> {
        let g = self.g;
        if g.is_box(t) {
            let s = g.select(g.lang_tr(La::BOXDROP), t, 0)?;
            return Some((FnId::of(g.iitems[g.timpls[s.im].items as usize].def()), s.iargs));
        }
        let a = g.adt(t)?;
        let f = FnId::of(g.iitems[g.timpls[a.drop.get()?].items as usize].def());
        if g.fns[f].np == 0 {
            return Some((f, t::UNIT));
        }
        Some((f, g.select(DROP, t, 0)?.iargs))
    }
    /// Does dropping a `t` do nothing, although there is a `drop`, as that of an array iterator over numbers? It asks
    /// `callee`, which gives the same in every thread.
    fn idle(&mut self, t: Ty, deep: u32) -> bool {
        let g = self.g;
        if deep > 6 || mods(t) != 0 || g.no_size(t) || g.is_box(t) || g.coro(t).is_some() {
            return false;
        }
        if let Some(Tk::Array(e, _)) = g.itself(t) {
            return self.idle(e, deep + 1);
        }
        if g.adt(t).is_some_and(|a| a.drop.is_some()) {
            let Some((f, a)) = self.own_drop(t) else { return false };
            if self.s.stack.contains(&(f.bits(), a))
                || !self
                    .callee(f.into(), a)
                    .is_some_and(|k| k.insts.iter().all(|i| matches!(i.op, op::NOP | op::RET)))
            {
                return false;
            }
        }
        g.drop_fields(t).iter().all(|x| !g.needs_drop(x.2) || self.idle(x.2, deep + 1))
    }
    /// How many calls are left if dropping a value of type `t`, which is aligned to `1 << al`, is written out here;
    /// `None`: that is not to be done.
    fn cheap(&mut self, t: Ty, al: u8, deep: u32) -> Option<u32> {
        let g = self.g;
        if deep > 6 || g.layout(t).lg > al || mods(t) != 0 || g.no_size(t) || g.coro(t).is_some() {
            return None;
        }
        if let Some(Tk::Array(e, n)) = g.itself(t) {
            return if n == Len::of(1) {
                self.cheap(e, al, deep + 1)
            } else {
                None
            };
        }
        let own = g.is_box(t) || g.adt(t).is_some_and(|a| a.drop.is_some());
        if own {
            let (f, a) = self.own_drop(t)?;
            if self.s.stack.contains(&(f.bits(), a)) {
                return None;
            }
            let k = self.callee(f.into(), a)?;
            if !self.fits(f.into(), k, false, false) {
                return None;
            }
            if self.s.open.is_empty() && k.cost > GLUE {
                return None;
            }
        }
        if g.is_box(t) {
            return Some(0);
        }
        let l = g.drop_fields(t);
        // If its own `drop` panics, the variant is still to be found out.
        if l.len() > 4 || l.iter().any(|x| x.0 != l[0].0) || own && l.first().is_some_and(|x| x.0 != NONE) {
            return None;
        }
        let mut n = 0;
        for x in &l {
            n += self.cheap(x.2, al.min(g.packed_to(t)), deep + 1).unwrap_or(1);
        }
        Some(n)
    }
    /// Drops the value of type `t` at `a`, for which `cheap` has a number.
    fn dropping(&mut self, a: (Ref, u32), t: Ty, depth: u32) {
        let was = if self.g.lines { self.s.glue(self.g, t) } else { None };
        self.dropping1(a, t, depth);
        if self.g.lines {
            self.s.exit(was);
        }
    }
    fn dropping1(&mut self, a: (Ref, u32), t: Ty, depth: u32) {
        let g = self.g;
        if let Some(Tk::Array(e, _)) = g.itself(t) {
            return self.dropping(a, e, depth);
        }
        let l = if g.is_box(t) { vec![] } else { g.drop_fields(t) };
        let own = g.is_box(t) || g.adt(t).is_some_and(|a| a.drop.is_some());
        let up = self.s.up;
        // Of an enum only this variant has something.
        let is = if l.is_empty() || l[0].0 == NONE {
            Is::Always
        } else {
            g.is_variant(t, l[0].0)
        };
        // If one panics, those behind it are due. Where they are has to be known.
        let mut nodes = vec![up];
        if g.unwinds && l.len() + own as usize > 1 {
            let (p, off, x) = if rk(a.0) == ADDR {
                self.s.locals[ri(a.0)].esc = true;
                (a.0, a.1, 0)
            } else {
                let l = self.local(t::USIZE, MEM);
                let y = &mut self.s.locals[l as usize];
                (y.depth, y.esc) = (0, true);
                self.store((mk(ADDR, l), 0), t::USIZE, a.0);
                (mk(ADDR, l), a.1, N_AT)
            };
            let mut top = up;
            for f in l.iter().rev() {
                self.s
                    .nodes
                    .push(Node { ty: f.2, p, off: off + g.field_off(t, f.1) as u32, x, b: NONE, up: top });
                top = self.s.nodes.len() as u32 - 1;
                nodes.push(top);
            }
        }
        if own {
            if let Some(n) = nodes.last().filter(|_| nodes.len() > 1) {
                self.owe(*n);
            }
            let (f, i) = self.own_drop(t).unwrap();
            let k = self.callee(f.into(), i).unwrap();
            self.s.frame += k.frame;
            let a0 = self.s.args.len();
            self.s.args.push(Arg::Val(a.0, a.1));
            self.enter(f.into(), i, k, a0, (NOREF, 0), false, depth, None);
            if self.s.up != up {
                self.owe(up);
            }
            if self.s.dead {
                return;
            }
        }
        let end = match is {
            Is::Always => NONE,
            Is::Never => return,
            _ => {
                let c = self.tested(a, is);
                if let Some(0) = self.cval(c) {
                    return;
                }
                let end = self.label();
                self.s.refs[end as usize] += 1;
                self.u(c);
                self.put(op::BRF, Mode::NONE, t::UNIT, c, end);
                end
            }
        };
        let al = g.packed_to(t);
        for (n, f) in l.iter().enumerate() {
            if self.s.dead {
                break;
            }
            let k = l.len() - 1 - n;
            if k < nodes.len() && nodes[k] != self.s.up {
                self.owe(nodes[k]);
            }
            let at = (a.0, a.1.wrapping_add(g.field_off(t, f.1) as u32));
            if self.cheap(f.2, al, 0).is_some_and(|n| n < 2) {
                self.dropping(at, f.2, depth);
            } else {
                let v = self.solid(at);
                self.u(v);
                self.wild();
                self.s.ndrops += 1;
                self.put(
                    op::DROP,
                    if g.layout(f.2).lg > al {
                        Mode::UNALIGNED
                    } else {
                        Mode::NONE
                    },
                    f.2,
                    v,
                    NONE,
                );
            }
        }
        if self.s.up != up {
            self.owe(up);
        }
        if end != NONE {
            self.s.dead = false;
            self.mark_label(end);
        }
    }
    /// Local `l` of the callee, a parameter, gets the value `v`.
    fn give(&mut self, k: &Ir, s0: usize, l: usize, v: (Ref, u32)) {
        let y = &k.locals[l];
        if y.flags & MEM == 0 && y.last_mod == 0 {
            self.s.subs[s0 + l] = Sub { r: v.0, off: v.1, ty: y.ty, mem: false };
            return;
        }
        let v = self.solid(v);
        let x = self.sub(k, s0, l);
        if x.mem {
            self.store((x.r, x.off), x.ty, v);
        } else {
            self.set(ri(x.r) as u32, v);
        }
    }
    #[inline(never)]
    fn as_it_was(
        &mut self,
        b: &Ir,
        w: &Walk,
        n: usize,
        ty: Ty,
        gc: Option<(CallableBits, Ty)>,
        told: Option<At>,
    ) -> ((Ref, u32), (Ref, u32)) {
        let g = self.g;
        let i = b.insts[n];
        let x = i.b as usize;
        let na = (b.extra[x] & NARGS) as usize;
        let e = self.s.extra.len();
        let sret = self.m(b, w, b.extra[x + 1]);
        let mut l = [NOREF; 8];
        let mut more = vec![];
        for j in 0..na {
            let r = b.extra[x + 2 + j];
            let mut a = self.m(b, w, r);
            // wasm takes constants for 32 bits here; a cast to the same type, which is left alone from here on, tells
            // what it is.
            if g.pw == 4
                && (i.op == op::CALL || b.extra[x + 2 + na + j] == NONE)
                && matches!(rk(a), IMM | BIG)
                && !matches!(rk(r), IMM | BIG)
            {
                let t = arg_ty(&b.insts, |l| b.locals[l].ty, r);
                let t = if t == Ty::NONE { t::USIZE } else { res(g, b.ltres, t) };
                let t = if mods(t) != 0 { t::USIZE } else { t };
                a = self.put(op::CAST, Mode::NONE, t, a, t.bits());
            }
            if j < 8 {
                l[j] = a;
            } else {
                more.push(a);
            }
        }
        debug_assert!(e == self.s.extra.len());
        self.s.extra.push(b.extra[x]);
        self.u(sret);
        self.s.extra.push(sret);
        for j in 0..na {
            let a = if j < 8 { l[j] } else { more[j - 8] };
            self.u(a);
            self.s.extra.push(a);
        }
        if i.op == op::CALLG {
            for j in 0..na {
                let t = b.extra[x + 2 + na + j];
                self.s.extra.push(if t == NONE {
                    t
                } else {
                    res(g, b.ltres, Ty::of_bits(t)).bits()
                });
            }
        }
        let a = match gc {
            Some((f, t)) => {
                self.s.gcalls.push((f, t.bits(), TUPLE));
                GENF | (self.s.gcalls.len() as u32 - 1)
            }
            _ => i.a,
        };
        self.s.calls += 1;
        self.wild();
        if b.extra[x] & SIMDC != 0 {
            self.s.vecs = true;
        }
        let r = self.put(i.op, Mode::NONE, ty, a, e as u32);
        self.say(told);
        ((r, 0), (NOREF, 0))
    }

    // ------------------------------------------------------------ parts
    /// The scalars that a value of type `t` consists of, as (place, size, type); `None` if they are not the same for
    /// all values, or too many.
    fn leaves(&mut self, t: Ty) -> Option<std::ops::Range<usize>> {
        let (a, n) = match self.leaf.get(&(t, self.few as u32)) {
            Some(x) => *x,
            None => {
                let mut v = vec![];
                let x = if self.leaves1(t, 0, &mut v) {
                    (self.leafs.len() as u32, v.len() as u32)
                } else {
                    (0, NONE)
                };
                self.leafs.extend(&v);
                self.leaf.insert((t, self.few as u32), x);
                x
            }
        };
        (n != NONE).then(|| a as usize..(a + n) as usize)
    }
    fn leaves1(&self, t: Ty, off: u32, out: &mut Vec<(u32, u32, Ty)>) -> bool {
        let g = self.g;
        if out.len() > 12 {
            return false;
        }
        if g.is_unit(t) {
            return true;
        }
        if mods(t) != 0 && g.is_fat(t) {
            out.extend([(off, g.pw, t::USIZE), (off + g.pw, g.pw, t::USIZE)]);
            return true;
        }
        let l = g.layout(t);
        if l.kind != 0 {
            out.push((off, l.size, t));
            return true;
        }
        // `MaybeUninit<T>` is like a `T`, but for what a `T` always is. One with more than two pieces for each word,
        // `[u8; 8]`, is memory that `mem::swap` and the like move as a whole.
        if !self.few && g.is_union(t) {
            let n = out.len();
            for (_, i, ty) in g.parts(t, |t| g.layout(t).size != 0) {
                if out.len() != n
                    || g.layout(ty).size != l.size
                    || !self.leaves1(ty, off + g.field_off(t, i) as u32, out)
                {
                    return false;
                }
            }
            if out.len() - n > 2 * l.size.div_ceil(g.pw) as usize {
                return false;
            }
            for x in &mut out[n..] {
                if is_ref(x.2) || x.2 == t::BOOL || x.2 == t::CHAR {
                    x.2 = t::U8.nth(x.1.trailing_zeros());
                }
            }
            return out[n..].iter().map(|x| x.1).sum::<u32>() == l.size;
        }
        if mods(t) != 0 || g.is_union(t) || matches!(g.itself(t), Some(Tk::Prim)) || g.vector(t).is_some() {
            return false;
        }
        if let Some(Tk::Array(e, _)) = g.itself(t) {
            let size = g.layout(e).size;
            if size == 0 || l.size / size > 8 {
                return false;
            }
            return (0..l.size / size).all(|i| self.leaves1(e, off + i * size, out));
        }
        // One that a future keeps is in no list of parts.
        if matches!(g.itself(t), Some(Tk::Closure(c, _)) if g.clos[c].is_lending()) {
            return false;
        }
        let e = g.enc(t);
        if e.wide || e.kind & MIXW != 0 {
            return false;
        }
        if e.kind != 0 && e.one == NONE {
            out.push((off + e.off, 1 << (e.kind & 3), t::U8.nth((e.kind & 3) as u32)));
            if e.kind & BOTHW != 0 {
                out.push((off + e.off + 8, 8, t::U64));
            }
        }
        for (_, i, ty) in g.parts(t, |_| true) {
            let n = out.len();
            if !self.leaves1(ty, off + g.field_off(t, i) as u32, out) {
                return false;
            }
            // Fields of different variants may share a place, if they are of one size.
            let mut k = n;
            while k < out.len() {
                let p = out[k];
                if out[..n].iter().any(|q| (q.0, q.1) == (p.0, p.1)) {
                    out.remove(k);
                    continue;
                }
                if out[..n].iter().any(|q| p.0 < q.0 + q.1 && q.0 < p.0 + p.1) {
                    return false;
                }
                k += 1;
            }
        }
        true
    }
    /// Notes that `off..off + size` of local `l` is a part; false if that does not go with the others. `any` if it is
    /// new.
    fn part(&mut self, l: u32, off: u32, size: u32, ty: Ty, sets: u32, any: &mut bool) -> bool {
        let s = &mut self.s;
        let (mut p, mut n) = (s.first[l as usize], 0);
        while p != 0 {
            let q = &mut s.parts[p as usize - 1];
            if q.off == off && q.size == size {
                q.sets += sets;
                return true;
            }
            if off < q.off + q.size && q.off < off + size {
                return false;
            }
            p = q.next;
            n += 1;
        }
        s.parts.push(Part { off, size, ty, loc: 0, sets, next: s.first[l as usize] });
        s.first[l as usize] = s.parts.len() as u32;
        *any = true;
        n < 16
    }
    /// Finds the locals in memory that can be split: all that reads or writes them fits the parts, and their address
    /// goes nowhere. False: none.
    fn split(&mut self) -> bool {
        let g = self.g;
        let nl = self.s.locals.len();
        self.s.parts.clear();
        self.s.first.clear();
        self.s.first.resize(nl, 0);
        if !self.s.split {
            return false;
        }
        if self.s.acc.is_empty() && self.s.cops.is_empty() {
            return false;
        }
        for k in 0..self.s.acc.len() {
            let a = self.s.acc[k];
            if !self.s.locals[a.l as usize].esc
                && !self.part(a.l, a.off, g.layout(a.ty).size, a.ty, a.w as u32, &mut false)
            {
                self.s.locals[a.l as usize].esc = true;
            }
        }
        let mut cops = std::mem::take(&mut self.s.cops);
        let whole = |s: &State, l: u32| l == NONE || s.locals[l as usize].esc;
        cops.retain(|c| !(whole(&self.s, c.d) && whole(&self.s, c.s)));
        self.s.when.clear();
        self.s.when.resize(nl, 1);
        let mut now = 1;
        for round in 0.. {
            let t0 = now;
            for c in &mut cops {
                let (a, b) = (
                    if c.d == NONE { 0 } else { self.s.when[c.d as usize] },
                    if c.s == NONE { 0 } else { self.s.when[c.s as usize] },
                );
                if a <= c.at && b <= c.at {
                    continue;
                }
                c.at = now;
                let mut lost = c.d == c.s;
                let size = g.layout(c.ty).size;
                for (x, xo, y, yo, w) in [(c.d, c.doff, c.s, c.soff, 1), (c.s, c.soff, c.d, c.doff, 0)] {
                    if x == NONE || self.s.locals[x as usize].esc {
                        continue;
                    }
                    let w = if round == 0 { w } else { 0 };
                    let (mut ok, mut any) = (true, false);
                    if y != NONE && !self.s.locals[y as usize].esc {
                        let mut p = self.s.first[y as usize];
                        while p != 0 {
                            let q = self.s.parts[p as usize - 1];
                            if q.off >= yo && q.off + q.size <= yo + size {
                                ok &= self.part(x, q.off - yo + xo, q.size, q.ty, w, &mut any);
                            }
                            p = q.next;
                        }
                    } else if let Some(v) = self.leaves(c.ty) {
                        for q in v {
                            let q = self.leafs[q];
                            ok &= self.part(x, xo + q.0, q.1, q.2, w, &mut any);
                        }
                    } else {
                        ok = false;
                    }
                    // One that straddles the end of what is copied cannot be moved.
                    let mut p = self.s.first[x as usize];
                    while p != 0 {
                        let q = self.s.parts[p as usize - 1];
                        if q.off < xo + size && q.off + q.size > xo && !(q.off >= xo && q.off + q.size <= xo + size) {
                            ok = false;
                        }
                        p = q.next;
                    }
                    if !ok {
                        self.s.locals[x as usize].esc = true;
                        any = true;
                        lost = true;
                    }
                    if any {
                        now += 1;
                        self.s.when[x as usize] = now;
                    }
                }
                // Now both sides have the same parts there: what it has changed itself is no news to it.
                if !lost {
                    c.at = now;
                }
            }
            if now == t0 {
                break;
            }
        }
        self.s.cops = cops;
        let mut found = false;
        for l in 0..nl {
            let x = self.s.locals[l];
            if x.esc {
                continue;
            }
            let mut p = self.s.first[l];
            while p != 0 {
                found = true;
                let ty = self.s.parts[p as usize - 1].ty;
                let n = self.local(ty, 0);
                self.s.locals[n as usize].depth = x.depth;
                let q = &mut self.s.parts[p as usize - 1];
                q.loc = n;
                p = q.next;
            }
        }
        found
    }

    /// Vectors are in memory, and each fn that one goes through copies it. A local that is written once, by a copy of
    /// one that is written once, just before, is that one. Between the two there is no jump: so in a loop either both
    /// are written again or none. What is overwritten before anybody reads it is not written.
    #[cold]
    #[inline(never)]
    fn merge(&mut self, params: &[u32]) {
        let k = self.s.ins.len();
        for n in 0..k {
            let i = self.s.ins[n];
            if i.op == op::COPY && g_vec(self.g, i.ty) && self.leaves(i.ty).is_none() {
                self.s.ins[n].x = Mode::WHOLE;
            }
        }
        #[derive(Clone, Copy, Default)]
        struct M {
            size: u32,
            writes: u32,
            /// Where it, or what it is a copy of, was written, and the last write; + 1 like `read`.
            at: u32,
            last: u32,
            read: u32,
            block: u32,
            leak: bool,
            is: u32,
        }
        let g = self.g;
        let mut ms: Vec<M> = (0..self.s.locals.len())
            .map(|l| {
                let x = self.s.locals[l];
                let ok = x.ty != Ty::NONE
                    && x.flags & (PAIR | DFLAG) == 0
                    && !g.no_size(x.ty)
                    && g.layout(x.ty).kind == 0
                    && (8..=64).contains(&g.layout(x.ty).size)
                    && self.leaves(x.ty).is_none();
                M {
                    size: if ok { g.layout(x.ty).size } else { 0 },
                    leak: !ok,
                    is: l as u32,
                    ..M::default()
                }
            })
            .collect();
        // What comes in was written before the first instruction, and is left alone.
        for &p in params {
            ms[(p & 0x3fff_ffff) as usize].leak = true;
        }
        // Neither is what a panic drops.
        for x in &self.s.nodes {
            if rk(x.p) == ADDR {
                ms[ri(x.p)].leak = true;
            }
        }
        let (mut block, mut gone, mut same, mut cons) = (1, vec![], vec![], vec![]);
        let s = &mut *self.s;
        for (n, i) in s.ins.iter().enumerate() {
            let p = n as u32 + 1;
            macro_rules! reads {
                ($r:expr) => {
                    if $r != NOREF && rk($r) == ADDR {
                        ms[ri($r)].read = p;
                    }
                };
            }
            macro_rules! leaks {
                ($r:expr) => {
                    if $r != NOREF && rk($r) == ADDR {
                        ms[ri($r)].leak = true;
                    }
                };
            }
            // All of it, or it counts twice.
            macro_rules! writes {
                ($r:expr, $all:expr) => {
                    if $r != NOREF && rk($r) == ADDR {
                        let m = &mut ms[ri($r)];
                        if !$all {
                            m.writes += 2;
                        } else {
                            if m.writes == 1 && m.block == block && m.read < m.last {
                                gone.push((ri($r), m.last - 1));
                            } else {
                                m.writes += 1;
                            }
                            (m.at, m.last, m.block) = (p, p, block);
                        }
                    }
                };
            }
            match i.op {
                op::LABEL | op::JMP | op::BRT | op::BRF => {
                    leaks!(if i.op == op::LABEL || i.op == op::JMP {
                        NOREF
                    } else {
                        i.a
                    });
                    block += 1;
                }
                op::NOP => {}
                op::LOAD => reads!(i.a),
                op::STORE => {
                    leaks!(i.b);
                    writes!(i.a, false);
                }
                op::COPY => {
                    let e = &s.extra[i.a as usize..];
                    let z = g.layout(i.ty).size;
                    let (d, f) = (e[0], e[2]);
                    let whole = |ms: &[M], r: Ref, o: u32| rk(r) == ADDR && o == 0 && ms[ri(r)].size == z;
                    reads!(f);
                    let from = if whole(&ms, d, e[1]) && whole(&ms, f, e[3]) && d != f {
                        let (a, b) = (ms[ri(f)], ms[ri(d)]);
                        (a.writes == 1 && a.block == block && b.read < a.at).then_some(a.at)
                    } else {
                        None
                    };
                    let w = whole(&ms, d, e[1]);
                    writes!(d, w);
                    if whole(&ms, d, e[1])
                        && e[3] == 0
                        && f != NOREF
                        && rk(f) == OBJ
                        && ms[ri(d)].read < p
                        && ms[ri(d)].last == p
                    {
                        let o = g.ob(ri(f) as usize);
                        if o.cst && !o.var {
                            cons.push((ri(d), f, p));
                        }
                    }
                    if let Some(at) = from {
                        ms[ri(d)].at = at;
                        same.push((ri(d), ri(f), p));
                    }
                }
                op::CALL | op::CALLG => {
                    let e = &s.extra[i.b as usize..];
                    let k = (e[0] & NARGS) as usize;
                    for r in &e[2..2 + k] {
                        if e[0] & SIMDC != 0 {
                            reads!(*r);
                        } else {
                            leaks!(*r);
                        }
                    }
                    writes!(e[1], true);
                }
                _ => {
                    let m = READS[i.op as usize];
                    if m & 1 != 0 {
                        leaks!(i.a);
                    }
                    if m & 2 != 0 {
                        leaks!(i.b);
                    }
                    if m & 4 != 0 {
                        let mut i = *i;
                        each_ref(&mut i, &mut s.extra, |r| leaks!(*r));
                    }
                }
            }
        }
        for (l, n) in gone {
            if !ms[l].leak && s.ins[n as usize].op == op::COPY {
                nop(s, n as usize);
            }
        }
        let mut any = false;
        for (d, f, p) in same {
            if ms[d].leak || ms[f].leak || ms[d].last != p || ms[d].writes != 1 || ms[f].writes != 1 {
                continue;
            }
            let to = ms[f].is;
            ms[d].is = to;
            any = true;
            nop(s, p as usize - 1);
            let x = s.locals[d];
            let y = &mut s.locals[to as usize];
            y.esc |= x.esc;
            y.depth = y.depth.min(x.depth);
            if g.layout(s.locals[d].ty).align() > g.layout(s.locals[to as usize].ty).align() {
                s.locals[to as usize].ty = s.locals[d].ty;
            }
        }
        // A constant that only the operations themselves read.
        let mut objs = vec![NOREF; ms.len()];
        for (d, f, p) in cons {
            if !ms[d].leak && ms[d].writes == 1 && ms[d].last == p {
                nop(s, p as usize - 1);
                objs[d] = f;
                any = true;
            }
        }
        if !any {
            return;
        }
        for n in 0..s.ins.len() {
            let mut i = s.ins[n];
            each_ref(&mut i, &mut s.extra, |r| {
                if rk(*r) == ADDR {
                    let l = ms[ri(*r)].is;
                    *r = if objs[l as usize] != NOREF {
                        objs[l as usize]
                    } else {
                        mk(ADDR, l)
                    };
                }
            });
            s.ins[n] = i;
        }
        let to = |l: u32| ms.get(l as usize).map_or(l, |m| m.is);
        for a in &mut s.acc {
            a.l = to(a.l);
        }
        for c in &mut s.cops {
            (c.d, c.s) = (to(c.d), to(c.s));
        }
        for l in &mut s.sets {
            l.0 = to(l.0);
        }
        s.cops.retain(|c| c.d != c.s || c.d == NONE);
    }

    /// A value in memory, an array say, goes through many fns of the library, and each copies it. A local that lives
    /// only from its first write until all of it is copied to another, without a jump in between and while nobody looks
    /// at the other one, is that other one from the start. What `split` makes parts of is left to it.
    #[inline(never)]
    fn chain(&mut self, params: &[u32]) {
        #[derive(Clone, Copy, Default)]
        struct M {
            /// 0: it stays as it is.
            size: u32,
            /// Where it is first and last named, + 1, with those that became it.
            first: u32,
            last: u32,
            block: u32,
            leak: bool,
            is: u32,
        }
        let g = self.g;
        let mut ms: Vec<M> = vec![M::default(); self.s.locals.len()];
        for &p in params {
            ms[(p & 0x3fff_ffff) as usize].leak = true;
        }
        for n in &self.s.nodes {
            if rk(n.p) == ADDR {
                ms[ri(n.p)].leak = true;
            }
        }
        // Only those that are copied as a whole matter.
        let mut any = false;
        for c in 0..self.s.cops.len() {
            let c = self.s.cops[c];
            if c.d == NONE
                || c.s == NONE
                || c.d == c.s
                || c.doff | c.soff != 0
                || ms[c.d as usize].leak
                || ms[c.s as usize].leak
            {
                continue;
            }
            let mut both = true;
            for l in [c.d, c.s] {
                let x = self.s.locals[l as usize];
                let ok = x.ty != Ty::NONE
                    && x.flags & (PAIR | DFLAG) == 0
                    && mods(x.ty) == 0
                    && !g.no_size(x.ty)
                    && g.layout(x.ty).kind == 0
                    && g.layout(x.ty).size == g.layout(c.ty).size
                    && self.leaves(x.ty).is_none();
                both &= ok;
            }
            if both {
                any = true;
                for l in [c.d, c.s] {
                    ms[l as usize].size = g.layout(c.ty).size;
                }
            }
        }
        if !any {
            return;
        }
        for (l, m) in ms.iter_mut().enumerate() {
            m.is = l as u32;
        }
        let s = &mut *self.s;
        // `wild`: the last place that may use memory through an address; `from`: the last copy of a whole value through
        // one, to this local.
        let (mut block, mut wild, mut from, mut found) = (1, 0, (0, 0), vec![]);
        for n in 0..s.ins.len() {
            let (mut i, p) = (s.ins[n], n as u32 + 1);
            let own = |r: Ref| r == NOREF || rk(r) == ADDR || rk(r) == OBJ;
            // Which operands are places that this reads or writes; the address of any other one is a value.
            let (mut places, mut far) = ([NOREF; 2], false);
            match i.op {
                op::NOP => continue,
                op::LABEL | op::JMP => {
                    block += 1;
                    continue;
                }
                op::BRT | op::BRF => block += 1,
                op::LOAD => {
                    places[0] = i.a;
                    far = !own(i.a);
                }
                op::STORE => {
                    places[0] = i.a;
                    far = !own(i.a);
                    if rk(i.b) == ADDR {
                        ms[ri(i.b)].leak = true;
                    }
                }
                op::COPY => {
                    let e = &s.extra[i.a as usize..];
                    let (d, f, z) = (e[0], e[2], g.layout(i.ty).size);
                    places = [d, f];
                    far = !own(d) || !own(f);
                    let whole = |r: Ref, o: u32| rk(r) == ADDR && o == 0 && ms[ri(r)].size == z;
                    if whole(d, e[1]) && whole(f, e[3]) && d != f {
                        let (x, y) = (ms[ri(d)], ms[ri(f)]);
                        if y.first != 0 && y.block == block && x.last < y.first && !y.leak {
                            found.push((ri(d), ri(f), p, wild < y.first || (wild, ri(f)) == from && wild == y.first));
                            if x.first == 0 {
                                (ms[ri(d)].first, ms[ri(d)].block) = (y.first, block);
                                if (y.first, ri(f)) == from {
                                    from.1 = ri(d);
                                }
                            }
                        }
                    } else if whole(d, e[1]) && !own(f) {
                        from = (p, ri(d));
                    }
                }
                op::FILL => {
                    places[0] = s.extra[i.a as usize];
                    far = !own(places[0]);
                }
                op::CALL | op::CALLG => {
                    let e = &s.extra[i.b as usize..];
                    places[0] = e[1];
                    far = true;
                    // What it writes may be an argument too.
                    if rk(e[1]) == ADDR && e[1] != NOREF && e[2..2 + (e[0] & NARGS) as usize].contains(&e[1]) {
                        ms[ri(e[1])].leak = true;
                    }
                }
                o => {
                    far = writes(o) || /* a `drop` looks at what is there by then */ throws(o)
                        || matches!(o, op::ISVAR | op::DISC)
                }
            }
            if far {
                wild = p;
            }
            let drop = matches!(i.op, op::DROP | op::DSET | op::SETVAR);
            each_ref(&mut i, &mut s.extra, |r| {
                if rk(*r) == ADDR {
                    let m = &mut ms[ri(*r)];
                    if m.first == 0 {
                        (m.first, m.block) = (p, block);
                    }
                    m.last = p;
                    if drop {
                        m.size = 0;
                    }
                    if !places.contains(r) {
                        m.leak = true;
                    }
                }
            });
        }
        found.retain(|&(d, f, p, quiet)| {
            let (x, y) = (ms[d], ms[f]);
            let ok = y.last == p && !y.leak && x.size != 0 && y.size != 0 && (quiet || !x.leak);
            if ok {
                ms[f].is = d as u32;
                nop(s, p as usize - 1);
            }
            ok
        });
        if found.is_empty() {
            return;
        }
        // The last one of each chain; they are in order.
        for &(d, f, ..) in found.iter().rev() {
            let to = ms[d].is;
            ms[f].is = to;
            let x = s.locals[f];
            let y = &mut s.locals[to as usize];
            y.esc |= x.esc;
            y.depth = y.depth.min(x.depth);
            if g.layout(x.ty).align() > g.layout(y.ty).align() {
                y.ty = x.ty;
            }
        }
        for n in 0..s.ins.len() {
            let mut i = s.ins[n];
            each_ref(&mut i, &mut s.extra, |r| {
                if rk(*r) == ADDR {
                    *r = mk(ADDR, ms[ri(*r)].is);
                }
            });
            s.ins[n] = i;
        }
        let to = |l: u32| ms.get(l as usize).map_or(l, |m| m.is);
        for a in &mut s.acc {
            a.l = to(a.l);
        }
        for c in &mut s.cops {
            (c.d, c.s) = (to(c.d), to(c.s));
        }
        for l in &mut s.sets {
            l.0 = to(l.0);
        }
        s.cops.retain(|c| c.d != c.s || c.d == NONE);
    }

    // ------------------------------------------------------------ copies of large values
    /// Each fn that a large value goes through copies it, from local to local. What is copied for the last time, to one
    /// that begins there, is that one from the start: both are never in use at once. So is what the fn returns the
    /// place where its result goes. The locals whose address goes nowhere and with few parts are split before.
    #[cold]
    #[inline(never)]
    fn one_place(&mut self, b: &Ir) {
        /// Of a local: where it is named first and last. `is`: what stands for it now, itself or another one or `SRET`.
        #[derive(Clone, Copy)]
        struct M {
            size: u32,
            first: u32,
            last: u32,
            named: u32,
            writes: u32,
            leak: bool,
            comes: bool,
            is: u32,
        }
        const SRET: u32 = NONE;
        let g = self.g;
        let n = self.s.ins.len();
        let mut ms: Vec<M> = (0..self.s.locals.len())
            .map(|l| {
                let x = self.s.locals[l];
                let ok = x.ty != Ty::NONE
                    && x.flags & (PAIR | DFLAG) == 0
                    && (l == 0 || self.s.locals[l - 1].flags & PAIR == 0)
                    && !g.no_size(x.ty);
                M {
                    size: if ok { g.layout(x.ty).size } else { 0 },
                    first: NONE,
                    last: 0,
                    named: 0,
                    writes: 0,
                    leak: !ok,
                    comes: false,
                    is: l as u32,
                }
            })
            .collect();
        for &p in b.params {
            let m = &mut ms[(p & 0x3fff_ffff) as usize];
            (m.comes, m.first, m.writes) = (true, 0, 1);
        }
        // Where something is due in a panic it has to stay what it is.
        for x in &self.s.nodes {
            if rk(x.p) == ADDR {
                ms[ri(x.p)].size = 0;
            }
        }
        for x in &self.s.kept {
            if rk(x.0) == ADDR {
                ms[ri(x.0)].size = 0;
            }
        }
        let sret = b.sret;
        let mut puts: Vec<u32> = vec![];
        let (mut copies, mut fills): (Vec<(u32, u32)>, Vec<(u32, u32)>) = (vec![], vec![]);
        let mut depth = 0;
        for k in 0..n {
            let mut i = self.s.ins[k];
            let p = k as u32;
            if i.op == MARK {
                depth = match i.a {
                    1 => depth + 1,
                    2 => depth - 1,
                    _ => depth,
                };
                continue;
            }
            // Nobody needs it, so it will go.
            if READS[i.op as usize] & 8 != 0 && self.s.to[k] == 0 {
                continue;
            }
            // As it is written by `write_bytes`.
            if i.op == op::CALL
                && i.a & GENF == 0
                && self.s.to[k] == 0
                && g.fns[FnId::at(i.a)].cabi
                && g.name(g.fns[FnId::at(i.a)].name) == "memset"
            {
                let e = &self.s.extra[i.b as usize..];
                if e[0] & NARGS == 3
                    && rk(e[2]) == ADDR
                    && ms[ri(e[2])].size != 0
                    && self.cval(e[4]) == Some(ms[ri(e[2])].size as i64)
                {
                    if let Some(v) = self.cval(e[3]) {
                        let (d, size) = (e[2], ms[ri(e[2])].size);
                        let v = self.imm(v & 255);
                        let e = self.s.extra.len() as u32;
                        self.s.extra.extend([d, 0, v, size]);
                        i = Inst { op: op::FILL, x: Mode::NONE, ty: t::U8, a: e, b: 0, ..i };
                        self.s.ins[k] = i;
                    }
                }
            }
            // How it is named: 0 read, 1 written, 2 it is a value.
            let mut name = |r: Ref, how: u32| {
                if r != NOREF && rk(r) == ADDR {
                    let m = &mut ms[ri(r)];
                    m.first = m.first.min(p);
                    m.last = m.last.max(p);
                    m.named += 1;
                    m.writes += (how == 1) as u32;
                    m.leak |= how == 2;
                }
            };
            match i.op {
                op::LOAD => name(i.a, 0),
                op::STORE => {
                    name(i.b, 2);
                    name(i.a, 1);
                }
                op::COPY | op::FILL => {
                    let e = &self.s.extra[i.a as usize..];
                    let (d, f) = ([e[0], e[1]], [e[2], e[3]]);
                    name(f[0], if i.op == op::COPY || i.is_from_address() { 0 } else { 2 });
                    name(d[0], 1);
                    if i.op == op::COPY
                        && f[1] == 0
                        && d[1] == 0
                        && rk(f[0]) == ADDR
                        && f[0] != d[0]
                        && (rk(d[0]) == ADDR || d[0] == sret)
                        && ms[ri(f[0])].size == g.layout(i.ty).size
                    {
                        copies.push((p, depth));
                    }
                    if i.op == op::FILL
                        && !i.is_from_address()
                        && d[1] == 0
                        && rk(d[0]) == ADDR
                        && self.cval(f[0]).is_some()
                        && ms[ri(d[0])].size as u64 == g.layout(i.ty).size as u64 * f[1] as u64
                    {
                        fills.push((d[0], p));
                    }
                }
                op::CALL | op::CALLG => {
                    let e = &self.s.extra[i.b as usize..];
                    let c = (e[0] & NARGS) as usize;
                    for r in &e[2..2 + c] {
                        name(*r, 2);
                    }
                    name(e[1], 1);
                    // Codegen puts it there from registers, and only a local has a place that it knows.
                    if rk(e[1]) == ADDR && kept_from_registers(g, e, i.ty) {
                        ms[ri(e[1])].size = 0;
                    }
                }
                _ => each_ref(&mut i, &mut self.s.extra, |r| name(*r, 2)),
            }
        }
        if copies.is_empty() && fills.is_empty() {
            return;
        }
        // Who names the place of the result?
        if sret != NOREF && copies.iter().any(|c| self.s.extra[self.s.ins[c.0 as usize].a as usize] == sret) {
            for k in 0..n {
                let mut i = self.s.ins[k];
                if i.op == MARK || READS[i.op as usize] & 8 != 0 && self.s.to[k] == 0 {
                    continue;
                }
                each_ref(&mut i, &mut self.s.extra, |r| {
                    if *r == sret {
                        puts.push(k as u32);
                    }
                });
            }
        }
        let gone = |s: &mut State, p: u32| {
            let e = s.ins[p as usize].a as usize;
            for r in [s.extra[e], s.extra[e + 2]] {
                if rk(r) == LOC {
                    s.locals[ri(r)].reads -= 1;
                }
            }
            nop(s, p as usize);
        };
        // Nobody has written what is copied: nothing to do.
        copies.retain(|&(p, _)| {
            let e = self.s.ins[p as usize].a as usize;
            let (d, f) = (self.s.extra[e], self.s.extra[e + 2]);
            let m = ms[ri(f)];
            if m.writes != 0 || m.leak || m.size == 0 {
                return true;
            }
            if rk(d) == ADDR {
                ms[ri(d)].writes -= 1;
                ms[ri(d)].named -= 1;
            }
            gone(&mut self.s, p);
            false
        });
        // Filled only to be copied once: the copy is filled.
        while let Some((l, at)) = fills.pop() {
            let m = ms[ri(l)];
            if m.leak || m.comes || m.named != 2 || m.writes != 1 {
                continue;
            }
            let i = self.s.ins[m.last as usize];
            if i.op != op::COPY || i.is_whole() || m.last <= at {
                continue;
            }
            let e = i.a as usize;
            if self.s.extra[e + 2] != l || self.s.extra[e + 3] != 0 || g.layout(i.ty).size != m.size {
                continue;
            }
            let from = self.s.ins[at as usize];
            let f = from.a as usize;
            (self.s.extra[e + 2], self.s.extra[e + 3]) = (self.s.extra[f + 2], self.s.extra[f + 3]);
            self.s.ins[m.last as usize] = Inst { a: i.a, ..from };
            nop(&mut self.s, at as usize);
            ms[ri(l)].size = 0;
            // The next copy of a chain.
            let d = self.s.extra[e];
            if rk(d) == ADDR && self.s.extra[e + 1] == 0 && ms[ri(d)].size == m.size {
                fills.push((d, m.last));
            }
        }
        // Does the fn end right behind `p`?
        let ends = |s: &State, p: u32| {
            let mut k = p as usize + 1;
            let mut left = 64;
            loop {
                let Some(i) = s.ins.get(k) else { return false };
                left -= 1;
                if left == 0 {
                    return false;
                }
                match i.op {
                    op::RET => return [i.a, i.b].iter().all(|r| *r == NOREF || rk(*r) != ADDR),
                    op::JMP => {
                        let Some(q) = s.ins.iter().position(|x| x.op == op::LABEL && x.a == i.a) else {
                            return false;
                        };
                        k = q;
                    }
                    op::LABEL => {}
                    op::NOP if i.a == 0 => {}
                    o if READS[o as usize] & 8 != 0 && s.to[k] == 0 => {}
                    _ => return false,
                }
                k += 1;
            }
        };
        // Only by copies of all of it before the end is the result written: then nobody reads it in between.
        let out = sret != NOREF
            && puts.iter().all(|p| {
                let i = self.s.ins[*p as usize];
                i.op == op::NOP || i.op == op::COPY && copies.iter().any(|c| c.0 == *p) && ends(&self.s, *p)
            });
        let root = |ms: &[M], mut l: u32| {
            while l != SRET && ms[l as usize].is != l {
                l = ms[l as usize].is;
            }
            l
        };
        let mut any = false;
        // The copies to the result that are gone; does the address of one of those locals go anywhere?
        let (mut done, mut leak): (Vec<u32>, bool) = (vec![], false);
        for &(p, depth) in copies.iter().rev() {
            let i = self.s.ins[p as usize];
            if i.op != op::COPY {
                continue;
            }
            let e = i.a as usize;
            let (d, f) = (self.s.extra[e], self.s.extra[e + 2]);
            let a = ri(f) as u32;
            let m = ms[a as usize];
            if m.size == 0 || m.is != a || m.last != p {
                continue;
            }
            let to = if rk(d) == ADDR { root(&ms, ri(d) as u32) } else { SRET };
            if to == SRET {
                // What is behind it has become the result, too, so nothing else is there up to the end.
                if !out || m.comes || depth != 0 || !ends(&self.s, p) {
                    continue;
                }
                if !done.is_empty() {
                    let who: Vec<u8> = (0..ms.len() as u32)
                        .map(|l| match root(&ms, l) {
                            SRET => 2,
                            x if x == a => 1,
                            _ => 0,
                        })
                        .collect();
                    if self.clash(&who, (m.leak, leak), &done, p, sret) {
                        continue;
                    }
                }
                ms[a as usize].is = SRET;
                done.push(p);
                leak |= m.leak;
            } else {
                let o = ms[to as usize];
                if to == a || o.size != m.size || o.first != p || m.leak || o.comes {
                    continue;
                }
                // Both are made anew in each round of the loop that this is in.
                if (self.s.locals[a as usize].depth as u32) < depth || (self.s.locals[to as usize].depth as u32) < depth
                {
                    continue;
                }
                // What came in keeps its place.
                let (from, to) = if m.comes { (to, a) } else { (a, to) };
                ms[from as usize].is = to;
                let (x, y) = (self.s.locals[from as usize], self.s.locals[to as usize]);
                let lower = g.layout(y.ty).align() < g.layout(x.ty).align();
                if lower && m.comes {
                    ms[from as usize].is = from;
                    continue;
                }
                let t = &mut self.s.locals[to as usize];
                t.esc = true;
                t.depth = y.depth.min(x.depth);
                if lower {
                    t.ty = x.ty;
                }
                let r = &mut ms[to as usize];
                (r.first, r.last, r.leak, r.writes) = (m.first, o.last, o.leak, o.writes + m.writes);
            }
            gone(&mut self.s, p);
            any = true;
        }
        if !any {
            return;
        }
        let s = &mut *self.s;
        let mut more = 0;
        for k in 0..n {
            let mut i = s.ins[k];
            each_ref(&mut i, &mut s.extra, |r| {
                if rk(*r) == ADDR {
                    let l = root(&ms, ri(*r) as u32);
                    *r = if l == SRET {
                        more += 1;
                        sret
                    } else {
                        mk(ADDR, l)
                    };
                }
            });
            s.ins[k] = i;
        }
        if more != 0 {
            s.locals[ri(sret)].reads += more;
        }
    }

    /// May locals `who` = 1 not be where those with 2 already are, the place of the result? Not if on some way one is
    /// named, then the other, then the first again; or, if its address went somewhere (`leak`), anything that may get
    /// at it by that, also a panic. `done`: where copies were that ended the use of a 2; `at`: the copy from 1 that is
    /// to go.
    #[cold]
    fn clash(&mut self, who: &[u8], leak: (bool, bool), done: &[u32], at: u32, sret: Ref) -> bool {
        // Bits of a state: 1, 2: that one was named, 4: 1 and then 2, 8: 2 and then 1; 16: something gets here.
        let mut labels: Vec<u8> = vec![];
        let mut again = true;
        while std::mem::take(&mut again) {
            let mut st = 16u8;
            for k in 0..self.s.ins.len() {
                let mut i = self.s.ins[k];
                if i.op == op::LABEL {
                    let l = i.a as usize;
                    if l >= labels.len() {
                        labels.resize(l + 1, 0);
                    }
                    st |= labels[l];
                    labels[l] = st;
                    continue;
                }
                if st == 0 || i.op != op::NOP && READS[i.op as usize] & 8 != 0 && self.s.to[k] == 0 {
                    continue;
                }
                let mut named = if done.contains(&(k as u32)) { 2 } else { 0 };
                if i.op != op::NOP {
                    each_ref(&mut i, &mut self.s.extra, |r| {
                        if rk(*r) == ADDR {
                            named |= who[ri(*r)];
                        }
                    });
                }
                if named == 3 && k as u32 != at {
                    return true;
                }
                if named & 1 != 0 {
                    if st & 4 != 0 {
                        return true;
                    }
                    st |= 1 | (st & 2) << 2;
                }
                if named & 2 != 0 {
                    if st & 8 != 0 {
                        return true;
                    }
                    st |= 2 | (st & 1) << 2;
                }
                let own = |r: Ref| rk(r) == ADDR || r == sret;
                let quiet = match i.op {
                    op::SET | op::JMP | op::BRT | op::BRF | op::NOP | op::WHEN | op::RET | op::RETG => true,
                    op::LOAD | op::STORE | op::ISVAR | op::DISC | op::SETVAR => own(i.a),
                    op::COPY => {
                        let e = i.a as usize;
                        own(self.s.extra[e]) && own(self.s.extra[e + 2])
                    }
                    o => o != op::PICK && READS[o as usize] & 8 != 0,
                };
                if !quiet && (st & 4 != 0 && leak.0 || st & 8 != 0 && leak.1) {
                    return true;
                }
                let to = match i.op {
                    op::JMP => i.a,
                    op::BRT | op::BRF => i.b,
                    _ => NONE,
                };
                if to != NONE {
                    let l = to as usize;
                    if l >= labels.len() {
                        labels.resize(l + 1, 0);
                    }
                    if labels[l] | st != labels[l] {
                        labels[l] |= st;
                        again = true;
                    }
                }
                if matches!(i.op, op::JMP | op::RET | op::RETG) {
                    st = 0;
                }
            }
        }
        false
    }

    // ------------------------------------------------------------ the walk between
    #[inline]
    fn hit(&self, a: (Ref, u32)) -> Option<Part> {
        if rk(a.0) != ADDR || self.s.locals[ri(a.0)].esc {
            return None;
        }
        let mut p = self.s.first[ri(a.0)];
        while p != 0 {
            let q = self.s.parts[p as usize - 1];
            if q.off == a.1 {
                return Some(q);
            }
            p = q.next;
        }
        None
    }
    fn is_split(&self, r: Ref) -> bool {
        self.s.split && rk(r) == ADDR && !self.s.locals[ri(r)].esc
    }
    /// `v` of type `from` as the same bits of type `to`.
    fn conv(&mut self, v: Ref, from: Ty, to: Ty) -> Ref {
        let (f, t) = (kind(self.g, from), kind(self.g, to));
        if f == t {
            return v;
        }
        if let Some(c) = self.cval(v) {
            let c = if t & FL != 0 && t & 3 == 2 {
                c as u32 as i64
            } else {
                wrap(c, t & 7 | 8)
            };
            return self.imm(c);
        }
        if self.s.jump && rk(v) == TMP && alike(self.g, from, to) {
            return v;
        }
        self.u(v);
        if (f ^ t) & FL != 0 {
            self.put(op::BITS, Mode::NONE, to, v, 0)
        } else {
            self.put(op::CAST, Mode::NONE, to, v, plain(from).bits())
        }
    }
    fn note(&mut self, l: u32, v: Ref) {
        let o = std::mem::replace(&mut self.s.kn[l as usize], v);
        let t = self.s.tick;
        self.s.log.push((l, o, t));
    }
    /// What is known of `l`, and of others because of it, ends: it changes.
    fn kill(&mut self, l: u32) {
        self.s.ver[l as usize] += 1;
        if self.s.kn[l as usize] != NOREF {
            self.note(l, NOREF);
        }
        let mut c = self.s.cph[l as usize];
        while c != 0 {
            let (m, next) = self.s.cps[c as usize - 1];
            if self.s.kn[m as usize] == mk(LOC, l) {
                self.note(m, NOREF);
            }
            c = next;
        }
        // What was read of it before and is needed later is copied where it was read.
        let mut a = std::mem::take(&mut self.s.alh[l as usize]);
        while a != 0 {
            let x = self.s.als[a as usize - 1];
            a = x.next;
            if self.s.left[x.t as usize] == 0 || self.s.vals[x.t as usize] != mk(LOC, l) {
                continue;
            }
            let ty = self.s.locals[l as usize].ty;
            let ty = if ty == Ty::NONE || mods(ty) != 0 { t::USIZE } else { ty };
            self.s.ins[x.slot as usize] = Inst::new(op::CAST, ty, mk(LOC, l), ty.bits());
            self.s.locals[l as usize].reads += 1;
            self.s.vals[x.t as usize] = mk(TMP, x.slot);
        }
    }
    /// The value of local `l` now, for all that read `t`.
    fn read(&mut self, l: u32, t: usize) -> Ref {
        let f = self.s.kn[l as usize];
        let v = if f != NOREF { f } else { mk(LOC, l) };
        if rk(v) == LOC {
            let slot = ri(self.put(op::NOP, Mode::NONE, t::UNIT, 0, 0)) as u32;
            let m = ri(v);
            self.s.als.push(Alias { t: t as u32, slot, next: self.s.alh[m] });
            self.s.alh[m] = self.s.als.len() as u32;
        }
        v
    }
    /// `l` = `v`; `once`: nowhere else.
    fn assign(&mut self, l: u32, v: Ref, once: bool) {
        if v == mk(LOC, l) {
            return;
        }
        self.u(v);
        self.put(op::SET, Mode::NONE, t::UNIT, l, v);
        self.kill(l);
        if self.s.known
            && match rk(v) {
                TMP => once || self.s.jump || ri(v) as u32 >= self.s.block,
                _ => true,
            }
        {
            self.note(l, v);
            if rk(v) == LOC {
                let m = ri(v);
                self.s.cps.push((l, self.s.cph[m]));
                self.s.cph[m] = self.s.cps.len() as u32;
            }
        }
    }
    /// A block starts. The place alone does not tell it from the last one: jumps that were not needed are taken away,
    /// and then two start at the same.
    fn begin(&mut self) {
        self.s.lost = false;
        self.s.block = self.s.ins.len() as u32;
        self.s.cells.clear();
    }
    fn jump_to(&mut self, l: u32) {
        self.s.refs[l as usize] += 1;
        self.s.sure = false;
        self.s.tick += 1;
        let (at, grave) = (self.s.tick, self.s.grave.len() as u32);
        let (run, end, mem) = (self.s.runs.len() as u32 - 1, self.s.ins.len() as u32, self.s.mem);
        let j = &mut self.s.jumps[l as usize];
        if j.n == 0 {
            let a = self.s.snaps.len() as u32;
            for x in self.s.log.iter().rev().take(6) {
                let v = self.s.kn[x.0 as usize];
                if v != NOREF && rk(v) != LOC {
                    self.s.snaps.push((x.0, v));
                }
            }
            *j = Jump {
                at,
                grave,
                n: 1,
                run,
                end,
                mem,
                fact: Fact::default(),
                snap: (a, self.s.snaps.len() as u32),
                last: self.s.facts.last().copied().unwrap_or_default(),
            };
        } else {
            j.n += 1;
            // What all jumps are behind.
            (j.run, j.end) = meet(&self.s.runs, (j.run, j.end), (run, end));
        }
    }
    /// Label `l`, which is reached: what holds here is what holds at all jumps to it. After a single one, and nothing
    /// that falls through, that is what held
    /// there: `log` goes back to it. What changed on the way is noted in `grave`, for other labels that are jumped to
    /// from there.
    fn join(&mut self, l: u32) {
        let j = self.s.jumps[l as usize];
        self.begin();
        // Without a jump so far it is where a loop starts.
        let (n, cur) = (self.s.ins.len() as u32, self.s.runs.len() as u32 - 1);
        if j.n == 0 {
            return;
        }
        self.s.sure = false;
        let mut j = j;
        if j.n > 1 || !self.s.dead {
            if !self.s.dead {
                (j.run, j.end) = meet(&self.s.runs, (j.run, j.end), (cur, n));
            }
            j.mem = self.s.memory;
        }
        let (up, depth) = (self.s.runs[j.run as usize], |k: u32| self.s.runs[k as usize].depth);
        // Two stretches as long as each other make one: so the way up takes few steps, however deep it is.
        let next = self.s.runs[up.far as usize];
        let far = if up.depth - next.depth == next.depth - depth(next.far) {
            next.far
        } else {
            j.run
        };
        self.s
            .runs
            .push(Run { start: n, up: j.run, end: j.end, mem: j.mem, depth: up.depth + 1, far });
        self.s.mem = 0;
        let g0 = self.s.grave.len();
        if j.n == 1 && self.s.dead {
            while let Some(&(l, v, t)) = self.s.log.last() {
                if t < j.at {
                    break;
                }
                self.s.log.pop();
                self.s.kn[l as usize] = v;
                self.s.grave.push(l);
            }
        } else {
            let mut k = self.s.log.len();
            while k > 0 && self.s.log[k - 1].2 >= j.at {
                k -= 1;
                let l = self.s.log[k].0;
                if self.s.kn[l as usize] != NOREF {
                    self.note(l, NOREF);
                }
            }
        }
        while self.s.facts.last().is_some_and(|f| f.at >= j.at) {
            self.s.facts.pop();
        }
        if j.n == 1 && self.s.dead && j.fact.r != NOREF {
            self.s.facts.push(Fact { at: self.s.tick, ..j.fact });
        }
        for k in j.grave as usize..g0 {
            let l = self.s.grave[k];
            if self.s.kn[l as usize] != NOREF {
                self.note(l, NOREF);
            }
        }
        // After a single jump all is as it was there, whatever comes in between here.
        if j.n == 1 && self.s.dead {
            for k in j.snap.0..j.snap.1 {
                let (l, v) = self.s.snaps[k as usize];
                if self.s.kn[l as usize] == NOREF {
                    self.note(l, v);
                }
            }
            if j.last.r != NOREF {
                self.s.facts.push(Fact { at: self.s.tick, ..j.last });
            }
        }
        self.s.dead = false;
    }
    /// Takes a jump away that leads to label `l`, which comes next. True if nothing else jumps there: then nothing
    /// changes on the way.
    fn falls(&mut self, l: u32) -> bool {
        if !self.s.dead || self.s.lost {
            return false;
        }
        let mut j = self.s.ins.len();
        while j > 0 && self.s.ins[j - 1].op == op::NOP {
            j -= 1;
        }
        if j == 0 || self.s.ins[j - 1].op != op::JMP || self.s.ins[j - 1].a != l {
            return false;
        }
        self.s.ins[j - 1] = Inst::NOP;
        self.s.refs[l as usize] -= 1;
        self.s.jumps[l as usize].n -= 1;
        self.s.dead = false;
        self.s.refs[l as usize] == 0
    }
    /// What the outcome `yes` of test `c` says.
    fn fact(&self, c: Ref, yes: bool) -> Fact {
        if rk(c) != TMP {
            return Fact::default();
        }
        let i = self.s.ins[ri(c)];
        if matches!(i.op, op::EQ | op::NE) && rk(i.a) == TMP {
            if let Some(v) = self.cval(i.b) {
                return Fact { r: i.a, v, not: (i.op == op::EQ) != yes, at: self.s.tick };
            }
        }
        // A condition is 0 or 1. One that is read may have been read before as a number, from the same byte.
        debug_assert!(
            (op::EQ..=op::GE).contains(&i.op)
                || i.op == op::ISVAR
                || i.ty == t::BOOL
                || i.op == op::LOAD && matches!(i.ty, t::U8 | t::I8),
            "a branch on what is no bool: op {} type {}",
            i.op,
            i.ty.bits()
        );
        Fact { r: c, v: yes as i64, not: false, at: self.s.tick }
    }
    /// Is `r` the constant `v`? `None` if that is not known.
    #[inline]
    fn is(&self, r: Ref, v: i64) -> Option<bool> {
        for f in self.s.facts.iter().rev().take(16) {
            if f.r == r {
                if f.v == v {
                    return Some(!f.not);
                }
                if !f.not {
                    return Some(false);
                }
            }
        }
        None
    }
    /// `v` was stored as a value of type `ty`: a reference is never 0.
    fn full(&mut self, v: Ref, ty: Ty) {
        if self.s.jump && rk(v) == TMP && is_ref(ty) {
            let at = self.s.tick;
            self.s.facts.push(Fact { r: v, v: 0, not: true, at });
        }
    }
    /// The place where a reference goes may also hold 0, and then its type is another: `None`. In a body that others
    /// take in a `CAST` tells them that this is one.
    fn known_ref(&mut self, v: Ref, from: Ty, to: Ty) -> Ref {
        if self.path.is_empty()
            || !self.s.jump
            || !is_ref(from)
            || !matches!(rk(v), TMP | LOC)
            || !alike(self.g, from, to)
        {
            return v;
        }
        if rk(v) == TMP {
            let i = self.s.ins[ri(v)];
            if i.op == op::CAST && is_ref(Ty::of_bits(i.b)) {
                return v;
            }
        }
        self.u(v);
        self.put(op::CAST, Mode::NONE, t::USIZE, v, from.bits())
    }
    /// As `now`, without a use.
    fn peek(&self, r: Ref) -> Ref {
        if r == NOREF {
            return r;
        }
        match rk(r) {
            TMP => self.s.vals[ri(r)],
            LOC => {
                let f = self.s.kn[ri(r)];
                if f != NOREF {
                    f
                } else {
                    r
                }
            }
            _ => r,
        }
    }
    /// The operand as it is now.
    #[inline(always)]
    fn now(&mut self, r: Ref) -> Ref {
        if r == NOREF {
            return r;
        }
        match rk(r) {
            TMP => {
                self.s.left[ri(r)] -= 1;
                self.s.vals[ri(r)]
            }
            LOC => {
                let f = self.s.kn[ri(r)];
                if f != NOREF {
                    f
                } else {
                    r
                }
            }
            _ => r,
        }
    }
    /// Is instruction `at` always before this place? `mem`: with nothing in between that writes to memory.
    fn before(&self, at: u32, mem: bool) -> bool {
        let (mut b, mut end, mut m) = (self.s.runs.len() - 1, self.s.ins.len() as u32, self.s.mem);
        for _ in 0..12 {
            let x = self.s.runs[b];
            if at >= x.start {
                return at < end && !(mem && m > at + 1);
            }
            if b == 0 || mem && m != 0 {
                return false;
            }
            (b, end, m) = (x.up as usize, x.end, x.mem);
        }
        false
    }
    fn ver(&self, r: Ref) -> u32 {
        if r != NOREF && rk(r) == LOC {
            self.s.ver[ri(r)]
        } else {
            0
        }
    }
    /// By this such an instruction is found in `had`.
    fn hash(o: u8, a: Ref, b: Ref) -> u32 {
        let f = |r: Ref| if r != NOREF && rk(r) == OBJ { 0 } else { r };
        (f(a) ^ if o == op::CAST { 0 } else { f(b).rotate_left(13) } ^ (o as u32) << 9).wrapping_mul(0x9E37_79B1)
    }
    /// The value of such an instruction that was made before, if it is the same now.
    fn same(&self, o: u8, t: Ty, a: Ref, b: Ref) -> Option<Ref> {
        if !self.s.cse {
            return None;
        }
        let x = Self::hash(o, a, b);
        let mut k = self.last(x);
        let mut left = ALIKE;
        while let Some(&h) = self.s.had.get(k as usize) {
            if h.hash == x {
                if let Some(v) = self.is_same(h, o, t, a, b) {
                    return Some(v);
                }
                left -= 1;
                if left == 0 {
                    return None;
                }
            }
            k = h.next;
        }
        None
    }
    /// The last one in the slot of this hash, or `NONE`.
    #[inline(always)]
    fn last(&self, hash: u32) -> u32 {
        let k = self.s.heads[(hash >> 24) as usize];
        if self.s.had.get(k as usize).is_some_and(|h| h.hash >> 24 == hash >> 24) {
            k
        } else {
            NONE
        }
    }
    #[inline]
    fn is_same(&self, h: Had, o: u8, t: Ty, a: Ref, b: Ref) -> Option<Ref> {
        let i = self.s.ins[h.at as usize];
        let mem = o == op::LOAD && !self.still(a, b, t);
        let hit = if i.op == op::STORE {
            o == op::LOAD && i.ty == t && i.a == a && i.offset() == b
        } else {
            i.op == o && i.ty == t && i.a == a && i.b == b
        };
        if !hit
            || h.a != self.ver(a)
            || h.b
                != self.ver(match o {
                    op::LOAD => h.v,
                    op::CAST => NOREF,
                    _ => b,
                })
            || !self.before(h.at, mem)
        {
            return None;
        }
        Some(h.v)
    }
    /// Is `a + o` memory that nobody writes to while the fn runs: behind a parameter `&T`, where `T` has no cell?
    fn still(&self, a: Ref, o: u32, t: Ty) -> bool {
        a != NOREF
            && rk(a) == LOC
            && self
                .s
                .still
                .get(ri(a))
                .is_some_and(|n| *n != 0 && o + self.g.layout(t).size <= *n)
    }
    /// Is `r` the same in the whole loop, and there before it?
    fn fixed(&self, r: Ref) -> bool {
        match rk(r) {
            TMP => (ri(r) as u32) < self.s.free.start,
            LOC => r != NOREF && self.s.inl[ri(r)] != self.s.loops,
            _ => true,
        }
    }
    /// Notes that instruction `at` made `v`.
    fn had(&mut self, o: u8, _: Ty, a: Ref, b: Ref, at: u32, v: Ref) {
        if !self.s.cse {
            return;
        }
        // None is lost: the numbers of the operands are others where `flat` was there before, and what is found must
        // not depend on them.
        let hash = Self::hash(o, a, b);
        let h = Had {
            hash,
            next: self.last(hash),
            at,
            v,
            a: self.ver(a),
            b: self.ver(match o {
                op::LOAD => v,
                op::CAST => NOREF,
                _ => b,
            }),
        };
        self.s.heads[(hash >> 24) as usize] = self.s.had.len() as u32;
        self.s.had.push(h);
    }
    /// The instruction, or the value that it had before.
    fn one(&mut self, o: u8, t: Ty, a: Ref, b: Ref) -> Ref {
        if let Some(v) = self.same(o, t, a, b) {
            return v;
        }
        if !self.s.free.is_empty()
            && match o {
                op::THREAD => true,
                op::LOAD => self.fixed(a) && (self.still(a, b, t) || self.s.quiet && (self.s.sure || rk(a) == ADDR)),
                op::WMUL | op::UMULH => self.fixed(a) && self.fixed(b),
                op::MUL | op::ADD | op::SUB | op::CHKIDX | op::CHKLE => {
                    self.s.sure && self.fixed(a) && self.fixed(b) && kind(self.g, t) & FL == 0
                }
                _ => false,
            }
        {
            // Before the loop.
            let k = self.s.free.start;
            self.s.free.start += 1;
            self.u(a);
            if o != op::LOAD {
                self.u(b);
            }
            self.s.ins[k as usize] = Inst { op: o, uses: 0, x: Mode::NONE, ty: t, a, b };
            if READS[o as usize] & 8 == 0 {
                let n = self.s.at.len();
                self.say_old();
                if let Some(x) = self.s.at.get_mut(n) {
                    x.i = k;
                    self.s.moved = true;
                }
            }
            let v = mk(TMP, k);
            self.had(o, t, a, b, k, v);
            return v;
        }
        self.u(a);
        if !matches!(o, op::LOAD | op::CAST) {
            self.u(b);
        }
        let v = self.put(o, Mode::NONE, t, a, b);
        if READS[o as usize] & 8 == 0 {
            self.say_old();
        }
        // It may panic, and what comes after it is not run then.
        if READS[o as usize] & 8 == 0 && kind(self.g, t) & FL == 0 {
            self.s.sure = false;
        }
        self.had(o, t, a, b, ri(v) as u32, v);
        v
    }
    /// What was stored at `a` + `o`, or loaded from there, in this block, and since then only what is elsewhere for
    /// certain was written.
    fn cell(&self, a: Ref, o: u32, t: Ty) -> Option<Ref> {
        self.s
            .cells
            .iter()
            .rev()
            .find(|c| {
                c.a == a
                    && c.o == o
                    && (c.ty == t
                        || is_int(t) && is_int(c.ty) && kind(self.g, t) == kind(self.g, c.ty)
                        || self.s.jump && alike(self.g, t, c.ty))
                    && c.va == self.ver(a)
                    && c.vv == self.ver(c.v)
            })
            .map(|c| c.v)
    }
    /// The last instruction stores `v` there.
    fn stored(&mut self, a: Ref, o: u32, t: Ty, v: Ref) {
        let mut cells = std::mem::take(&mut self.s.cells);
        self.wrote();
        if !self.s.cse || a == NOREF || t == Ty::NONE {
            return;
        }
        let (z, va) = (self.g.layout(t).size, self.ver(a));
        cells.retain(|c| {
            if c.a == a && c.va == va {
                c.o + c.z <= o || o + z <= c.o
            } else {
                rk(c.a) == ADDR && rk(a) == ADDR
            }
        });
        self.s.cells = cells;
        self.keep(a, o, t, v);
    }
    /// The last instruction copies `z` bytes from `s` to `d`.
    fn copied(&mut self, d: (Ref, u32), s: (Ref, u32), z: u32) {
        let mut cells = std::mem::take(&mut self.s.cells);
        self.wrote();
        if rk(d.0) != ADDR {
            return;
        }
        // Of `s` they stay only if nobody else can have changed it.
        cells.retain(|c| rk(c.a) == ADDR && c.a != d.0 || c.a == s.0);
        if s.0 != d.0 {
            for k in 0..cells.len() {
                let c = cells[k];
                if c.a == s.0 && c.o >= s.1 && c.o + c.z <= s.1 + z {
                    cells.push(Cell { a: d.0, o: c.o - s.1 + d.1, ..c });
                }
            }
            cells.retain(|c| rk(c.a) == ADDR);
        } else {
            cells.retain(|c| c.a != d.0);
        }
        let n = cells.len();
        if n > 12 {
            cells.drain(..n - 12);
        }
        self.s.cells = cells;
    }
    fn keep(&mut self, a: Ref, o: u32, t: Ty, v: Ref) {
        if !self.s.cse || a == NOREF || v == NOREF || t == Ty::NONE {
            return;
        }
        if self.s.cells.len() == 12 {
            self.s.cells.remove(0);
        }
        let c = Cell { a, o, z: self.g.layout(t).size, ty: t, v, va: self.ver(a), vv: self.ver(v) };
        self.s.cells.push(c);
    }
    /// The last instruction writes to memory, or may do so. What panics after it may not come before it.
    fn wrote(&mut self) {
        self.s.sure = false;
        self.s.cells.clear();
        debug_assert!(self.s.stack.iter().all(|x| x.0 != 0 || x.1 != t::UNIT), "a write that the loop does not know");
        let n = self.s.ins.len() as u32;
        (self.s.mem, self.s.memory) = (n, n);
    }
    /// An address: one that is only computed goes into what uses it.
    fn place(&mut self, r: Ref, o: u32) -> (Ref, u32) {
        let a = self.now(r);
        if rk(a) == TMP {
            let i = self.s.ins[ri(a)];
            if i.op == op::PADD && (rk(i.a) == ADDR || rk(i.a) == TMP) && i.b.wrapping_add(o) < 65536 {
                return (i.a, i.b + o);
            }
        }
        (a, o)
    }
    /// Where a jump to label `l` leads if the outcome of the test there is known, and what is set on the way. The label
    /// is further on.
    fn ahead(&mut self, l: u32, sets: &mut Vec<(u32, Ref, bool)>) -> Option<Way> {
        let mut k = self.s.pos[l as usize] as usize;
        if k <= self.s.now as usize || self.head(k) {
            return None;
        }
        let mut tv = [(0usize, NOREF, 0u32); 8];
        let mut not = 0u32;
        let mut nt = 0;
        let mut steps = 0;
        let g = self.g;
        sets.clear();
        loop {
            k += 1;
            steps += 1;
            if steps > 14 || k >= self.s.old.len() {
                return None;
            }
            let i = self.s.old[k];
            // Is it the opposite of what `tv` has for it?
            macro_rules! turned {
                ($r:expr) => {
                    rk($r) == TMP && tv[..nt].iter().position(|x| x.0 == ri($r)).is_some_and(|x| not >> x & 1 != 0)
                };
            }
            // For those that ask `turned` themselves.
            macro_rules! val_or_not {
                ($r:expr) => {{
                    let r = $r;
                    match rk(r) {
                        TMP => match tv[..nt].iter_mut().find(|x| x.0 == ri(r)) {
                            Some(x) => {
                                x.2 += 1;
                                x.1
                            }
                            None => {
                                let v = self.s.vals[ri(r)];
                                if v == NOREF || ri(r) >= self.s.now as usize || rk(v) == LOC {
                                    NOREF
                                } else {
                                    v
                                }
                            }
                        },
                        LOC => self.held(ri(r) as u32, sets),
                        _ => r,
                    }
                }};
            }
            macro_rules! val {
                ($r:expr) => {{
                    let r = $r;
                    let v = val_or_not!(r);
                    if turned!(r) {
                        NOREF
                    } else {
                        v
                    }
                }};
            }
            // What is only moved need not be known: then it is the local.
            macro_rules! any {
                ($r:expr) => {{
                    let r = $r;
                    let v = val!(r);
                    if v == NOREF && r != NOREF && rk(r) == LOC {
                        r
                    } else {
                        v
                    }
                }};
            }
            let v = match i.op {
                op::LABEL | op::NOP if i.op == op::LABEL || i.a == 0 => continue,
                op::LOAD => {
                    let q = self.hit((i.a, i.b))?;
                    let v = self.held(q.loc, sets);
                    if v != NOREF && kind(g, q.ty) != kind(g, i.ty) {
                        match self.cval(v) {
                            Some(c) if (kind(g, q.ty) | kind(g, i.ty)) & FL == 0 => {
                                let c = wrap(c, kind(g, i.ty));
                                self.imm(c)
                            }
                            _ => NOREF,
                        }
                    } else if v == NOREF && kind(g, q.ty) == kind(g, i.ty) {
                        mk(LOC, q.loc)
                    } else {
                        v
                    }
                }
                op::STORE => {
                    let v = any!(i.b);
                    let q = self.hit((i.a, i.offset()))?;
                    if v == NOREF || kind(g, q.ty) != kind(g, i.ty) || sets.len() > 5 {
                        return None;
                    }
                    sets.push((q.loc, v, q.sets == 1));
                    continue;
                }
                op::SET => {
                    let v = any!(i.b);
                    if v == NOREF || sets.len() > 5 {
                        return None;
                    }
                    sets.push((i.a, v, false));
                    continue;
                }
                op::COPY => {
                    if !self.parts_ahead(&i, sets) {
                        return None;
                    }
                    continue;
                }
                op::JMP => {
                    let p = self.s.pos[i.a as usize] as usize;
                    if p <= k || self.head(p) {
                        return None;
                    }
                    k = p;
                    continue;
                }
                op::BRT | op::BRF => {
                    let c = val_or_not!(i.a);
                    if c == NOREF {
                        return None;
                    }
                    let c = match self.cval(c) {
                        Some(c) => c,
                        // A test just before: it can jump by itself.
                        None if self.s.jump
                            && rk(c) == TMP
                            && ri(c) as u32 >= self.s.block
                            && (op::EQ..=op::GE).contains(&self.s.ins[ri(c)].op) =>
                        {
                            if tv[..nt].iter().any(|x| self.s.left[x.0] != x.2) {
                                return None;
                            }
                            let yes = (i.op == op::BRT) != turned!(i.a);
                            return Some(Way { to: i.b, behind: k as u32, test: c, yes });
                        }
                        _ => return None,
                    };
                    if tv[..nt].iter().any(|x| self.s.left[x.0] != x.2) {
                        return None;
                    }
                    if (c != 0) == (i.op == op::BRT) {
                        return Some(Way { to: i.b, behind: NONE, test: NOREF, yes: true });
                    }
                    return Some(Way { to: NONE, behind: k as u32, test: NOREF, yes: true });
                }
                op::CAST => {
                    let v = val!(i.a);
                    if v == NOREF {
                        v
                    } else {
                        match self.cval(v) {
                            Some(c) if (kind(g, i.ty) | kind(g, Ty::of_bits(i.b))) & FL == 0 => {
                                let c = crate::ir::fcast(c, kind(g, Ty::of_bits(i.b)), kind(g, i.ty));
                                self.imm(c)
                            }
                            _ => NOREF,
                        }
                    }
                }
                op::NOT if i.ty == t::BOOL => {
                    let v = val_or_not!(i.a);
                    if v == NOREF {
                        v
                    } else {
                        match self.cval(v) {
                            Some(c) => mk(IMM, c as u32 ^ 1),
                            _ if !turned!(i.a) => {
                                not |= 1 << nt;
                                v
                            }
                            _ => NOREF,
                        }
                    }
                }
                op::WADD | op::WSUB | op::EQ..=op::GE | op::AND | op::OR | op::XOR => {
                    let (x, y) = (val!(i.a), val!(i.b));
                    if x == NOREF || y == NOREF {
                        NOREF
                    } else {
                        match (self.cval(x), self.cval(y)) {
                            (Some(x), Some(y)) => match fold(i.op, x, y, kind(g, i.ty)) {
                                Some(v) => self.imm(v),
                                _ => NOREF,
                            },
                            (_, Some(c)) if self.s.jump && rk(x) == TMP && matches!(i.op, op::EQ | op::NE) => {
                                match self.is(x, c) {
                                    Some(v) => mk(IMM, (v == (i.op == op::EQ)) as u32),
                                    // Which of the two tests an `Ordering` is made of it is.
                                    _ => match self.ordering(x) {
                                        Some((gt, lt)) if i.op == op::EQ && (c == 1 || c == -1) => {
                                            if c == 1 {
                                                gt
                                            } else {
                                                lt
                                            }
                                        }
                                        _ => NOREF,
                                    },
                                }
                            }
                            _ => NOREF,
                        }
                    }
                }
                _ => return None,
            };
            if nt == 8 {
                return None;
            }
            tv[nt] = (k, v, 0);
            nt += 1;
        }
    }
    /// A copy from one split local to another, on the way: what each part of the target is set to. Not if there are
    /// many, or if one is taken as another type.
    fn parts_ahead(&mut self, i: &Inst, sets: &mut Vec<(u32, Ref, bool)>) -> bool {
        let e = i.a as usize;
        let [d, doff, s, soff] = [0, 1, 2, 3].map(|j| self.s.extra[e + j]);
        if !self.is_split(d) || !self.is_split(s) || d == s {
            return false;
        }
        let end = doff + self.g.layout(i.ty).size;
        let mut p = self.s.first[ri(d)];
        while p != 0 {
            let q = self.s.parts[p as usize - 1];
            p = q.next;
            if q.off < doff || q.off + q.size > end {
                continue;
            }
            let Some(f) = self.hit((s, q.off - doff + soff)) else {
                return false;
            };
            if kind(self.g, f.ty) != kind(self.g, q.ty) || sets.len() > 5 {
                return false;
            }
            let v = self.held(f.loc, sets);
            sets.push((q.loc, if v == NOREF { mk(LOC, f.loc) } else { v }, q.sets == 1));
        }
        true
    }
    /// Is the label there the start of a loop? Nobody jumps over it into the loop.
    fn head(&self, k: usize) -> bool {
        k > 0 && {
            let i = self.s.old[k - 1];
            i.op == MARK && i.a == 1
        }
    }
    /// Where a jump to `l` leads if only another jump is there.
    fn end_of(&self, mut l: u32) -> u32 {
        if !self.s.jump {
            return l;
        }
        for _ in 0..4 {
            let mut k = self.s.pos[l as usize] as usize;
            if k <= self.s.now as usize || self.head(k) {
                break;
            }
            loop {
                k += 1;
                if k >= self.s.old.len() {
                    return l;
                }
                let i = self.s.old[k];
                if !(i.op == op::LABEL || i.op == op::NOP && i.a == 0) {
                    break;
                }
            }
            let i = self.s.old[k];
            if i.op != op::JMP {
                break;
            }
            l = i.a;
        }
        l
    }
    /// The label behind instruction `k` of the old code.
    fn label_after(&mut self, k: u32) -> u32 {
        match self.s.after.iter().find(|x| x.0 == k) {
            Some(x) => x.1,
            _ => {
                let l = self.label();
                self.s.pos.push(k + 1);
                self.s.jumps.push(Jump::default());
                self.s.after.push((k, l));
                self.s.aft = self.s.aft.min(k + 1);
                l
            }
        }
    }
    /// A branch to `l`, if `c` is `yes`.
    fn branch(&mut self, c: Ref, yes: bool, l: u32) {
        self.jump_to(l);
        self.u(c);
        self.s.behind = Behind { branch: self.s.ins.len() as u32, facts: self.s.facts.len() };
        self.s.brs.push(self.s.ins.len() as u32);
        self.put(if yes { op::BRT } else { op::BRF }, Mode::NONE, t::UNIT, c, l);
        // Nobody else gets here, so memory is as it was.
        let cells = if self.s.jump && !self.few {
            std::mem::take(&mut self.s.cells)
        } else {
            vec![]
        };
        self.begin();
        if self.s.jump && !self.few {
            self.s.cells = cells;
        }
        let f = self.fact(c, yes);
        if f.r != NOREF {
            self.s.jumps[l as usize].fact = f;
            self.s.facts.push(self.fact(c, !yes));
        }
    }
    /// At label `l`: a branch to it over a jump is turned around, and the jump goes. True if nothing else jumps to `l`.
    fn turn(&mut self, l: u32) -> bool {
        if !self.s.dead || !self.s.jump || self.s.lost {
            return false;
        }
        let mut j = self.s.ins.len();
        let mut at = [0; 2];
        for a in &mut at {
            loop {
                if j == 0 {
                    return false;
                }
                j -= 1;
                if self.s.ins[j].op != op::NOP {
                    break;
                }
                if self.s.ins[j].a != 0 {
                    return false;
                }
            }
            *a = j;
        }
        let (y, x) = (self.s.ins[at[0]], self.s.ins[at[1]]);
        if y.op != op::JMP || !matches!(x.op, op::BRT | op::BRF) || x.b != l || y.a == l {
            return false;
        }
        // It goes where the jump was: a copy that `kill` puts between the two is needed at `y.a`.
        self.s.ins[at[0]] = Inst { op: if x.op == op::BRT { op::BRF } else { op::BRT }, b: y.a, ..x };
        self.s.ins[at[1]] = Inst::NOP;
        if let Some(b) = self.s.brs.iter_mut().rev().find(|b| **b == at[1] as u32) {
            *b = at[0] as u32;
        }
        self.s.refs[l as usize] -= 1;
        self.s.jumps[l as usize].n -= 1;
        self.s.dead = false;
        let (t, f) = (self.fact(x.a, x.op == op::BRT), self.fact(x.a, x.op == op::BRF));
        // What was known behind the branch, from its test or of what came there, is so at the other label now.
        let before = if self.s.behind.branch == at[1] as u32 {
            self.s.behind.facts
        } else {
            0
        };
        self.s.facts.truncate(before);
        self.s.behind = Behind { branch: at[0] as u32, facts: before };
        if t.r != NOREF {
            self.s.facts.push(t);
            let j = &mut self.s.jumps[y.a as usize];
            if j.n == 1 {
                j.fact = f;
            }
        }
        self.s.refs[l as usize] == 0
    }
    /// What `l` holds after `sets`, if that is not only its own name.
    fn held(&self, l: u32, sets: &[(u32, Ref, bool)]) -> Ref {
        if let Some(x) = sets.iter().rev().find(|x| x.0 == l) {
            return x.1;
        }
        self.s.kn[l as usize]
    }
    fn go(&mut self, l: u32, sets: &mut Vec<(u32, Ref, bool)>) {
        if let Some(w) = if self.s.known { self.ahead(l, sets) } else { None } {
            // A value that is itself changed on the way would be read too late.
            if !sets
                .iter()
                .enumerate()
                .any(|(n, x)| rk(x.1) == LOC && sets[..n].iter().any(|y| mk(LOC, y.0) == x.1))
            {
                if w.test == NOREF
                    && self.never(if w.behind == NONE {
                        self.s.pos[w.to as usize]
                    } else {
                        w.behind + 1
                    })
                    && self.nowhere()
                {
                    return;
                }
                for n in 0..sets.len() {
                    let x = sets[n];
                    self.assign(x.0, x.1, false);
                }
                if w.test != NOREF {
                    let l = self.end_of(w.to);
                    self.branch(w.test, w.yes, l);
                }
                let to = if w.behind == NONE {
                    self.end_of(w.to)
                } else {
                    self.label_after(w.behind)
                };
                self.jump_to(to);
                self.put(op::JMP, Mode::NONE, t::UNIT, to, 0);
                self.s.dead = true;
                return;
            }
        }
        let l = self.end_of(l);
        self.jump_to(l);
        self.put(op::JMP, Mode::NONE, t::UNIT, l, 0);
        self.s.dead = true;
    }
    /// If `x` is `(a > b) - (a < b)`, which the library makes an `Ordering` of: the two tests.
    /// `n`, if `x` is the address `n` bytes behind `y`.
    fn beyond(&self, x: Ref, y: Ref) -> Option<Ref> {
        let bare = |mut r: Ref| {
            while rk(r) == TMP && r != NOREF {
                let i = self.s.ins[ri(r)];
                if i.op == op::CAST && alike(self.g, i.ty, Ty::of_bits(i.b)) {
                    r = i.a;
                } else {
                    break;
                }
            }
            r
        };
        let (x, y) = (bare(x), bare(y));
        if rk(x) != TMP || !self.s.jump {
            return None;
        }
        let i = self.s.ins[ri(x)];
        if i.op != op::ELEM || i.a != y || self.g.layout(i.ty).size != 1 || self.cval(i.b).is_some() {
            return None;
        }
        // Neither has changed since.
        (rk(i.a) != LOC && rk(i.b) != LOC || self.same(op::ELEM, i.ty, i.a, i.b) == Some(x)).then_some(i.b)
    }
    /// What `x` was before it was a `u8`, if only that is asked whether it is a number.
    fn byte(&self, x: Ref, o: u8) -> Ref {
        let (mut r, g) = (x, self.g);
        if self.few {
            return r;
        }
        while matches!(o, op::EQ | op::NE) && rk(r) == TMP && r != NOREF {
            let i = self.s.ins[ri(r)];
            if i.op == op::CAST
                && rk(i.a) == TMP
                && kind(g, i.ty) & (FL | 3) == 0
                && kind(g, Ty::of_bits(i.b)) & (FL | 3) == 0
            {
                r = i.a;
            } else {
                break;
            }
        }
        r
    }
    fn ordering(&self, x: Ref) -> Option<(Ref, Ref)> {
        let i = self.s.ins[ri(x)];
        if i.op != op::WSUB {
            return None;
        }
        let test = |r: Ref, o: u8| {
            if rk(r) != TMP {
                return None;
            }
            let i = self.s.ins[ri(r)];
            let r = if i.op == op::CAST && rk(i.a) == TMP { i.a } else { r };
            (self.s.ins[ri(r)].op == o).then_some(r)
        };
        let (gt, lt) = (test(i.a, op::GT)?, test(i.b, op::LT)?);
        let (p, q) = (self.s.ins[ri(gt)], self.s.ins[ri(lt)]);
        ((p.a, p.b, p.ty) == (q.a, q.b, q.ty) && kind(self.g, p.ty) & FL == 0).then_some((gt, lt))
    }
    /// Is it said of what is at `k` of the old code that nothing gets there (`unreachable_unchecked`)?
    fn never(&self, k: u32) -> bool {
        if !self.s.nots || !self.s.jump || k == 0 {
            return false;
        }
        self.s.old[k as usize..]
            .iter()
            .find(|i| i.op != op::LABEL && !(i.op == op::NOP && i.a == 0))
            .is_some_and(|i| i.is_never())
    }
    /// Nothing gets here. If there is only a little behind a branch, it always jumps, and that goes.
    fn nowhere(&mut self) -> bool {
        if !self.s.jump || self.s.dead || self.s.block == 0 {
            return false;
        }
        let k = self.s.block as usize - 1;
        let b = self.s.ins[k];
        if !matches!(b.op, op::BRT | op::BRF) {
            return false;
        }
        // Who takes in something like `unwrap_unchecked` can learn from the test, so it stays there.
        if !self.path.is_empty() && self.s.old.len() <= SHORT {
            return false;
        }
        if !self.s.ins[k + 1..].iter().all(|i| {
            select::empty(i)
                || i.op == op::LABEL && self.s.refs[i.a as usize] == 0
                || i.op == op::SET
                || i.op == op::LOAD
                || select::cheap(i.op)
        }) {
            return false;
        }
        for j in k + 1..self.s.ins.len() {
            self.s.uncount(j);
            self.s.ins[j] = Inst::NOP;
        }
        self.s.uncount(k);
        self.s.ins[k] = Inst::new(op::JMP, t::UNIT, b.b, 0);
        // What is known now is not so at the label.
        (self.s.dead, self.s.lost) = (true, true);
        true
    }
    /// The end of a loop whose test is in `from..=t`, and whose body is behind label `l`.
    fn bottom(&mut self, from: usize, t: usize, l: u32, sets: &mut Vec<(u32, Ref, bool)>) {
        let (top, i) = (self.s.old[from - 1].a, self.s.old[t]);
        debug_assert!(self.s.dead);
        if self.s.refs[top as usize] == 0 {
            return;
        }
        if !self.falls(top) && !self.turn(top) {
            self.join(top);
        }
        self.s.dead = false;
        self.put(op::LABEL, Mode::NONE, t::UNIT, top, 0);
        let c = self.again(from, t, sets);
        let on = i.op == op::BRF;
        match self.cval(c) {
            Some(v) => {
                if (v != 0) != on {
                    return self.go(i.b, sets);
                } else {
                    self.jump_to(l);
                    self.put(op::JMP, Mode::NONE, t::UNIT, l, 0);
                    self.s.dead = true;
                }
            }
            None => {
                self.branch(c, on, l);
                self.go(i.b, sets);
            }
        }
    }
    /// Instruction `i` at `k` of the old code, one that is no label.
    fn step(&mut self, k: usize, i: Inst, sets: &mut Vec<(u32, Ref, bool)>) {
        let g = self.g;
        match i.op {
            op::JMP => self.go(i.a, sets),
            op::BRT | op::BRF => {
                let c = self.now(i.a);
                // To nowhere: behind the last alternative of a pattern that matches everything.
                if self.s.pos[i.b as usize] == 0 && self.s.old[0].op != op::LABEL {
                    return;
                }
                if let Some(v) = self.cval(c) {
                    if (v != 0) == (i.op == op::BRT) {
                        self.go(i.b, sets);
                    }
                    return;
                }
                if let Some(v) = self.is(c, 1) {
                    if v == (i.op == op::BRT) {
                        self.go(i.b, sets);
                    }
                    return;
                }
                let mut yes = i.op == op::BRT;
                let mut c = c;
                if self.s.jump && rk(c) == TMP {
                    let x = self.s.ins[ri(c)];
                    if x.op == op::NOT && x.ty == t::BOOL && rk(x.a) == TMP {
                        (c, yes) = (x.a, !yes);
                        if let Some(v) = self.is(c, 1) {
                            if v == yes {
                                self.go(i.b, sets);
                            }
                            return;
                        }
                    }
                }
                let l = self.end_of(i.b);
                if self.never(self.s.pos[l as usize]) {
                    let f = self.fact(c, !yes);
                    if f.r != NOREF {
                        self.s.facts.push(f);
                    }
                    return;
                }
                self.branch(c, yes, l);
            }
            op::SET => {
                let v = self.now(i.b);
                self.assign(i.a, v, false);
            }
            op::LOAD => {
                if let Some(q) = self.hit((i.a, i.b)) {
                    let v = self.read(q.loc, k);
                    let w = self.conv(v, q.ty, i.ty);
                    self.s.vals[k] = w;
                    return;
                }
                let (a, o) = self.place(i.a, i.b);
                if let Some(v) = self.of_const(a, o, i.ty) {
                    self.s.vals[k] = v;
                    return;
                }
                if !self.s.cells.is_empty() {
                    if let Some(v) = self.cell(a, o, i.ty) {
                        self.s.vals[k] = v;
                        return;
                    }
                }
                if rk(a) == ADDR {
                    if let Some(v) = self.same(op::LOAD, i.ty, a, o) {
                        self.s.vals[k] = v;
                        return;
                    }
                    let v = self.put(op::LOAD, Mode::NONE, i.ty, a, o);
                    self.had(op::LOAD, i.ty, a, o, ri(v) as u32, v);
                    self.s.vals[k] = v;
                } else {
                    self.s.vals[k] = self.one(op::LOAD, i.ty, a, o);
                }
                self.keep(a, o, i.ty, self.s.vals[k]);
            }
            op::STORE => {
                let v = self.now(i.b);
                if let Some(q) = self.hit((i.a, i.offset())) {
                    self.full(v, i.ty);
                    let v = self.conv(v, i.ty, q.ty);
                    let v = self.known_ref(v, i.ty, q.ty);
                    self.full(v, i.ty);
                    self.assign(q.loc, v, q.sets == 1);
                    return;
                }
                let (a, o) = self.place(i.a, i.offset());
                self.uv(a);
                self.u(v);
                let at = self.put(op::STORE, Mode::at_offset(o), i.ty, a, v);
                self.stored(a, o, i.ty, v);
                if v != NOREF && i.ty != Ty::NONE {
                    self.had(op::LOAD, i.ty, a, o, ri(at) as u32, v);
                }
            }
            op::COPY => self.move_(&i),
            op::FILL if self.fill_word(&i) => {}
            op::RET | op::RETG => {
                let (x, y) = (self.now(i.a), self.now(i.b));
                self.u(x);
                self.u(y);
                self.put(i.op, i.x, i.ty, x, y);
                self.s.dead = true;
            }
            op::TRAP => {
                if i.is_never() && self.nowhere() {
                    return;
                }
                self.put(op::TRAP, i.x, t::UNIT, i.a, i.b);
                self.say_old();
                self.s.dead = true;
            }
            op::CHKIDX..=op::CHKNE => {
                let (x, y) = (self.now(i.a), self.now(i.b));
                if let (Some(p), Some(q)) = (self.cval(x), self.cval(y)) {
                    if holds(i.op, p, q) {
                        return;
                    }
                }
                if self.same(i.op, i.ty, x, y).is_some()
                    || i.op == op::CHKIDX
                        && (self.same(op::LT, t::USIZE, x, y).is_some_and(|c| self.is(c, 1) == Some(true))
                            || self.same(op::GE, t::USIZE, x, y).is_some_and(|c| self.is(c, 1) == Some(false)))
                {
                    return;
                }
                self.one(i.op, i.ty, x, y);
            }
            op::THREAD => self.s.vals[k] = self.one(op::THREAD, i.ty, i.a, NOREF),
            op::ELEM => {
                let (a, x) = (self.now(i.a), self.now(i.b));
                if let Some(c) = self.cval(x) {
                    let o = c.wrapping_mul(g.layout(i.ty).size as i64);
                    if (0..65536).contains(&o) {
                        self.s.vals[k] = if o == 0 && rk(a) != LOC {
                            a
                        } else {
                            self.u(a);
                            self.put(op::PADD, Mode::NONE, t::UNIT, a, o as u32)
                        };
                        return;
                    }
                }
                self.s.vals[k] = self.one(op::ELEM, i.ty, a, x);
            }
            op::CAST => {
                let a = self.now(i.a);
                if let Some(v) = self.cval(a).filter(|_| g.pw != 4 || i.ty != Ty::of_bits(i.b)) {
                    let t = kind(g, i.ty);
                    let v = crate::ir::fcast(v, kind(g, Ty::of_bits(i.b)), t);
                    if !(t & FL != 0 && nan(v, t)) {
                        self.s.vals[k] = self.imm(v);
                        return;
                    }
                }
                if rk(a) == TMP && a != NOREF && self.s.jump {
                    if alike(g, i.ty, Ty::of_bits(i.b)) {
                        self.full(a, Ty::of_bits(i.b));
                        let a = if is_ref(Ty::of_bits(i.b)) && !is_ref(i.ty) {
                            self.known_ref(a, Ty::of_bits(i.b), i.ty)
                        } else {
                            a
                        };
                        self.s.vals[k] = a;
                        if is_ref(Ty::of_bits(i.b)) && !is_ref(i.ty) {
                            self.full(a, Ty::of_bits(i.b));
                        }
                        return;
                    }
                }
                // There and back, through a type that has room for it.
                if rk(a) == TMP && a != NOREF && self.s.jump && !self.few {
                    let c = self.s.ins[ri(a)];
                    if c.op == op::CAST && rk(c.a) == TMP {
                        let (from, mid, to) = (kind(g, Ty::of_bits(c.b)), kind(g, c.ty), kind(g, i.ty));
                        if from == to
                            && (from | mid) & FL == 0
                            && mods(Ty::of_bits(c.b)) == 0
                            && mods(i.ty) == 0
                            && mid & 3 >= from & 3
                            && i.ty != t::BOOL
                        {
                            self.s.vals[k] = c.a;
                            return;
                        }
                    }
                }
                let v = self.one(op::CAST, i.ty, a, i.b);
                self.s.vals[k] = v;
                if is_ref(Ty::of_bits(i.b)) && !is_ref(i.ty) {
                    self.full(v, Ty::of_bits(i.b));
                }
            }
            o if o <= op::GE => {
                let (x, y) = (self.now(i.a), self.now(i.b));
                if let (Some(p), Some(q)) = (self.cval(x), self.cval(y)) {
                    let t = kind(g, i.ty);
                    if let Some(v) = fold(o, p, q, t).filter(|v| t & FL == 0 || o >= op::EQ || !nan(*v, t)) {
                        self.s.vals[k] = self.imm(v);
                        return;
                    }
                }
                if let Some(v) = self.neutral(o, i.ty, x, y) {
                    self.s.vals[k] = if rk(v) == LOC { self.read(ri(v) as u32, k) } else { v };
                    return;
                }
                if x == y && (op::EQ..=op::GE).contains(&o) && x != NOREF && kind(g, i.ty) & FL == 0 {
                    self.s.vals[k] = mk(IMM, matches!(o, op::EQ | op::LE | op::GE) as u32);
                    return;
                }
                if matches!(o, op::EQ | op::NE) && rk(x) == TMP {
                    if let Some(v) = self.cval(y).and_then(|c| self.is(x, c)) {
                        self.s.vals[k] = mk(IMM, (v == (o == op::EQ)) as u32);
                        return;
                    }
                }
                // How far an address of bytes is from where it came from.
                if matches!(o, op::WSUB | op::EQ | op::NE) && !self.few && rk(x) == TMP && x != NOREF {
                    if let Some(n) = self.beyond(x, y) {
                        if o == op::WSUB {
                            self.s.vals[k] = if rk(n) == LOC { self.read(ri(n) as u32, k) } else { n };
                            return;
                        }
                        if rk(n) != LOC && self.cval(n).is_none() {
                            self.s.vals[k] = self.one(o, t::USIZE, n, mk(IMM, 0));
                            return;
                        }
                    }
                }
                // No variable is at 0.
                if matches!(o, op::EQ | op::NE) && rk(x) == ADDR && self.cval(y) == Some(0) {
                    self.s.vals[k] = mk(IMM, (o == op::NE) as u32);
                    return;
                }
                // A test of the outcome of a test.
                if matches!(o, op::EQ | op::NE) && rk(x) == TMP {
                    if let Some(c @ 0..=1) = self.cval(y) {
                        let z = self.s.ins[ri(x)].op;
                        if (op::EQ..=op::GE).contains(&z) || z == op::ISVAR {
                            self.s.vals[k] = if (c == 1) == (o == op::EQ) {
                                x
                            } else {
                                self.u(x);
                                self.put(op::NOT, Mode::NONE, t::BOOL, x, 0)
                            };
                            return;
                        }
                    }
                }
                // A test of an `Ordering` is one of what was compared.
                if (op::EQ..=op::GE).contains(&o) && rk(x) == TMP {
                    let z = self.byte(x, o);
                    if let (Some(c), Some((gt, _))) =
                        (self.cval(y).map(|c| if z != x { c as i8 as i64 } else { c }), self.ordering(z))
                    {
                        if !(-1..=1).contains(&c) && matches!(o, op::EQ | op::NE) {
                            self.s.vals[k] = mk(IMM, (o == op::NE) as u32);
                            return;
                        }
                        let to = match (o, c) {
                            (_, 0) => o,
                            (op::EQ, 1) => op::GT,
                            (op::NE, 1) => op::LE,
                            (op::EQ, -1) => op::LT,
                            (op::NE, -1) => op::GE,
                            _ => op::NOP,
                        };
                        let c = self.s.ins[ri(gt)];
                        // Neither side has changed since.
                        let kept = self.same(op::GT, c.ty, c.a, c.b) == Some(gt) || rk(c.a) != LOC && rk(c.b) != LOC;
                        if to != op::NOP && kept {
                            self.s.vals[k] = self.one(to, c.ty, c.a, c.b);
                            return;
                        }
                    }
                }
                // Not the outcome of a test.
                if o == op::XOR && i.ty == t::BOOL && self.s.jump && rk(x) == TMP && self.cval(y) == Some(1) {
                    self.s.vals[k] = match self.is(x, 1) {
                        Some(v) => mk(IMM, !v as u32),
                        _ => {
                            self.u(x);
                            self.put(op::NOT, Mode::NONE, t::BOOL, x, 0)
                        }
                    };
                    return;
                }
                // The opposite was asked before.
                if (op::EQ..=op::GE).contains(&o) && self.s.jump && kind(g, i.ty) & FL == 0 {
                    if let Some(c) = self.same(NOT[(o - op::EQ) as usize], i.ty, x, y).filter(|c| rk(*c) == TMP) {
                        self.s.vals[k] = match self.is(c, 1) {
                            Some(v) => mk(IMM, !v as u32),
                            _ => {
                                self.u(c);
                                self.put(op::NOT, Mode::NONE, t::BOOL, c, 0)
                            }
                        };
                        return;
                    }
                }
                self.s.vals[k] = self.one(o, i.ty, x, y);
            }
            op::UN if self.cval(self.peek(i.a)).is_some() => {
                let v = self.now(i.a);
                let v = crate::fx::intrin::fold_un(i.b, self.cval(v).unwrap(), kind(g, i.ty));
                self.s.vals[k] = self.imm(v);
            }
            op::NOT if i.ty == t::BOOL && self.s.jump => {
                let x = self.now(i.a);
                self.s.vals[k] = match self.cval(x).or_else(|| self.is(x, 1).map(|v| v as i64)) {
                    Some(v) => mk(IMM, v as u32 ^ 1),
                    _ if rk(x) == TMP && self.s.ins[ri(x)].op == op::NOT => {
                        let y = self.s.ins[ri(x)].a;
                        if rk(y) == TMP {
                            y
                        } else {
                            self.u(x);
                            self.put(op::NOT, Mode::NONE, i.ty, x, 0)
                        }
                    }
                    _ => {
                        self.u(x);
                        self.put(op::NOT, Mode::NONE, i.ty, x, 0)
                    }
                };
            }
            op::CALL if self.s.extra[i.b as usize] & (CCALL | NARGS) == CCALL | 3 && self.same_bytes(k, i) => {}
            _ => {
                let mut i = i;
                let o = i.op;
                let mut extra = std::mem::take(&mut self.s.extra);
                each_ref(&mut i, &mut extra, |r| {
                    let mut v = self.now(*r);
                    if g.pw == 4
                        && matches!(o, op::CALL | op::CALLG)
                        && matches!(rk(v), IMM | BIG)
                        && !matches!(rk(*r), IMM | BIG)
                    {
                        let t = arg_ty(&self.s.old, |l| self.s.locals[l].ty, *r);
                        let t = if t == Ty::NONE || mods(t) != 0 { t::USIZE } else { t };
                        v = self.put(op::CAST, Mode::NONE, t, v, t.bits());
                    }
                    *r = v;
                    self.u(v);
                });
                self.s.extra = extra;
                self.s.vals[k] = self.put(i.op, i.x, i.ty, i.a, i.b);
                if writes(i.op) {
                    self.wrote();
                }
                if READS[i.op as usize] & 8 == 0 {
                    self.say_old();
                    self.s.sure = false;
                }
            }
        }
    }
    /// Call `i` at `k`: is it a `memcmp` of a few bytes, and only asked if they are the same? Then they are read here.
    fn same_bytes(&mut self, k: usize, i: Inst) -> bool {
        let g = self.g;
        let e = i.b as usize + 2;
        let (a, b, n) = (self.s.extra[e], self.s.extra[e + 1], self.peek(self.s.extra[e + 2]));
        let Some(n @ 1..=16) = self.cval(n) else { return false };
        let Some(&t) = self.s.old.get(k + 1) else { return false };
        if g.fns[FnId::at(i.a)].name != self.memcmp
            || !matches!(t.op, op::EQ | op::NE)
            || t.a != mk(TMP, k as u32)
            || self.s.left[k] != 1
            || self.cval(t.b) != Some(0)
        {
            return false;
        }
        let (ty, size) = match n {
            1 => (t::U8, 1),
            2..=3 => (t::U16, 2),
            4..=7 => (t::U32, 4),
            _ => (t::U64, 8),
        };
        let (a, b) = (self.place(a, 0), self.place(b, 0));
        self.now(self.s.extra[e + 2]);
        let both = |s: &mut Self, o: u32| (s.fetch(a, o, ty), s.fetch(b, o, ty));
        let (x, y) = both(self, 0);
        self.s.vals[k + 1] = if n == size {
            self.one(t.op, ty, x, y)
        } else {
            // The second read has bytes of the first one again.
            let (v, w) = both(self, (n - size) as u32);
            let (x, y) = (self.one(op::XOR, ty, x, y), self.one(op::XOR, ty, v, w));
            let x = self.one(op::OR, ty, x, y);
            self.one(t.op, ty, x, mk(IMM, 0))
        };
        self.s.old[k + 1] = Inst::NOP;
        true
    }
    fn fetch(&mut self, a: (Ref, u32), o: u32, t: Ty) -> Ref {
        if rk(a.0) == ADDR {
            self.put(op::LOAD, Mode::NONE, t, a.0, a.1 + o)
        } else {
            self.one(op::LOAD, t, a.0, a.1 + o)
        }
    }
    /// The loop that starts at `k` and ends at `end`: where the test is with which it starts, if it only computes,
    /// leads out of the loop, and nobody else needs what it computes.
    fn test_of(&self, k: usize, end: usize) -> Option<usize> {
        if self.s.old[k + 1].op != op::LABEL {
            return None;
        }
        let mut e = end;
        while e > k && self.s.old[e - 1].op == op::NOP && self.s.old[e - 1].a == 0 {
            e -= 1;
        }
        if !ends(self.s.old[e - 1].op) {
            return None;
        }
        let (mut own, mut all) = (0, 0);
        for j in k + 2..(k + 10).min(end) {
            let i = self.s.old[j];
            for r in [(1, i.a), (2, i.b)] {
                if READS[i.op as usize] & r.0 != 0 && rk(r.1) == TMP && ri(r.1) > k {
                    own += 1;
                }
            }
            match i.op {
                op::BRT | op::BRF => return (own == all && self.s.pos[i.b as usize] as usize > end).then_some(j),
                op::NOP if i.a == 0 => {}
                op::LOAD
                | op::CAST
                | op::NOT
                | op::PADD
                | op::ELEM
                | op::WADD
                | op::WSUB
                | op::AND
                | op::OR
                | op::XOR
                | op::EQ..=op::GE => all += self.s.left[j],
                _ => return None,
            }
        }
        None
    }
    /// The test in `from..to` once more; what it says at the end.
    fn again(&mut self, from: usize, to: usize, sets: &mut Vec<(u32, Ref, bool)>) -> Ref {
        for j in from..=to {
            let i = self.s.old[j];
            for r in [(1, i.a), (2, i.b)] {
                if READS[i.op as usize] & r.0 != 0 && rk(r.1) == TMP {
                    self.s.left[ri(r.1)] += 1;
                }
            }
        }
        for j in from..to {
            let i = self.s.old[j];
            if i.op != op::NOP {
                self.step(j, i, sets);
            }
        }
        self.now(self.s.old[to].a)
    }
    /// Forward once more: parts of locals in memory become locals, and what is known takes the place of what is read.
    fn values(&mut self) {
        let s = &mut *self.s;
        std::mem::swap(&mut s.ins, &mut s.old);
        std::mem::swap(&mut s.to, &mut s.left);
        std::mem::swap(&mut s.at, &mut s.at0);
        std::mem::swap(&mut s.due, &mut s.due0);
        s.at.clear();
        (s.ac, s.moved) = (0, false);
        s.due.clear();
        let mut nd = 0;
        std::mem::swap(&mut s.lines, &mut s.lines0);
        s.lines.clear();
        let mut ln = 0;
        // Where something of `due0` or `lines0` is next.
        let mut next = 0;
        let n = s.old.len();
        s.ins.clear();
        s.to.clear();
        s.vals.clear();
        s.vals.resize(n, NOREF);
        let nl = s.locals.len();
        for l in &mut s.locals {
            l.reads = 0;
        }
        for r in &mut s.refs {
            *r = 0;
        }
        s.kn.clear();
        s.kn.resize(nl, NOREF);
        s.cph.clear();
        s.cph.resize(nl, 0);
        s.alh.clear();
        s.alh.resize(nl, 0);
        s.log.clear();
        s.grave.clear();
        s.cps.clear();
        s.als.clear();
        s.after.clear();
        s.aft = NONE;
        s.facts.clear();
        s.behind = Behind::default();
        s.snaps.clear();
        s.jumps.clear();
        s.jumps.resize(s.refs.len(), Jump::default());
        s.pos.clear();
        s.pos.resize(s.refs.len(), 0);
        for &k in &s.labs {
            let i = &s.old[k as usize];
            if i.op == op::LABEL {
                s.pos[i.a as usize] = k;
            }
        }
        debug_assert!(s
            .old
            .iter()
            .enumerate()
            .all(|(k, i)| i.op != op::LABEL || s.labs.binary_search(&(k as u32)).is_ok()));
        (s.dead, s.lost, s.block, s.tick) = (false, false, 0, 0);
        s.cells.clear();
        s.runs.clear();
        s.runs.push(Run::default());
        (s.mem, s.memory) = (0, 0);
        s.had.clear();
        s.heads.resize(256, 0);
        s.ver.clear();
        s.ver.resize(nl, 0);
        s.inl.clear();
        s.inl.resize(nl, 0);
        s.loops = 0;
        s.free = 0..0;
        s.stack.clear();
        s.tops.clear();
        s.ends.clear();
        if s.lift {
            s.ends.resize(s.lsets.len(), 0);
            if !s.lsets.is_empty() {
                for (k, i) in s.old.iter().enumerate() {
                    if i.op == MARK {
                        if i.a == 1 {
                            s.stack.push((i.b, t::UNIT));
                        } else if i.a == 2 {
                            let l = s.stack.pop().unwrap().0;
                            s.ends[l as usize] = k as u32;
                        }
                    }
                }
            }
        }
        let mut sets = vec![];
        let mut skip = 0;
        for k in 0..n {
            if k < skip {
                continue;
            }
            self.s.now = k as u32;
            if k as u32 >= next {
                while nd < self.s.due0.len() && self.s.due0[nd].0 <= k as u32 {
                    let up = self.s.due0[nd].1;
                    nd += 1;
                    self.owe(up);
                }
                let s = &mut *self.s;
                if ln < s.lines0.len() && s.lines0[ln].i <= k as u32 {
                    while ln < s.lines0.len() && s.lines0[ln].i <= k as u32 {
                        ln += 1;
                    }
                    let l = s.lines0[ln - 1];
                    s.line(l.spot, l.into);
                }
                next = s
                    .due0
                    .get(nd)
                    .map_or(u32::MAX, |d| d.0)
                    .min(s.lines0.get(ln).map_or(u32::MAX, |l| l.i));
            }
            if k as u32 == self.s.aft {
                let l = self.s.after.iter().find(|x| x.0 + 1 == k as u32).unwrap().1;
                self.s.aft = self
                    .s
                    .after
                    .iter()
                    .map(|x| x.0 + 1)
                    .filter(|x| *x > k as u32)
                    .min()
                    .unwrap_or(NONE);
                if !self.falls(l) && !self.turn(l) {
                    self.join(l);
                    self.s.dead = false;
                }
                self.put(op::LABEL, Mode::NONE, t::UNIT, l, 0);
            }
            let i = self.s.old[k];
            if i.op == MARK {
                if i.a == 1 {
                    // In dead code nothing revives a loop: its label comes first. A test at its start comes before the
                    // loop and at its end, so that what follows is in each round, and the first one is not different.
                    let test = if self.s.dead || !self.s.lift {
                        None
                    } else {
                        self.test_of(k, self.s.ends[i.b as usize] as usize)
                    };
                    if let Some(t) = test {
                        for j in k + 2..=t {
                            let i = self.s.old[j];
                            self.s.now = j as u32;
                            if i.op != op::NOP {
                                self.step(j, i, &mut sets);
                            }
                        }
                    }
                    self.s.stack.push((self.s.dead as u32, t::UNIT));
                    self.s.tops.push((0, 0, 0));
                    if self.s.dead {
                        continue;
                    }
                    let (a, z) = self.s.lsets[i.b as usize];
                    let mut wrote = false;
                    self.s.loops += 1;
                    self.s.free = 0..0;
                    // One without another inside.
                    if self.s.lift && self.s.lsets.get(i.b as usize + 1).is_none_or(|x| x.0 >= z) {
                        let n = self.s.ins.len() as u32;
                        for _ in 0..ROOM {
                            self.put(op::NOP, Mode::NONE, t::UNIT, 0, 0);
                        }
                        self.s.free = n..n + LIFTED;
                    }
                    for j in a..z {
                        let (l, off, ty) = self.s.sets[j as usize];
                        if l >= NONE - 1 {
                            wrote |= l == NONE;
                            continue;
                        }
                        wrote |= self.s.locals[l as usize].flags & MEM != 0 && !self.is_split(mk(ADDR, l));
                        if self.s.locals[l as usize].flags & MEM == 0 {
                            self.kill(l);
                            self.s.inl[l as usize] = self.s.loops;
                        } else if !self.s.locals[l as usize].esc {
                            let end = if ty == Ty::NONE {
                                u32::MAX
                            } else {
                                off + self.g.layout(ty).size
                            };
                            let mut p = self.s.first[l as usize];
                            while p != 0 {
                                let q = self.s.parts[p as usize - 1];
                                if q.off >= off && q.off < end {
                                    self.kill(q.loc);
                                    self.s.inl[q.loc as usize] = self.s.loops;
                                }
                                p = q.next;
                            }
                        }
                    }
                    self.put(MARK, Mode::NONE, t::UNIT, 1, 0);
                    self.begin();
                    // From here on memory may be as the loop leaves it.
                    self.s.stack.last_mut().unwrap().1 = Ty::of_bits(wrote as u32);
                    self.s.quiet = !wrote;
                    if wrote {
                        self.wrote();
                    }
                    self.s.sure = true;
                    if let Some(t) = test {
                        let l = self.label();
                        self.s.pos.push(k as u32 + 1);
                        self.s.jumps.push(Jump::default());
                        self.join(l);
                        self.put(op::LABEL, Mode::NONE, t::UNIT, l, 0);
                        // It was so in both places. The test itself goes if nobody needs it.
                        let c = self.again(k + 2, t, &mut sets);
                        let f = self.fact(c, self.s.old[t].op == op::BRF);
                        if f.r != NOREF {
                            self.s.facts.push(f);
                        }
                        *self.s.tops.last_mut().unwrap() = (k as u32 + 2, t as u32, l);
                        skip = t + 1;
                    }
                } else if i.a == 2 {
                    let (from, t, l) = self.s.tops.pop().unwrap();
                    if t != 0 {
                        self.bottom(from as usize, t as usize, l, &mut sets);
                    }
                    self.s.free = 0..0;
                    if self.s.stack.pop().unwrap().0 == 0 {
                        self.put(MARK, Mode::NONE, t::UNIT, 2, 0); // a place for a label

                        self.put(op::NOP, Mode::NONE, t::UNIT, 0, 0);
                    }
                }
                continue;
            }
            if i.op == op::LABEL {
                if !self.s.dead && self.s.jumps[i.a as usize].n != 0 {
                    if self.s.known && self.ahead(i.a, &mut sets).is_some() {
                        self.go(i.a, &mut sets);
                    }
                }
                if self.s.dead && self.s.refs[i.a as usize] == 0 {
                    continue;
                }
                if self.falls(i.a) || self.turn(i.a) {
                    self.put(op::LABEL, Mode::NONE, t::UNIT, i.a, 0);
                    continue;
                }
                self.join(i.a);
                self.put(op::LABEL, Mode::NONE, t::UNIT, i.a, 0);
                continue;
            }
            if self.s.dead {
                continue;
            }
            self.step(k, i, &mut sets);
        }
    }
    /// Counts the use of an address in a load or store.
    #[inline(always)]
    fn uv(&mut self, a: Ref) {
        if rk(a) != ADDR {
            self.u(a);
        }
    }
    /// An array of a few numbers that are all the same is stored as one, as in `usize::from_ne_bytes([x; 8])`: what
    /// reads it as one then has it.
    #[inline(never)]
    fn fill_word(&mut self, i: &Inst) -> bool {
        let g = self.g;
        let [d, off, v, n] = [0, 1, 2, 3].map(|j| self.s.extra[i.a as usize + j]);
        if i.is_from_address()
            || g.pw != 8
            || i.ty == Ty::NONE
            || !is_int(i.ty)
            || matches!(i.ty, t::I128 | t::U128)
            || self.is_split(d)
        {
            return false;
        }
        let k = kind(g, i.ty) & 3;
        let (word, all) = match n << k {
            2 => (t::U16, 0x0101),
            4 => (t::U32, 0x0101_0101),
            8 => (t::U64, 0x0101_0101_0101_0101u64),
            _ => return false,
        };
        if n < 2 {
            return false;
        }
        let small = [t::U8, t::U16, t::U32, t::U64][k as usize];
        // One bit for each of them.
        let ones = match k {
            0 => all,
            1 => all & 0x0001_0001_0001_0001,
            _ => 0x0000_0001_0000_0001,
        };
        let v = self.now(v);
        let w = if let Some(c) = self.cval(v) {
            let c = c as u64 & (u64::MAX >> (64 - (8 << k)));
            self.imm(wrap(c.wrapping_mul(ones) as i64, kind(g, word)))
        } else {
            let mut v = v;
            if i.ty != small && is_signed(i.ty) {
                self.u(v);
                v = self.put(op::CAST, Mode::NONE, small, v, i.ty.bits());
            }
            self.u(v);
            let v = self.put(op::CAST, Mode::NONE, word, v, small.bits());
            let m = self.imm(ones as i64);
            self.u(v);
            self.put(op::WMUL, Mode::NONE, word, v, m)
        };
        let at = self.place(d, off);
        // An instruction has no room for a larger offset.
        let (a, o) = if at.1 > Inst::FAR { (self.solid(at), 0) } else { at };
        self.uv(a);
        self.u(w);
        self.put(op::STORE, Mode::at_offset(o), word, a, w);
        self.stored(a, o, word, w);
        true
    }
    fn move_(&mut self, i: &Inst) {
        let g = self.g;
        let e = i.a as usize;
        let x = [0, 1, 2, 3].map(|j| self.s.extra[e + j]);
        let (dl, sl) = (self.is_split(x[0]), self.is_split(x[2]));
        if !dl && !sl {
            let (d, s) = (self.place(x[0], x[1]), self.place(x[2], x[3]));
            let z = g.layout(i.ty).size;
            if !i.is_whole() && z <= 8 && rk(s.0) == ADDR && d.1 < 1 << 16 {
                let known = self
                    .s
                    .cells
                    .iter()
                    .rev()
                    .find(|c| c.a == s.0 && c.o == s.1 && c.z == z && c.va == self.ver(s.0) && c.vv == self.ver(c.v))
                    .map(|c| (c.ty, c.v));
                if let Some((ty, v)) = known {
                    self.uv(d.0);
                    self.u(v);
                    self.put(op::STORE, Mode::at_offset(d.1), ty, d.0, v);
                    self.stored(d.0, d.1, ty, v);
                    self.s.maybe = true;
                    return;
                }
            }
            self.uv(d.0);
            self.uv(s.0);
            self.s.extra[e..e + 4].copy_from_slice(&[d.0, d.1, s.0, s.1]);
            let past = self.past(x[0], d.0, d.1, z as u64) || self.past(x[2], s.0, s.1, z as u64);
            self.put(op::COPY, i.x, i.ty, i.a, if past { PAST } else { i.b });
            self.copied(d, s, g.layout(i.ty).size);
            return;
        }
        let size = g.layout(i.ty).size;
        let d = if dl { (x[0], x[1]) } else { self.place(x[0], x[1]) };
        let s = if sl { (x[2], x[3]) } else { self.place(x[2], x[3]) };
        let (l, o) = if dl { (ri(d.0), d.1) } else { (ri(s.0), s.1) };
        if dl && sl && d.0 == s.0 {
            fail(0, "internal: a copy within a local");
        }
        let mut p = self.s.first[l];
        while p != 0 {
            let q = self.s.parts[p as usize - 1];
            p = q.next;
            if q.off < o || q.off + q.size > o + size {
                continue;
            }
            let at = q.off - o;
            let (v, ty) = if sl {
                let f = self.hit((s.0, s.1 + at)).unwrap();
                let v = self.s.kn[f.loc as usize];
                (if v != NOREF { v } else { mk(LOC, f.loc) }, f.ty)
            } else {
                {
                    let ty = plain(q.ty);
                    let had = self.cell(s.0, s.1 + at, ty);
                    (
                        if let Some(v) = had {
                            v
                        } else {
                            self.uv(s.0);
                            self.put(op::LOAD, Mode::NONE, ty, s.0, s.1 + at)
                        },
                        ty,
                    )
                }
            };
            if dl {
                let v = self.conv(v, ty, q.ty);
                self.assign(q.loc, v, q.sets == 1);
            } else {
                let d = if d.1 + at > Inst::FAR {
                    (self.solid(d), at)
                } else {
                    (d.0, d.1 + at)
                };
                self.uv(d.0);
                self.u(v);
                self.put(op::STORE, Mode::at_offset(d.1), plain(ty), d.0, v);
                self.stored(d.0, d.1, plain(ty), v);
            }
        }
    }

    // ------------------------------------------------------------ the whole
    /// Makes the finished form of `b` in `out`.
    fn run(&mut self, b: &Ir) {
        let s = &mut self.s;
        s.labs.clear();
        s.flags = false;
        s.ins.clear();
        s.to.clear();
        s.extra.clear();
        s.locals.clear();
        s.bigs.clear();
        s.gcalls.clear();
        s.refs.clear();
        s.refs.push(0);
        s.map.clear();
        s.subs.clear();
        s.stack.clear();
        s.args.clear();
        s.open.clear();
        s.homes.clear();
        s.acc.clear();
        s.cops.clear();
        s.sets.clear();
        s.lsets.clear();
        s.at.clear();
        s.lines.clear();
        s.into.clear();
        (s.line, s.within) = (None, 0);
        s.due.clear();
        s.nodes.clear();
        s.paths.clear();
        s.nmap.clear();
        s.kept.clear();
        (s.up, s.ndrops) = (NONE, 0);
        s.nots = false;
        s.maybe = false;
        s.brs.clear();
        (s.place, s.here, s.track, s.lib) = (0, false, b.track, b.lib);
        s.base = 0;
        s.split = self.opt.has(crate::opt::SPLIT);
        s.known = self.opt.has(crate::opt::VALUES);
        s.cse = self.opt.has(crate::opt::CSE);
        s.jump = self.opt.has(crate::opt::JUMPS);
        s.lift = self.opt.has(crate::opt::LOOPS);
        (s.dead, s.took, s.calls, s.frame, s.vecs, s.huge, s.large) = (false, 0, 0, 0, false, false, false);
        s.subs
            .resize(b.locals.len(), Sub { r: NOREF, off: 0, ty: Ty::NONE, mem: false });
        // Locals of the fn itself keep their numbers, which `params` has.
        let g = self.g;
        for (n, y) in b.locals.iter().enumerate() {
            let pair = y.flags & PAIR != 0 || n > 0 && b.locals[n - 1].flags & PAIR != 0;
            // Nobody uses it: then its type may be one that has no size, as in codegen.
            let ty = if y.ty == Ty::NONE || y.end == 0 && y.weight == 0 && !pair {
                Ty::NONE
            } else {
                res(g, b.ltres, y.ty)
            };
            if y.flags & DFLAG != 0 {
                let on = y.ty == Ty::NONE || g.needs_drop(res(g, b.ltres, y.ty));
                self.s.flags |= on;
                self.s.locals.push(Loc {
                    ty: Ty::NONE,
                    flags: if on { MEM | DFLAG } else { 0 },
                    depth: 0,
                    starts: y.starts,
                    esc: true,
                    reads: 0,
                });
                self.s.subs[n] = Sub { r: mk(ADDR, n as u32), off: 0, ty: Ty::NONE, mem: true };
                continue;
            }
            self.s.locals.push(Loc {
                ty,
                flags: y.flags & (MEM | PAIR) | if pair { MEM } else { 0 },
                depth: 0,
                starts: Starts::UNASKED,
                esc: y.flags & PAIR != 0 || pair,
                reads: 0,
            });
            let mem = y.flags & MEM != 0 || pair;
            // One pair that is no parameter is one local: it can be split.
            if pair && self.s.split {
                continue;
            }
            self.s.locals[n].depth = y.depth;
            self.s.subs[n] = Sub {
                r: mk(if mem { ADDR } else { LOC }, n as u32),
                off: 0,
                ty: if mem && (ty == Ty::NONE || mods(ty) == 0 && g.layout(ty).kind == 0) {
                    t::USIZE
                } else {
                    ty
                },
                mem,
            };
        }
        for &p in b.params {
            let l = (p & 0x3fff_ffff) as usize;
            self.s.locals[l].esc = true;
            if self.s.locals[l].ty == Ty::NONE && b.locals[l].ty != Ty::NONE {
                let ty = res(g, b.ltres, b.locals[l].ty);
                self.s.locals[l].ty = ty;
                if self.s.subs[l].r != NOREF {
                    self.s.subs[l].ty = if self.s.subs[l].mem && mods(ty) == 0 && g.layout(ty).kind == 0 {
                        t::USIZE
                    } else {
                        ty
                    };
                }
            }
            for l in [l, l + 1] {
                if l < b.locals.len() && self.s.subs[l].r == NOREF {
                    let ty = b.locals[l].ty;
                    self.s.subs[l] = Sub {
                        r: mk(ADDR, l as u32),
                        off: 0,
                        ty: if ty == Ty::NONE { t::USIZE } else { res(g, b.ltres, ty) },
                        mem: true,
                    };
                }
            }
        }
        self.expand(b, None, 0, 0);
        if self.s.vecs && self.s.split {
            self.merge(b.params);
        }
        if self.s.huge && self.s.split {
            self.constants(b.params);
        }
        if self.s.large && self.s.split {
            self.chain(b.params);
        }
        self.s.still.clear();
        if self.s.cse || self.s.lift {
            for &p in b.params {
                let l = p as usize;
                if p >> 30 != 0 || self.s.locals[l].flags & (MEM | PAIR) != 0 {
                    continue;
                }
                let t = self.s.locals[l].ty;
                if t == Ty::NONE || !is_ref(t) {
                    continue;
                }
                let fat = g.is_fat(t);
                let (m, t) = g.deref(t);
                if m != crate::glob::REF || fat || g.cells(t) {
                    continue;
                }
                let n = g.layout(t).size;
                if self.s.still.len() <= l {
                    self.s.still.resize(l + 1, 0);
                }
                self.s.still[l] = n;
            }
            if !self.s.still.is_empty() {
                let s = &mut *self.s;
                for &(l, ..) in &s.sets {
                    if let Some(x) = s.still.get_mut(l as usize) {
                        *x = 0;
                    }
                }
            }
        }
        let found = self.split();
        if found || self.s.known {
            self.values();
        } else {
            let s = &mut *self.s;
            s.brs.extend(
                s.ins
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| matches!(i.op, op::BRT | op::BRF))
                    .map(|(k, _)| k as u32),
            );
        }
        if self.s.huge {
            self.one_place(b);
        }
        if self.opt.has(crate::opt::SELECT) && g.pw == 8 {
            // what came from a fn without checks wraps already
            let wraps = self.opt.has(crate::opt::WRAP) && self.s.lib & crate::pre::CHECKED == 0;

            self.selects(wraps);
        }
        if self.s.vecs {
            self.lanes_named();
        }
        // Constants of the vector fns of core come as arguments, and most are only looked at by the generator.
        if self.s.maybe || self.s.vecs {
            self.unread();
        }
        self.finish(b);
        if *crate::verify::ON {
            let sized = self.opt.has(crate::opt::VALUES) && self.opt.has(crate::opt::JUMPS);
            crate::verify::verify(g, &self.s.out.ir(), sized, "after inlining");
        }
    }
    /// Is there something in `b` that is dropped in a way this cannot deal with?
    fn skips(&self, b: &Ir) -> bool {
        if self.opt.has(crate::opt::DROPS) && b.lib & crate::pre::CORO == 0 {
            b.nodes.iter().any(|n| n.x & (N_ENV | N_STATE) != 0)
        } else {
            busy(self.g, b)
        }
    }
    /// Is there anything in `b` that this could make better: a local in memory that could be split, a loop, or a call
    /// that could be taken in?
    fn worth(&mut self, b: &Ir) -> bool {
        let o = self.opt;
        if o.has(crate::opt::SPLIT) && b.locals.iter().skip(b.params.len()).any(|l| l.flags & (MEM | PAIR) != 0)
            || o.has(crate::opt::VALUES) && b.loops.len() > 1
        {
            return true;
        }
        b.insts.iter().any(|i| match i.op {
            op::CALL if i.a & GENF == 0 && b.extra[i.b as usize] & (CCALL | SIMDC) == 0 => self
                .callee(FnId::at(i.a).into(), t::UNIT)
                .is_some_and(|k| k.cost as usize <= self.limit(FnId::at(i.a).into())),
            op::CALL | op::CALLG if i.a & GENF != 0 => {
                let f = b.gcalls[(i.a & !GENF) as usize].0;
                f == FCALL || f == FCLONE || f >= NBF.into()
            }
            _ => false,
        })
    }
    /// What `b` will ask `callee` for, once each. For a body that is most of the program: several threads can make
    /// these before it is looked at.
    pub fn wishes(&self, b: &Ir) -> Vec<(CallableBits, Ty)> {
        let g = self.g;
        let mut l = vec![];
        if b.cabi || b.stop != 0 || !b.hops.is_empty() || self.skips(b) {
            return l;
        }
        for i in b.insts {
            let x = match i.op {
                op::CALL | op::CALLG if b.extra[i.b as usize] & (CCALL | SIMDC) != 0 => None,
                op::CALL | op::CALLG if i.a & GENF != 0 => {
                    let (f, s, n) = b.gcalls[(i.a & !GENF) as usize];
                    let t = if n == TUPLE {
                        res(g, b.ltres, Ty::of_bits(s))
                    } else {
                        let l: Vec<Ty> = b.gargs[s as usize..(s + n) as usize]
                            .iter()
                            .map(|t| res(g, b.ltres, *t))
                            .collect();
                        g.intern_tuple(&l)
                    };
                    if f == FCALL {
                        let mut t = g.tuple_of(t)[0];
                        while mods(t) != 0 {
                            t = g.deref(t).1;
                        }
                        match g.tys[t] {
                            Tk::Closure(c, a) if !g.lends(t) => Some((CallableBits::closure(c), a)),
                            Tk::FnDef(f, a) => self.target(f.into(), a),
                            _ => None,
                        }
                    } else if f < NBF.into() {
                        None
                    } else {
                        self.target(f, t)
                    }
                }
                op::CALL => Some((FnId::at(i.a).into(), t::UNIT)),
                op::DROP => {
                    let t = res(g, b.ltres, i.ty);
                    if mods(t) == 0 && g.needs_drop(t) && (g.is_box(t) || g.adt(t).is_some_and(|a| a.drop.is_some())) {
                        self.own_drop(t).map(|(f, l)| (f.into(), l))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(x) = x {
                l.push(x);
            }
        }
        l.sort_unstable();
        l.dedup();
        l
    }
    /// The body of `f` for `t` is made, for others to find.
    pub fn ahead_of(&mut self, f: CallableBits, t: Ty) {
        self.begin_other();
        self.callee(f, t);
    }
    /// Makes code of `b`, the body of `f`, better, if there is anything to do: then `out` has the result.
    pub fn top(&mut self, f: CallableBits, b: &Ir) -> Option<Ir<'_>> {
        if b.cabi || b.stop != 0 || !b.hops.is_empty() || self.skips(b) {
            return None;
        }
        self.start(f);
        if !self.worth(b) {
            return None;
        }
        self.run(b);
        if self.s.took == 0 && !self.s.split && !self.s.known {
            return None;
        }
        Some(self.s.out.ir())
    }

    // ------------------------------------------------------------ the second walk
    /// The fns `memset`, `copy_up`, `copy_up2` and `fill_up` of `lib/intrins.rs`; not in one of them, nor in a `memset`
    /// or `memmove` that a program brings along.
    #[cold]
    #[inline(never)]
    fn at_once(&self) -> Option<(FnId, [u32; 3])> {
        use crate::glob::{d, di, dk};
        let g = self.g;
        let own = |f: CallableBits| {
            f.as_fn().filter(|f| *f >= NBF).is_some_and(|f| {
                matches!(g.name(g.fns[f].name), "memset" | "memmove" | "memcpy" | "copy_up" | "copy_up2" | "fill_up")
            })
        };
        if self.root.is_some_and(own) || self.path.iter().any(|x| own(x.0)) {
            return None;
        }
        let module = |m: u32, n: &str| {
            let x = g.names.get(m, g.syms.find(n)?).ty;
            (dk(x) == d::MOD).then_some(di(x) as u32)
        };
        let func = |m: u32, n: &str| {
            let x = g.names.get(m, g.syms.find(n)?).val;
            (dk(x) == d::FN).then_some(di(x) as u32)
        };
        let m = module(g.core.peek().0, "intrinsics_")?;
        let l = module(m, "loops")?;
        Some((
            FnId::at(func(module(m, "bytes")?, "memset")?),
            [func(l, "copy_up")?, func(l, "copy_up2")?, func(l, "fill_up")?],
        ))
    }
    /// `simd_shuffle` gets the constant that says which lanes, and not a copy of it in memory: it is never read while
    /// the program runs. The copy is the last thing that was written there, in the same block.
    #[inline(never)]
    fn lanes_named(&mut self) {
        let (g, s) = (self.g, &mut *self.s);
        for k in 0..s.ins.len() {
            let i = s.ins[k];
            if !matches!(i.op, op::CALL | op::CALLG)
                || s.extra[i.b as usize] & SIMDC == 0
                || s.extra[i.b as usize] & NARGS != 3
            {
                continue;
            }
            let f = if i.a & GENF == 0 {
                FnId::at(i.a).into()
            } else {
                s.gcalls[(i.a & !GENF) as usize].0
            };
            let at = i.b as usize + 4;
            let from = s.extra[at];
            if f.as_fn().is_none_or(|f| g.name(g.fns[f].name) != "simd_shuffle") || rk(from) != ADDR {
                continue;
            }
            let Some(&c) = writer_before(&s.ins[..k], &s.extra, from).filter(|c| c.op == op::COPY) else {
                continue;
            };
            let e = &s.extra[c.a as usize..];
            let (o, of, p) = (e[1], e[2], e[3]);
            if (o, p) != (0, 0) || !(rk(of) == OBJ || rk(of) == TMP && s.ins[ri(of)].op == op::ACADDR) {
                continue;
            }
            if rk(of) == TMP {
                s.to[ri(of)] += 1;
            }
            s.extra[at] = of;
        }
    }
    /// Writes to a local in memory that nobody reads go, and what they copied from may then be unread too. An address
    /// that is a value somewhere counts as a reader; `esc` does not tell, since it stays when that is gone.
    #[inline(never)]
    fn unread(&mut self) {
        let s = &mut *self.s;
        let into = |i: &Inst, extra: &[u32]| match i.op {
            op::STORE => i.a,
            op::COPY | op::FILL => extra[i.a as usize],
            _ => NOREF,
        };
        // How often each is read, for those in memory.
        let (ins, extra, locals, to) = (&mut s.ins, &mut s.extra, &mut s.locals, &mut s.to);
        s.readers.clear();
        s.readers.resize(locals.len(), 0);
        let readers = &mut s.readers;
        // The second half of a pair is written as itself, but may be read behind the address of the first.
        let whole = |locals: &[Loc], l: usize| {
            if l > 0 && locals[l - 1].flags & PAIR != 0 {
                l - 1
            } else {
                l
            }
        };
        // What a panic drops is read there.
        for n in &s.nodes {
            if rk(n.p) == ADDR {
                readers[whole(locals, ri(n.p))] += 1;
            }
        }
        for i in ins.iter_mut() {
            if i.op == MARK || i.op == op::NOP {
                continue;
            }
            let d = into(i, extra);
            let mut first = d != NOREF;
            // Of a write the first is where it goes.
            each_ref(i, extra, |r| {
                if std::mem::take(&mut first) {
                    return;
                }
                if rk(*r) == ADDR {
                    readers[whole(locals, ri(*r))] += 1;
                }
            });
        }
        for k in (0..ins.len()).rev() {
            let i = &mut ins[k];
            if i.op == MARK || i.op == op::NOP {
                continue;
            }
            let d = into(i, extra);
            let gone = if d == NOREF {
                READS[i.op as usize] & 8 != 0 && to[k] == 0
            } else {
                rk(d) == ADDR && readers[whole(locals, ri(d))] == 0 && locals[ri(d)].flags & MEM != 0
            };
            if !gone {
                continue;
            }
            let mut first = d != NOREF;
            each_ref(i, extra, |r| {
                if std::mem::take(&mut first) {
                    return;
                }
                match rk(*r) {
                    TMP => to[ri(*r)] -= 1,
                    LOC => locals[ri(*r)].reads -= 1,
                    ADDR => readers[whole(locals, ri(*r))] -= 1,
                    _ => {}
                }
            });
            *i = Inst::NOP;
        }
    }
    fn finish(&mut self, b: &Ir) {
        let g = self.g;
        let at_once = if !self.s.lsets.is_empty() && g.pw == 8 && self.opt.has(crate::opt::FILLS) {
            self.at_once()
        } else {
            None
        };
        // A body that others take in: they turn its loops.
        let small = self.path.last().map_or(0, |p| self.limit(p.0));
        let s = &mut self.s;
        if std::mem::take(&mut s.moved) {
            s.at.sort_by_key(|a| a.i);
        }
        let n = s.ins.len();
        // Backwards: what nobody needs goes, and with it what only that needed. The next two that stay; per loop around
        // here its end and, if that jumps back, where; the loops whose test comes to their end.
        let (mut n1, mut n2) = (n, n);
        s.tops.clear();
        s.turns.clear();
        if s.lift {
            s.pos.clear();
            s.pos.resize(s.refs.len(), 0);
        }
        for k in (0..n).rev() {
            let mut i = s.ins[k];
            if i.op == MARK {
                if i.a != 0 {
                    if let (Some((f, up)), 1, true) = (at_once, i.a, s.lift) {
                        if s.fill_loop(g, f, k) {
                            n1 = s.next(k);
                            n2 = s.next(n1);
                            continue;
                        }
                        s.copy_loop(g, up, k);
                    }
                    if s.lift {
                        s.around(k, i.a);
                    }
                    (n1, n2) = (k, n1);
                }
                continue;
            }
            // Most only compute.
            let gone = if READS[i.op as usize] & 8 != 0 {
                s.to[k] == 0
            } else {
                match i.op {
                    op::SET => s.locals[i.a as usize].reads == 0 && s.locals[i.a as usize].flags & MEM == 0,
                    // By a number of bits that is fine.
                    op::SHL | op::SHR => {
                        s.to[k] == 0 && i.b != NOREF && rk(i.b) == IMM && ri(i.b) < 8 << (kind(g, i.ty) & 3)
                    }
                    op::LABEL => {
                        if s.lift {
                            s.pos[i.a as usize] = k as u32;
                        }
                        s.refs[i.a as usize] == 0
                    }
                    op::BRT | op::BRF => {
                        // Over a jump: it is turned around, and the jump goes.
                        if s.jump
                            && n2 < n
                            && s.ins[n1].op == op::JMP
                            && s.ins[n2].op == op::LABEL
                            && s.ins[n2].a == i.b
                            && s.ins[n1].a != i.b
                        {
                            let none = Inst::NOP;
                            s.ins[k] =
                                Inst { op: if i.op == op::BRT { op::BRF } else { op::BRT }, b: s.ins[n1].a, ..i };
                            s.ins[n1] = none;
                            s.refs[i.b as usize] -= 1;
                            if s.refs[i.b as usize] == 0 {
                                s.ins[n2] = none;
                            }
                            i = s.ins[k];
                            n1 = s.next(k);
                            n2 = if n1 < n { s.next(n1) } else { n };
                        }
                        // To what comes next anyway.
                        if s.jump && n1 < n && s.ins[n1].op == op::LABEL && s.ins[n1].a == i.b {
                            s.refs[i.b as usize] -= 1;
                            if s.refs[i.b as usize] == 0 {
                                s.ins[n1] = Inst::NOP;
                                n1 = n2;
                                n2 = if n1 < n { s.next(n1) } else { n };
                            }
                            true
                        } else {
                            if s.jump && s.lift && s.past(k) {
                                i = s.ins[k];
                                n1 = s.next(k);
                            }
                            if s.jump
                                && rk(i.a) == TMP
                                && (op::LT..=op::GE).contains(&s.ins[ri(i.a)].op)
                                && rk(s.ins[ri(i.a)].b) == IMM
                            {
                                s.range(g, k);
                            }
                            (n1, n2) = (k, n1);
                            continue;
                        }
                    }
                    _ => {
                        (n1, n2) = (k, n1);
                        continue;
                    }
                }
            };
            if gone {
                let (to, locals) = (&mut s.to, &mut s.locals);
                each_ref(&mut i, &mut s.extra, |r| match rk(*r) {
                    TMP => to[ri(*r)] -= 1,
                    LOC => locals[ri(*r)].reads -= 1,
                    _ => {}
                });
                s.ins[k] = Inst::NOP;
            } else {
                (n1, n2) = (k, n1);
            }
        }
        if !s.turns.is_empty()
            && small != 0
            && s.ins
                .iter()
                .filter(|i| !matches!(i.op, op::NOP | op::LABEL | op::JMP | op::RET | op::RETG))
                .count()
                <= small
        {
            s.turns.clear();
        }
        let room = n + (HEAD + 4) * s.turns.len();
        let o = &mut s.out;
        let mut insts = std::mem::take(&mut o.insts);
        if insts.len() < room {
            insts.resize(room, Inst::NOP);
        }
        o.clear();
        (o.track, o.def, o.lib) = (
            b.track,
            b.def,
            b.lib & crate::pre::OPT | s.lib & (crate::pre::DEPENDS | crate::pre::ASKS | crate::pre::CHECKED),
        );
        o.ltres.clear();
        o.unsorted = true;
        o.info = 0;
        o.frame = 0;
        o.ret = if b.ret == Ty::NONE {
            Ty::NONE
        } else {
            word(g, res(g, b.ltres, b.ret))
        };
        std::mem::swap(&mut o.bigs, &mut s.bigs);
        std::mem::swap(&mut o.gcalls, &mut s.gcalls);
        std::mem::swap(&mut o.extra, &mut s.extra);
        // Only what is left in it gets a number: a body that is taken in brings all of its locals and labels along.
        // That number is kept with `NUM` where the uses were counted.
        const NUM: u32 = 1 << 31;
        #[inline(never)]
        fn number(o: &mut Body, locals: &mut [Loc], l: usize) -> usize {
            // The two halves of a pair stay side by side.
            let l0 = if l > 0 && locals[l - 1].flags & PAIR != 0 {
                l - 1
            } else {
                l
            };
            for k in l0..=l0 + (locals[l0].flags & PAIR != 0) as usize {
                let y = &mut locals[k];
                y.reads = NUM | o.locals.len() as u32;
                o.locals.push(Local {
                    ty: y.ty,
                    start: u32::MAX,
                    end: 0,
                    weight: 0,
                    call_s: 0,
                    call_e: 0,
                    last_mod: 0,
                    loopid: 0,
                    depth: y.depth,
                    flags: if y.flags & MEM != 0 && !y.esc && y.flags & PAIR == 0 {
                        y.flags | READ
                    } else {
                        y.flags
                    },
                    starts: y.starts,
                    gap: [0],
                });
            }
            (locals[l].reads & !NUM) as usize
        }
        if s.deep.len() < room {
            s.deep.resize(room, 0);
        }
        let (ins, to, locals, refs, at, deep, stack, out) = (
            &s.ins[..n],
            &mut s.to[..n],
            &mut s.locals[..],
            &mut s.refs[..],
            &s.at[..],
            &mut s.deep[..room],
            &mut s.open,
            &mut insts[..room],
        );
        let (turns, mut held, mut turned) = (&mut s.turns, None::<Turn>, std::mem::take(&mut s.turned));
        macro_rules! loc {
            ($l:expr) => {{
                let l = $l as usize;
                let r = locals[l].reads;
                if r & NUM != 0 {
                    (r & !NUM) as usize
                } else {
                    number(o, locals, l)
                }
            }};
        }
        macro_rules! lab {
            ($l:expr) => {{
                let l = $l as usize;
                if refs[l] & NUM == 0 {
                    refs[l] = NUM | o.labels.len() as u32;
                    o.labels.push(Lab { refs: 0, alias: 0 });
                }
                refs[l] & !NUM
            }};
        }
        let _ = lab!(0);
        // Flags are also named by nodes and by lists of what is left: with something to drop all keep their numbers.
        if s.ndrops != 0 || !s.nodes.is_empty() || s.flags {
            for l in 0..locals.len() {
                if locals[l].reads & NUM == 0 {
                    number(o, locals, l);
                }
            }
            for l in &mut o.locals {
                if l.flags & DFLAG != 0 {
                    (l.start, l.end, l.weight) = (0, TO_THE_END, 1);
                    o.ndrops = 1;
                }
            }
            o.paths.extend(&s.paths);
        }
        for &p in b.params {
            let n = loc!(p & 0x3fff_ffff);
            o.params.push(p & 0xc000_0000 | n as u32);
            let x = &mut o.locals[n];
            x.start = 0;
            if x.flags & MEM != 0 {
                x.end = TO_THE_END;
            }
        }
        o.sret = b.sret;
        if b.sret != NOREF {
            let n = loc!(ri(b.sret));
            o.sret = mk(rk(b.sret), n as u32);
            o.locals[n].start = 0;
        }
        let sret = o.sret;
        // How often each of the first parameters is compared with a constant, if they are the first locals.
        let np = if o.params.iter().enumerate().all(|(i, p)| (p & 0x3fff_ffff) as usize == i) {
            o.params.len().min(16)
        } else {
            0
        };
        let mut picks = 0u32;
        let (mut block, mut call) = (0u32, 0u32);
        let (mut rets, mut p) = (0, 0u32); // `p`: how many there are in `out`
        fn mention(o: &mut Body, stack: &[u32], l: usize, p: u32) {
            let (depth, nc) = (stack.len(), o.ncalls);
            let x = &mut o.locals[l];
            if x.start == u32::MAX {
                let d = (x.depth as usize).min(depth);
                x.depth = d as u8;
                (x.start, x.call_s) = if d < depth {
                    let l = o.loops[stack[d] as usize];
                    (l.start, l.calls)
                } else {
                    (p, nc)
                };
            }
            x.end = p;
            x.call_e = nc;
            x.weight = x.weight.saturating_add(1 << (3 * depth.min(5)));
            // The outermost loop that starts behind it. Its depth does not tell: what is passed on from one loop may be
            // used in the next.
            if depth > 0 && o.loops[stack[depth - 1] as usize].start >= x.start {
                let mut d = 0;
                while o.loops[stack[d] as usize].start < x.start {
                    d += 1;
                }
                x.loopid = stack[d];
            }
        }
        let mut extra = std::mem::take(&mut o.extra);
        let (mut does, mut ac, mut cost, mut nd, mut up, mut nl, mut next) = (0, 0, 0, 0, NONE, 0, 0);
        let goes = |r: Ref| {
            if rk(r) == ADDR {
                0
            } else if r == sret {
                PUTS
            } else {
                WRITES
            }
        };
        for k in 0..n {
            let mut i = ins[k];
            let uses = std::mem::replace(&mut to[k], p);
            if i.op == MARK {
                if i.a == 1 && turns.last().is_some_and(|t| t.at == k as u32) {
                    // Not if somebody jumps to its start from outside.
                    held = turns.pop().filter(|t| refs[ins[t.lab as usize].a as usize] & NUM == 0);
                    if held.is_some() {
                        continue;
                    }
                }
                if i.a == 1 {
                    o.loops.push(LoopRange { start: p, end: 0, calls: o.ncalls });
                    stack.push(o.loops.len() as u32 - 1);
                } else if i.a == 2 {
                    let l = stack.pop().unwrap() as usize;
                    (o.loops[l].end, o.loops[l].calls) = (p, o.ncalls);
                }
                if i.a != 0 {
                    out[p as usize] = Inst { a: 0, b: 0, ..i };
                    deep[p as usize] = 0;
                    p += 1;
                }
                continue;
            }
            // A value that is needed here.
            macro_rules! value {
                ($r:expr) => {{
                    let r: &mut Ref = $r;
                    let t = to[ri(*r)] as usize;
                    *r = mk(TMP, t as u32);
                    // It went into a local that has not changed since, nor does further down in a loop around here: so
                    // it is read there, and does not need a register of its own.
                    let y = if t + 1 < p as usize { out[t + 1] } else { out[t] };
                    if s.jump
                        && y.op == op::SET
                        && y.b == *r
                        && o.locals[y.a as usize].last_mod as usize == t + 2
                        && stack.last().is_none_or(|&l| o.loops[l as usize].start as usize <= t)
                        && out[t].uses != 255
                        && !out[t].crosses()
                    {
                        out[t].uses -= 1;
                        if out[t].uses == 1
                            && Inst::can_go_near(y.a)
                            && out[t].goes() == Goes::Open
                            && out[t].op != op::RET2
                        {
                            out[t].set_goes(Goes::Near(y.a));
                        }
                        *r = mk(LOC, y.a);
                        mention(o, stack, y.a as usize, p);
                    } else {
                        if !out[t].crosses() && ((t as u32) < block || (t as u32) < call) {
                            let l = o.locals.len() as u32;
                            let (d, y) = (deep[t] as u8, out[t]);
                            let ty = if !matches!(
                                y.op,
                                op::EQ..=op::GE | op::PADD | op::ELEM | op::FIELD | op::ACADDR | op::FNADDR | op::RET2
                            ) && y.ty != Ty::NONE
                                && mods(y.ty) == 0
                                && self.opt.has(crate::opt::FLOATS)
                                && g.layout(y.ty).kind & FL != 0
                            {
                                y.ty
                            } else {
                                Ty::NONE
                            };
                            o.locals.push(Local {
                                ty,
                                start: t as u32,
                                end: 0,
                                weight: 1 << (3 * d.min(5)),
                                call_s: deep[t] >> 8,
                                call_e: 0,
                                last_mod: 0,
                                loopid: 0,
                                depth: d,
                                flags: 0,
                                starts: Starts::UNASKED,
                                gap: [0],
                            });
                            out[t].cross(t as u32, l, &mut o.bigcross);
                        }
                        if let Some(l) = out[t].crossing_local(t, &o.bigcross) {
                            mention(o, stack, l as usize, p);
                        }
                    }
                }};
            }
            if let Some(t) = held {
                if i.op == op::LABEL && k < t.br as usize {
                    continue;
                }
            }
            // The end of such a loop: who jumped to its start comes here.
            if i.op == op::JMP && turned.last().is_some_and(|t| t.jmp == k as u32) {
                let t = turned.pop().unwrap();
                if refs[i.a as usize] & NUM != 0 || refs[i.a as usize] > 1 {
                    let l = lab!(i.a);
                    out[p as usize] = Inst::new(op::LABEL, t::UNIT, l, 0);
                    deep[p as usize] = o.ncalls << 8 | stack.len() as u32;
                    p += 1;
                    block = p;
                }
                let mut new = [0u32; HEAD];
                let mut nn = 0;
                for j in t.lab as usize + 1..=t.br as usize {
                    let mut c = ins[j];
                    if c.op == op::NOP {
                        continue;
                    }
                    let was = out[to[j] as usize];
                    each_ref(&mut c, &mut [], |r| match rk(*r) {
                        TMP if ri(*r) > t.lab as usize => {
                            let q = (t.lab as usize + 1..ri(*r)).filter(|&j| ins[j].op != op::NOP).count();
                            *r = mk(TMP, new[q]);
                        }
                        TMP => {
                            let d = to[ri(*r)] as usize;
                            out[d].uses = out[d].uses.saturating_add(1);
                            value!(r)
                        }
                        LOC => {
                            let l = loc!(ri(*r));
                            *r = mk(LOC, l as u32);
                            mention(o, stack, l, p)
                        }
                        _ => {}
                    });
                    if j == t.br as usize {
                        c.op = if c.op == op::BRT { op::BRF } else { op::BRT };
                        c.b = t.body;
                        o.labels[t.body as usize].refs += 1;
                    } else {
                        new[nn] = p;
                        nn += 1;
                        c.uses = was.uses;
                        if was.goes() == Goes::Branch {
                            c.set_goes(Goes::Branch);
                        }
                    }
                    out[p as usize] = c;
                    deep[p as usize] = o.ncalls << 8 | stack.len() as u32;
                    p += 1;
                }
                let x = ins[t.br as usize].b;
                if !ins[k + 1..]
                    .iter()
                    .take_while(|i| i.op == op::NOP || i.op == op::LABEL)
                    .any(|i| i.op == op::LABEL && i.a == x)
                {
                    let l = lab!(x);
                    o.labels[l as usize].refs += 1;
                    out[p as usize] = Inst::new(op::JMP, t::UNIT, l, 0);
                    deep[p as usize] = o.ncalls << 8 | stack.len() as u32;
                    p += 1;
                }
                continue;
            }
            let last = p.wrapping_sub(1) as usize;
            each_ref(&mut i, &mut extra, |r| match rk(*r) {
                TMP => value!(r),
                LOC => {
                    let l = loc!(ri(*r));
                    *r = mk(LOC, l as u32);
                    mention(o, stack, l, p)
                }
                ADDR => {
                    let l = loc!(ri(*r));
                    *r = mk(ADDR, l as u32);
                    let x = &mut o.locals[l];
                    x.flags |= MEM;
                    x.end = TO_THE_END;
                    x.weight = 1;
                    x.start = x.start.min(p);
                }
                _ => {}
            });
            i.uses = uses.min(255) as u8;
            // Most only compute.
            if READS[i.op as usize] & 8 != 0 {
                if matches!(i.op, op::EQ | op::NE) && rk(i.b) == IMM && rk(i.a) == LOC && ri(i.a) < np {
                    picks += 1 << 16;
                    picks |= 1 << ri(i.a);
                }
                out[p as usize] = i;
                deep[p as usize] = o.ncalls << 8 | stack.len() as u32;
                p += 1;
                cost += !(i.op == op::CAST && i.ty == t::USIZE && is_ref(Ty::of_bits(i.b))) as u32;
                continue;
            }
            match i.op {
                op::SET => i.a = loc!(i.a) as u32,
                op::LABEL | op::JMP => i.a = lab!(i.a),
                op::BRT | op::BRF => i.b = lab!(i.b),
                _ => {}
            }
            // Hints are for values with one use.
            if i.op == op::SET
                && rk(i.b) == TMP
                && ri(i.b) == last
                && out[last].uses == 1
                && Inst::can_go_near(i.a)
                && out[last].goes() == Goes::Open
                && out[last].op != op::RET2
            {
                out[last].set_goes(Goes::Near(i.a));
            }
            if matches!(i.op, op::BRT | op::BRF | op::WHEN)
                && rk(i.a) == TMP
                && ri(i.a) == last
                && out[last].uses == 1
                && out[last].goes() == Goes::Open
                && ((op::EQ..=op::GE).contains(&out[last].op) && (i.op != op::WHEN || kind(g, out[last].ty) & FL == 0)
                    || out[last].op == op::ISVAR)
            {
                out[last].set_goes(Goes::Branch);
            }
            let mut ncall = o.ncalls;
            match i.op {
                op::STORE | op::SETVAR => {
                    does |= goes(i.a);
                    if rk(i.a) == ADDR {
                        o.locals[ri(i.a)].flags &= !READ;
                    }
                }
                op::COPY | op::FILL => {
                    let d = extra[i.a as usize];
                    does |= goes(d);
                    if rk(d) == ADDR {
                        o.locals[ri(d)].flags &= !READ;
                    }
                }
                op::ALOAD..=op::AMIN | op::ACAS | op::FENCE | op::HIDE => does |= WRITES,
                op::SET => {
                    mention(o, stack, i.a as usize, p);
                    o.locals[i.a as usize].last_mod = p + 1;
                }
                op::LABEL => block = p + 1,
                op::JMP => o.labels[i.a as usize].refs += 1,
                op::BRT | op::BRF => o.labels[i.b as usize].refs += 1,
                op::RET | op::RETG => {
                    if i.op == op::RETG {
                        does |= PUTS;
                    }
                    rets += 1;
                    if rets == 1 {
                        o.info = p;
                    }
                }
                op::DROP => {
                    does |= WRITES;
                    o.ncalls += 1;
                    call = p;
                    ncall += 1;
                }
                op::CALL | op::CALLG => {
                    let c = extra[i.b as usize] & NARGS;
                    if i.op == op::CALL {
                        for j in 0..(c as usize).min(8) {
                            let a = extra[i.b as usize + 2 + j];
                            if rk(a) == TMP {
                                let x = &mut out[ri(a)];
                                if x.uses == 1 && x.goes() == Goes::Open && x.op != op::ISVAR && x.op != op::DISC {
                                    x.set_goes(Goes::Arg(j as u32));
                                }
                            }
                        }
                    }
                    does |= WRITES;
                    o.max_args = o.max_args.max(if i.op == op::CALLG { 2 * c } else { c });
                    o.ncalls += 1;
                    call = p;
                    ncall += 1;
                }
                _ => {}
            }
            // What is due in a panic.
            if k as u32 >= next {
                while nd < s.due.len() && s.due[nd].0 <= k as u32 {
                    up = s.due[nd].1;
                    nd += 1;
                }
                if nl < s.lines.len() && s.lines[nl].i <= k as u32 {
                    while nl < s.lines.len() && s.lines[nl].i <= k as u32 {
                        nl += 1;
                    }
                    let l = s.lines[nl - 1];
                    crate::lines::note(&mut o.notes.lines, p as usize, l.spot, l.into);
                }
                while ac < at.len() && (at[ac].i as usize) < k {
                    ac += 1;
                }
                let mut to = at.get(ac).map_or(u32::MAX, |a| a.i);
                if to == k as u32 {
                    o.at.push(At { i: p, ..at[ac] });
                    to += 1;
                }
                next = to
                    .min(s.due.get(nd).map_or(u32::MAX, |d| d.0))
                    .min(s.lines.get(nl).map_or(u32::MAX, |l| l.i));
            }
            if o.due.last().map_or(NONE, |d| d.1) != up && throws(i.op) {
                o.due.push((p, up));
            }
            // A test for what never happens goes there.
            if i.is_never() {
                cost = cost.saturating_sub(3);
            }
            // What it adds where it is taken in: the jumps to its end and what puts the result together mostly go
            // there.
            cost += match i.op {
                op::LABEL | op::RET | op::RETG | op::JMP | op::SETVAR => 0,
                op::STORE => (i.a != sret || sret == NOREF) as u32,
                _ => 1,
            };
            out[p as usize] = i;
            deep[p as usize] = ncall << 8 | stack.len() as u32;
            p += 1;
            // Behind the first test the loop starts.
            if let Some(mut t) = held {
                if t.br == k as u32 {
                    held = None;
                    o.loops.push(LoopRange { start: p, end: 0, calls: o.ncalls });
                    stack.push(o.loops.len() as u32 - 1);
                    out[p as usize] = Inst::NOP;
                    deep[p as usize] = 0;
                    p += 1;
                    t.body = o.labels.len() as u32;
                    o.labels.push(Lab { refs: 0, alias: 0 });
                    out[p as usize] = Inst::new(op::LABEL, t::UNIT, t.body, 0);
                    deep[p as usize] = o.ncalls << 8 | stack.len() as u32;
                    p += 1;
                    block = p;
                    turned.push(t);
                }
            }
        }
        s.turned = turned;
        insts.truncate(p as usize);
        (o.insts, o.extra, o.cost) = (insts, extra, cost);
        // One that is written is another then.
        for j in 0..np {
            if picks >> j & 1 != 0 && (o.params[j] >> 30 != PM_REG || o.locals[j].last_mod != 0) {
                picks = 0;
            }
        }
        // One or two questions make a body little shorter.
        o.picks = if picks >> 16 < 3 { 0 } else { picks };
        if s.ndrops != 0 {
            o.ndrops = s.ndrops;
        }
        if !s.into.is_empty() {
            o.notes.into.extend(&s.into);
        }
        if !o.due.is_empty() {
            o.nodes.extend(&s.nodes);
            for n in &o.nodes {
                let x = &mut o.locals[ri(n.p)];
                x.flags = x.flags & !READ | MEM;
                (x.start, x.end, x.weight) = (0, TO_THE_END, 1);
            }
        }
        // The only `RET` is at the end, but for the ends of loops.
        o.info = (rets == 1 && o.insts[o.info as usize + 1..].iter().all(|i| i.op == op::NOP)) as u32 * SINGLE | does;
        let mut frame = 0;
        for l in &mut o.locals {
            if l.start == u32::MAX {
                l.start = 0;
            }
            if l.flags & MEM != 0 && l.end != 0 && l.ty != Ty::NONE {
                frame += g.layout(l.ty).size;
            }
        }
        // Large parameters do not count: where it is taken in they are mostly in one place, see `one_place`, or need
        // none.
        if frame > FRAME {
            for p in b.params {
                if p >> 30 == PM_PTR {
                    let y = &b.locals[(p & 0x3fff_ffff) as usize];
                    if y.ty != Ty::NONE {
                        frame = frame.saturating_sub(g.layout(res(g, b.ltres, y.ty)).size);
                    }
                }
            }
        }
        o.frame = frame;
    }
}
impl State {
    /// The code from here on comes from `spot`, in the callee `into`.
    #[cold]
    #[inline(never)]
    fn line(&mut self, spot: Spot, into: u32) {
        let spot = spot.or(self.line.map(|l| l.0));
        self.line = Some((spot, into));
        crate::lines::note(&mut self.lines, self.ins.len(), spot, into);
    }
    /// `f` is taken in here; `exit` gets what this gives.
    #[cold]
    #[inline(never)]
    fn enter(&mut self, f: CallableBits, ty: Ty) -> Option<(Spot, u32, u32)> {
        let (spot, into) = self.line.unwrap_or((Spot::default(), self.within));
        self.into.push(Into { up: into, spot, f: f.bits(), ty });
        let old = std::mem::replace(&mut self.within, self.into.len() as u32);
        // What it does before its first line belongs to it all the same.
        self.line(spot, self.within);
        Some((spot, into, old))
    }
    /// The same for the code that drops a value of type `t`.
    #[cold]
    #[inline(never)]
    fn glue(&mut self, g: &G, t: Ty) -> Option<(Spot, u32, u32)> {
        let spot = g.of_core().glue?;
        let r = self.enter(FDROP.into(), t)?;
        self.line(spot, self.within);
        Some(r)
    }
    /// The same for the method that rustc has in between if this calls a fn that generic code was given.
    #[cold]
    #[inline(never)]
    fn shim(&mut self, g: &G, c: Option<(CallableBits, Ty)>) -> Option<(Spot, u32, u32)> {
        let mut first = None;
        for (_, ty, spot) in c.filter(|c| c.0 == FCALL).map_or(vec![], |c| g.shimmed(g.tuple_of(c.1))) {
            let r = self.enter(FSHIM.into(), ty)?;
            self.line(spot, self.within);
            first = first.or(Some(r));
        }
        first
    }
    #[cold]
    #[inline(never)]
    fn exit(&mut self, was: Option<(Spot, u32, u32)>) {
        if let Some((spot, into, old)) = was {
            self.within = old;
            self.line(spot, into);
        }
    }
    /// The callees that `b`, which is copied now, has already in it. How many there were before.
    #[cold]
    #[inline(never)]
    fn hold_into(&mut self, b: &Ir, rt: impl Fn(Ty) -> Ty) -> u32 {
        let (n, within, at) = (self.into.len() as u32, self.within, self.line.map(|l| l.0));
        self.into.extend(b.notes.into.iter().map(|x| Into {
            up: if x.up == 0 { within } else { n + x.up },
            spot: x.spot.or(at),
            ty: rt(x.ty),
            ..*x
        }));
        n
    }
    /// For `finish`, at the start of a loop, in which all is tidy already: one that only writes the same byte
    /// everywhere, as `fill` and `iter_mut` make them, calls `memset`, which is `f`. `p` is a pointer that counts on in
    /// `l: if p == end { goto out } q = p + size; p = q; *p_before = v; goto l`, and `out` is right behind it.
    #[inline(never)]
    fn fill_loop(&mut self, g: &G, f: FnId, from: usize) -> bool {
        let to = self.tops.last().map_or(0, |t| t.0 as usize);
        // Label, comparison, branch, addition, assignment, store, jump.
        let (mut at, mut n) = ([0; 7], 0);
        for k in from + 1..to {
            let i = self.ins[k];
            if i.op == op::NOP
                || i.op == op::CAST && kind(g, i.ty) & (FL | 3) == 3 && kind(g, Ty::of_bits(i.b)) & (FL | 3) == 3
            {
                continue;
            }
            if n == 7 {
                return false;
            }
            at[n] = k;
            n += 1;
        }
        if n != 7 {
            return false;
        }
        let [label, test, exit, add, set, store, jump] = at.map(|k| self.ins[k]);
        if [label.op, test.op, exit.op, add.op, set.op, store.op, jump.op]
            != [op::LABEL, op::EQ, op::BRT, op::PADD, op::SET, op::STORE, op::JMP]
        {
            return false;
        }
        let (p, end) = (mk(LOC, set.a), test.b);
        let tmp = |k: usize| mk(TMP, k as u32);
        let outside = |r: Ref| {
            r != NOREF
                && match rk(r) {
                    TMP => ri(r) < from,
                    LOC => r != p,
                    IMM => true,
                    _ => false,
                }
        };
        // Where it writes is what `p` was before.
        let old = |r: Ref| {
            r != NOREF && rk(r) == TMP && ri(r) > from && ri(r) < at[4] && {
                let i = self.ins[ri(r)];
                i.op == op::CAST && i.a == p
            }
        };
        if test.a != p
            || !outside(end)
            || rk(end) == IMM
            || exit.a != tmp(at[1])
            || add.a != p
            || set.b != tmp(at[3])
            || !old(store.a)
            || store.offset() != 0
            || jump.a != label.a
            || self.refs[label.a as usize] != 1
        {
            return false;
        }
        if self.to[at[1]] != 1 || self.to[at[3]] != 1 || store.ty == Ty::NONE {
            return false;
        }
        let k = kind(g, store.ty);
        let size = 1 << (k & 3);
        if k == 0 || k & FL != 0 || g.layout(store.ty).size != size || add.b != size {
            return false;
        }
        let Some(byte) = self.same_byte(store.b, size, outside(store.b)) else {
            return false;
        };
        let mut behind = to + 1;
        while self.ins.get(behind).is_some_and(|i| i.op == op::NOP && i.a == 0) {
            behind += 1;
        }
        if self.ins.get(behind).is_none_or(|i| i.op != op::LABEL || i.a != exit.b) {
            return false;
        }
        let none = Inst::NOP;
        let e = self.extra.len() as u32;
        self.extra.extend([3 | CCALL, NOREF, p, byte, tmp(at[1])]);
        let s = self;
        // `add` read `p`, as the call does; `test` was read by the branch, as the length is by the call; `end` is read
        // once more.
        s.ins[at[1]] = Inst { op: op::WSUB, ty: t::USIZE, a: end, b: p, ..none };
        s.ins[at[2]] = Inst { op: op::CALL, ty: g.fns[f].ret, a: f.bits(), b: e, ..none };
        s.ins[at[4]] = Inst { b: end, ..set };
        for k in [from, at[0], at[3], at[5], at[6], to] {
            s.ins[k] = none;
        }
        s.to[at[1]] = 1;
        s.to[at[2]] = 0;
        s.to[at[3]] = 0;
        s.to[ri(store.a)] -= 1;
        match rk(end) {
            TMP => s.to[ri(end)] += 1,
            _ => s.locals[ri(end)].reads += 1,
        }
        s.refs[label.a as usize] = 0;
        s.refs[exit.b as usize] -= 1;
        if s.refs[exit.b as usize] == 0 {
            s.ins[behind] = none;
        }
        s.tops.pop();
        true
    }
    /// `v` of `size` bytes, if these are all the same: one of them. `same`: `v` does not change.
    fn same_byte(&self, v: Ref, size: u32, same: bool) -> Option<Ref> {
        let c = match rk(v) {
            IMM => ((v << 3) as i32 >> 3) as i64,
            BIG => self.bigs[ri(v)],
            _ => return (size == 1 && same).then_some(v),
        };
        (0..size)
            .all(|j| (c >> (8 * j)) as u8 == c as u8)
            .then_some(mk(IMM, c as u8 as u32))
    }
    /// Are the places before the loop at `from`, which `values` left, still free?
    fn room(&self, from: usize) -> bool {
        from >= ROOM && self.ins[from - ROOM..from].iter().all(|i| i.op == op::NOP && i.a == 0)
    }
    fn uses(&mut self, r: Ref) {
        if r == NOREF {
            return;
        }
        match rk(r) {
            TMP => self.to[ri(r)] += 1,
            LOC => self.locals[ri(r)].reads += 1,
            ADDR => self.locals[ri(r)].esc = true,
            _ => {}
        }
    }
    /// Before the loop at `from`: if `n - i` is at least `SHORT_COPY`, `i = f(args)`, and if that is `n`, on to label
    /// `out`, if there is one.
    fn call_before(&mut self, from: usize, (n, i): (Ref, Ref), out: Option<u32>, f: u32, args: &[Ref]) {
        let k = from - ROOM;
        let tmp = |j: usize| mk(TMP, (k + j) as u32);
        let (e, over) = (self.extra.len() as u32, self.refs.len() as u32);
        self.extra.extend([args.len() as u32, NOREF]);
        self.extra.extend(args);
        self.refs.push(1);
        self.pos.push(from as u32 - 1);
        let new = |op: u8, ty: Ty, a: u32, b: u32| Inst { op, uses: 0, x: Mode::NONE, ty, a, b };
        self.ins[k..from].copy_from_slice(&[
            new(op::WSUB, t::USIZE, n, i),
            new(op::LT, t::USIZE, tmp(0), mk(IMM, SHORT_COPY)),
            new(op::BRT, t::UNIT, tmp(1), over),
            new(op::CALL, t::USIZE, f, e),
            new(op::SET, t::UNIT, ri(i) as u32, tmp(3)),
            new(op::NOP, t::UNIT, 0, 0),
            new(op::NOP, t::UNIT, 0, 0),
            new(op::LABEL, t::UNIT, over, 0),
        ]);
        self.to[k..from].fill(0);
        for r in [n, i, tmp(0), tmp(1), tmp(3)] {
            self.uses(r);
        }
        for r in args {
            self.uses(*r);
        }
        let Some(o) = out else { return };
        (self.ins[k + 5], self.ins[k + 6]) = (new(op::EQ, t::USIZE, i, n), new(op::BRT, t::UNIT, tmp(5), o));
        self.refs[o as usize] += 1;
        for r in [i, n, tmp(5)] {
            self.uses(r);
        }
    }
    /// For `finish` as well: a loop that counts up and only copies from one array to another, or writes the same byte,
    /// as `for i in a..n { d[i] = s[i] }` with its checks of bounds, stays as it is, but before it `copy_up` or
    /// `fill_up` of `lib/intrins.rs` do what they can of it.
    #[inline(never)]
    fn copy_loop(&mut self, g: &G, [copy, copy2, fill]: [u32; 3], from: usize) {
        let to = self.tops.last().map_or(0, |t| t.0 as usize);
        if !self.room(from) {
            return;
        }
        let none = Inst::NOP;
        let tmp = |k: usize| mk(TMP, k as u32);
        // The instructions, casts aside; there are at most label, test, branch, two checks, two elements, load, store,
        // addition, assignment, jump. What is computed here is used here, but the loop stays, so nobody has to look.
        let (mut at, mut n) = ([0; 12], 0);
        for k in from + 1..to {
            let i = self.ins[k];
            if i.op == op::NOP
                || i.op == op::CAST && kind(g, i.ty) & (FL | 3) == 3 && kind(g, Ty::of_bits(i.b)) & (FL | 3) == 3
            {
                continue;
            }
            if n == at.len() {
                return;
            }
            at[n] = k;
            n += 1;
        }
        if n < 7 {
            return;
        }
        let (label, last) = (self.ins[at[0]], self.ins[at[n - 1]]);
        // The test is at the start, or `values` has put it at the end.
        let top = last.op == op::JMP;
        let (t0, body) = if top { (1, 3..n - 1) } else { (n - 2, 1..n - 2) };
        let (test, leave) = (self.ins[at[t0]], self.ins[at[t0 + 1]]);
        if label.op != op::LABEL || self.refs[label.a as usize] != 1 || (if top { last.a } else { last.b }) != label.a {
            return;
        }
        if test.op != op::LT
            || kind(g, test.ty) != KPTR
            || leave.op != (if top { op::BRF } else { op::BRT })
            || leave.a != tmp(at[t0])
        {
            return;
        }
        let mut out = None;
        if !top {
            let mut k = to + 1;
            while self.ins.get(k).is_some_and(|i| i.op == op::NOP && i.a == 0) {
                k += 1;
            }
            match self.ins.get(k) {
                Some(i) if i.op == op::LABEL => out = Some(i.a),
                // The loop starts whatever `i` is, so nobody jumped there: a label is made once all is well.
                Some(_) if k > to + 1 => out = Some(NONE),
                _ => return,
            }
        }
        let body = &at[body];
        let Some(set) = body.iter().copied().find(|k| self.ins[*k].op == op::SET) else {
            return;
        };
        let i = mk(LOC, self.ins[set].a);
        let outside = |r: Ref| {
            r != NOREF
                && match rk(r) {
                    TMP => ri(r) < from,
                    LOC => r != i,
                    IMM | BIG | ADDR => true,
                    _ => false,
                }
        };
        let ins = &self.ins;
        let index = |r: Ref, k: usize| {
            r != NOREF
                && (r == i && k < set
                    || rk(r) == TMP && ri(r) > from && ri(r) < set && ins[ri(r)].op == op::CAST && ins[ri(r)].a == i)
        };
        if !(if top {
            index(test.a, at[1])
        } else {
            at[t0] > set && (test.a == i || test.a == self.ins[set].b)
        }) || !outside(test.b)
            || rk(test.b) == ADDR
            || rk(test.b) == IMM && ri(test.b) < SHORT_COPY as usize
        {
            return;
        }
        let (mut lim, mut lim2, mut load, mut store, mut add) = (test.b, NOREF, none, none, NOREF);
        for &k in body {
            let x = self.ins[k];
            match x.op {
                op::CHKIDX if index(x.a, k) && outside(x.b) && lim2 == NOREF => {
                    if lim == test.b {
                        lim = x.b;
                    } else if x.b != test.b && x.b != lim {
                        lim2 = x.b;
                    }
                }
                op::ELEM if index(x.b, k) && outside(x.a) => {}
                op::LOAD if load.op == op::NOP && x.b == 0 => load = Inst { b: k as u32, ..x },
                op::STORE if store.op == op::NOP && x.offset() == 0 => store = x,
                op::WADD | op::ADD
                    if add == NOREF && index(x.a, k) && x.b == mk(IMM, 1) && kind(g, x.ty) & (FL | 3) == 3 =>
                {
                    add = tmp(k)
                }
                op::SET if k == set && x.b == add => {}
                _ => return,
            }
        }
        if store.op == op::NOP || store.ty == Ty::NONE || add == NOREF {
            return;
        }
        let size = g.layout(store.ty).size;
        // An address in this loop: the array.
        let base = |r: Ref| {
            if r != NOREF
                && rk(r) == TMP
                && ri(r) > from
                && ins[ri(r)].op == op::ELEM
                && g.layout(ins[ri(r)].ty).size == size
            {
                Some(ins[ri(r)].a)
            } else {
                None
            }
        };
        let Some(d) = base(store.a) else { return };
        let (f, what) = if load.op == op::NOP {
            let k = kind(g, store.ty);
            if k & FL != 0 || size != 1 << (k & 3) {
                return;
            }
            let Some(b) = self.same_byte(store.b, size, outside(store.b)) else {
                return;
            };
            (fill, b)
        } else {
            if store.b != mk(TMP, load.b) || load.ty == Ty::NONE || g.layout(load.ty).size != size {
                return;
            }
            let Some(b) = base(load.a) else { return };
            (if lim2 == NOREF { copy } else { copy2 }, b)
        };
        let n = test.b;
        if out == Some(NONE) {
            let l = self.refs.len() as u32;
            self.refs.push(0);
            self.pos.push(to as u32 + 1);
            self.ins[to + 1] = Inst { op: op::LABEL, a: l, ..none };
            self.to[to + 1] = 0;
            out = Some(l);
        }
        let args = [d, what, i, n, lim, mk(IMM, size), lim2];
        self.call_before(from, (n, i), out, f, &args[..if lim2 == NOREF { 6 } else { 7 }]);
    }
    /// For `finish`, backwards at a `MARK`: the loop that starts here is noted in `turns` if it starts with a test that
    /// leads out of it, whose values nobody else needs, and ends with a jump back.
    fn around(&mut self, k: usize, a: u32) {
        if a == 2 {
            let mut e = k;
            while e > 0 && self.ins[e - 1].op == op::NOP && self.ins[e - 1].a == 0 {
                e -= 1;
            }
            self.tops.push((
                k as u32,
                e.wrapping_sub(1) as u32,
                if e > 0 && self.ins[e - 1].op == op::JMP {
                    self.ins[e - 1].a
                } else {
                    NONE
                },
            ));
            return;
        }
        let Some((end, jmp, l)) = self.tops.pop() else { return };
        let mut j = k + 1;
        while j < end as usize && self.ins[j].op == op::NOP && self.ins[j].a == 0 {
            j += 1;
        }
        let lab = j;
        if l == NONE || jmp as usize <= lab || self.ins[lab].op != op::LABEL || self.ins[lab].a != l {
            return;
        }
        let (mut own, mut all, mut many) = (0, 0, 0);
        loop {
            j += 1;
            if j >= jmp as usize {
                return;
            }
            let i = self.ins[j];
            if i.op == op::NOP {
                if i.a != 0 {
                    return;
                }
                continue;
            }
            many += 1;
            if many > HEAD {
                return;
            }
            for (m, r) in [(1, i.a), (2, i.b)] {
                if READS[i.op as usize] & m != 0 {
                    match rk(r) {
                        TMP if ri(r) > lab => own += 1,
                        ADDR => return,
                        _ => {}
                    }
                }
            }
            match i.op {
                op::BRT | op::BRF => {
                    if own == all && many > 1 && (self.pos[i.b as usize] > end || self.pos[i.b as usize] == 0) {
                        self.turns
                            .push(Turn { at: k as u32, lab: lab as u32, br: j as u32, jmp, body: 0 });
                    }
                    return;
                }
                op::LOAD
                | op::CAST
                | op::NOT
                | op::PADD
                | op::ELEM
                | op::WADD
                | op::WSUB
                | op::AND
                | op::OR
                | op::XOR
                | op::EQ..=op::GE => all += self.to[j],
                _ => return,
            }
        }
    }
    /// The next instruction behind `k` that stays.
    fn next(&self, k: usize) -> usize {
        let mut j = k + 1;
        while j < self.ins.len() && self.ins[j].op == op::NOP && self.ins[j].a == 0 {
            j += 1;
        }
        j
    }
    /// A branch at `k` to a label where there is only a jump goes to where that leads. `pos` has the labels behind `k`.
    fn past(&mut self, k: usize) -> bool {
        const NONE_: Inst = Inst::NOP;
        let l = self.ins[k].b;
        let at = self.pos[l as usize] as usize;
        if at == 0 {
            return false;
        }
        let jump = self.next(at);
        if jump >= self.ins.len() || self.ins[jump].op != op::JMP {
            return false;
        }
        // That of a loop, at its end, stays: where it is has been noted, and turning the loop needs it.
        let behind = self.next(jump);
        if behind < self.ins.len() && self.ins[behind].op == MARK {
            return false;
        }
        let to = self.ins[jump].a;
        if to == l {
            return false;
        }
        self.ins[k].b = to;
        self.refs[l as usize] -= 1;
        self.refs[to as usize] += 1;
        if self.refs[l as usize] != 0 {
            return true;
        }
        self.ins[at] = NONE_;
        let mut p = at;
        while p > k && self.ins[p].op == op::NOP {
            p -= 1;
        }
        if !ends(self.ins[p].op) {
            return true;
        }
        // Nobody gets to that jump any more, and the one before it may lead to the next instruction now.
        self.ins[jump] = NONE_;
        self.refs[to as usize] -= 1;
        let (q, i) = (self.next(jump), self.ins[p]);
        if i.op == op::JMP && q < self.ins.len() && self.ins[q].op == op::LABEL && self.ins[q].a == i.a {
            self.ins[p] = NONE_;
            self.refs[i.a as usize] -= 1;
            if self.refs[i.a as usize] == 0 {
                self.ins[q] = NONE_;
            }
        }
        true
    }
    /// `x >= lo && x <= hi` with constants, whose second branch is at `k`, is one test: `x - lo <= hi - lo` without a
    /// sign.
    fn range(&mut self, g: &G, k: usize) {
        let prev = |s: &Self, mut j: usize| loop {
            if j == 0 {
                return usize::MAX;
            }
            j -= 1;
            if s.ins[j].op != op::NOP || s.ins[j].a != 0 {
                return j;
            }
        };
        let q = prev(self, k);
        if q != ri(self.ins[k].a) {
            return;
        }
        let r = prev(self, q);
        if r == usize::MAX || !matches!(self.ins[r].op, op::BRT | op::BRF) {
            return;
        }
        let p = prev(self, r);
        if p == usize::MAX || self.ins[r].a != mk(TMP, p as u32) || self.to[p] != 1 || self.to[q] != 1 {
            return;
        }
        let (c, b, d, e) = (self.ins[p], self.ins[r], self.ins[q], self.ins[k]);
        if !(op::LT..=op::GE).contains(&c.op)
            || c.ty != d.ty
            || c.a != d.a
            || !matches!(rk(c.a), TMP | LOC)
            || c.goes() != Goes::Open
            || d.goes() != Goes::Open
            || rk(c.b) != IMM
            || !(t::I8..=t::USIZE).contains(&c.ty) && c.ty != t::CHAR
        {
            return;
        }
        // Who is out of the range goes to `b.b`, by the second branch or past it.
        let past = self.ins[k + 1..]
            .iter()
            .take_while(|i| i.op == op::LABEL || i.op == op::NOP && i.a == 0)
            .any(|i| i.op == op::LABEL && i.a == b.b);
        let takes = if e.b == b.b {
            false
        } else if past {
            true
        } else {
            return;
        };
        // The first and the last value for which the test is `yes`.
        let end = |i: Inst, yes: bool| {
            let v = ((i.b << 3) as i32 >> 3) as i64;
            match (i.op, yes) {
                (op::GE, true) | (op::LT, false) => (Some(v), None),
                (op::GT, true) | (op::LE, false) => (Some(v + 1), None),
                (op::LE, true) | (op::GT, false) => (None, Some(v)),
                _ => (None, Some(v - 1)),
            }
        };
        let (lo, hi) = match (end(c, b.op == op::BRF), end(d, (e.op == op::BRT) == takes)) {
            ((Some(l), _), (_, Some(h))) | ((_, Some(h)), (Some(l), _)) => (l, h),
            _ => return,
        };
        if lo > hi
            || kind(g, c.ty) & 4 == 0 && lo < 0
            || !(-(1 << 28)..1 << 28).contains(&hi)
            || hi - lo >= 1 << 28
            || !(-(1 << 28)..1 << 28).contains(&lo)
        {
            return;
        }
        let u = if g.layout(c.ty).size == 8 { t::U64 } else { t::U32 };
        let imm = |v: i64| mk(IMM, v as u32 & 0x1fff_ffff);
        match rk(c.a) {
            TMP => self.to[ri(c.a)] -= 1,
            _ => self.locals[ri(c.a)].reads -= 1,
        }
        self.ins[p] = Inst { op: op::CAST, ty: u, a: c.a, b: c.ty.bits(), ..c };
        // An addition: the constant of a value without a sign is not negative.
        self.ins[r] = if lo < 0 {
            Inst { op: op::WADD, ty: u, a: mk(TMP, p as u32), b: imm(-lo), ..c }
        } else {
            Inst { op: op::WSUB, ty: u, a: mk(TMP, p as u32), b: imm(lo), ..c }
        };
        self.to[r] = 1;
        self.ins[q] = Inst { op: op::LE, ty: u, a: mk(TMP, r as u32), b: imm(hi - lo), ..d };
        self.ins[k].op = if takes { op::BRT } else { op::BRF };
        self.refs[b.b as usize] -= 1;
    }
}
#[derive(Clone, Copy)]
struct Walk {
    m0: usize,
    s0: usize,
    l0: u32,
    /// The same for nodes, `kept` and paths.
    n0: usize,
    k0: usize,
    p0: u32,
    /// What is due around it.
    up: u32,
}
fn kind(g: &G, t: Ty) -> u8 {
    if t == Ty::NONE || mods(t) != 0 {
        15
    } else {
        let k = g.layout(t).kind;
        if k == 0 {
            15
        } else {
            k
        }
    }
}
/// Does the check `o` hold for these?
fn holds(o: u8, p: i64, q: i64) -> bool {
    match o {
        op::CHKIDX => (p as u64) < q as u64,
        op::CHKLE => p as u64 <= q as u64,
        _ => p != q,
    }
}
/// Does nothing that comes after `o` follow it?
fn ends(o: u8) -> bool {
    matches!(o, op::JMP | op::RET | op::RETG | op::TRAP)
}
/// The type of operand `r`, for wasm: `NONE` is an address.
/// Is `ty` of such an instruction the type of what it makes?
fn typed(op: u8) -> bool {
    matches!(op, op::MUL..=op::WSUB | op::NEG | op::NOT | op::WNEG | op::CAST | op::FCONST | op::UN | op::ROR | op::BITS
        | op::LOAD | op::ACONST | op::CALL | op::CALLG | op::ALOAD..=op::AMIN | op::ACAS | op::UMULH)
}
fn arg_ty(ins: &[Inst], local: impl Fn(usize) -> Ty, r: Ref) -> Ty {
    match rk(r) {
        TMP if typed(ins[ri(r)].op) => ins[ri(r)].ty,
        LOC => local(ri(r)),
        _ => Ty::NONE,
    }
}
fn nan(v: i64, k: u8) -> bool {
    if k == KF32 {
        f32::from_bits(v as u32).is_nan()
    } else {
        f64::from_bits(v as u64).is_nan()
    }
}
