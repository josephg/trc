//! The fused body pass: parse + name lookup + inference + type check + IR generation in one forward
//! walk over the tokens. There is no AST; the few constructs whose evaluation order differs from
//! source order rewind the token cursor instead.
use crate::other_type::OtherType;
use crate::{
    crowd::Named,
    glob::*,
    ir::*,
    lex::*,
    mac::*,
    places::pn,
    util::{same, Few},
};
#[path = "asmx.rs"]
mod asmx;
pub use asmx::Entries;
#[path = "alike.rs"]
pub mod alike;
#[path = "annotations.rs"]
pub mod annotations;
#[path = "arguments.rs"]
pub mod arguments;
#[path = "assign.rs"]
mod assign;
#[path = "casts.rs"]
mod casts;
#[path = "clo.rs"]
mod clo;
#[path = "coro.rs"]
mod coro;
#[path = "drops.rs"]
pub mod drops;
#[path = "fmtc.rs"]
pub mod fmtc;
#[path = "fxmac.rs"]
mod fxmac;
#[path = "miscounted.rs"]
mod miscounted;
#[path = "missing.rs"]
pub mod missing;
#[path = "names.rs"]
mod names;
#[path = "object.rs"]
pub mod object;
#[path = "operands.rs"]
pub mod operands;
#[path = "question_mark.rs"]
pub mod question_mark;
use operands::{ASSIGNS, SIGNS};
#[path = "lay.rs"]
mod lay;
#[path = "nomethod.rs"]
mod nomethod;
#[path = "resting.rs"]
mod resting;
#[path = "said.rs"]
pub mod said;
#[path = "say.rs"]
pub mod say;
#[path = "shapes.rs"]
mod shapes;
#[path = "sizes.rs"]
pub mod sizes;
#[path = "soft.rs"]
pub mod soft;
#[path = "unsatisfied.rs"]
mod unsatisfied;
#[path = "wide.rs"]
pub mod wide;
use soft::is_soft;
use wide::{is_odd, is_wide};
#[path = "advice.rs"]
pub mod advice;
#[path = "blame.rs"]
pub mod blame;
#[path = "borrowck.rs"]
pub mod borrowck;
#[path = "calm.rs"]
pub mod calm;
#[path = "cgen.rs"]
mod cgen;
#[path = "cond.rs"]
pub mod cond;
#[path = "constlife.rs"]
pub mod constlife;
#[path = "denied.rs"]
pub mod denied;
#[path = "dropck.rs"]
mod dropck;
#[path = "exh.rs"]
pub(crate) mod exh;
#[path = "fallen.rs"]
pub mod fallen;
#[path = "forall.rs"]
mod forall;
#[path = "formed.rs"]
pub mod formed;
#[path = "gat.rs"]
pub mod gat;
#[path = "general.rs"]
pub mod general;
#[path = "graph.rs"]
mod graph;
#[path = "habits.rs"]
mod habits;
#[path = "iconst.rs"]
mod iconst;
#[path = "intrin.rs"]
pub mod intrin;
#[path = "lifetimes.rs"]
pub mod lifetimes;
#[path = "loans.rs"]
pub mod loans;
#[path = "matching.rs"]
pub mod matching;
#[path = "migrate.rs"]
mod migrate;
#[path = "nearby.rs"]
mod nearby;
#[path = "opaque.rs"]
pub mod opaque;
#[path = "ops.rs"]
mod ops;
#[path = "pat.rs"]
mod pat;
#[path = "regions.rs"]
pub mod regions;
#[path = "skel.rs"]
mod skel;
#[path = "slots.rs"]
pub mod slots;
#[path = "solve/mod.rs"]
pub mod solve;
#[path = "straight.rs"]
pub mod straight;
#[path = "tails.rs"]
mod tails;
#[path = "trail.rs"]
pub mod trail;
#[path = "ubchk.rs"]
mod ubchk;
#[path = "unchangeable.rs"]
mod unchangeable;
#[path = "unlike.rs"]
mod unlike;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum V {
    Unit,
    S(Ref),      // scalar
    F(Ref, Ref), // fat pointer, or an unsized place when the type is Slice/str
    M(Ref, u32), // aggregate rvalue in memory
    L(Ref, u32), // memory place
    Var(u32),    // local variable place (scalar, or fat in l and l+1)
    J(Ref, u32), // pending bool: condition, where in `jl` the true and the false label are
    Done,        // aggregate already written to the destination
}
use V::*;
/// The type and value of an expression, of which there are more than of anything else here. Two words, so it goes
/// through registers: in memory it was written in parts and then read as a whole, for which the processor has to wait.
/// `t` has the kind of value above the type.
#[derive(Clone, Copy)]
pub struct E {
    t: u64,
    w: u64,
}
impl E {
    #[inline(always)]
    pub fn new(ty: Ty, v: V) -> E {
        let (k, a, b) = match v {
            Unit => (0, 0, 0),
            S(a) => (1, a, 0),
            F(a, b) => (2, a, b),
            M(a, b) => (3, a, b),
            L(a, b) => (4, a, b),
            Var(a) => (5, a, 0),
            J(a, b) => (6, a, b),
            Done => (7, 0, 0),
        };
        E { t: ty.bits() as u64 | k << 32, w: a as u64 | (b as u64) << 32 }
    }
    #[inline(always)]
    pub fn ty(&self) -> Ty {
        Ty::of_bits(self.t as u32)
    }
    #[inline(always)]
    pub fn v(&self) -> V {
        let (a, b) = (self.w as u32, (self.w >> 32) as u32);
        match self.t >> 32 {
            0 => Unit,
            1 => S(a),
            2 => F(a, b),
            3 => M(a, b),
            4 => L(a, b),
            5 => Var(a),
            6 => J(a, b),
            _ => Done,
        }
    }
    /// The same value as of type `ty`.
    #[inline(always)]
    pub fn typed(self, ty: Ty) -> E {
        E { t: self.t >> 32 << 32 | ty.bits() as u64, w: self.w }
    }
    #[inline(always)]
    pub fn set_ty(&mut self, ty: Ty) {
        self.t = self.t >> 32 << 32 | ty.bits() as u64;
    }
    #[inline(always)]
    pub fn set_v(&mut self, v: V) {
        *self = E::new(self.ty(), v);
    }
}
#[derive(Clone, Copy)]
pub struct Dst {
    pub p: Ref,
    pub off: u32,
}
const ND: Dst = Dst { p: NOREF, off: 0 };
#[derive(Clone, Copy, PartialEq)]
enum Cls {
    Unit,
    Scalar,
    Fat,
    Agg,
}
/// The types that a tuple has or an `App` is applied to, for `Fx::telem`: of a type for all a `List`, of one of this
/// body a run in `Fx::ltl`.
#[derive(Clone, Copy, PartialEq)]
struct Elems {
    start: u32,
    /// How many, and `OWN` if they are in `ltl`.
    n: u32,
}
impl Elems {
    const OWN: u32 = 1 << 31;
    const NONE: Elems = Elems { start: 0, n: 0 };
    #[inline(always)]
    fn own(start: u32, n: u32) -> Elems {
        Elems { start, n: n | Self::OWN }
    }
    #[inline(always)]
    fn len(self) -> u32 {
        self.n & !Self::OWN
    }
    #[inline(always)]
    fn is_empty(self) -> bool {
        self.len() == 0
    }
    /// Where they begin in `ltl`, if they are there.
    #[inline(always)]
    fn as_own(self) -> Option<u32> {
        (self.n >= Self::OWN).then_some(self.start)
    }
    #[inline(always)]
    fn of(l: List) -> Elems {
        Elems { start: l.start(), n: l.len() }
    }
}
#[derive(Clone, Copy, PartialEq)]
/// `Ptr`: what is below more pointers than fit into a `Ty`.
enum Lt {
    IntVar,
    FloatVar,
    Var,
    Link(Ty),
    Tuple(Elems),
    Array(Ty, Len),
    Slice(Ty),
    App(AdtId, Elems),
    FnDef(FnId, Ty),
    FnPtr(Ty, Ty),
    Ptr(Ty),
    /// An opaque type: item, arguments.
    Opq(ATyId, Ty),
    Dyn(u32, Ty, Ty),
}
/// Where `Fx::note_links` began.
struct LinkNote {
    noted: usize,
    types: usize,
    /// How much there was for lints, see `Fx::sures` and `Facts::risks`.
    sures: usize,
    risks: usize,
    /// All local types, only with DERUST_STRICT.
    copy: Vec<Lt>,
}
/// The local types. `sh` may need a new one, `Lt::Ptr`, with nothing but a `&self`: hence the cell. References into it
/// are never kept.
#[derive(Default)]
struct Lts(std::cell::UnsafeCell<Vec<Lt>>);
impl std::ops::Deref for Lts {
    type Target = Vec<Lt>;
    #[inline]
    fn deref(&self) -> &Vec<Lt> {
        unsafe { &*self.0.get() }
    }
}
impl std::ops::DerefMut for Lts {
    #[inline]
    fn deref_mut(&mut self) -> &mut Vec<Lt> {
        self.0.get_mut()
    }
}
/// A bound not decided yet. `watch`: the inference variable to wait for. `tried`: `Fx::openness` of its arguments when
/// it was last tried in vain, or 0.
#[derive(Clone, Copy)]
struct Ob {
    tr: Asks,
    args: Ty,
    watch: u32,
    tk: Written,
    tried: u64,
}
/// Outcome of `select`: nothing, where-clause `env[i]`, impl with its arguments at `ltl[gv..]`, or not known yet.
#[derive(Clone, Copy)]
enum Pick {
    No,
    Builtin,
    Env(usize),
    Impl(TImplId, u32),
    Maybe,
}
/// Where to go on after the expansion of a macro that is a statement. `last`: what it leaves is the value of the block.
/// `semi`: a `;` followed.
#[derive(Clone, Copy)]
struct Frame {
    after: u32,
    end: u32,
    want: Ty,
    dst: Dst,
    last: bool,
    semi: bool,
}
struct LoopCx {
    // as in `Merge`
    node: u32,
    due: usize,
    broken: bool, // there is a `break`, not counting those whose value diverges
    label: u32,
    brk: u32,
    cont: u32,
    res: E,
    dst: Dst,
    slot: u32,
    want: Ty,
    hint: Ty,
    is_loop: bool,
    mem: bool,
    never: bool,
    cond: bool, // at the condition of a `while`
}
/// `LoopCx::label` of a `try` block, and of one with a type.
const TRY: u32 = u32::MAX;
const TRYBIKE: u32 = u32::MAX - 1;
impl LoopCx {
    fn sofar(&self) -> Merge {
        Merge {
            taken: vec![],
            out: self.brk,
            node: self.node,
            back: false,
            code: false,
            ty: self.res.ty(),
            want: self.want,
            hint: self.hint,
            dst: self.dst,
            slot: self.slot,
            any: self.res.v() != Unit,
            mem: self.mem,
            never: self.never,
            at: 0,
        }
    }
}
/// A place to go back to (`rewind`).
struct Mark {
    p: u32,
    n: u32,
    x: usize,
    bs: u32,
    dead: bool,
    due: usize,
    recs: usize,
    drops: u32,
    trail: usize,
}
/// `want` is what arms coerce to; `hint` is only passed down to them. `mem`: an arm of open type (see `is_open`) went
/// to memory, so the others do too. An arm of a `match` whose guard has a `let`, with alternatives of which a value may
/// match several: `A | B if let P = x => y` is read as `A if let P = x => y, B if let P = x => y`. `at`: the next
/// alternative; `choice`: the one within it, see `Fx::pick_alt`; `names`: what the first one binds.
struct Again {
    guard: u32,
    nested: bool,
    at: u32,
    choice: Vec<(u32, u32)>,
    names: Option<Vec<(u32, Ty)>>,
}
struct Merge {
    /// Where the trail takes `&mut`s as the values of arms so far: a later arm that is a `&` makes them borrows.
    taken: Vec<u32>,
    // where the arms so far go
    out: u32,
    // what has their values, in the trail
    node: u32,
    // whether earlier arms may still be converted
    back: bool,
    // all arms are fn items or closures
    code: bool,
    ty: Ty,
    want: Ty,
    hint: Ty,
    dst: Dst,
    slot: u32,
    any: bool,
    mem: bool,
    never: bool, // an arm of type `!`

    /// Its place, see `Fx::widen`.
    at: u32,
}
/// `Mac`: the path names a macro; the cursor is back at its start.
enum P {
    Mac,
    Var(u32),
    Def(Def, Def),
    SizeOf(Ty),
    MinMax(Ty, bool),
    /// A const parameter and its type.
    Par(Ty, Ty),
    /// A method of a type that has no definition.
    Method(Ty, u32),
}

/// See `Fx::coro`.
struct Coro {
    /// Where it begins.
    tk: u32,
    out: Ty,
    cx: Ref,
    env: u32,
    end: u32,
    held: Vec<(u32, Ty, V)>,
    ends: Vec<(u32, u32)>,
    /// Those of `super let`, which stay when their block is over.
    kept: Vec<u32>,
    own: Vec<u32>, // in `gargs`: where its own type belongs, if it is that of an `async move` closure
    asy: bool,     // of an `async` closure
    base: u32,     // the first variable of that
    kind: CloKind,
    yt: Ty,
    rt: Ty,
    /// Where the body makes what a call returns. It has no place in the frame: nothing in it outlives an `.await`.
    room: Dst,
    /// What it was given when it went on.
    arg: Option<V>,
    /// Where it goes when it is asked again after the end.
    none: u32,
    /// The state needs two bytes.
    wide: bool,
}
/// `Clo::kind`, what it yields and what it is given.
#[derive(Clone, Copy)]
struct Flow {
    kind: CloKind,
    yt: Ty,
    rt: Ty,
}
const WAITS: Flow = Flow { kind: CloKind::Async, yt: Ty::NONE, rt: Ty::NONE };
const NO_CORO: Coro = Coro {
    tk: 0,
    out: Ty::NONE,
    cx: NOREF,
    env: 0,
    end: 0,
    held: vec![],
    ends: vec![],
    kept: vec![],
    own: vec![],
    asy: false,
    base: 0,
    kind: CloKind::Async,
    yt: Ty::NONE,
    rt: Ty::NONE,
    room: ND,
    arg: None,
    none: 0,
    wide: false,
};

/// `Fx::tagc`: a place with an enum, a local with what tells its variant, whether that is the discriminant, and the
/// type: another enum may begin there too.
const NOTAG: (Ref, u32, Ref, bool, Ty) = (NOREF, 0, NOREF, false, Ty::NONE);
/// What a declaration leads to that is not read while it is read itself. If there is such a thing in it, it is given up
/// (`Fx::deferred`) and read again later.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PutsOff {
    Nothing,
    /// Whatever has to be evaluated.
    Constants,
    ConstantsAndAliases,
}
impl PutsOff {
    #[inline(always)]
    pub fn constants(self) -> bool {
        self != PutsOff::Nothing
    }
}

/// The variable that is named at `tok`.
struct NamedValue {
    tok: u32,
    ty: Ty,
}

pub struct Fx<'g> {
    /// See `both_ways`.
    one_way: Option<wide::Checks>,
    /// `G::nsym` when this was made.
    names: usize,
    pub g: &'g G,
    /// The crate it was made for: it knows no names of later ones.
    pub p: u32,
    /// Where the expression begins that is being made: the place that a panic in it tells.
    st: u32,
    /// The operator whose trait is asked for, or 0.
    opat: Written,
    /// There was an array whose length does not fit into a type's word.
    huge: bool,
    /// The last `fmt::Arguments` made that is only a text: where it is, and the object with the text.
    last_text: (Ref, u32),
    /// The last expression in the block read last, or its `}`: for messages.
    tail: u32,
    /// The `}` of the last branch that must have the type of those before it, and the `if` that this branch belongs to,
    /// or 0: for messages.
    branch: (u32, u32),
    macs: bool, // are there any?
    /// Tokens from here on may be of a `macro`: `X0`, or `NONE` if there is none. While a path is read as one there:
    /// the module that the code is in, else `NONE`.
    sited: u32,
    home: u32,
    #[allow(clippy::box_collection)] // to keep this struct small
    up: Box<Vec<Frame>>,
    pub module: u32,
    /// Headers whose `[const]` bounds are taken for granted, if not those around `cur`, see cond.rs.
    cheads: Vec<(u32, u32)>,
    pub self_ty: Ty,
    /// The struct, enum or union whose `where` is read, or `NONE`.
    pub own_adt: Option<AdtId>,
    pub b: Body,
    ret: Ty,
    lt: Lts,
    /// Local types that are `Lt::Ptr`.
    ltps: std::cell::RefCell<Vec<Ty>>,
    /// Locals that hold where the text or slice that is matched is, and what computed that, for `own`.
    kept: Vec<(u32, Ref)>,
    /// Where the places of what is indexed or has its field taken begin: what is made before stays as it is. If that is
    /// a variable whose value was taken, the variable.
    cut: (u32, Ref),
    ltl: Vec<Ty>,
    vars: Vec<E>,
    /// Is the trail for the borrow checker written? See `trail.rs`.
    pub tl_on: bool,
    /// Is this within a type that binds lifetimes, and what is known of these. `nominal_ty`: the path that was read
    /// last is that of a type, not of an alias or associated type. `exact`: marks count.
    marking: bool,
    nominal_ty: bool,
    exact: bool,
    slo: Box<slots::Slots>,
    /// What the types that are read say of lifetimes.
    pub trees: said::Writer,
    moving: Vec<(Ty, Ty, Ty)>, // see `marks_later`: the type, then the mark and the content of what it was made of
    pub tl: Box<trail::Trail>,
    /// For what the borrow checker reads elsewhere: see `Fx::read`.
    readers: Vec<Box<Fx<'g>>>,
    /// Where the variable stands that is bound next.
    pub bound_at: u32,
    scope: Scope,          // symbol -> var index + 1
    undo: Vec<(u32, u32)>, // (symbol, previous)
    pls: Vec<V>,           // places of the parameters
    loopstack: Vec<u32>,
    cx: Vec<LoopCx>,
    args: Vec<(Ref, u32)>,
    block_start: u32,
    last_call: u32,
    last_side: u32, // position after the last store or call
    pub(crate) dead: bool,
    /// An expression of type `!` has been read since the start of the body, whatever else: a block without a value then
    /// has type `!` too. Not `dead`, which also knows that `while true` never ends, but not that a `break` there was
    /// said to.
    div: bool,
    nostruct: bool,
    pub safe: bool,
    pub need_safe: bool,
    /// Where a type last came from nothing but what was expected; whether that was for the right side of an arithmetic
    /// operator, which expects nothing in rustc; `strict`: in a pass that only checks that it was not needed, with the
    /// operands it was needed for. Expected of arguments for parameters of a type not known yet: see `expect`; and of
    /// the method call that comes next.
    hints: Vec<(Ty, Ty)>,
    mwant: Ty,
    /// The `(` of the last call that was begun, and how many arguments it needs; with bit 31, or more.
    counted: (u32, u32),
    hinted: u32,
    guess: bool,
    strict: bool,
    opens: Vec<(Ty, Ty, u32)>,
    /// Operands of `asm!`: type, class, place, does it go in?
    asms: Vec<(Ty, crate::asm::Class, u32, bool)>,
    /// Bindings from here on may be bound again by the alternative that is read (`usize::MAX`: this is the first);
    /// those that were.
    alt_lo: usize,
    again: Vec<u32>,
    /// While `choosing`: which alternative to read of each pattern with alternatives inside the one of an arm, and how
    /// many it has.
    choosing: bool,
    choice: Vec<(u32, u32)>,
    chosen: usize,

    /// With `G::lines`: for each block around the cursor how many values were due when it began, when its statement
    /// did, and where it ends; and the token that the next call belongs to, if not to `st`.
    pub ends: Vec<(u32, u32, u32)>,
    pub ln: u32,
    pub cmode: bool,
    /// In a closure in a constant?
    pub kclo: bool,
    /// In a constant or a `const fn`.
    pub kctx: bool,
    /// One that the borrow checker may tell better, see `Fx::tell_later`.
    wrong_move: std::cell::RefCell<Option<Box<CompileError>>>,
    /// What else the borrow checker has found in the body, beside the error that is raised.
    pub others: Vec<CompileError>,
    /// In a lenient go: which parts of the declaration are checked, see `Fx::piece`.
    pub parts: Option<Box<crate::lenient::Parts>>,
    /// What a `&mut` in a `const fn` is made to.
    lents: Vec<Ref>,
    /// The locals with names in constants and `const fn`s, and where those are.
    named: Vec<(u32, u32)>,
    /// Start and end of the last path to a constant; element types that must be `Copy` unless there is at most one,
    /// once the number is known. The parentheses at the cursor are a tuple, also with one element: arguments of a call.
    astuple: bool,
    /// Where a macro call may be the value of a block, or where what it made begins: an expression there that a `cfg`
    /// cuts out is no error.
    gone: u32,
    /// The same for an element of an array, which is then none. Was it so?
    elem1: u32,
    none: bool,
    /// Where a macro that is a whole element of a list begins to be read: attributes may stand there.
    listed: u32,

    /// `<` of the parameters of an associated type that is read, or 0.
    pub gat: u32,
    kpath: (u32, u32),
    reps: Vec<(Len, Ty, u32)>,
    anys: Vec<(Ty, Ty, u32)>,
    // see `cast_any`
    numeq: Vec<(Ty, Ty, u32, (Ty, Ty))>,
    // see `cast_open`
    /// Blocks in what is read may have items in them.
    pub inner: bool,
    pub(crate) uns: bool, // in an unsafe block or fn; if lints are looked for, only in such a fn
    /// Only if lints are looked for.
    pub(super) lnt: Option<Box<crate::lint::Facts>>,
    /// Operations of constants that may panic each time: see `doubt`.
    pub(super) sures: Vec<(u32, u8, Ty, i64, i64)>,
    /// See known.rs.
    pub(super) odds: Vec<crate::known::Odd>,
    /// For denied.rs: where raw pointers are dereferenced; where casts of `&T` to these end, and `T`; where calls of
    /// `null` end; the method called on a `static mut`.

    /// What `any_life` found.
    anylf: bool,
    stars: Vec<u32>,
    refcasts: Vec<(u32, Ty)>,
    nulls: Vec<u32>,
    smut: u32,
    ltat: u32, // the `<` of the last list of arguments in a body, if it begins with a lifetime
    uasg: u32, // the `=` that makes a field of a union a place to write to
    /// See `ubchk.rs`.
    pub raws: Vec<(Ref, Ty, u32)>,
    /// Does the code have these checks?
    pub ub: bool,
    /// A module of another crate, and whether that has the checks for overflow and for raw pointers.
    pub theirs: (u32, bool, bool),
    /// The macro whose argument is being borrowed, or 0.
    pub fmt: u32,
    /// The one whose arguments are being read.
    pub fmtm: u32,
    /// Pointers that have been checked: for which alignment, and where.
    pub good: Vec<(Ref, u32, u32)>,
    rawp: u32, // here begins the operand of a `&raw`, which may be `*p` or a static
    pub puts_off: PutsOff,
    /// There was something in it that is put off.
    pub deferred: bool,
    /// Direct-mapped cache in front of the shared (locked) type table.
    tycache: Vec<std::cell::Cell<(Tk, Ty)>>,
    /// Direct-mapped cache of successful name lookups: (owner, symbol) -> [type, value] definition.
    /// Labels of pending bools, see `V::J`. The first is of those without any.
    jl: Vec<(u32, u32)>,
    ncache: Vec<std::cell::Cell<(u64, [Def; 2])>>,
    tagc: (Ref, u32, Ref, bool, Ty),
    bind_base: usize,

    /// The pattern of an arm of a `match` is read.
    arm: bool,

    /// See `Fx::lend`: variable, the local with the address, the place of its own.
    lent: Vec<(u32, u32, E)>,
    negs: Vec<(Ty, u32)>,
    /// See `cast_later`.
    ptr_casts: Vec<(Ty, Ty, Ty, Ty, u32)>,
    /// See `wide`: type variables that are, and are next, known to be wide; the halves of the last value; variables
    /// that must not be. Before each `Fx::pass`: the numbers of variables are those of that reading.
    wides: Vec<(u32, u32, Ty)>,
    wat: usize,
    wnext: u32,
    whalf: (Ref, Ref, Ref, u32),
    narrow: Vec<u32>,
    /// Variables taken for objects, because one was expected where a pointer to them is: that, and the first linked to
    /// it.
    dyns: Vec<(u32, u32)>,
    rewide: bool,
    lits: Vec<(Ty, u128, u32)>, // large ones whose type is not known yet
    neg: u32,                   // the literal here is under a `-`
    late: Vec<(u32, u32)>,      // `let x;` without a type: (var, local)
    /// Inside a closure; then variables below `vbase` belong to enclosing bodies.
    incl: bool,
    vbase: u32,
    // where variables are named before this token, they are what `vars` says; if 0, they need `slow_var`
    pub(crate) fast: u32,
    notes: clo::Notes,
    scratch: clo::Scratch,
    npool: Vec<clo::Notes>,
    /// Does anything in the crate implement `Drop`? If not, `d` stays empty.
    dr: bool,
    /// The same of the body as a whole: in some constants `dr` is off.
    bdr: bool,
    /// Shall the body say what a panic drops? Those of core and those that no crate has written always do where that is
    /// possible at all, as they are for both ways to end.
    unw: bool,
    /// Nodes of patterns, see `pat::Pn`; what the next one is part of. Matches to check at the end of the body.
    pn: Vec<pat::Pn>,
    pfi: u32,
    chk: Vec<exh::Chk>,
    /// Is any struct packed? Then: the places found in such, with their types, and how much they are aligned at least
    /// (log2).
    pk: bool,
    unal: Vec<(Ref, u32, Ty, u32)>,
    d: drops::Drops,
    pclos: Vec<clo::PClo>,
    iconsts: Vec<iconst::IConst>,
    early: Vec<(u32, (u32, u32, u32))>, // macro calls that `prom_primary` has expanded: where, and what `expand` says
    roots: Vec<(Ref, Ty)>,              // addresses of constants that are not known yet, and their types
    /// What the references lead to that a constant in a pattern is being followed through.
    cpin: Vec<(u32, u32, Ty)>,
    /// May the constant contain a `&mut`?
    pub cmut: bool,
    /// In constants and `const fn`s: where each temporary is that needs drop, as (local, token).
    temps: Vec<(u32, u32)>,
    /// In constants: where each statement begins, as (instruction, token).
    pub marks: Vec<(u32, u32)>,
    /// Where the last branch that is not taken began.
    cold: u32,
    pool: Vec<Body>,
    // cast to an integer: (type, token, 1: or a float, 2 or 3: that is what it is cast to), checked at the end
    later: Vec<(Ty, u32, u8)>,
    trans: Vec<(Ty, Ty, u32)>, // transmute: (from, to, token), checked at the end
    /// When a body is read again after an error: its variables from `let`, by their tokens.
    named_values: Vec<NamedValue>,
    /// Fns named as values with a parameter of a `?Sized` type parameter: see `note_unsized_values`.
    unsized_values: Vec<(Ty, u32)>,
    simds: Vec<(u32, Vec<Ty>, u32)>, // `simd_*`: (name, type arguments, token), checked at the end
    // types given to values of type `!`: what they are if nothing else settles them (rustc before 1.100: `()`)
    divs: Vec<Ty>,
    /// What is unified now is undone again, see `tried`.
    trying: bool,
    /// Variables that got a type while `noting` was not 0, with what they were.
    noted: Vec<(u32, Lt)>,
    /// So many callers want to know which variables get a type, or to undo it.
    noting: u32,
    cinit: V,
    /// Generic parameters in scope: name -> parameter type.
    /// Generic parameters in scope: name, what it stands for, and the type of a constant, else 0.
    psc: Vec<(u32, Ty, Ty)>,
    /// What the next `targ_list` is for, if that is known; the token of an argument in one; was there ever a constant
    /// among them?
    argof: Def,
    /// May `impl Trait` stand here? See `opaque`. The bounds of those that are parameters.
    pub(super) impls: u8,
    pub(super) apb: Vec<Bound>,
    argat: u32,
    argin: (Def, usize),
    cargs: bool,
    eqp: u32,       // where only the `=` of a `>=` or `>>=` is left
    half: bool,     // the first `>` of a `>>` token has been consumed
    pty: Ty,        // set by `path`: the applied type the last segment was looked up in, or NONE
    targs: Vec<Ty>, // set by `path` and `postfix`: turbofish arguments of the last segment
    rdst: Dst,      // where an in-memory return value goes
    gret: Ref,      // saved sret pointer if the return type is a bare parameter
    binat: u32,
    // operators on a type not known yet, see `late_op`: where the last one is; the end of each, and where it is
    binops: Vec<(u32, u32)>,
    /// The types of parameters of closures that nothing tells before the body: each was made as a variable.
    untold: Vec<Ty>,
    pub(crate) casts: Vec<(Ty, u32, Ty)>,
    // see `late_cast`: variables, where they are and what is cast (or `NONE`); what they turned out to be there
    castv: Vec<(u32, Ty)>,
    // type variables whose pointers were taken as thin, or as fat if they are in `fatv`; or (true) see `late_move`
    asked: std::cell::RefCell<Vec<(u32, bool)>>,
    // the `%` of floats whose type an earlier reading only found out later; was one found in this?
    pub(super) rems: (Vec<(u32, Ty)>, bool),
    movev: Vec<u32>, // types with variables, by number, that an earlier reading of this body found not to be `Copy`
    // type variables that an earlier reading of this body found to stand for `str` or a slice, or (true) for a
    // parameter in `openp`
    fatv: Vec<(u32, bool)>,
    /// This is the second reading of a generic body, for instances with arguments that have no size. Pointers to the
    /// parameters in `openp` are then thin or fat by instance, as values of the type of a parameter are of a class that
    /// only the instance knows: such pointers are kept in memory too.
    pub wide: bool,
    /// A `const fn`, for constants.
    pub cread: bool,
    /// May this body have parameters without a size, and pass on such values?
    unsz: bool,
    pub trial: bool,       // only to see whether the types fit, see `misfit`
    pub thunk: bool,       // not the body of the fn of a trait, but one that calls it, for an object
    pub cur: Option<FnId>, // the fn that is read
    openp: u64,
    pub relaxes: bool, // `?Sized` was read

    /// Types whose arguments an impl allows, see `reaches`: (`Func::igt`, type, in which fn if it names a parameter).
    reached: [(u32, Ty, Option<FnId>); 16],
    mrlx: Option<u64>,           // the parameters with `?Sized` of the impl that `mat` compares with
    opent: std::cell::Cell<u32>, // where a value of open type first appeared, or 0
    /// Bounds in scope, closed over supertraits.
    pub(super) env: Vec<Bound>,
    /// Set while `poll` asks again. An error leaves it set, up to the next `poll`.
    polls: bool,
    /// The trait (and its arguments) whose impl the item is in: in scope there even if not imported.
    pub own: Option<TraitId>,
    pub owna: Ty,
    /// Reading a body, with `env` complete. Elsewhere associated types of parameters are found by reading the bounds in
    /// the
    /// source: of the trait `trown` itself, those already read (`kb`), a parameter list, a `where` (or the `(` of the
    /// fn it belongs to) and a list of supertraits.
    inbody: bool,
    /// Types may have `_`: in bodies, not in signatures.
    holes: bool,
    trown: Option<TraitId>,
    kb: (u32, u32),
    pl: u32,
    pub wh: u32,
    /// `granted` is reading.
    granting: bool,
    supq: u32,
    scand: u32,
    /// The list of type parameters whose default is read, and a name: `scan` looks only at bounds of that. 0: none.
    dfl: (u32, u32),
    /// Const parameters whose types are being read, by their names' tokens.
    pub(super) cparq: Vec<u32>,
    spec: bool, // only trying: associated types that cannot be told become new variables
    coh: bool,  // comparing impls: see `knowable`
    /// What has no size in the alias that is read, `Alias::bad`.
    bad: Ty,
    missed: u8, // 1: note failures to prove an associated type's trait as 2 instead of reporting them
    projd: u32,
    /// Associated types that were found deep in others, by what `spell` says.
    projs: std::collections::HashMap<Vec<u32>, (Ty, u32)>,
    /// The most local types that one of them needs, + 1: its `.1`.
    projt: u32,
    /// Has any of them a parameter? Then what is known of that counts.
    projp: bool,
    low: usize, // `par::low`
    /// How many times `*` went through a trait, at the token with this position.
    derefs: (u32, u32),
    goals: Vec<(TraitId, Ty)>, // with variables, being selected
    proofs: Vec<(Asks, Ty)>,
    waits: u32, // whose bounds are being proved; how often one of those waited
    /// The opaque types of the fn whose body this is, with the variables for what they are; in the end that, for
    /// `publish`; do they stand for these in `inst`? Was one of them returned?
    hid: Vec<(ATyId, Ty, Ty)>,
    hidt: Vec<(ATyId, Ty)>,
    hiding: bool,
    bare: bool, // see `uncover`
    /// Is there anything in `hid` or `defs`? The opaque types of aliases that the body defines; what they are, if that
    /// is known: arguments, type. Whose alias is read.

    /// See `widens_later`.
    unlike: Vec<(u32, Ty, Ty, u32)>,
    hides: bool,
    defs: Vec<ATyId>,
    known: Vec<(ATyId, Ty, Ty)>,
    pub stands: Stands,
    alw: Option<AliasId>,
    /// The `dyn` types in the alias that is being read.
    aldyn: Vec<u32>,
    /// Is there an opaque type in this body? The fn whose signature is read, and its last one, + 1.
    pub opqs: bool,
    chain: (FnId, Maybe<ATyId>),
    /// The fields of types that hold closures of this body, and the types whose fields `auto` would have needed: see
    /// `auto_in`.
    held: Vec<(Ty, Vec<Ty>)>,
    unheld: std::cell::RefCell<Vec<Ty>>,
    /// Of an operand that `apart` reads: 1 a place behind a pointer in a constant is to be left as its address, 2 it
    /// was one.
    bhd: u8,
    /// What `leans` has found for a trait and a kind of type.
    leaning: std::collections::HashMap<(TraitId, u32), bool>,
    seenp: Vec<Ty>, // opaque associated types whose bounds are in `env`
    /// Those that only a bound names: their own bounds come into `env` when somebody asks for them, see `ask_about`.
    unasked: Vec<Ty>,
    /// Is something being added to `env` that follows from another bound?
    implying: bool,
    nest: u32, // how many of `seenp` are being told what they are, one within the other
    pub(super) said: bool,
    // the places in `env` of what is not a bound of the fn, but what a trait says of its associated type; is `assume`
    // adding such?
    saids: Vec<u32>,
    // those of `binds` on types of the first parameter: in a trait they hold for all that is one
    pub implied: Vec<Bound>,
    // set by `trait_ref`: `Item = Type`, `Item<Own..> = Type`; of `Item: Bounds` where these are, else 0
    binds: Vec<(u32, Ty, Ty, u32)>,
    pub sized: bool, // `Sized` was asked of the first parameter
    pub rlx: u64,    // parameters with `?Sized`
    foreign: bool,   // are there extern types?
    /// By the number of a fn modulo 256: that fn, and what `relaxed_read` says of it.
    rlx_read: std::cell::Cell<Vec<(FnId, u64, u64)>>,
    /// The `<` of the impl whose parameters were looked at last, and which of them are `?Sized`.
    rlx_impl: (u32, u64),
    /// The fn, or with `unsatisfied::IN_CONST` the constant, of an inherent impl whose bounds are being proved for the
    /// arguments that are here in `ltl`.
    asker: Option<(u32, u32)>,
    /// The parameters with `?Sized` of the impl or type whose head is checked.
    head_rlx: u64,
    /// See `sized_behind`: per type.
    pointed_at: std::collections::HashMap<AdtId, u64, Bh>,
    /// See `sized_later`: types and places.
    need_size: Vec<(Ty, u32)>,
    own_rlx: (Option<FnId>, u64), // the same of the fn whose body this is, once it was asked for, and which fn that was
    pub szd: u64,                 // and with `Sized`
    /// What the types read since it was reset have: 1 lifetimes that are named, or types that have some; 2 references
    /// without. See life.rs.
    pub lf: u8,
    /// `'static` was read, or an alias of a type with lifetimes.
    pub forever: bool,
    // the first place that needs `unsafe` and has none, and what to say of it: told if all else is right
    risk: (std::cell::Cell<u32>, std::cell::Cell<String>),
    // what a closure or an `async` block returns, where only a `?` has said it, and where that is
    tried: Vec<(Ty, u32)>,
    /// Behind the value of the last assignment that had another type than the place: only for errors.
    assigned_value: u32,
    never: u32,  // the last label that nothing jumps to because a condition is known
    ghost: bool, // in a branch that is not taken, whose drops are asked for all the same: see `mention`
    gener: bool, // in a fn with type parameters
    used: bool,  // the fields for traits and bounds need a reset
    /// Postfix operators from here on are not of the operand that is read.
    stop: u32,
    // how many projections were left with a variable that a bound would settle, and the keys of `projs` that depend on
    // it
    loose: (u32, Vec<Vec<u32>>),
    behind: u32, // the field that ends here was looked for behind a reference or `Deref`
    /// If that was `Deref`: the field, and the value before it. Only errors ask for it.
    base_of: (u32, E),
    /// This body is read again because of an error in it, see recover.rs.
    pub telling: bool,
    /// While `telling`: what each method was called on, by the token of its name.
    calls_told: Vec<nomethod::Called>,
    /// Then: by the token that ends a call or a `S { .. }`, the type that it has whatever is wrong in it.
    pub results: Vec<(u32, Ty)>,
    /// And the types of what is left out, by the token that stands there.
    pub given_types: Vec<(u32, Ty)>,
    /// And the variables with their types, and where the type parameters come from that may stay open.
    let_types: Vec<(u32, Ty)>,
    /// The `;` behind the last expression of a block, which would be its value without that, and the type of it.
    given_up: Vec<(u32, Ty)>,
    pub right_operand: Option<operands::Misfit>,
    /// What the call that was looked at last takes.
    taken: Option<arguments::Taken>,
    origins: Vec<annotations::Origin>,
    /// Is the body read again for what `unsafe` code does with a type that nothing tells? See fallen.rs.
    watching: bool,
    // behind a field of a union; calls of `deref` on such ones, or fields of them, that nobody wrote
    ufld: (u32, Vec<u32>),
    /// The next constant is all of the expression, not only its first operand.
    whole: bool,
    /// There is a `const { .. }` in it: only if its type has no `Cell` and needs no drop may it be borrowed itself.
    unsure: bool,
    /// Is a promoted constant read, and did an operator in it overflow?
    pub(super) prom: bool,
    /// The `n` of `[x; n]`, an expression, is read.
    pub(super) repeats: bool,
    over: bool,
    /// The place in a constant that was read last in `const_expr`, if it is one.
    within: Option<(Ref, u32)>,
    /// In an async body: the type of its value (else NONE), `cx`, the first instruction behind the prologue, the end of
    /// the block, and what is in scope at each `YIELD` (a label): type and place; and locals with the position behind
    /// which they are out of scope.
    coro: Coro,
    /// The type after `->` of the `async fn` whose body is read.
    aout: Ty,
    /// The closure that comes next is one.
    is_coro: bool,
    /// An `AsyncFn` bound is being looked at, for which closures will do whose futures refer to them.
    lend_ok: bool,
    /// The type of the operand that `prom_unary` read last.
    pt: Ty,
    /// Behind `&mut`: what is here must be a new value.
    mutp: u32,
    /// Where the operand of the `&*` being read begins, or `NONE` once that has been promoted.
    lent_star: u32,
    half_or: u32, // a `||` whose first `|` ended the parameters of a closure
    halfo: bool,  // the first `<` of a `<<` token has been consumed
    pending: Vec<Ob>,
    /// The associated type that `check_impl` is at.
    given_item: Option<ATyId>,
    fuel: u32,
    plain: bool, // the next method lookup ignores traits
    tq: Vec<Ty>, // set by `path`: arguments given to a trait whose item it names
    /// Bounds of the signatures read so far, and whose they are: (fn, start, count).
    pub sigb: Vec<Bound>,
    pub sigf: Vec<(FnId, u32, u32)>,
    /// Expander of macros, and the symbols of variables bound by the body of one: (name, context) -> index in `scope`.
    x: Box<X<'g>>,
    hy: Box<std::collections::HashMap<(u32, u32), u32, Bh>>,
}

const NCB: u32 = 11;
/// In place of a name in `cached`, for a fn: 2 if it is unstable, else 1.
const UNSTABLE: u32 = NONE - 1;
/// Of any item.
const NEWITEM: u32 = NONE - 2;
/// Is it `const` only with a feature?
const NEWCONST: u32 = NONE - 3;
/// In a key of `ncache`: seen from outside the module.
const FAR: u32 = 1 << 29;
const UREAD: &str = "access to union field";
/// In the second word of a queued argument: the first is the address of a value of this (open) type.
const ARGT: u32 = 1 << 31;
/// Impl headers `select` may accept for one question.
const FUEL: u32 = 20000;
/// With the place of a `match` or the like in `castv`: the type of its arms.
const ARMS: u32 = 1 << 31;
/// With the place of a comparison in `castv`: the type of its right operand.
pub(crate) const RIGHT: u32 = 1 << 31;
/// Of associated types of more associated types than this no bounds are known. With `trait Native { type Ty: Num; }`
/// and `trait Num { type Native: Native; }` those of each name two more, without end.
const DEEP: u32 = 8;
/// See `spell`.
const PARAMS: u32 = 1 << 31;
pub fn prec(t: u32) -> u8 {
    PREC[t as usize]
}
const PREC: [u8; 64] = {
    let mut p = [0u8; 64];
    p[k::STAR as usize] = 9;
    p[k::SLASH as usize] = 9;
    p[k::PCT as usize] = 9;
    p[k::PLUS as usize] = 8;
    p[k::MINUS as usize] = 8;
    p[k::SHL as usize] = 7;
    p[k::SHR as usize] = 7;
    p[k::AND as usize] = 6;
    p[k::XOR as usize] = 5;
    p[k::OR as usize] = 4;
    let mut i = k::EQEQ;
    while i <= k::GE {
        p[i as usize] = 3;
        i += 1;
    }
    p[k::ANDAND as usize] = 2;
    p[k::OROR as usize] = 1;
    p
};

/// Runs `f` with an `Fx` that this thread keeps for such questions, of which there are thousands: a new one means to
/// clear 32 KB and to get memory for a table of all symbols. Those that read bodies (`body`) are kept apart. After an
/// error it is not used again.
pub fn with_kept<R>(g: &G, body: bool, f: impl FnOnce(&mut Fx<'static>) -> R) -> R {
    thread_local! {
        static KEPT: [std::cell::RefCell<Vec<Box<Fx<'static>>>>; 2] = const {
            [const { std::cell::RefCell::new(vec![]) }; 2]
        };
    }
    let g: &'static G = g.forever();
    // In a project a thread reads for one crate after the other: it keeps those for a few.
    const FEW: usize = 6;
    let mut fx = KEPT
        .with(|k| {
            let mut l = k[body as usize].borrow_mut();
            let at = l.iter().rposition(|f| std::ptr::eq(f.g, g))?;
            Some(l.remove(at))
        })
        .filter(|f| f.has_all_names())
        .unwrap_or_else(|| Box::new(Fx::new(g)));
    if g.body_order == crate::bodies::Order::Alone {
        fx.anew();
    }
    let r = f(&mut fx);
    fx.put_aside();
    let old = KEPT.with(|k| {
        let mut l = k[body as usize].borrow_mut();
        l.push(fx);
        (l.len() > FEW).then(|| l.remove(0))
    });
    drop(old);
    r
}
/// How many there were: `SUBT=1` shows it, for tests/threads.py.
pub static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// See `Fx::other_body`.
type About = (Vec<(Ref, Ty, u32)>, Vec<(Ref, u32, u32)>, Vec<(Ref, u32, Ty, u32)>, Vec<(u32, Ref)>, Vec<(Ref, Ty)>);
/// A number for each symbol, with room for more. Memory of the system is 0 already, and only the pages with names that
/// occur are touched.
struct Scope {
    l: std::mem::ManuallyDrop<Vec<u32>>,
    /// Bytes that are lent, if this is for a project, where names come all the time.
    lent: usize,
}
impl Scope {
    fn new(n: usize) -> Scope {
        let (l, lent) = if crate::project::on() {
            let room = (n + (1 << 20)).next_power_of_two();
            let p = crate::util::lend(room * 4) as *mut u32;
            (unsafe { Vec::from_raw_parts(p, n, room) }, room * 4)
        } else {
            // Room for `own_sym`: the first push would copy all of it.
            let mut v = vec![0; n + (1 << 13)];
            v.truncate(n);
            (v, 0)
        };
        Scope { l: std::mem::ManuallyDrop::new(l), lent }
    }
}
impl Drop for Fx<'_> {
    /// Each change of `scope` is noted in `undo`: taken back, all of it is 0.
    fn drop(&mut self) {
        if self.scope.lent != 0 {
            for (sym, old) in std::mem::take(&mut self.undo).into_iter().rev() {
                if let Some(x) = self.scope.get_mut(sym as usize) {
                    *x = old;
                }
            }
            if self.g.watched {
                assert!(self.scope.iter().all(|x| *x == 0), "a name is left in `Fx::scope`");
            }
            crate::util::hand_back_clean(self.scope.l.as_mut_ptr() as *mut u8, self.scope.lent);
        }
    }
}
impl std::ops::Deref for Scope {
    type Target = Vec<u32>;
    #[inline(always)]
    fn deref(&self) -> &Vec<u32> {
        &self.l
    }
}
impl std::ops::DerefMut for Scope {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Vec<u32> {
        &mut self.l
    }
}
impl<'g> Fx<'g> {
    /// Have no names come since it was made, with an edit?
    pub fn has_all_names(&self) -> bool {
        self.g.win.no == 0 || self.names == self.g.nsym.peek()
    }
    pub fn new(g: &'g G) -> Self {
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Fx {
            g,
            one_way: None,
            names: g.nsym.peek(),
            opat: Written::NOWHERE,
            huge: false,
            own_adt: None,
            tl_on: false,
            marking: false,
            nominal_ty: false,
            exact: false,
            slo: Default::default(),
            trees: Default::default(),
            moving: vec![],
            tl: Default::default(),
            readers: vec![],
            bound_at: 0,
            lents: vec![],
            named: vec![],
            cheads: vec![],
            cut: (0, NOREF),
            low: crate::par::low(0),
            tail: 0,
            branch: (0, 0),
            p: 0,
            st: 0,
            last_text: (NOREF, 0),
            macs: !g.side.is_null(),
            sited: if g.mac.decls.peek() { crate::load::X0 } else { NONE },
            home: NONE,
            up: Default::default(),
            x: Box::new(X::new(g)),
            hy: Default::default(),
            module: 0,
            self_ty: Ty::NONE,
            b: Body::default(),
            ret: t::UNIT,
            lt: Default::default(),
            ltps: Default::default(),
            kept: vec![],
            ltl: vec![],
            vars: vec![],
            scope: Scope::new(g.nsym.peek() + 1),
            undo: vec![],
            pls: vec![],
            loopstack: vec![],
            cx: vec![],
            args: vec![],
            cur: None,
            asked: Default::default(),
            binat: 0,
            binops: vec![],
            untold: vec![],
            casts: vec![],
            castv: vec![],
            fatv: vec![],
            movev: vec![],
            rems: (vec![], false),
            trial: false,
            wide: false,
            cread: false,
            unsz: false,
            thunk: false,
            relaxes: false,
            openp: 0,
            reached: [(0, t::UNIT, None); 16],
            mrlx: None,
            pk: false,
            jl: vec![(0, 0)],
            astuple: false,
            gone: 0,
            elem1: 0,
            none: false,
            listed: 0,
            unal: vec![],
            argof: Def::NONE,
            argat: 0,
            argin: (Def::NONE, 0),
            kpath: (0, 0),
            reps: vec![],
            anys: vec![],
            numeq: vec![],
            bad: t::UNIT,
            gat: 0,
            cargs: false,
            impls: 0,
            hid: vec![],
            hidt: vec![],
            hiding: false,
            bare: false,
            hides: false,
            unlike: vec![],
            defs: vec![],
            known: vec![],
            stands: Stands::Result,
            alw: None,
            aldyn: vec![],
            opqs: false,
            chain: (FCLONE, Maybe::NONE),
            held: vec![],
            unheld: Default::default(),
            apb: vec![],
            iconsts: vec![],
            early: vec![],
            roots: vec![],
            cpin: vec![],
            cmut: false,
            marks: vec![],
            temps: vec![],
            cold: NONE,
            pn: vec![],
            pfi: 0,
            chk: vec![],
            eqp: NONE,
            uns: false,
            lnt: None,
            sures: vec![],
            odds: vec![],
            anylf: false,
            stars: vec![],
            refcasts: vec![],
            nulls: vec![],
            smut: 0,
            raws: vec![],
            ub: g.ub,
            theirs: (NONE, false, false),
            fmt: 0,
            fmtm: 0,
            good: vec![],
            rawp: NONE,
            uasg: 0,
            ltat: 0,
            lits: vec![],
            neg: NONE,
            own: None,
            owna: t::UNIT,
            inbody: false,
            holes: false,
            trown: None,
            kb: (0, 0),
            pl: 0,
            wh: 0,
            granting: false,
            supq: 0,
            scand: 0,
            dfl: (0, 0),
            cparq: vec![],
            spec: false,
            coh: false,
            missed: 0,
            projd: 0,
            projs: Default::default(),
            projt: 0,
            projp: false,
            derefs: (0, 0),
            goals: vec![],
            proofs: vec![],
            waits: 0,
            bhd: 0,
            loose: (0, vec![]),
            behind: 0,
            base_of: (0, E::new(Ty::NONE, Unit)),
            telling: false,
            calls_told: vec![],
            results: vec![],
            given_types: vec![],
            let_types: vec![],
            given_up: vec![],
            taken: None,
            right_operand: None,
            origins: vec![],
            watching: false,
            within: None,
            leaning: std::collections::HashMap::new(),
            seenp: vec![],
            unasked: vec![],
            implying: false,
            nest: 0,
            said: false,
            saids: vec![],
            binds: vec![],
            implied: vec![],
            sized: false,
            rlx: 0,
            foreign: false,
            head_rlx: 0,
            asker: None,
            pointed_at: Default::default(),
            need_size: vec![],
            own_rlx: (None, 0),
            rlx_read: Default::default(),
            rlx_impl: (0, 0),
            szd: 0,
            lf: 0,
            forever: false,
            gener: false,
            ghost: false,
            used: false,
            halfo: false,
            half_or: 0,
            stop: 0,
            ufld: (0, vec![]),
            whole: false,
            unsure: false,
            prom: false,
            repeats: false,
            over: false,
            coro: NO_CORO,
            aout: Ty::NONE,
            is_coro: false,
            lend_ok: false,
            pt: t::UNIT,
            mutp: 0,
            lent_star: 0,
            block_start: 0,
            last_call: 0,
            last_side: 0,
            dead: false,
            div: false,
            nostruct: false,
            safe: false,
            need_safe: false,
            hints: vec![],
            tried: vec![],
            assigned_value: 0,
            never: NONE,
            risk: (std::cell::Cell::new(NONE), Default::default()),
            mwant: Ty::NONE,
            counted: (0, 0),
            hinted: 0,
            guess: false,
            strict: false,
            opens: vec![],
            asms: vec![],
            alt_lo: usize::MAX,
            again: vec![],
            choosing: false,
            choice: vec![],
            chosen: 0,
            ends: vec![],
            ln: 0,
            cmode: false,
            kclo: false,
            inner: false,
            kctx: false,
            wrong_move: Default::default(),
            others: vec![],
            parts: None,
            puts_off: PutsOff::Nothing,
            deferred: false,
            tycache: vec![std::cell::Cell::new((Tk::Prim, t::UNIT)); 768],
            ncache: vec![std::cell::Cell::new((0, [Def::NONE; 2])); 1 << NCB],
            tagc: NOTAG,
            bind_base: 0,
            arm: false,
            lent: vec![],
            negs: vec![],
            ptr_casts: vec![],
            dyns: vec![],
            wides: vec![],
            wat: 0,
            wnext: NONE,
            whalf: (NOREF, 0, 0, 0),
            narrow: vec![],
            rewide: false,
            late: vec![],
            incl: false,
            vbase: 0,
            fast: 0,
            notes: Default::default(),
            scratch: Default::default(),
            npool: vec![],
            dr: false,
            bdr: false,
            unw: false,
            d: Default::default(),
            pclos: vec![],
            pool: vec![],
            later: vec![],
            trans: vec![],
            named_values: vec![],
            unsized_values: vec![],
            simds: vec![],
            divs: vec![],
            trying: false,
            noted: vec![],
            noting: 0,
            cinit: Unit,
            psc: vec![],
            half: false,
            pty: Ty::NONE,
            targs: vec![],
            rdst: ND,
            given_item: None,
            gret: NOREF,
            opent: Default::default(),
            polls: false,
            env: vec![],
            pending: vec![],
            fuel: 0,
            plain: false,
            tq: vec![],
            sigb: vec![],
            sigf: vec![],
        }
    }
    #[inline]
    fn cached(&self, owner: impl Into<Owner>, sym: u32, ns: usize, f: impl FnOnce() -> Def) -> Def {
        let key = owner.into().key(sym);
        let c = &self.ncache[(key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - NCB)) as usize];
        let (ck, mut v) = c.get();
        if ck == key {
            if v[ns].is_some() {
                return v[ns];
            }
        } else {
            v = [Def::NONE; 2];
        }
        let r = f();
        if r.is_some() {
            v[ns] = r;
            c.set((key, v));
        }
        r
    }
    #[inline]
    fn lookup(&self, m: u32, sym: u32, ns: usize) -> Def {
        self.cached(m, sym, ns, || {
            let r = self.g.lookup(m, sym, ns);
            self.one(m, sym, ns, r);
            r
        })
    }
    #[inline]
    fn scoped(&self, m: u32, sym: u32, ns: usize) -> Def {
        let r = self.lookup(m, sym, ns);
        if r.is_some() {
            return r;
        }
        self.around(m, sym, ns)
    }
    /// `scoped` for what is not in the module itself.
    #[inline(never)]
    fn around(&self, mut m: u32, sym: u32, ns: usize) -> Def {
        while self.g.modules[m as usize].block {
            m = self.g.modules[m as usize].parent;
            let r = self.lookup(m, sym, ns);
            if r.is_some() {
                return r;
            }
        }
        if ns == 0 && self.g.others.peek() {
            let r = self.g.other_crate(m, sym);
            if r.is_some() {
                return r;
            }
        }
        if self.g.prel.peek() == 0 {
            return Def::NONE;
        }
        // The one of std is globs of globs.
        let p = self.g.prel_in(m);
        if p == NONE {
            Def::NONE
        } else {
            self.cached(p, sym, ns, || self.g.lookup(p, sym, ns))
        }
    }
    /// `r` is what `sym` was found to be in module `m`: fails if globs also give something else.
    fn one(&self, m: u32, sym: u32, ns: usize, r: Def) {
        if r.is_some() && self.g.modules[m as usize].globs != 0 && sym < SCOPE && self.g.clash(m, sym, ns) {
            fail(self.p.max(1) - 1, format!("`{}` is ambiguous", self.g.name(sym)));
        }
    }
    /// Associated item or variant `sym` of a nominal type.
    #[inline]
    fn assoc(&self, ty: Ty, sym: u32) -> Def {
        self.cached(Owner::of_type(ty), sym, 1, || self.g.names.get(Owner::of_type(ty), sym).val)
    }
    fn member(&self, x: Def, sym: u32, ns: usize) -> Def {
        let r = match dk(x) {
            d::MOD => match self.inside_of(di(x) as u32, sym, ns) {
                Ok(r) => r,
                Err(_) => self.private_in(di(x) as u32, sym, ns, self.p - 1),
            },
            d::TYPE => self.assoc(x.ty(), sym),
            _ => Def::NONE,
        };
        if self.of_older(x) {
            self.using(r, self.p - 1);
        }
        r
    }
    /// Is `x` a module or a type of a library? What else a path goes through has only items of its own, or imports,
    /// which were looked at.
    #[inline]
    fn of_older(&self, x: Def) -> bool {
        match dk(x) {
            d::MOD => (di(x) as u32) < self.g.staged.peek(),
            d::TYPE => self.g.older_type(x.ty()),
            // A trait, for example: `using` asks whether the item itself is.
            _ => true,
        }
    }
    /// Rejects the use at `tk` of `x` if that is an item of a library that needs a feature.
    #[cold]
    #[inline(never)]
    fn using(&self, x: Def, tk: u32) {
        if (dk(x) != d::FN || self.newfn(FnId::of(x)))
            && crate::collect::older(self.g, x)
            && !self.g.in_lib(self.module)
        {
            self.using1(x, tk);
        }
    }
    /// The answer to `ask` about the item `x`, which is asked for once: `cached` with 1 for no and 2 for yes. `what`
    /// is `NEWITEM`, `NEWCONST` or `UNSTABLE`.
    #[inline]
    fn asked_once(&self, x: u32, what: u32, ask: impl FnOnce() -> bool) -> bool {
        self.cached(x, what, 0, || Def::of_bits(1 + ask() as u32)) == Def::of_bits(2)
    }
    #[inline]
    fn newfn(&self, f: FnId) -> bool {
        self.g.fns[f].inl & crate::collect::NEWFN != 0
    }
    #[inline(never)]
    fn using1(&self, x: Def, tk: u32) {
        if self.asked_once(x.bits(), NEWITEM, || crate::collect::unstable_item(self.g, x, self.p)) {
            crate::collect::stable(self.g, x, tk);
        }
    }
    /// Name `sym` in module `m`; an error if it cannot be seen from here.
    #[inline]
    fn inside_of(&self, m: u32, sym: u32, ns: usize) -> Result<Def, ()> {
        // All of a module around this one can be seen.
        if self.g.sees(m, self.module) {
            return Ok(self.lookup(m, sym, ns));
        }
        // Not in what is cached: core's own fns may be read here before.
        if m == self.g.intrm.peek() && !self.of_lib() {
            self.g.by_accident(m, sym, self.p.max(1) - 1);
        }
        if m == self.g.intrm.peek()
            && !self.of_lib()
            && self.g.gated(m, sym)
            && self.g.lookup_vis(m, sym, ns, self.module).0.is_some()
        {
            fail(
                self.p.max(1) - 1,
                format!("use of unstable library feature `core_intrinsics`: `{}`", self.g.name(sym)),
            );
        }
        // Under a key of its own is what every module can see.
        let mut v = 0;
        let r = self.cached(m | FAR, sym, ns, || {
            let r;
            (r, v) = self.g.lookup_vis(m, sym, ns, self.module);
            self.one(m, sym, ns, r);
            if self.g.open(v) {
                r
            } else {
                Def::NONE
            }
        });
        if self.g.open(v) {
            return Ok(r);
        }
        if self.g.sees(v, self.module) {
            Ok(self.g.lookup_vis(m, sym, ns, self.module).0)
        } else {
            Err(())
        }
    }
    #[cold]
    fn private(&self, x: Def, sym: u32, tk: u32) -> ! {
        crate::wording::private_item(self.g, x, sym, tk).raise()
    }
    /// The same for what `sym` is in module `m`.
    #[cold]
    fn private_in(&self, m: u32, sym: u32, ns: usize, tk: u32) -> ! {
        let x = self.g.lookup(m, sym, ns);
        crate::wording::private(self.g, m, sym, x, tk).raise()
    }
    /// May this module use the associated item `x` of a type?
    fn usable(&self, x: Def) -> bool {
        self.g.sees(
            match dk(x) {
                d::FN => self.g.fns[FnId::of(x)].vis,
                d::CONST => self.g.consts[ConstId::of(x)].vis,
                _ => 0,
            } & !LEAK,
            self.module,
        )
    }
    /// Rejects a use of `t` if a type in it cannot be seen from here.
    #[inline]
    fn see_ty(&self, t: Ty, tk: u32) {
        if let Some(a) = self.g.hidden(t, self.module) {
            self.hidden_ty(a, tk)
        }
    }
    #[cold]
    fn hidden_ty(&self, a: &Adt, tk: u32) -> ! {
        fail(tk, format!("type `{}` is private", self.g.tyname(a.ty)))
    }
    /// The same for argument `t` of the generic call `c`, which only inference may have given.
    #[cold]
    fn see_arg(&self, t: Ty, c: &(CallableBits, u32, u32)) {
        // Bodies of the library may be read again, in the terms of another image, and what the compiler makes is in no
        // module.
        if !self.g.own(self.p) || self.p < 2 || self.cur.is_some_and(|f| self.g.fns[f].derived()) {
            return;
        }
        let Some(a) = self.g.hidden(t, self.module) else { return };
        let i = self.b.gcalls.iter().position(|x| x == c).unwrap() as u32 | GENF;
        let at = self
            .b
            .insts
            .iter()
            .position(|x| matches!(x.op, op::CALL | op::CALLG) && x.a == i)
            .and_then(|i| self.b.at.iter().find(|a| a.i == i as u32));
        self.hidden_ty(a, at.map_or(self.p.saturating_sub(1), |a| a.tok))
    }
    /// The same for the signature of fn `f`, which has types that are visible in fewer places than itself.
    #[cold]
    fn see_sig(&self, f: FnId, tk: u32) {
        let f = &self.g.fns[f];
        for t in self.g.list(f.params) {
            self.see_ty(*t, tk);
        }
        self.see_ty(f.ret, tk);
    }
    /// Use of field `f`: is it private, or its type?
    #[inline]
    fn see_field(&self, f: &Field, tk: u32) {
        if !self.g.open(f.vis) && f.vis != self.module {
            self.see_field1(f, tk);
        }
    }
    #[cold]
    fn see_field1(&self, f: &Field, tk: u32) {
        if !self.sees_at(self.g.real(f.vis & !LEAK), tk) {
            let g = self.g;
            let name = if f.name < NKW {
                f.name.to_string()
            } else {
                g.name(f.name).to_string()
            };
            let mut adts = g.all(&g.adts).map(|i| &g.adts[i]);
            let of = adts.find(|a| g.fields.slice(a.f0 as usize, a.nf as usize).iter().any(|x| std::ptr::eq(x, f)));
            let of = of.map_or("type `_`".into(), |a| format!("{} `{}`", crate::wording::adt_kind(a), g.name(a.name)));
            fail(tk, format!("field `{name}` of {of} is private"));
        }
        self.see_ty(f.ty, tk);
    }
    /// The same for a field that a struct expression or pattern names: `rustc` looks at that after all bodies.
    #[inline]
    fn see_named(&self, f: &Field, tk: u32) {
        if !self.g.open(f.vis) && f.vis != self.module {
            if let Err(e) = guard(|| self.see_field1(f, tk)) {
                self.g.lasts.lock().unwrap().push(e);
            }
        }
    }
    /// The module around `x`, for `super`.
    fn up(&self, x: Def) -> Def {
        match self.g.up(x) {
            Def::NONE => fail(self.p - 1, "there are too many leading `super` keywords"),
            r => r,
        }
    }
    /// The last segment of a path in both namespaces. Of a value, the type of that name matters only before a `{`; most
    /// have none, which takes a search of all globs to find out.
    #[inline]
    fn both(&self, x: Def, sym: u32) -> P {
        // A private constructor does not matter before a `{`.
        let v = if dk(x) == d::MOD {
            match self.inside_of(di(x) as u32, sym, 1) {
                Ok(r) => {
                    if self.of_older(x) {
                        self.using(r, self.p - 1);
                    }
                    r
                }
                Err(_) => {
                    if self.t().kind() == k::LC {
                        Def::NONE
                    } else {
                        self.private_in(di(x) as u32, sym, 1, self.p - 1)
                    }
                }
            }
        } else {
            self.member(x, sym, 1)
        };
        let ty = match self.t().kind() {
            // `if name == names::A {`, with a type of that name that cannot be seen from here: the brace is that of the
            // block.
            k::LC if v.is_some() && dk(x) == d::MOD => self.inside_of(di(x) as u32, sym, 0).unwrap_or(Def::NONE),
            k::LC => self.member(x, sym, 0),
            _ if v.is_none() => self.member(x, sym, 0),
            _ => Def::NONE,
        };
        P::Def(ty, v)
    }
    /// Like `G::first`. Primitive names get their own keys: they would otherwise miss everywhere, every time.
    #[inline]
    fn first(&self, m: u32, sym: u32, ns: usize) -> Def {
        if sym < s::NPRE {
            if sym.wrapping_sub(s::F16) < 2 && ns == 0 {
                return self.odd_float(m, sym);
            }
            self.cached(m, sym | 1 << 30, ns, || self.g.first(m, sym, ns))
        } else {
            match self.scoped(m, sym, ns) {
                Def::NONE if ns == 0 => self.g.outside(m, sym),
                r => r,
            }
        }
    }
    fn intern(&self, k: Tk) -> Ty {
        let (a, b) = match k {
            Tk::Array(e, n) => (e, n.bits()),
            Tk::Slice(e) => (e, Len::END),
            _ => return self.g.intern(k),
        };
        let c = &self.tycache
            [(crate::util::mix(a.bits() as u64 | (b as u64) << 32, 0x9E37_79B9_7F4A_7C15) >> 7 & 255) as usize];
        if c.get().0 == k {
            return c.get().1;
        }
        let t = self.g.intern(k);
        c.set((k, t));
        t
    }
    fn intern_tuple(&self, l: &[Ty]) -> Ty {
        let mut h = l.len() as u64;
        for x in l {
            h = crate::util::mix(h ^ x.bits() as u64 ^ 0x5bd1, 0x9E37_79B9_7F4A_7C15);
        }
        let c = &self.tycache[256 + (h & 255) as usize];
        if let Tk::Tuple(a) = c.get().0 {
            if same(self.g.list(a), l) {
                return c.get().1;
            }
        }
        let t = self.g.intern_tuple(l);
        c.set((self.g.tys[t], t));
        t
    }
    fn intern_app(&self, d: AdtId, l: &[Ty]) -> Ty {
        let mut h = d.bits() as u64;
        for x in l {
            h = crate::util::mix(h ^ x.bits() as u64 ^ 0x5bd1, 0x9E37_79B9_7F4A_7C15);
        }
        let c = &self.tycache[512 + (h & 255) as usize];
        if let Tk::App(e, a) = c.get().0 {
            if e == d && same(self.g.list(a), l) {
                return c.get().1;
            }
        }
        let t = self.g.intern_app(d, l);
        c.set((self.g.tys[t], t));
        t
    }
    /// It is kept for later, perhaps until the end: what macros have made for it is looked at before that, for lints.
    pub fn put_aside(&mut self) {
        self.x.reset();
    }
    /// `reset` between signatures, most of which only read types.
    pub fn reset_sig(&mut self) {
        if self.b.insts.is_empty() && self.lt.is_empty() && self.vars.is_empty() && self.b.labels.len() == 1 {
            self.x.reset();
            self.psc.clear();
            self.half = false;
            self.halfo = false;
            if self.own.or(self.trown).is_some() || self.kb.1 | self.pl | self.wh != 0 {
                self.unscope();
            }
        } else {
            self.reset();
        }
    }
    /// Forgets all about traits; only if something of the kind was set since.
    #[cold]
    fn untrait(&mut self) {
        self.unscope();
        (self.used, self.spec, self.coh, self.missed, self.projd, self.scand) = (false, false, false, 0, 0, 0);
        self.env.clear();
        if !self.projs.is_empty() {
            self.projs.clear();
            (self.projt, self.projp) = (0, false);
        }
        self.saids.clear();
        self.seenp.clear();
        self.unasked.clear();
        self.goals.clear();
        self.proofs.clear();
        self.waits = 0;
        self.binds.clear();
        self.pending.clear();
        self.tq.clear();
    }
    /// What macros make is put in the same places in each body: a place that one remembered means nothing in the next.
    #[inline]
    fn forget_places(&mut self) {
        (self.gone, self.elem1, self.listed) = (0, 0, 0);
        (self.mutp, self.lent_star, self.half_or, self.uasg) = (0, 0, 0, 0);
        (self.tail, self.bound_at, self.binat, self.argat, self.behind) = (0, 0, 0, 0, 0);
        self.base_of.0 = 0;
        (self.rawp, self.neg, self.eqp) = (NONE, NONE, NONE);
        (self.kpath, self.counted, self.branch) = ((0, 0), (0, 0), (0, 0));
        (self.none, self.unsure, self.bhd) = (false, false, 0);
        (self.pfi, self.chosen, self.smut) = (0, 0, 0);
        self.last_text.0 = NOREF;
        self.wrong_move.take();
        self.others.clear();
    }
    fn unscope(&mut self) {
        (self.own, self.trown, self.kb, self.pl, self.wh, self.supq, self.gat) = (None, None, (0, 0), 0, 0, 0, 0);
    }
    pub fn reset(&mut self) {
        // Bodies of core may have used `d` before one of a crate that does not.
        let used = std::mem::replace(&mut self.bdr, self.g.mayd.peek());
        self.dr = self.bdr;
        self.unw = self.bdr && self.g.unwinds;
        self.derefs = (0, 0); // by places, which expansions in another body have as well
        self.held.clear();
        self.opqs = false;
        self.ufld = (0, vec![]);
        self.hid.clear();
        self.hidt.clear();
        if self.hides {
            (self.hides, self.hiding) = (false, false);
            self.defs.clear();
        }
        self.lents.clear();
        self.named.clear();
        self.temps.clear();
        self.calls_told.clear();
        self.named_values.clear();
        if self.tl_on {
            self.tl.clear();
        }
        self.sures.clear();
        self.st = 0; // what a fn that the compiler makes says must not depend on the one read before
        self.cur = None;
        self.head_rlx = 0;
        self.asked.get_mut().clear();
        self.casts.clear();
        self.unlike.clear();
        self.trans.clear();
        self.binops.clear();
        self.untold.clear();
        self.pn.clear();
        self.chk.clear();
        self.iconsts.clear();
        self.roots.clear();
        self.early.clear();
        self.cparq.clear();
        self.cmut = false;
        self.marks.clear();
        self.cold = NONE;
        self.foreign = self.g.feat(crate::mac::EXTTY);
        self.pk = self.g.packed.load(std::sync::atomic::Ordering::Relaxed);
        if self.pk {
            self.unal.clear();
        }
        self.d.el.0 = NOREF;
        if self.dr || used {
            self.reset_drops();
        }
        self.b.clear();
        self.jl.truncate(1);
        self.cut_lt(0);
        self.kept.clear();
        self.cut = (0, NOREF);
        self.ltl.clear();
        self.vars.clear();
        self.late.clear();
        self.loopstack.clear();
        self.cx.clear();
        self.args.clear();
        self.negs.clear();
        self.ptr_casts.clear();
        self.dyns.clear();
        self.lits.clear();
        self.narrow.clear();
        self.whalf.0 = NOREF;
        if !self.wides.is_empty() {
            self.first_wide();
        }
        self.uns = false;
        self.pop_scope(0);
        self.forget_places();
        if self.macs {
            self.reset_mac();
        }
        self.psc.clear();
        self.half = false;
        self.ltat = 0;
        self.targs.clear();
        self.pty = Ty::NONE;
        self.rdst = ND;
        self.gret = NOREF;
        self.opent.set(0);
        self.inbody = false;
        self.holes = false;
        self.gener = false;
        self.halfo = false;
        if self.used {
            self.untrait();
        }
        self.plain = false;
        self.arm = false;
        self.tried.clear();
        self.lent.clear();
        self.raws.clear();
        self.good.clear();
        self.reps.clear();
        self.anys.clear();
        self.numeq.clear();
        self.moving.clear();
        self.block_start = 0;
        self.last_call = 0;
        self.last_side = 0;
        (self.dead, self.ghost) = (false, false);
        self.div = false;
        self.nostruct = false;
        self.inner = false;
        self.need_safe = false;
        self.hints.clear();
        self.never = NONE;
        self.risk.0.set(NONE);
        self.mwant = Ty::NONE;
        self.hinted = 0;
        self.guess = false;
        self.asms.clear();
        self.alt_lo = usize::MAX;
        self.choosing = false;
        self.cmode = false;
        self.kctx = false;
        self.tagc = NOTAG;
        self.bind_base = 0;
        self.ub = self.g.ub;
        // Of an alias or a type that had an error or a closure in it.
        self.bad = t::UNIT;
        self.pclos.clear();
        if self.g.watched {
            self.at_rest();
        }
    }

    // ------------------------------------------------------------ tokens
    #[inline]
    fn t(&self) -> u32 {
        self.g.tok(self.p)
    }
    #[inline]
    fn peek(&self, n: u32) -> u32 {
        self.g.tok(self.p + n)
    }
    #[inline]
    fn eat(&mut self, t: u32) -> bool {
        let r = self.t() == t;
        self.p += r as u32;
        r
    }
    #[inline]
    fn want(&mut self, t: u32, what: &str) {
        if !self.eat(t) {
            self.err(format!("expected {what}"));
        }
    }
    #[cold]
    fn err(&self, m: impl Into<String>) -> ! {
        let m = m.into();
        // Behind a type parameter nothing can take these arguments.
        if self.t() == k::LT
            && m.starts_with("expected")
            && self.g.tok(self.p - 1).kind() == k::IDENT
            && self.psc.iter().any(|x| x.0 == self.g.tok(self.p - 1).payload())
        {
            fail(
                self.p + 1,
                if self.peek(2) == k::EQ {
                    "associated item constraints are not allowed here"
                } else {
                    "type arguments are not allowed on this type parameter"
                },
            );
        }
        fail(self.p, m)
    }
    #[cold]
    fn mismatched(&self, label: impl Into<String>) -> ! {
        mismatched(self.p, label)
    }
    /// Where body `f` was being read, else its name.
    #[cold]
    fn no_ident(&self) -> ! {
        if self.p > 0 && self.g.tok(self.p - 1) == k::PATH && self.t() == kw(s::CRATE) {
            self.err("global paths cannot start with `crate`");
        }
        self.err("expected identifier")
    }
    fn ident(&mut self) -> u32 {
        let t = self.t();
        if t.kind() != k::IDENT {
            self.no_ident();
        }
        self.p += 1;
        t.payload()
    }

    // ------------------------------------------------------------ inference
    fn newvar(&mut self, int: bool) -> Ty {
        // One of a trial goes again, and has the number of a later one.
        if self.lt.len() as u32 == self.wnext && !self.trying {
            return self.forced();
        }
        self.lt.push(if int { Lt::IntVar } else { Lt::Var });
        Ty::local(self.lt.len() as u32 - 1)
    }
    fn remod(&self, base: Ty, ms: u32) -> Ty {
        let mut b = base;
        if ms & 7 != 0 {
            b = self.ptr_to(b, ms & 7);
        }
        if ms >> 3 != 0 {
            b = self.ptr_to(b, ms >> 3);
        }
        b
    }
    /// `G::ptr_to`, also for local types.
    #[inline]
    fn ptr_to(&self, t: Ty, m: u32) -> Ty {
        if !t.is_local() || mods(t) >> 3 == 0 {
            self.g.ptr_to(t, m)
        } else {
            self.ptr_deep(t).with_pointer(m)
        }
    }
    #[cold]
    fn ptr_deep(&self, t: Ty) -> Ty {
        let mut l = self.ltps.borrow_mut();
        // The list may have been cut since.
        l.retain(|x| matches!(self.lt.get(x.local_number() as usize), Some(Lt::Ptr(_))));
        if let Some(x) = l
            .iter()
            .find(|x| matches!(self.lt[x.local_number() as usize], Lt::Ptr(u) if u == t))
        {
            return *x;
        }
        // SAFETY: no reference into the list is alive.
        let v = unsafe { &mut *self.lt.0.get() };
        v.push(Lt::Ptr(t));
        l.push(Ty::local(v.len() as u32 - 1));
        *l.last().unwrap()
    }
    /// `G::deref`, also for local types.
    #[inline]
    fn der(&self, t: Ty) -> (u32, Ty) {
        if t.is_local() && mods(t) >> 3 == 0 {
            if let Lt::Ptr(i) = self.lt[t.local_number() as usize] {
                return (mods(t), i);
            }
        }
        self.g.deref(t)
    }
    /// Follows variable links at the head of the type.
    #[inline]
    pub(crate) fn sh(&self, mut t: Ty) -> Ty {
        while t.is_local() && t != Ty::NONE {
            match self.lt[t.local_number() as usize] {
                Lt::Link(u) => t = if mods(t) == 0 { u } else { self.remod(u, mods(t)) },
                _ => break,
            }
        }
        t
    }
    /// Fully resolved form: global if everything inside is known, otherwise as resolved as possible.
    #[inline]
    pub(crate) fn norm(&self, t: Ty, dflt: bool) -> Ty {
        if !t.is_local() {
            t
        } else {
            self.norm_local(t, dflt)
        }
    }
    fn norm_local(&self, t: Ty, dflt: bool) -> Ty {
        let t = self.sh(t);
        if !t.is_local() || t == Ty::NONE {
            return t;
        }
        let r = match self.lt[t.local_number() as usize] {
            Lt::IntVar if dflt => t::I32,
            Lt::FloatVar if dflt => t::F64,
            Lt::Ptr(e) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                e
            }
            Lt::Array(e, n) => {
                let (e, n) = (self.norm(e, dflt), self.ln(n));
                if e.is_local() || Self::ln_open(n) {
                    return t;
                }
                self.intern(Tk::Array(e, n))
            }
            Lt::Slice(e) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::Slice(e))
            }
            Lt::FnDef(f, e) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::FnDef(f, e))
            }
            Lt::FnPtr(e, m) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::FnPtr(e, self.mark_now(t, e, m, NONE)))
            }
            Lt::Dyn(d, e, m) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::Dyn(d, e, self.mark_now(t, e, m, d)))
            }
            Lt::Opq(i, e) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::Proj(i, e))
            }
            Lt::App(d, a) => {
                let mut l = Few::new();
                for x in self.telems(a) {
                    let x = self.norm(x, dflt);
                    if x.is_local() {
                        return t;
                    }
                    l.push(x);
                }
                self.intern_app(d, &l)
            }
            Lt::Tuple(a) => {
                let mut l = Few::new();
                for x in self.telems(a) {
                    let x = self.norm(x, dflt);
                    if x.is_local() {
                        return t;
                    }
                    l.push(x);
                }
                self.intern_tuple(&l)
            }
            _ => return t,
        };
        self.remod(r, mods(t))
    }
    fn deref_ty(&self, t: Ty) -> (u32, Ty) {
        let t = self.sh(t);
        if mods(t) == 0 {
            return (0, t);
        }
        let (k, i) = self.der(t);
        (k, self.sh(i))
    }
    fn unify(&mut self, a: Ty, b: Ty) -> bool {
        let (a, b) = (self.sh(a), self.sh(b));
        if a == b {
            return true;
        }
        if self.hides {
            if let Some(r) = self.own_opaque(a, b) {
                return r;
            }
        }
        if !Ty::any_local([a, b]) {
            return !a.is_prim() && !b.is_prim() && !self.exact && self.g.but_marks(a, b);
        }
        if mods(a) != 0 && mods(b) != 0 {
            let (ka, ia) = self.der(a);
            let (kb, ib) = self.der(b);
            return ka == kb && self.unify(ia, ib);
        }
        let var = |s: &Self, x: Ty| {
            if x.is_local() && mods(x) == 0 {
                match s.lt[x.local_number() as usize] {
                    Lt::IntVar => 1,
                    Lt::Var => 2,
                    Lt::FloatVar => 3,
                    _ => 0,
                }
            } else {
                0
            }
        };
        let (va, vb) = (var(self, a), var(self, b));
        // The newer variable leads to the older one. The other way round the type of a `match` with a thousand arms,
        // each a number of its own, would be behind a thousand variables.
        let (a, b) = if va != 0 && va == vb && a < b { (b, a) } else { (a, b) };
        // A type cannot hold itself.
        if (va == 2 && vb == 0 && b.is_local() && self.occurs(a, b))
            || (vb == 2 && va == 0 && a.is_local() && self.occurs(b, a))
        {
            return false;
        }
        if (is_odd(b) || !self.narrow.is_empty()) && va != 0 {
            self.relink(a, b, va);
        }
        if va == 2 || (va == 1 && (vb == 1 || is_int(b))) || (va == 3 && (vb == 3 || is_float(b))) {
            self.link(a, b);
            return true;
        }
        if (is_odd(a) || !self.narrow.is_empty()) && vb != 0 {
            self.relink(b, a, vb);
        }
        if vb == 2 || (vb == 1 && is_int(a)) || (vb == 3 && is_float(a)) {
            self.link(b, a);
            return true;
        }
        if va | vb != 0 || mods(a) != 0 || mods(b) != 0 {
            return false;
        }
        match (self.lk(a), self.lk(b)) {
            (Lt::Array(x, n), Lt::Array(y, m)) => self.same_len(n, m) && self.unify(x, y),
            (Lt::Slice(x), Lt::Slice(y)) => self.unify(x, y),
            (Lt::FnPtr(x, m), Lt::FnPtr(y, n)) => {
                (m == n || !self.exact || self.marks_agree((a, x, m), (b, y, n))) && self.unify(x, y)
            }
            (Lt::FnDef(f, x), Lt::FnDef(g, y)) => f == g && self.unify(x, y),
            (Lt::Opq(f, x), Lt::Opq(g, y)) => f == g && self.unify(x, y),
            (Lt::Dyn(f, x, _), Lt::Dyn(g, y, _)) => f == g && self.unify(x, y),
            (Lt::App(d, x), Lt::App(e, y)) => {
                d == e
                    && (0..x.len()).all(|i| {
                        let (p, q) = (self.telem(x, i), self.telem(y, i));
                        self.unify(p, q)
                    })
            }
            (Lt::Tuple(x), Lt::Tuple(y)) => {
                x.len() == y.len()
                    && (0..x.len()).all(|i| {
                        let (p, q) = (self.telem(x, i), self.telem(y, i));
                        self.unify(p, q)
                    })
            }
            _ => false,
        }
    }
    /// Is variable `v` within `t`?
    fn occurs(&self, v: Ty, t: Ty) -> bool {
        let mut t = self.sh(t);
        while mods(t) != 0 {
            t = self.deref_ty(t).1;
        }
        if !t.is_local() || t == Ty::NONE {
            return false;
        }
        match self.lk(t) {
            Lt::Array(e, _) | Lt::Slice(e) | Lt::FnDef(_, e) | Lt::FnPtr(e, _) | Lt::Opq(_, e) | Lt::Dyn(_, e, _) => {
                self.occurs(v, e)
            }
            Lt::App(_, s) | Lt::Tuple(s) => self.telems(s).any(|x| self.occurs(v, x)),
            _ => t == v,
        }
    }
    #[inline]
    fn telem(&self, l: Elems, i: u32) -> Ty {
        debug_assert!(i < l.len());
        match l.as_own() {
            Some(start) => self.ltl[(start + i) as usize],
            None => self.g.tylist[(l.start + i) as usize],
        }
    }
    /// All of them.
    fn telems(&self, l: Elems) -> impl Iterator<Item = Ty> + '_ {
        (0..l.len()).map(move |i| self.telem(l, i))
    }
    /// Structural view of a (head-resolved, non-pointer) type.
    fn lk(&self, t: Ty) -> Lt {
        if t.is_local() {
            return match self.lt[t.local_number() as usize] {
                Lt::Array(e, n) if n.ty().is_some() => Lt::Array(e, self.ln(n)),
                l => l,
            };
        }
        match self.g.tys[t] {
            Tk::Array(e, n) => Lt::Array(e, n),
            Tk::Tuple(a) => Lt::Tuple(Elems::of(a)),
            Tk::Slice(e) => Lt::Slice(e),
            Tk::App(d, a) => Lt::App(d, Elems::of(a)),
            Tk::FnDef(f, e) => Lt::FnDef(f, e),
            Tk::FnPtr(e, m) => Lt::FnPtr(e, m),
            Tk::Dyn(d, e, m) => Lt::Dyn(d, e, m),
            Tk::Proj(i, e) if self.g.opaque(i) || self.g.atys[i].np != 0 => Lt::Opq(i, e),
            _ => Lt::Link(t),
        }
    }
    /// Fully known and free of generic parameters, so its layout can be computed now.
    #[inline]
    pub(crate) fn conc(&self, t: Ty) -> bool {
        !t.is_local() && self.g.plain(t)
    }
    pub(super) fn is_var(&self, t: Ty) -> bool {
        let t = self.sh(t);
        t != Ty::NONE && t.is_local() && mods(t) == 0 && matches!(self.lt[t.local_number() as usize], Lt::Var)
    }
    /// A bare generic parameter: a value whose register class only the instance knows. Kept in memory.
    /// So is an associated type of one.
    fn is_param(&self, t: Ty) -> bool {
        let t = self.sh(t);
        t.is_param()
            || t.is_row() && self.g.hasj(t) && matches!(self.g.itself(t), Some(Tk::Proj(..)))
            || t.is_local()
                && mods(t) == 0
                && t != Ty::NONE
                && matches!(self.lt[t.local_number() as usize], Lt::Opq(..))
    }
    /// The register class of a value of this type is not known yet: a parameter, or a variable that a later statement
    /// may fix. Such values live in memory. Reading one after its type became known loads it (`pre`).
    #[inline]
    fn is_open(&self, t: Ty) -> bool {
        (t.is_local() || self.gener) && (self.is_param(t) || self.is_var(t) || self.gener && self.is_open_ptr(t))
    }
    /// As what a value travels whose class is `Agg`: `t` if by address, `NONE` if the instance says that. `G::inner`
    /// with what is known here.
    fn moves(&self, t: Ty) -> Ty {
        if self.is_open(t) {
            return Ty::NONE;
        }
        let t = self.sh(t);
        let a = if mods(t) != 0 || t.is_prim() {
            return t;
        } else if t.is_local() {
            let Lt::App(a, ..) = self.lt[t.local_number() as usize] else {
                return t;
            };
            a
        } else {
            let (Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..)) = self.g.tys[t] else {
                return t;
            };
            a
        };
        if self.g.adts[a].thin == Thin::No || !t.is_local() && self.g.own_inner(t) {
            return t;
        }
        // It may be known by now.
        let t1 = if t.is_local() { self.norm(t, false) } else { t };
        if t1.is_local() || !self.g.plain(t1) {
            return Ty::NONE;
        }
        let a = self.g.inner(t1);
        if self.g.by_addr(a) {
            t
        } else {
            a
        }
    }
    /// Does it travel in another way than by address, or may it?
    #[inline]
    fn regs(&self, t: Ty) -> bool {
        self.moves(t) != self.sh(t)
    }
    fn is_fat(&self, t: Ty) -> bool {
        if !t.is_local() {
            return self.g.is_fat(t);
        }
        if mods(t) >> 3 != 0 {
            return false;
        }
        let b = self.sh(t.base());
        mods(b) == 0 && self.no_len(b)
    }
    /// Is the pointee `b` something without a size? What it is may be found later: see `late_var`.
    fn no_len(&self, b: Ty) -> bool {
        if !b.is_local() {
            return self.g.no_size(b);
        }
        match self.lt[b.local_number() as usize] {
            Lt::Slice(_) | Lt::Dyn(..) => true,
            Lt::Var => self.late_var(b.local_number(), false),
            // Its arguments are not known yet, and it may be one of these.
            Lt::Opq(it, _) if self.g.may_lack_opaque(it) => self.late_var(b.local_number(), false),
            Lt::App(d, ..) if self.g.adts[d].tail != t::UNIT => {
                let e = self.end_var(b);
                mods(e) == 0 && e != t::UNIT && (!e.is_local() && self.g.no_size(e) || e.is_local() && self.no_len(e))
            }
            _ => false,
        }
    }
    /// Are pointers to what variable `v` will stand for fat, or (`open`) of open class? The first reading of a body
    /// says no, see `late_fat`.
    #[cold]
    fn late_var(&self, v: u32, open: bool) -> bool {
        let mut l = self.asked.borrow_mut();
        if l.last() != Some(&(v, false)) {
            l.push((v, false));
        }
        self.fatv.contains(&(v, open))
    }
    /// Does a closure that uses up a value of type `t`, not known enough yet to tell, move it? The first reading of a
    /// body says no, see `late_fat`.
    #[cold]
    pub(super) fn late_move(&self, t: Ty) -> bool {
        let t = self.sh(t).local_number();
        self.asked.borrow_mut().push((t, true));
        self.movev.contains(&t)
    }
    /// Is it a pointer that is thin or fat by instance?
    #[inline]
    pub(crate) fn is_open_ptr(&self, t: Ty) -> bool {
        self.wide && self.open_ptr(t)
    }
    #[inline(never)]
    fn open_ptr(&self, t: Ty) -> bool {
        let t = self.sh(t);
        if mods(t) == 0 || mods(t) >> 3 != 0 {
            return false;
        }
        let b = self.sh(t.base());
        if mods(b) != 0 {
            return false;
        }
        self.open_base(b)
    }
    /// May the pointee `b` have no size in an instance of this second body?
    fn open_base(&self, b: Ty) -> bool {
        if mods(b) != 0 {
            return false;
        }
        if b.is_local() {
            return match self.lt[b.local_number() as usize] {
                Lt::Var => self.late_var(b.local_number(), true),
                Lt::Opq(it, _) if self.g.may_lack_opaque(it) => self.late_var(b.local_number(), true),
                Lt::App(..) => {
                    let e = self.end_var(b);
                    e != t::UNIT && mods(e) == 0 && self.open_base(e)
                }
                _ => false,
            };
        }
        if b.is_param() {
            return b.param_number() < 64 && self.openp >> b.param_number() & 1 != 0;
        }
        if !b.is_prim() && self.g.tail(b) == OPEN_TAIL {
            return self.open_base(self.g.tail_type(b));
        }
        self.g.open_proj(b)
    }
    /// Does `t`, if it is known, end in one of the parameters in `rlx`?
    #[cold]
    fn open_in(&self, mut t: Ty, rlx: u64) -> bool {
        while t != Ty::NONE && mods(t) == 0 && !t.is_local() && !t.is_prim() && self.g.tail(t) == OPEN_TAIL {
            t = self.g.tail_type(t);
        }
        t.param_number() < 64 && rlx >> t.param_number() & 1 != 0
    }
    /// May `t` have no size in an instance of this body?
    pub(super) fn may_open(&self, t: Ty) -> bool {
        let mut t = self.sh(t);
        if t.is_local() {
            t = self.end_var(t);
        }
        while mods(t) == 0 && !t.is_local() && !t.is_prim() && self.g.tail(t) == OPEN_TAIL {
            t = self.g.tail_type(t);
        }
        let is_relaxed = |i: u32| {
            let relaxed = if self.cur.is_none() {
                self.head_rlx
            } else {
                self.relaxed_of(self.cur.unwrap())
            };
            relaxed >> i & 1 != 0
        };
        let param = t.param_number();
        param < 64 && is_relaxed(param) || self.g.open_proj(t)
    }
    /// What the type `t`, an applied struct with parts not known yet, ends in, or `()`.
    #[cold]
    fn end_var(&self, mut t: Ty) -> Ty {
        loop {
            if mods(t) != 0 {
                return t::UNIT;
            }
            match self.lk(t) {
                Lt::App(d, s) if t.is_local() => match self.g.adts[d].tail {
                    t::UNIT => return t::UNIT,
                    x if x.is_param() => t = self.sh(self.telem(s, x.param_number())),
                    x if x == t::STR || matches!(self.g.itself(x), Some(Tk::Slice(_))) => return t::STR,
                    // An associated type of what is not known.
                    _ => return t::UNIT,
                },
                Lt::Slice(_) => return t::STR,
                _ => return t,
            }
        }
    }
    /// Notes a pointer that the first body takes for thin and that may be fat by instance, though no type argument
    /// shows it.
    #[cold]
    #[inline(never)]
    fn note_open(&self, t: Ty) {
        let b = self.g.deref(t).1;
        if !self.wide && mods(b) == 0 && (self.g.open_proj(b) || !b.is_prim() && self.g.tail(b) == OPEN_TAIL) {
            let mut l = self.b.open.borrow_mut();
            if !l.contains(&b) {
                l.push(b);
            }
        }
    }
    /// The pointer `e` of open class, from its two words. An instance in which it is thin takes the first.
    #[cold]
    #[inline(never)]
    fn pack(&mut self, e: E) -> E {
        let F(a, b) = e.v() else { return e };
        let ty = self.tuple(&[t::USIZE, t::USIZE]);
        let d = self.memlocal(ty);
        self.store(t::USIZE, d.p, 0, a);
        self.store(t::USIZE, d.p, self.g.pw, b);
        let x = self.memlocal(e.ty());
        self.copy(e.ty(), x.p, 0, d.p, 0);
        E::new(e.ty(), M(x.p, 0))
    }
    /// A pointer to the place `e`, whose address and metadata are known.
    #[cold]
    #[inline(never)]
    fn pack_ref(&mut self, e: E) -> V {
        let t = self.sh(e.ty());
        if self.open_base(t) {
            let t = self.ptr_to(t, REF);
            self.pack(E::new(t, e.v())).v()
        } else {
            e.v()
        }
    }
    /// Its two words. The second is 0 if it is thin.
    #[cold]
    #[inline(never)]
    fn unpack(&mut self, e: E) -> E {
        if let F(..) = e.v() {
            return e;
        }
        let (p, o) = self.place(e);
        let ty = self.tuple(&[t::USIZE, t::USIZE]);
        let d = self.memlocal(ty);
        let z = self.imm(0);
        self.store(t::USIZE, d.p, self.g.pw, z);
        self.copy(e.ty(), d.p, 0, p, o);
        let (a, b) = (self.load(t::USIZE, d.p, 0), self.load(t::USIZE, d.p, self.g.pw));
        E::new(e.ty(), F(a, b))
    }
    /// Was the answer of `late_var` or `late_move` wrong for some variable? Then the body, whose variables get the same
    /// numbers again, has to be read once more.
    #[cold]
    #[inline(never)]
    fn late_fat(&mut self) -> bool {
        let mut again = false;
        for (v, tk, _) in std::mem::take(&mut self.casts) {
            let to = self.norm(v, false);
            if to.is_local() {
                self.nothing_tells(tk & !(ARMS | RIGHT));
            }
            self.castv.push((tk, to));
            again = true;
        }
        for (v, moves) in std::mem::take(self.asked.get_mut()) {
            if v as usize >= self.lt.len() {
                continue;
            }
            let mut t = self.sh(Ty::local(v));
            // The arguments of an opaque type are known now, and with them whether it has a size.
            if matches!(self.lk_any(t), Lt::Opq(..)) {
                t = self.norm(t, false);
            }
            if moves {
                let is = self.builtin(COPY, t) == Answer::No;
                if is != self.movev.contains(&v) {
                    again = true;
                    if is {
                        self.movev.push(v);
                    } else {
                        self.movev.retain(|x| *x != v);
                    }
                }
                continue;
            }
            let known = mods(t) == 0 && !self.is_var(t);
            if known && !t.is_local() && self.g.hasj(t) {
                self.note_open(t.with_pointer(REF));
            }
            for (is, k) in [
                (known && self.is_fat(t.with_pointer(REF)), false),
                (known && self.is_open_ptr(t.with_pointer(REF)), true),
            ] {
                if is != self.fatv.contains(&(v, k)) {
                    again = true;
                    if is {
                        self.fatv.push((v, k));
                    } else {
                        self.fatv.retain(|x| *x != (v, k));
                    }
                }
            }
        }
        again
    }
    pub(crate) fn unfat(&mut self) {
        self.fatv.clear();
        self.movev.clear();
        self.castv.clear();
        if !self.rems.0.is_empty() {
            self.rems.0.clear();
        }
        self.rems.1 = false;
    }
    /// Reads a body again, by `f`, until all pointers in it were taken for what they are.
    #[inline]
    pub(crate) fn settle_fat<R>(&mut self, mut r: R, mut f: impl FnMut(&mut Self) -> R) -> R {
        let mut n = 0;
        while std::mem::take(&mut self.rems.1)
            | ((!self.asked.get_mut().is_empty() || !self.casts.is_empty()) && self.late_fat())
        {
            n += 1;
            if n > 8 {
                fail(self.p.saturating_sub(1), "type annotations needed");
            }
            self.x.again();
            r = f(self);
            if self.need_safe && !self.safe {
                self.safe = true;
                self.x.again();
                r = f(self);
            }
        }
        self.unfat();
        r
    }
    fn newlt(&mut self, l: Lt) -> Ty {
        self.lt.push(l);
        Ty::local(self.lt.len() as u32 - 1)
    }
    fn mkfnptr(&mut self, e: Ty, m: Ty) -> Ty {
        let e = self.norm(e, false);
        if !e.is_local() {
            self.intern(Tk::FnPtr(e, m))
        } else {
            self.newlt(Lt::FnPtr(e, m))
        }
    }
    /// Fn `f` of core is used. If it gives values that need drop, and nothing in this crate looked like that before,
    /// all begins again, see `names_that_drop`.
    fn leads(&self, f: FnId) {
        if !self.bdr && self.g.fns[f].gives && !self.g.lenient.on {
            self.g.late_drops.store(true, std::sync::atomic::Ordering::Relaxed);
            fail(self.p, "drops");
        }
    }
    pub(super) fn mkfndef(&mut self, f: FnId, e: Ty) -> Ty {
        if f < self.g.base.fns {
            self.leads(f);
        }
        if self.g.fns[f].opaques.is_some() {
            self.opqs = true;
        }
        let e = self.norm(e, false);
        if !e.is_local() {
            self.intern(Tk::FnDef(f, e))
        } else {
            if self.lnt.is_some() && self.g.fns[f].unsaf {
                self.note_risk(self.p - 1, fallen::Kind::Named, e);
            }
            self.newlt(Lt::FnDef(f, e))
        }
    }
    fn mkslice(&mut self, e: Ty) -> Ty {
        let e = self.norm(e, false);
        if !e.is_local() {
            self.intern(Tk::Slice(e))
        } else {
            self.newlt(Lt::Slice(e))
        }
    }
    // ---- traits
    /// Trait reference with the arguments at `ltl[gv..]`, see `Bound::args`.
    fn trref(&mut self, tr: TraitId, gv: u32) -> Ty {
        let n = self.g.traits[tr].np;
        if n == 1 {
            return self.norm(self.ltl[gv as usize], false);
        }
        let mut l = Few::new();
        l.fill((gv..gv + n).map(|i| self.norm(self.ltl[i as usize], false)));
        self.tuple(&l)
    }
    fn tuple(&mut self, l: &[Ty]) -> Ty {
        if l.iter().all(|x| !x.is_local()) {
            self.intern_tuple(l)
        } else {
            let s = self.ltl.len() as u32;
            self.ltl.extend(l);
            self.newlt(Lt::Tuple(Elems::own(s, l.len() as u32)))
        }
    }
    /// Is it one of `AsyncFnOnce`, `AsyncFnMut` and `AsyncFn`, which core declares in a row?
    #[inline(never)]
    pub(super) fn async_fns(&self, tr: impl Into<Asks>) -> bool {
        let first = self.lang(La::ASYNC_ONCE);
        first != 0 && tr.into().as_trait().is_some_and(|tr| (first..first + 3).contains(&tr.bits()))
    }
    fn trself(&self, tr: TraitId, args: Ty) -> Ty {
        if self.g.traits[tr].np == 1 {
            return self.sh(args);
        }
        let args = self.sh(args);
        let Lt::Tuple(s) = self.lk(args) else { unreachable!() };
        self.sh(self.telem(s, 0))
    }
    /// `G::asks_size` of the bounds in scope, which may have types of this body.
    #[cold]
    fn env_asks_size(&self, t: Ty) -> bool {
        let g = self.g;
        self.env.iter().any(|b| {
            b.tr.is_trait()
                && g.ends_in(self.trself(b.tr.expect_trait(), b.args), t)
                && (b.tr == g.lang_tr(La::TSIZED) || g.self_sized(b.tr.expect_trait()))
        })
    }
    /// Reads `Trait<..>`, applied to `me`.
    pub fn trait_ref(&mut self, me: Ty) -> Bound {
        self.trait_ref0(me, false)
    }
    /// The same as the trait and its arguments.
    pub fn trait_of_ref(&mut self, me: Ty) -> (TraitId, Ty) {
        let b = self.trait_ref(me);
        (b.tr.expect_trait(), b.args)
    }
    /// The path from `start` to the cursor names `def`, which is no trait.
    #[cold]
    fn no_trait(&self, start: u32, def: Def) -> ! {
        let g = self.g;
        let name = g.name(g.tok(self.p - 1).payload());
        if def.is_none() {
            fail(start, format!("cannot find trait `{name}` in this scope"));
        }
        if !matches!(dk(def), d::MOD | d::TYPE | d::VARIANT | d::ALIAS | d::ATYPE) {
            CompileError::new(start, format!("cannot find trait `{name}` in this scope"))
                .with_code(404)
                .raise();
        }
        if dk(def) == d::MOD && self.t() == k::LT {
            CompileError::new(self.p + 1, format!("type arguments are not allowed on module `{name}`"))
                .beside(self.p - 1, crate::marks::Extent::Token, format!("not allowed on module `{name}`"))
                .raise();
        }
        let kind = crate::wording::kind_of_def(g, def);
        let path = crate::requires::as_written(g, start, self.p);
        let path = path.trim().trim_start_matches("::");
        if path == "Self" {
            fail(start, "expected trait, found self type `Self`");
        }
        let label = if dk(def) == d::ALIAS {
            "type aliases cannot be used as traits"
        } else {
            "not a trait"
        };
        CompileError::new(start, format!("expected trait, found {kind} `{path}`"))
            .label(label)
            .raise()
    }
    /// `value`: in the path of a value, where `Fn<(A,)>` needs no feature.
    fn trait_ref0(&mut self, me: Ty, value: bool) -> Bound {
        let start = self.p;
        let t = self.t();
        if !matches!(t.kind(), k::IDENT | k::KW | k::PATH) {
            self.err("expected trait");
        }
        self.p += 1;
        if t.kind() == k::IDENT && self.t() != k::PATH && self.psc.iter().any(|x| x.0 == t.payload()) {
            fail(start, format!("expected trait, found type parameter `{}`", self.g.name(t.payload())));
        }
        let cur = self.tpath(t);
        if dk(cur) != d::TRAIT {
            self.no_trait(start, cur);
        }
        let tr = TraitId::at(di(cur) as u32);
        if self.puts_off.constants() && self.g.traits[tr].state != BoundsAre::Read {
            self.trait_first(tr);
        }
        let old = self.binds.len();
        let fns = is_fn_trait(tr)
            || matches!(self.t().kind(), k::LP | k::LT) && self.async_fns(tr)
            || self.t().kind() == k::LP && self.has_feat(crate::mac::UNBOXED);
        if self.trees.on && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
            self.said_left_out(self.g.traits[tr].lt);
        }
        if self.marking && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
            self.slots_left_out(self.g.traits[tr].lt);
        }
        let mut calls = false;
        let l = if self.at_lt(0) {
            if fns && !value && !self.g.in_core(self.module) {
                self.g.needs(start, crate::mac::UNBOXED);
            }
            self.argof = cur;
            self.targ_list()
        } else if fns && self.t().kind() == k::LP {
            self.no_lifetimes_here(tr, start);
            let im = std::mem::replace(&mut self.impls, 0);
            let mk = self.marking;
            if mk {
                self.slot_args();
            }
            let a = self.ty_list(false);
            if mk {
                self.slot_out();
            }
            let r = if self.eat(k::ARROW) {
                self.lf |= 1;
                self.ty_unsized()
            } else {
                t::UNIT
            };
            if mk {
                self.slot_done();
            }
            self.impls = im;
            self.used = true;
            self.binds.push((s::OUTPUT, r, t::UNIT, 0));
            calls = true;
            vec![self.plist(&a)]
        } else {
            vec![]
        };
        self.trees.calls = calls;
        let mk = std::mem::take(&mut self.marking);
        let saying = self.trees.hush();
        let b = self.applied(start, tr, me, l);
        self.trees.go_on(saying);
        self.marking = mk;
        if self.binds.len() != old && old != 0 {
            fail(start, "unsupported: nested associated type constraints");
        }
        b
    }
    /// The header of an impl that is read early names trait `tr`: its bounds are read now. If they are just being read,
    /// the header has to wait.
    #[cold]
    fn trait_first(&mut self, tr: TraitId) {
        crate::decls::read_trait(self.g, tr);
        self.deferred |= self.g.traits[tr].state != BoundsAre::Read;
    }
    /// Trait `tr` is written as `Tr(A) -> B`, where its lifetimes cannot be given.
    fn no_lifetimes_here(&self, tr: TraitId, tk: u32) {
        let t = &self.g.traits[tr];
        if t.lt != 0 && !self.g.in_core(t.module) {
            let takes = crate::wording::lifetimes(self.g, t.lt);
            crate::wording::wrong_count(tk, "trait", "", "lifetime", (takes, takes), 0).raise();
        }
    }
    /// Is the lifetime at the cursor written `'r#name`? The lexer does not say.
    #[cold]
    fn raw_life(&self) -> bool {
        let q = self.g.srcpos(self.p);
        self.g.src[self.g.offset(q)..].starts_with(b"'r#")
    }
    /// Skips `for<'a>`: lifetimes are not checked.
    /// Reads a lifetime.
    #[inline(never)]
    fn life(&mut self) {
        if self.trees.on {
            self.said_life();
        }
        self.lf |= 1;
        self.forever |= self.t().payload() == s::STATIC;
        self.g.life(self.p);
        if self.inbody && self.t().payload() >= crate::lex::NKW {
            self.g.lifes.lock().unwrap().push(self.p);
        }
        self.p += 1;
    }
    fn for_lifetimes(&mut self) -> bool {
        let r = self.t() == kw(s::FOR) && self.at_lt(1);
        if r {
            let q = self.p + 1;
            self.lifetimes(q + 1);
            if self.marking {
                self.bind_names(q);
            }
        }
        r
    }
    /// The list of `for<..>` from `q` on, which ends behind the cursor then.
    #[cold]
    fn lifetimes(&mut self, q: u32) {
        self.p = self.g.skip_angles(q - 1);
        let mut i = q;
        while i < self.p - 1 {
            let t = self.g.tok(i);
            if t.kind() == k::HASH {
                i = self.g.generic_attrs(i);
                continue;
            }
            if (i == q || !matches!(self.g.tok(i - 1), k::PLUS | k::COLON))
                && (t.kind() == k::IDENT || t == kw(s::CONST))
            {
                fail(i, "only lifetime parameters can be used in this context");
            }
            i += 1;
        }
        if let Some(q) = (q..self.p - 1)
            .find(|i| {
                if (i - q) & 1 == 0 {
                    self.g.tok(*i).kind() != k::LIFE
                } else {
                    self.g.tok(*i) != k::COMMA
                }
            })
            .filter(|q| self.g.tok(*q).kind() == k::LIFE || matches!(self.g.tok(*q), k::PLUS | k::COLON))
        {
            if self.g.tok(q) == k::COLON && self.g.tok(q + 1).kind() == k::LIFE {
                fail(q + 1, "bounds cannot be used in this context");
            }
            if self.g.tok(q) == k::COLON {
                return self.g.life_bounds(q + 1);
            }
            fail(q, "expected one of `,`, `:`, or `>`");
        }
    }
    /// `(T, U)`, as a list.
    fn ty_list(&mut self, vari: bool) -> Vec<Ty> {
        let end = self.p + self.t().payload();
        self.p += 1;
        let mut l = vec![];
        while self.p < end {
            if self.t() == k::HASH {
                self.elem();
                continue;
            }
            if self.marking {
                self.slot_arg(l.len() as u32);
            }
            // Names of parameters mean nothing.
            if self.peek(1) == k::COLON && (self.t().kind() == k::IDENT || self.t() == kw(s::UNDERSCORE)) {
                if !vari {
                    self.g.gate(self.p, "named_fn_trait_parameters");
                }
                self.p += 2;
            }
            if vari && self.t() == k::DOT2 && self.peek(1) == k::DOT {
                let q = self.p;
                self.p += 2;
                self.eat(k::COMMA);
                if self.p != end {
                    fail(q, "`...` must be the last argument of a C-variadic function");
                }
                break;
            }
            l.push(self.ty_unsized());
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,` or `)`");
            }
        }
        self.p = end + 1;
        l
    }
    /// Is the token `n` ahead a `<`, or the first or second half of a `<<`?
    #[inline]
    pub(super) fn at_lt(&self, n: u32) -> bool {
        matches!(self.peek(n), k::LT | k::SHL)
    }
    /// Consumes one `<` at which the cursor is.
    fn open_lt(&mut self) {
        self.eqp = NONE;
        if self.t() == k::SHL {
            self.halfo = !self.halfo;
            if self.halfo {
                return;
            }
        }
        self.p += 1;
    }
    fn applied(&mut self, tk: u32, tr: TraitId, me: Ty, mut l: Vec<Ty>) -> Bound {
        let np = {
            let x = &self.g.traits[tr];
            if x.lt != 0 {
                self.lf |= 1;
            }
            x.np
        };
        if (l.len() as u32) + 1 < np {
            let t = self.g.traits[tr];
            self.defaults(t.gt, t.module, Some(me), &mut l);
        }
        if l.len() as u32 + 1 != np {
            let t = &self.g.traits[tr];
            let takes = crate::wording::takes(self.g, t.gt);
            crate::wording::wrong_count(tk, "trait", self.g.name(t.name), "generic", takes, l.len() as u32).raise();
        }
        if np == 1 {
            return Bound { tr: tr.into(), args: me };
        }
        let (gt, m) = {
            let x = &self.g.traits[tr];
            (x.gt, x.module)
        };
        self.fit(gt, m, &mut l, tk);
        l.insert(0, me);
        Bound { tr: tr.into(), args: self.tuple(&l) }
    }
    /// `T: Sized` was read, which outdoes `T: ?Sized`.
    fn says_sized(&mut self, me: Ty) {
        let i = me.param_number();
        if i < 64 {
            self.szd |= 1 << i;
        }
    }
    /// The rest of `?Sized`.
    #[cold]
    fn relax(&mut self, me: Ty) {
        let q = self.p;
        while matches!(self.t().kind(), k::IDENT | k::PATH) || self.t().kind() == k::KW && self.t() != kw(s::WHERE) {
            self.p += 1;
        }
        if self.p == q {
            self.no_ident();
        }
        self.relaxes = true;
        let i = me.param_number();
        if i < t::NPARAM {
            self.rlx |= 1u64.checked_shl(i).unwrap_or(0);
        } else if self.impls != 0 {
            self.relaxed_opaque(me);
        }
        if self.g.tok(self.p - 1) != tok(k::IDENT, s::SIZED) {
            // That there is no such trait comes first.
            if self.g.tok(q) == kw(s::FOR) {
                CompileError::new(q + 1, "`for<...>` binder should be placed before trait bound modifiers")
                    .marking(crate::marks::Extent::UpTo(self.g.skip_angles(q + 1)))
                    .beside(q - 1, crate::marks::Extent::Token, "place the `for<...>` binder before any modifiers")
                    .raise();
            }
            if self.g.tok(q).kind() != k::KW {
                self.p = q;
                self.trait_ref(me);
            }
            fail(q, "bound modifier `?` can only be applied to `Sized`");
        }
    }
    /// Reads `A + B<C>`.
    fn bound_list(&mut self, me: Ty, out: &mut Vec<Bound>) {
        let whose = self.trees.whose.take();
        loop {
            // `Sized` holds for everything a bound can be about; what is not sized is rejected where it matters.
            let (from, mut hr, n) = (self.p, self.for_lifetimes(), out.len());
            let cst = self.const_mark();
            match self.t().kind() {
                k::LIFE => {
                    if hr {
                        self.err("`for<...>` may only modify trait bounds, not lifetime bounds");
                    }
                    self.life();
                    if let Some(whose) = &whose {
                        self.demand_lasts(whose);
                    } else if self.trees.on {
                        self.trees.lasts();
                    }
                    if self.marking {
                        self.slot_bound();
                    }
                }
                k::ODD if self.t() == odd::QUEST => {
                    self.p += 1;
                    self.relax(me);
                }
                k::ODD => self.p += odd::wrongs(self.t()),
                k::IDENT if self.t().payload() == s::SIZED && self.g.lexical(self.module, s::SIZED, 0).is_none() => {
                    self.sized |= me == t::PARAM0;
                    self.says_sized(me);
                    if me == t::NEVER || !me.is_param() {
                        if let Some(tr) = self.lang_trait(La::TSIZED) {
                            out.push(Bound { tr: tr.into(), args: me });
                        }
                    }
                    self.p += 1
                }
                k::LP => {
                    let end = self.p + self.t().payload();
                    self.p += 1;
                    if self.t() == kw(s::USE) {
                        self.err("precise capturing lists may not be parenthesized");
                    }
                    let (mut q, mut d) = (self.p, 0);
                    while q < end {
                        match self.g.tok(q).kind() {
                            k::LT => d += 1,
                            k::GT => d -= 1,
                            k::SHL => d += 2,
                            k::SHR => d -= 2,
                            k::PLUS if d == 0 => fail(q, "expected `)`, found `+`"),
                            k::LP | k::LB => q += self.g.tok(q).payload(),
                            _ => {}
                        }
                        q += 1;
                    }
                    self.trees.whose = whose.clone();
                    self.bound_list(me, out);
                    if self.p != end || matches!(self.g.tok(end - 1).kind(), k::LP | k::PLUS | k::LIFE) {
                        self.err("expected a bound and `)`");
                    }
                    self.p += 1;
                }
                k::KW if self.t() == kw(s::USE) && self.trees.alone => self.p = self.g.skip_angles(self.p + 1),
                k::KW if self.t() == kw(s::USE) => self.use_list(),
                k::IDENT | k::KW | k::NTO | k::PATH if self.t() != kw(s::WHERE) => {
                    let tk = self.p;
                    let part = self.t().kind() == k::NTO;
                    if part {
                        self.p += 1;
                    }
                    let (b, mut is) = match &whose {
                        Some(whose) => {
                            let (b, is) = self.demand_trait(whose, from);
                            (b, Some(is))
                        }
                        None => {
                            let nodes = self.trees.nodes.len();
                            let b = self.trait_ref(me);
                            if self.trees.on {
                                self.trees.bound_by_object(self.g, from, nodes);
                            }
                            (b, None)
                        }
                    };
                    if cst {
                        self.g.cmarks.lock().unwrap().push((tk, self.g.tok(tk - 1) == kw(s::CONST), b));
                    }
                    if cst && !self.g.traits[b.tr.expect_trait()].konst {
                        fail(
                            tk,
                            format!(
                                "`const` can only be applied to `const` traits, which `{}` is not",
                                self.g.name(self.g.traits[b.tr.expect_trait()].name)
                            ),
                        );
                    }
                    // `Fn(&T)` has a `for<'a>` that is not written.
                    if is_fn_trait(b.tr) {
                        hr |= (tk..self.p).any(|q| matches!(self.g.tok(q).kind(), k::AND | k::ANDAND | k::LIFE));
                    }
                    let sized = self.g.traits[b.tr.expect_trait()].is(La::TSIZED);
                    if part {
                        self.want(tok(k::NTC, fr::PATH), "the end of a macro fragment");
                    }
                    if sized {
                        self.sized |= me == t::PARAM0;
                        self.says_sized(me);
                        if me == t::NEVER || !me.is_param() {
                            out.push(b);
                        }
                    } else if matches!(self.g.traits[b.tr.expect_trait()].lang.get(), Some(La::PSIZED | La::MSIZED)) {
                        let i = me.param_number();
                        if i < t::NPARAM {
                            self.rlx |= 1u64.checked_shl(i).unwrap_or(0);
                        } else {
                            self.relaxes = true;
                            if self.impls != 0 {
                                self.relaxed_opaque(me);
                            }
                        }
                    } else {
                        out.push(b);
                    }
                    for (i, (sym, ty, own, at)) in std::mem::take(&mut self.binds).into_iter().enumerate() {
                        let Some((it, a)) = self.sup_type(b, sym) else {
                            fail(
                                tk,
                                format!(
                                    "associated type `{}` not found for `{}`",
                                    self.g.name(sym),
                                    self.g.name(self.g.traits[b.tr.expect_trait()].name)
                                ),
                            )
                        };
                        let a = self.bind_own(it, a, own, tk);
                        if at != 0 {
                            let n = out.len();
                            if let Some(is) = &is {
                                let of = self.proj(it, a, at);
                                self.whose_item(is, i, it, a, of);
                            }
                            self.item_bounds(it, a, at, out);
                            if me == t::PARAM0 {
                                self.implied.extend_from_slice(&out[n..]);
                            }
                            continue;
                        }
                        if !ty.is_local() && self.g.hasj(ty) {
                            self.g.own_answer(it, a, ty, tk);
                        }
                        let args = self.tuple(&[a, ty]);
                        out.push(Bound { tr: Asks::item(it), args });
                        if let Some(is) = &mut is {
                            is.items.push((it, ty));
                        }
                    }
                    if let (Some(is), Some(l)) = (is, &mut self.trees.demands) {
                        l.push(said::Demand::Is(is));
                    }
                }
                _ => return,
            }
            if hr {
                self.g.binders.lock().unwrap().extend(out[n..].iter().map(|b| (*b, from)));
            }
            if self.t() == k::ADDEQ {
                self.eqp = self.p;
                return;
            }
            if !self.eat(k::PLUS) {
                return;
            }
        }
    }
    /// Bounds in the parameter list at `<` (or 0), whose parameters are in scope.
    pub fn param_bounds(&mut self, q: u32, out: &mut Vec<Bound>, dflt: bool) {
        if q == 0 {
            return;
        }
        self.p = (q & !GC) + 1;
        loop {
            if self.t() == k::HASH {
                self.p = self.g.generic_attrs(self.p);
                continue;
            }
            let t = self.t();
            self.p += 1;
            // The type that stands for a constant is in the way of no `derive`.
            if t == kw(s::CONST) {
                let n = self.t().payload();
                let Some(me) = self.psc.iter().rev().find(|x| x.0 == n).map(|x| x.1) else {
                    self.err("expected identifier")
                };
                out.extend([Bound { tr: COPY.into(), args: me }, Bound { tr: CLONE.into(), args: me }]);
                self.demand_of_constant(me);
                self.p += 2;
                let of = self.ty();
                if self.eat(k::EQ) {
                    if matches!(self.t().kind(), k::LC | k::NTO) {
                        let q = self.p;
                        self.p += self.t().payload();
                        if self.g.tok(q).kind() == k::LC && self.p > q + 1 {
                            self.const_default(q, of);
                        }
                    } else {
                        self.literal_default(of);
                    }
                    self.p += 1;
                    self.list_goes_on();
                }
                if self.eat(k::COMMA) {
                    continue;
                }
                break;
            }
            if t.kind() != k::LIFE && t.kind() != k::IDENT {
                break;
            }
            if self.eat(k::COLON) {
                if t.kind() == k::LIFE {
                    let from = self.p - 2;
                    while self.t().kind() == k::LIFE || self.t() == k::PLUS {
                        self.lf |= 1;
                        self.forever |= self.t() == tok(k::LIFE, s::STATIC);
                        self.p += 1;
                    }
                    self.demands_of_life(from);
                } else {
                    let me = self.psc.iter().rev().find(|x| x.0 == t.payload()).unwrap().1;
                    self.whose_param(me);
                    self.bound_list(me, out);
                }
            }
            if self.at_eq() {
                if !dflt && (self.g.tok((q & !GC) - 2) == kw(s::TYPE) || !self.g.writes("invalid_type_param_default")) {
                    self.err("defaults for generic parameters are not allowed here");
                }
                if dflt && t.kind() == k::IDENT {
                    self.default_(t.payload());
                }
                self.p = self.g.skip_default(self.p + 1);
            }
            if !self.eat(k::COMMA) {
                if !matches!(self.t(), k::GT | k::SHR | k::GE | k::SHREQ) {
                    self.err(if matches!(self.t().kind(), k::LT | k::LP) {
                        "this trait takes no generic arguments, or not in this form"
                    } else {
                        "expected `,` or `>`"
                    });
                }
                break;
            }
        }
        self.half = false;
    }
    /// Behind a default.
    fn list_goes_on(&self) {
        if !matches!(self.t().kind(), k::GT | k::SHR | k::GE | k::SHREQ) && self.t() != k::COMMA {
            self.err("expected `,` or `>`");
        }
    }
    /// The default at `=` of type parameter `n` names only those before it.
    #[cold]
    fn default_(&mut self, n: u32) {
        let (q, i) = (self.p, self.psc.iter().rposition(|x| x.0 == n).unwrap());
        let l = self.psc.split_off(i);
        if self.half {
            return self.psc.extend(l);
        }
        self.p += 1;
        self.ty_unsized();
        if !self.half {
            self.list_goes_on();
        }
        self.psc.extend(l);
        (self.p, self.half, self.halfo) = (q, false, false);
    }
    /// Supertraits and `where` of a trait, from the token after its parameters.
    pub fn super_bounds(&mut self, q: u32, out: &mut Vec<Bound>) {
        self.p = q;
        let alias = matches!(self.t(), k::EQ | k::GE | k::SHREQ);
        if alias {
            self.p += 1;
            self.bound_list(t::PARAM0, out);
        } else if self.eat(k::COLON) {
            self.bound_list(t::PARAM0, out);
        }
        self.where_bounds(out);
        if self.t().kind() != if alias { k::SEMI } else { k::LC } {
            self.err(if alias { "expected `;`" } else { "expected `{`" });
        }
    }
    /// Those of an impl, in the order of rustc: what `where` says of `R::Target` is asked only if `R: Deref` holds.
    pub fn impl_bounds(&mut self, gt: u32, out: &mut Vec<Bound>) {
        let q = self.p;
        self.param_bounds(gt, out, false);
        self.p = q;
        self.where_bounds(out);
    }
    /// Reads `where ..` if the cursor is at one.
    pub fn where_bounds(&mut self, out: &mut Vec<Bound>) {
        if !self.eat(kw(s::WHERE)) {
            return;
        }
        if self.t() == k::LT
            && (self.peek(1) == k::GT
                || matches!(self.peek(1).kind(), k::LIFE | k::IDENT)
                    && matches!(self.peek(2), k::GT | k::COMMA | k::COLON | k::EQ))
        {
            self.err("generic parameters on `where` clauses are reserved for future use");
        }
        while !matches!(self.t().kind(), k::LC | k::SEMI | k::EQ) {
            if self.t().kind() == k::LIFE {
                if self.peek(1) != k::COLON {
                    fail(self.p + 1, "expected `:`");
                }
                let from = self.p;
                while matches!(self.t().kind(), k::LIFE | k::COLON | k::PLUS) {
                    self.lf |= 1;
                    self.forever |= self.t() == tok(k::LIFE, s::STATIC);
                    self.p += 1;
                }
                self.demands_of_life(from);
            } else {
                let (q, hr, n) = (self.p, self.for_lifetimes(), out.len());
                let me = self.whose_bounds(q);
                self.want(k::COLON, "`:`");
                if matches!(self.t().kind(), k::COMMA | k::LC | k::SEMI)
                    && self.own_adt.is_some_and(|a| self.g.names_adt(me, a))
                {
                    fail(q, format!("overflow evaluating whether `{}` is well-formed", self.tn(me)));
                }
                self.bound_list(me, out);
                if !me.is_local() && !self.g.hasp(me) {
                    self.closed_bounds(q, &out[n..]);
                }
                if hr {
                    self.g.binders.lock().unwrap().extend(out[n..].iter().map(|b| (*b, q)));
                }
            }
            if !self.eat(k::COMMA) {
                if !matches!(self.t().kind(), k::LC | k::SEMI) && !self.at_eq() {
                    self.err("expected `,` or `{`");
                }
                break;
            }
        }
    }
    /// Notes bounds on types without parameters, written from `q` on, that must hold: those that name a lifetime are
    /// taken for granted.
    #[cold]
    fn closed_bounds(&self, q: u32, l: &[Bound]) {
        let g = self.g;
        // It is read again if something in it is not known yet.
        let life = |q: u32| g.tok(q).kind() == k::LIFE && g.tok(q).payload() != s::STATIC;
        // `Self` may name one in the header.
        let head = |mut q: u32| loop {
            if q == 0
                || matches!(g.tok(q), t if t == kw(s::IMPL) || t == kw(s::STRUCT) || t == kw(s::ENUM) || t == kw(s::FN)
                    || t == kw(s::TRAIT))
            {
                return false;
            }
            if life(q) {
                return true;
            }
            q -= 1;
        };
        if self.deferred
            || (q..self.p).any(|q| life(q) || g.tok(q) == kw(s::SELFTY) && head(q))
            || self.of_lib()
            || g.feature("trivial_bounds")
        {
            return;
        }
        g.flats
            .lock()
            .unwrap()
            .extend(l.iter().filter(|b| !b.args.is_local() && !g.hasp(b.args)).map(|b| (q, *b)));
    }
    /// Adds a bound to those in scope, with the supertraits it implies.
    pub fn assume(&mut self, b: Bound) {
        if let Some(b) = self.assume_only(b) {
            self.assume_implied(b);
        }
    }
    /// The bound itself, if it is new, without what follows from it.
    fn assume_only(&mut self, b: Bound) -> Option<Bound> {
        if b.tr.is_trait() && !b.args.is_local() && self.g.hasj(b.args) {
            self.assume_first(b);
        }
        let b = Bound { tr: b.tr, args: self.nz(b.args) };
        if self.env.contains(&b) {
            return None;
        }
        self.used = true;
        if self.said || !self.saids.is_empty() {
            let n = self.env.len() as u32;
            while self.saids.last().is_some_and(|x| *x >= n) {
                self.saids.pop();
            }
            if self.said {
                self.saids.push(n);
            }
        }
        self.env.push(b);
        // What an associated type is may say more about the bounds before, as in `trait A: B<Self::T>` with `X: A<T =
        // u8>`.
        if !b.tr.is_trait() {
            for i in 0..self.env.len() - 1 {
                let a = self.env[i].args;
                if !a.is_local() && self.g.names_type(a, b.tr.expect_item()) {
                    self.env[i].args = self.nz(a);
                }
            }
            return None;
        }
        Some(b)
    }
    fn assume_implied(&mut self, b: Bound) {
        let g = self.g;
        let t = g.traits[b.tr.expect_trait()];
        let old = std::mem::replace(&mut self.implying, true);
        if b.args.is_local() {
            self.assume_more(b);
        } else {
            for s in g.bounds.slice(t.b0 as usize, t.na as usize) {
                let a = g.subst(s.args, g.trargs(b.tr.expect_trait(), &b.args));
                self.assume(Bound { tr: s.tr, args: a });
            }
        }
        self.implying = old;
    }
    /// `A: B<A>` with `trait B<A: K, C = <A as K>::K>: K`: what makes it a type is what follows from it.
    #[cold]
    fn assume_first(&mut self, b: Bound) {
        let old = std::mem::replace(&mut self.missed, 1);
        self.nz(b.args);
        if std::mem::replace(&mut self.missed, old) == 1 {
            return;
        }
        let g = self.g;
        let t = g.traits[b.tr.expect_trait()];
        for s in g.bounds.slice(t.b0 as usize, t.na as usize) {
            let a = g.subst(s.args, g.trargs(b.tr.expect_trait(), &b.args));
            if !g.hasj(a) {
                self.assume(Bound { tr: s.tr, args: a });
            }
        }
    }
    /// Those about associated types come after the ones that say what these are.
    pub fn assume_all(&mut self, l: &[Bound]) {
        self.gather(None, l);
    }
    fn assume_anew(&mut self, l: &[Bound]) {
        let g = self.g;
        let plain = || l.iter().filter(|b| !g.hasj(b.args));
        if plain().any(|b| !b.tr.is_trait() || l.len() > 1 && g.names_types(b.tr, 0)) {
            // What an associated type is comes first: supertraits may name it. Then all bounds, before what follows
            // from them: that of `T: Foo<Iter = J>` may need `J: It`.
            for b in plain().filter(|b| !b.tr.is_trait()) {
                self.assume(*b);
            }
            let new: Vec<Bound> = plain()
                .filter(|b| b.tr.is_trait())
                .filter_map(|b| self.assume_only(*b))
                .collect();
            for b in new {
                self.assume_implied(b);
            }
        } else {
            // All before what follows from them: with `V: Has<Key<K>>, K: Tr` what `Has` asks of `Key<K>` needs the
            // second.
            let from = self.env.len();
            for b in plain() {
                self.assume_only(*b);
            }
            for i in from..self.env.len() {
                let b = self.env[i];
                if b.tr.is_trait() {
                    self.assume_implied(b);
                }
            }
        }
        let mut left: Vec<Bound> = l.iter().copied().filter(|b| g.hasj(b.args)).collect();
        let mut again = true;
        while !left.is_empty() {
            let n = left.len();
            left.retain(|b| {
                self.missed = 1;
                let a = self.nz(b.args);
                let ok = self.missed == 1;
                self.missed = 0;
                if ok {
                    self.assume(Bound { tr: b.tr, args: a });
                }
                !ok
            });
            if left.len() == n {
                let b = left[0];
                if !std::mem::take(&mut again) || !b.tr.is_trait() {
                    self.assume(b);
                    break;
                }
                self.assume_first(b);
            }
        }
    }
    // ---- associated types
    /// A global type, with its associated types replaced as far as the bounds in scope allow.
    pub fn nz(&mut self, t: Ty) -> Ty {
        if t == Ty::NONE || t.is_local() || !self.g.hasj(t) {
            return t;
        }
        let (gv, lv) = (self.ltl.len(), self.lt.len());
        let n = t::params();
        self.ltl.extend((0..n).map(|i| Ty::param(i)));
        let r = self.inst(t, gv as u32);
        let r = if r.is_local() { self.told_by_waiting(r) } else { r };
        // Bounds that name one another ask for this millions of times.
        if self.lt.len() == lv && self.ltl.len() == gv + n as usize {
            self.ltl.truncate(gv);
        }
        r
    }
    /// `t`, which came from a type without variables. One that is in it now is a parameter of an impl that only its
    /// bounds tell, as `T` in `impl<T, L: Deref<Target = N>, N: Number<Real = T>> Mul for Row<L> { type Output = T; }`.
    /// Some of these wait until another one is known, so they are asked again.
    #[cold]
    fn told_by_waiting(&mut self, t: Ty) -> Ty {
        let known = self.norm(t, false);
        // Not while `poll` goes through the list. It may also come back here with the same type, if that is an opaque
        // one with itself in its bounds.
        if !known.is_local() || self.spec || self.pending.is_empty() || self.polls {
            return known;
        }
        self.poll(true);
        self.norm(t, false)
    }
    /// A trait applied to its own parameters.
    pub fn identity(&mut self, tr: TraitId) -> Ty {
        let np = self.g.traits[tr].np;
        if np == 1 {
            t::PARAM0
        } else {
            let l: Vec<Ty> = (0..np).map(|i| Ty::param(i)).collect();
            self.intern_tuple(&l)
        }
    }
    /// Associated type `sym` of the trait of `b` or a supertrait: (item, arguments of its trait).
    fn sup_type(&mut self, b: Bound, sym: u32) -> Option<(ATyId, Ty)> {
        let g = self.g;
        if !b.tr.is_trait() {
            return None;
        }
        let e = g.names.get(Owner::of_trait(b.tr.expect_trait()), sym).ty;
        if e.is_some() {
            return Some((ATyId::of(e), b.args));
        }
        if g.traits[b.tr.expect_trait()].state == BoundsAre::Unread {
            crate::decls::trait_bounds(g, b.tr.expect_trait());
        }
        let t = &g.traits[b.tr.expect_trait()];
        g.bounds.slice(t.b0 as usize, t.ns as usize).iter().find_map(|s| {
            if !s.tr.is_trait() {
                return None;
            }
            let args = if b.args == Ty::NONE {
                Ty::NONE
            } else {
                self.of_sup(b, s.args)
            };
            self.sup_type(Bound { tr: s.tr, args }, sym)
        })
    }
    /// `args`, of a bound of trait `b`, as they are for `b`.
    fn of_sup(&mut self, b: Bound, args: Ty) -> Ty {
        let g = self.g;
        if !b.args.is_local() {
            return g.subst(args, g.trargs(b.tr.expect_trait(), &b.args));
        }
        let l = if g.traits[b.tr.expect_trait()].np == 1 {
            vec![b.args]
        } else {
            self.elems(b.args)
        };
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        self.inst(args, gv)
    }
    /// Puts what trait aliases stand for in their place, for an object type.
    #[cold]
    #[inline(never)]
    fn expand_aliases(&mut self, l: &mut Vec<Bound>, tk: u32) {
        let (g, mut i) = (self.g, 0);
        while i < l.len() {
            let b = l[i];
            if !b.tr.is_trait() || !g.traits[b.tr.expect_trait()].is_alias() {
                i += 1;
                continue;
            }
            if g.traits[b.tr.expect_trait()].state == BoundsAre::Unread {
                crate::decls::trait_bounds(g, b.tr.expect_trait());
            }
            let t = &g.traits[b.tr.expect_trait()];
            let me = |a: &Ty| g.occurs(*a, 0);
            if t.sized
                || g.bounds.slice(t.b0 as usize, t.ns as usize).iter().any(|s| {
                    if !s.tr.is_trait() {
                        me(&g.pair(s.args).1)
                    } else {
                        g.trargs(s.tr.expect_trait(), &s.args)[1..].iter().any(me)
                    }
                })
            {
                fail(tk, format!("the trait alias `{}` is not dyn compatible", g.name(t.name)));
            }
            l.remove(i);
            for (j, s) in g.bounds.slice(t.b0 as usize, t.ns as usize).iter().enumerate() {
                let args = self.of_sup(b, s.args);
                l.insert(i + j, Bound { tr: s.tr, args });
            }
        }
    }
    /// `ty::sym`, a type; `kwself`: `ty` was written `Self`.
    #[inline(never)]
    fn assoc_ty(&mut self, ty: Ty, sym: u32, kwself: bool, tk: u32) -> Ty {
        let ty = self.sh(ty);
        // Bounds are read to find it, which are not of this type.
        let saying = self.trees.hush();
        self.trees.wanted = saying.on;
        let r = self.assoc_ty1(ty, sym, kwself, tk);
        self.trees.go_on(saying);
        r
    }
    fn assoc_ty1(&mut self, ty: Ty, sym: u32, kwself: bool, tk: u32) -> Ty {
        let marking = std::mem::take(&mut self.slo.own_args);
        let mut l: Vec<(ATyId, Ty)> = vec![];
        if self.dfl.0 != 0 {
            self.in_default(ty, sym, tk, &mut l);
        }
        if let Some(own) = self.own.filter(|_| kwself) {
            l.extend(self.sup_type(Bound { tr: own.into(), args: self.owna }, sym));
            if !l.is_empty() {
                if let Some(a) = self.adt_of(ty).filter(|a| self.g.adts[*a].is_enum()) {
                    if dk(self.g.names.get(Owner::of_type(self.g.adts[a].ty), sym).val) == d::VARIANT {
                        denied::found(
                            self.g,
                            tk,
                            crate::lint::l::ambiguous_associated_items,
                            "ambiguous associated item: a variant has this name too",
                        );
                    }
                }
            }
        }
        if l.is_empty() {
            if self.inbody {
                for i in 0..self.env.len() {
                    let b = self.env[i];
                    if b.tr.is_trait() && self.trself(b.tr.expect_trait(), b.args) == ty {
                        let e = self.g.names.get(Owner::of_trait(b.tr.expect_trait()), sym).ty;
                        if e.is_some() {
                            l.push((ATyId::of(e), b.args));
                        }
                    }
                }
            } else {
                self.anylf = false;
                self.scan(ty, sym, &mut l);
                if self.anylf {
                    self.anylf = false;
                    fail(tk, "cannot use the associated type of a trait with uninferred generic parameters");
                }
            }
        }
        l.sort_unstable();
        l.dedup();
        if l.len() > 1 && self.kb.1 != 0 {
            // Known bounds have what `<A as Tr>::Item` in their arguments is, those from the text the item itself.
            let mut seen = vec![];
            l.retain(|(it, a)| {
                let is = (*it, self.nz_or(*a));
                let new = !seen.contains(&is);
                seen.push(is);
                new
            });
        }
        self.slo.own_args = marking;
        match l[..] {
            [(it, a)] => {
                let a = self.own_args(it, a, tk);
                let r = self.proj(it, a, tk);
                self.slo.projected = Some((it, a));
                if self.trees.wanted {
                    self.trees.is(said::Of::Item { it, args: a });
                }
                self.nominal_ty = false;
                r
            }
            [] => fail(tk, format!("associated type `{}` not found for `{}`", self.g.name(sym), self.tn(ty))),
            _ => fail(tk, format!("ambiguous associated type `{}` in bounds of `{}`", self.g.name(sym), self.tn(ty))),
        }
    }
    /// `T::sym` in the default of a type parameter: `T` stands for `ty` already, but its bounds are those in the list
    /// that the default is in, or in the `where` behind that.
    #[cold]
    fn in_default(&mut self, ty: Ty, sym: u32, tk: u32, l: &mut Vec<(ATyId, Ty)>) {
        let (g, (gt, _)) = (self.g, self.dfl);
        let end = g.skip_angles(gt);
        if !(gt..end).contains(&tk) || g.tok(tk - 1) != k::PATH || g.tok(tk - 2).kind() != k::IDENT {
            return;
        }
        let wh = if g.tok(end).kind() == k::LP {
            end
        } else {
            g.find_where(end)
        };
        let save = (self.trown, self.kb, self.supq, self.pl, self.wh, self.gat, self.dfl);
        (self.trown, self.kb, self.supq, self.pl, self.wh, self.gat, self.dfl) =
            (None, (0, 0), 0, gt, wh, 0, (0, g.tok(tk - 2).payload()));
        self.scan(ty, sym, l);
        (self.trown, self.kb, self.supq, self.pl, self.wh, self.gat, self.dfl) = save;
    }
    /// Finds associated type `sym` of parameter `ty` through bounds that may not have been read yet.
    fn scan(&mut self, ty: Ty, sym: u32, l: &mut Vec<(ATyId, Ty)>) {
        let (g, only) = (self.g, std::mem::take(&mut self.dfl.1));
        if let Some(own) = self.trown.filter(|_| ty == t::PARAM0) {
            let args = self.identity(own);
            let e = g.names.get(Owner::of_trait(own), sym).ty;
            if e.is_some() {
                l.push((ATyId::of(e), args));
            } else if g.traits[own].state == BoundsAre::Read {
                l.extend(self.sup_type(Bound { tr: own.into(), args }, sym));
            }
        }
        for b in g.bounds.slice(self.kb.0 as usize, self.kb.1 as usize) {
            if b.tr.is_trait() && g.trargs(b.tr.expect_trait(), &b.args)[0] == ty {
                l.extend(self.sup_type(*b, sym));
            }
        }
        let save = (self.p, self.half, self.halfo, std::mem::take(&mut self.binds));
        self.scand += 1;
        if self.scand > 32 {
            self.err("cycle in the bounds of a type parameter");
        }
        if self.supq != 0 && ty == t::PARAM0 {
            self.scan_bounds(self.supq, ty, sym, l, 0..0);
        }
        let list = |q: u32| (q & !GC, if q != 0 { g.skip_angles(q & !GC) } else { 0 });
        let own = list(self.gat);
        for (mut q, end) in
            [list(self.pl), (self.wh, u32::MAX), own, (if own.1 != 0 { g.find_where(own.1) } else { 0 }, u32::MAX)]
        {
            if q == 0 {
                continue;
            }
            if g.tok(q).kind() == k::LP {
                q = g.find_where(q + g.tok(q).payload() + 1);
                if q == 0 {
                    continue;
                }
            }
            // Each clause: subject, `:`, bounds; up to a comma outside brackets.
            let (mut d, mut first) = (0, true);
            while q < end {
                q += first as u32;
                let mut t = g.tok(q);
                // `for<'a> T: Tr<'a>`.
                let from = q;
                if first && t == kw(s::FOR) && g.tok(q + 1) == k::LT {
                    q = g.skip_angles(q + 1);
                    t = g.tok(q);
                }
                if first
                    && matches!(t.kind(), k::IDENT | k::KW)
                    && g.tok(q + 1) == k::COLON
                    && (only == 0 || only == t.payload())
                    && self.psc.iter().rev().find(|x| x.0 == t.payload()).map(|x| x.1) == Some(ty)
                {
                    self.scan_bounds(q + 2, ty, sym, l, from..q);
                }
                first = false;
                match t.kind() {
                    k::LT => d += 1,
                    k::GT | k::GE => d -= 1,
                    k::SHR | k::SHREQ => d -= 2,
                    k::SHL => d += 2,
                    k::LP | k::LB => q += t.payload(),
                    k::LC if end != u32::MAX => q += t.payload(),
                    k::COMMA if d == 0 => {
                        first = true;
                        continue;
                    }
                    k::LC | k::SEMI | k::EOF => break,
                    _ => {}
                }
                if d < 0 {
                    break;
                }
                q += 1;
            }
        }
        self.scand -= 1;
        (self.p, self.half, self.halfo, self.binds) = save;
    }
    /// The bound at `start`, on trait `tr`, has the lifetimes of the `for<..>` at `hr`: if they are among its
    /// arguments, `T::sym` does not say for which.
    #[cold]
    fn any_life(&mut self, hr: std::ops::Range<u32>, start: u32, sym: u32, tr: TraitId) {
        let g = self.g;
        // Only the arguments of the trait count, not what is said of its types, which comes behind them: `Tr<F<'b> =
        // T>`.
        let said = |t: u32| t == k::EQ || t == k::COLON;
        let binds = |p: u32| {
            g.tok(p).kind() == k::IDENT
                && matches!(g.tok(p - 1), k::LT | k::COMMA)
                && (said(g.tok(p + 1)) || g.tok(p + 1) == k::LT && said(g.tok(g.skip_angles(p + 1))))
        };
        let end = (start + 1..self.p).find(|p| binds(*p)).unwrap_or(self.p);
        self.anylf |= g.names.get(Owner::of_trait(tr), sym).ty.is_some()
            && hr
                .into_iter()
                .any(|q| g.tok(q).kind() == k::LIFE && (start..end).any(|p| g.tok(p) == g.tok(q)));
    }
    /// `of`: the `for<..>` before the type that has these bounds.
    fn scan_bounds(&mut self, q: u32, me: Ty, sym: u32, l: &mut Vec<(ATyId, Ty)>, of: std::ops::Range<u32>) {
        (self.p, self.half, self.halfo) = (q, false, false);
        loop {
            if self.t() == odd::QUEST {
                self.p += 1;
            }
            let hr = self.p;
            let hr = if self.for_lifetimes() { hr..self.p } else { of.clone() };
            self.const_mark();
            let (t, start) = (self.t(), self.p);
            match t.kind() {
                k::LIFE => self.p += 1,
                // `?Sized`; `(Bound)`.
                k::ODD if t == odd::QUEST => {
                    self.p += 1;
                    self.for_lifetimes();
                    while matches!(self.t().kind(), k::IDENT | k::PATH | k::KW) && self.t() != kw(s::WHERE) {
                        self.p += 1;
                    }
                    if self.at_lt(0) {
                        self.p = self.g.skip_angles(self.p);
                    }
                }
                k::LP => {
                    let after = self.p + t.payload() + 1;
                    let p = self.p + 1;
                    self.scan_bounds(p, me, sym, l, hr);
                    (self.p, self.half, self.halfo) = (after, false, false);
                }
                k::IDENT | k::KW | k::PATH if t != kw(s::WHERE) => {
                    self.p += 1;
                    let cur = self.tpath(t);
                    // Read its arguments only if it is the one: they may name other associated types.
                    if dk(cur) == d::TRAIT
                        && self
                            .sup_type(Bound { tr: TraitId::at(di(cur) as u32).into(), args: Ty::NONE }, sym)
                            .is_some()
                    {
                        self.p = start;
                        let b = self.trait_ref(me);
                        self.binds.clear();
                        l.extend(self.sup_type(b, sym));
                        if !hr.is_empty() {
                            self.any_life(hr, start, sym, b.tr.expect_trait());
                        }
                    } else if self.at_lt(0) {
                        self.p = self.g.skip_angles(self.p);
                    } else if self.t().kind() == k::LP {
                        self.group_skip();
                        if self.eat(k::ARROW) {
                            self.p = self.g.skip_ty(self.p);
                        }
                    }
                }
                _ => return,
            }
            if !self.eat(k::PLUS) {
                return;
            }
        }
    }
    /// The associated type `it` of trait reference `args`.
    fn proj(&mut self, it: ATyId, args: Ty, tk: u32) -> Ty {
        let g = self.g;
        // A constant in it was not evaluated: all is read again.
        if self.puts_off.constants() && self.deferred {
            return t::UNIT;
        }
        let a = self.norm(args, false);
        if g.opaque(it) {
            return self.opq(it, a);
        }
        if !self.inbody {
            return if a.is_local() {
                self.newvar(false)
            } else if g.hasp(a) || g.ready.peek() < 2 {
                g.intern(Tk::Proj(it, a))
            } else {
                self.proj_conc(it, a, tk)
            };
        }
        if self.conc(a) && g.ready.peek() >= 2 {
            return self.proj_conc(it, a, tk);
        }
        if let Some(t) = self.try_proj(it, a, tk) {
            return t;
        }
        // Asked before and still open: one variable stands for all of them, so that what one gets to know, the others
        // do.
        let known = self
            .pending
            .iter()
            .rev()
            .filter(|o| o.tr == Asks::item(it))
            .map(|o| self.pair(o.args));
        if let Some((_, t)) = known.into_iter().find(|(x, _)| self.same(*x, a) == Answer::Yes) {
            return t;
        }
        let v = self.newvar(false);
        if !self.spec {
            self.used = true;
            let args = self.tuple(&[a, v]);
            let watch = self.open_var(a);
            self.pending
                .push(Ob { tr: Asks::item(it), args, watch, tk: Written::at(tk), tried: 0 });
        }
        v
    }
    fn proj_conc(&mut self, it: ATyId, a: Ty, tk: u32) -> Ty {
        match self.g.try_proj(it, a) {
            Some(t) => {
                if self.g.hasj(t) {
                    self.nz(t)
                } else {
                    t
                }
            }
            None => self.noproj(it, a, tk),
        }
    }
    /// Nothing proves the trait that `it` belongs to.
    fn noproj(&mut self, it: ATyId, a: Ty, tk: u32) -> Ty {
        if self.spec {
            return self.newvar(false);
        }
        if self.missed != 0 && !a.is_local() {
            self.missed = 2;
            return self.g.intern(Tk::Proj(it, a));
        }
        let (whole, tr) = (a, self.g.trait_of(it));
        let a = self.own_split(it, a).0;
        // A bound that never holds may say so where it names a lifetime.
        let named = self
            .env
            .iter()
            .filter(|b| b.tr == Asks::item(it) && !b.args.is_local())
            .map(|b| self.pair(b.args))
            .find(|x| x.0 == whole);
        if let Some((_, value)) = named {
            return value;
        }
        if !a.is_local()
            && (self.env.iter().any(|b| b.tr == tr && b.args == a) || self.granted(tr, a) || self.g.projects(a, DEEP))
        {
            return self.g.intern(Tk::Proj(it, whole));
        }
        // `Self::X` in an impl whose own bounds hold only there: `impl<'a> Tr for W<'a> where &'a [u8]: Archive`.
        if Some(tr) == self.own && a == self.owna {
            return self.g.intern(Tk::Proj(it, whole));
        }
        // What traits say of their associated types is being assumed, one after the other: the bound that gives this
        // one may still wait for its turn (fearless_simd). The trait itself was checked, and `assume_only` puts in what
        // is told later.
        if self.said && !a.is_local() && !self.conc(a) {
            return self.g.intern(Tk::Proj(it, whole));
        }
        self.unproved(tr, a, Written::at(tk))
    }
    /// `T: Shl<i32, Output = T> + Shl<u32, Output = T>`: the result of an operator with a literal on the right is known
    /// before the type of that is.
    #[cold]
    #[inline(never)]
    fn flows(&mut self, tr: TraitId, args: Ty) -> Option<(CloKind, Ty, Ty)> {
        let l = self.g.traits[tr].lang.get()?;
        if !matches!(l, La::FUTURE | La::ITERATOR | La::FUSED | La::COROUTINE | La::AITER) {
            return None;
        }
        let me = self.trself(tr, args);
        if mods(me) != 0 || me.is_local() {
            return None;
        }
        let (c, a) = self.g.coro(me)?;
        let (kind, params, ret) = if self.pclos.is_empty() {
            let x = &self.g.clos[c];
            let a = self.g.tuple_of(a);
            (x.kind, self.g.subst(x.params, a), self.g.subst(x.ret, a))
        } else {
            let x = self.clo_of(me);
            (x.kind, x.params, x.ret)
        };
        let of = G::flow_tr(kind);
        if of != l && !(kind == CloKind::Gen && l == La::FUSED) {
            return None;
        }
        Some((
            kind,
            if !kind.is_coroutine() {
                Ty::NONE
            } else {
                self.pair(params).1
            },
            ret,
        ))
    }
    fn agreed(&mut self, it: ATyId, tr: Asks, a: Ty) -> Option<Ty> {
        if ![La::SHL, La::SHR, La::ADD, La::SUB, La::MUL, La::DIV, La::REM, La::BITAND, La::BITOR, La::BITXOR]
            .iter()
            .any(|l| tr == self.lang_tr(*l))
        {
            return None;
        }
        let me = self.pair(a).0;
        if me.is_local() || mods(me) != 0 || !matches!(self.g.itself(me), Some(Tk::Param(_) | Tk::Proj(..))) {
            return None;
        }
        let mut r = None;
        for i in 0..self.env.len() {
            let b = self.env[i];
            if b.tr != tr || self.same(b.args, a) == Answer::No {
                continue;
            }
            let t = self.env.iter().find_map(|c| {
                if c.tr == Asks::item(it) {
                    let (x, t) = self.pair(c.args);
                    (x == b.args).then_some(t)
                } else {
                    None
                }
            })?;
            if t.is_local() || r.is_some_and(|r| r != t) {
                return None;
            }
            r = Some(t);
        }
        r
    }
    /// The operators that trait `tr` stands for, if it does so for what is at `tk`.
    #[cold]
    fn signs_of(&self, tr: TraitId, tk: u32) -> Option<std::ops::Range<u32>> {
        let g = self.g;
        let nth = |l: &[La]| l.iter().position(|x| g.lang_trait(*x) == Some(tr)).map(|i| i as u32);
        if let Some(i) = nth(&SIGNS) {
            Some(k::STAR + i..k::STAR + i + 1)
        } else if let Some(i) = nth(&ASSIGNS) {
            Some(k::MULEQ + i..k::MULEQ + i + 1)
        } else if nth(&[La::EQ]).is_some() {
            Some(k::EQEQ..k::NE + 1)
        } else if nth(&[La::PARTIAL_ORD]).is_some() && crate::spans::in_body(g, tk) {
            Some(k::LT..k::GE + 1)
        } else {
            None
        }
    }
    /// Where the operator of trait `tr` is whose right side ends at `tk`; `tk` if it is none.
    #[cold]
    fn sign_at(&self, tr: TraitId, tk: u32) -> u32 {
        let g = self.g;
        let Some(signs) = self.signs_of(tr, tk) else { return tk };
        let (mut q, mut depth) = (tk, 0);
        while q > 1 {
            let t = g.tok(q);
            if matches!(t.kind(), k::RP | k::RB | k::RC | k::NTC) {
                depth += 1;
            } else if crate::mac::opens(t) {
                if depth == 0 {
                    return tk;
                }
                depth -= 1;
            } else if matches!(t.kind(), k::EOF | 63) {
                return tk;
            } else if depth == 0 && q != tk && signs.contains(&t) {
                return q;
            } else if depth == 0 && matches!(t.kind(), k::SEMI | k::COMMA) {
                return tk;
            }
            q -= 1;
        }
        tk
    }
    #[cold]
    fn unproved(&self, tr: TraitId, a: Ty, site: Written) -> ! {
        self.uncover_fn(a);
        if let Some(asker) = self.asker {
            self.unsatisfied_impl(asker, (tr, a), site.raised_at());
        }
        let g = self.g;
        // What the compiler makes has no text around it that tells more.
        let Some(tk) = site.token() else {
            if !a.is_local() {
                g.unmet(site, tr, a).raise();
            }
            let others = match self.lk_any(self.sh(a)) {
                Lt::Tuple(from) if g.traits[tr].np > 1 => {
                    (1..from.len()).map(|i| self.tn(self.telem(from, i))).collect()
                }
                _ => vec![],
            };
            g.unmet_error(site, tr, &self.tn(self.trself(tr, a)), &others).raise();
        };
        let tk = self.sign_at(tr, tk);
        let sign = crate::wording::operator(g, g.tok(tk)).filter(|_| {
            let signs = self.signs_of(tr, tk);
            signs.is_some_and(|signs| signs.contains(&g.tok(tk)))
        });
        let of_operand = tk;
        let tk = crate::spans::argument(g, tk, Some(tr.into()));
        if tr == FN || tr == FNMUT {
            self.wrong_kind(tr, self.trself(tr, a), tk);
        }
        let me = self.trself(tr, a);
        let is_derived = self.cur.is_some_and(|f| g.fns[f].derived());
        if tr == self.lang_tr(La::EQ) && sign.is_none() && is_derived && !self.implements_any(tr, me) {
            crate::wording::no_operator(g, tk, tr, "==", &self.tn(me), &[]).raise();
        }
        let index = |i: usize| match self.lk_any(self.sh(a)) {
            Lt::Tuple(from) if from.len() == 2 => Some(self.telem(from, i as u32)),
            _ => None,
        };
        let is_index = tr == self.lang_tr(La::INDEX) || g.name(g.traits[tr].name) == "SliceIndex";
        let bracket = if is_index {
            crate::spans::bracket_around(g, tk)
        } else {
            None
        };
        let is_text = |ty: Ty| {
            self.adt_of(ty).is_some_and(|x| {
                let x = &g.adts[x];
                g.in_lib(x.module) && matches!(g.name(x.name), "String" | "Vec")
            })
        };
        if let (Some(open), Some(by)) = (bracket, index(1)) {
            if tr == self.lang_tr(La::INDEX) && (is_text(me) || self.sh(me) == t::STR) {
                self.wrong_index(me, by, open + 1);
            }
            if g.name(g.traits[tr].name) == "SliceIndex" && g.in_lib(g.traits[tr].module) {
                self.wrong_index(by, me, open + 1);
            }
        }
        self.stricter(tr.into(), me, tk);
        self.not_changeable(tr, me, a, tk);
        self.wrong_arguments(tr.into(), a, tk);
        let operator = g.tok(tk - 1);
        if tr == self.lang_tr(La::NOT) && operator == k::BANG || tr == self.lang_tr(La::NEG) && operator == k::MINUS {
            self.no_unary(me, tk);
        }
        let operand = crate::spans::sign_before(g, of_operand);
        if tr == self.lang_tr(La::NOT) || tr == self.lang_tr(La::NEG) {
            if let Some(operand) = operand {
                self.no_unary(me, operand);
            }
        }
        if let (true, Some(added)) = (tr == self.lang_tr(La::ADD) || tr == self.lang_tr(La::ADD_A), index(1)) {
            if is_text(me) && self.tn(me) == "String" && g.tok(tk).kind() != k::IDENT {
                self.not_added(added, tk);
            }
        }
        if sign.is_none() {
            // A number of which no more is known has the type that it would get in the end.
            let settled = self.norm(a, true);
            let env: Vec<Bound> = self.env.iter().filter(|b| !b.args.is_local()).copied().collect();
            if !settled.is_local() && (!a.is_local() || g.lacks_within(tr, settled, &env)) {
                g.unmet_for(Written::at(tk), tr, settled, self.steps_of_proofs(), &env).raise();
            }
        }
        // The arguments of the trait, but not one that is `Self` by default.
        let others: Vec<Ty> = match self.lk_any(self.sh(a)) {
            Lt::Tuple(s) if g.traits[tr].np > 1 => (1..s.len()).map(|i| self.telem(s, i)).collect(),
            _ => vec![],
        };
        let others: Vec<String> = others.into_iter().map(|t| self.tn(t)).filter(|t| *t != self.tn(me)).collect();
        let tk = if sign.as_ref().is_some_and(|sign| sign.ends_with('=')) && matches!(g.tok(tk), k::MULEQ..=k::OREQ) {
            crate::attr::start_of(g, tk)
        } else {
            tk
        };
        // What is compared with a number must be the same, and with a `T: PartialEq`.
        let compares = tr == self.lang_tr(La::EQ) || tr == self.lang_tr(La::PARTIAL_ORD);
        // A type that can be compared with itself alone tells what the other one has to be.
        let compares_with_itself = || {
            let head = self.adt_of(self.sh(me)).map(|a| g.adts[a].ty)?;
            let mut impls = g.impls_for(tr, self.head(head), || None);
            impls.next(g)?;
            impls.next(g).is_none().then_some(())
        };
        let is_lent = |sign: u32| matches!(g.tok(crate::spans::left_operand(g, sign)), k::AND | k::ANDAND);
        if let (true, Some(_), [_]) = (compares, &sign, &others[..]) {
            if !is_lent(tk) && !self.tn(me).starts_with("Pin<") && compares_with_itself().is_some() {
                let right = match self.lk_any(self.sh(a)) {
                    Lt::Tuple(from) => self.telem(from, 1),
                    _ => me,
                };
                let mut e = self.unlike(0, me, right);
                e.tok = tk + 1;
                e.raise();
            }
        }
        if let (true, Some(_), [other]) =
            (compares && !me.is_local() && (self.prim(me) || self.says(tr.into(), me)), &sign, &others[..])
        {
            let mut e = match index(1) {
                Some(right) => self.unlike(0, me, right),
                None => mismatched(tk + 1, format!("expected `{}`, found `{other}`", self.tn(me))),
            };
            e.tok = tk + 1;
            e.raise();
        }
        if let (true, Some(_), Some(right)) = (compares, &sign, index(1)) {
            if let Some(e) = self.compares_reference(tk, tr, me, right) {
                self.with_impls(e).raise();
            }
        }
        if let Some(sign) = sign.filter(|_| !self.implements_any(tr, me)) {
            crate::wording::no_operator(g, tk, tr, &sign, &self.tn(me), &others).raise();
        }
        // `Vec<u8> == Vec<&str>`: it is `u8` that can't be compared.
        let settled = self.norm(a, true);
        if compares && !settled.is_local() {
            let env: Vec<Bound> = self.env.iter().filter(|b| !b.args.is_local()).copied().collect();
            if g.lacks_within(tr, settled, &env) {
                g.unmet_for(Written::at(tk), tr, settled, vec![], &env).raise();
            }
        }
        let e = self.with_impls(g.unmet_error(Written::at(tk), tr, &self.tn(me), &others));
        let known = self.norm(me, false);
        if !known.is_local() {
            e.about(known).raise()
        } else {
            e.raise()
        }
    }
    /// Fails if the fn whose parameters are at `sig` is that of an impl and asks more of `me` than that of the trait.
    #[cold]
    fn stricter(&self, tr: Asks, me: Ty, sig: u32) {
        let g = self.g;
        let Some(f) = g.own_fns().map(|i| &g.fns[i]).find(|f| f.sig == sig) else {
            return;
        };
        let bounds = g.bounds.slice(f.b0 as usize, f.nb as usize);
        if f.sig == 0 || f.self_ty == Ty::NONE || !bounds.iter().any(|b| b.tr == tr) {
            return;
        }
        let real = if tr.is_trait() {
            tr
        } else {
            g.trait_of(tr.expect_item()).into()
        };
        if let Some(at) = crate::spans::own_bound(g, sig, g.traits[real.expect_trait()].name, &self.tn(me)) {
            CompileError::new(at, "impl has stricter requirements than trait")
                .with_code(276)
                .raise();
        }
    }
    /// Fails if trait `tr`, one of `Fn`, `FnMut` and `FnOnce`, does not hold as the parameters are of other types.
    #[cold]
    fn wrong_arguments(&self, tr: Asks, a: Ty, tk: u32) {
        if !matches!(tr.as_trait(), Some(FN | FNMUT | FNONCE)) {
            return;
        }
        let g = self.g;
        let me = self.sh(self.trself(tr.expect_trait(), a));
        let what = match self.tn(me).as_str() {
            name if name.starts_with("{closure") => "closure",
            name if name.starts_with("fn") => "function",
            _ => return,
        };
        // A closure is told of at what it is given to, one in a variable where that is.
        let mut at = tk;
        if what == "closure" && g.tok(tk).kind() != k::IDENT {
            let mut p = tk - 1;
            while !matches!(g.tok(p).kind(), k::LP | k::SEMI | k::LC | k::EOF) {
                p = if matches!(g.tok(p).kind(), k::RP | k::RB | k::RC | k::NTC) {
                    crate::attr::open_of(g, p)
                } else {
                    p
                } - 1;
            }
            if g.tok(p).kind() == k::LP && g.tok(p - 1).kind() == k::IDENT {
                at = if g.tok(p - 2) == k::DOT {
                    p - 1
                } else {
                    crate::spans::path_start(g, p - 1)
                };
            }
        }
        CompileError::new(at, format!("type mismatch in {what} arguments"))
            .with_code(631)
            .raise()
    }
    /// Has the parameter `ty` a bound with trait `tr`?
    #[cold]
    fn says(&self, tr: Asks, ty: Ty) -> bool {
        let g = self.g;
        if self.cur.is_none() {
            return false;
        }
        let f = &g.fns[self.cur.unwrap()];
        let bounds = g.bounds.slice(f.b0 as usize, f.nb as usize);
        bounds
            .iter()
            .any(|b| b.tr == tr && !b.args.is_local() && g.trargs(tr.expect_trait(), &b.args)[0] == ty)
    }
    /// Is there an impl of `tr` for types like `ty`, for any arguments of the trait?
    #[cold]
    fn implements_any(&self, tr: TraitId, ty: Ty) -> bool {
        let g = self.g;
        let ty = self.sh(ty);
        let head = |t: Ty| g.adt(t).map_or(t, |a| a.ty);
        let own = self.adt_of(ty).map_or(ty, |a| g.adts[a].ty);
        let number = matches!(self.lk_any(ty), Lt::IntVar | Lt::FloatVar) && mods(ty) == 0;
        let list = |t: Ty| mods(t) == 0 && !t.is_local() && matches!(g.itself(t), Some(Tk::Array(..) | Tk::Slice(_)));
        number
            || self.says(tr.into(), ty)
            || g.impls_of(tr).into_iter().map(|i| &g.timpls[i]).any(|im| {
                !im.neg && !im.args.is_local() && {
                    let of = g.trargs(tr, &im.args)[0];
                    let (kind, inner) = if is_ptr(of) { g.deref(of) } else { (0, of) };
                    let (own_kind, own_inner) = if mods(ty) != 0 { self.der(ty) } else { (0, own) };
                    // `impl<T: ..> Tr for T` is for few, as fn pointers; `for &T` is for those whose `T` has it.
                    kind == own_kind
                        && if matches!(g.kind(inner), Tk::Param(_)) {
                            kind > MUTREF || kind != 0 && self.implements_any(tr, own_inner)
                        } else {
                            list(inner) && (list(own_inner) || matches!(self.lk_any(own_inner), Lt::Array(..)))
                                || self.is_tuple_like(inner, own_inner)
                                || head(inner) == self.adt_of(own_inner).map_or(own_inner, |a| g.adts[a].ty)
                        }
                        && self.parts_implement(tr, im, inner, if mods(ty) != 0 { own_inner } else { ty })
                }
            })
    }
    /// Fails if `ty`, a field of a type that derives `PartialEq`, can be compared with nothing: rustc finds that in the
    /// `==` that the derive makes. In an enum references are compared.
    #[cold]
    pub fn compared_by_derive(&self, ty: Ty, is_enum: bool, tk: u32) {
        let tr = self.lang_tr(La::EQ);
        if !self.implements_any(tr, ty) {
            let name = format!("{}{}", if is_enum { "&" } else { "" }, self.tn(ty));
            crate::wording::no_operator(self.g, tk, tr, "==", &name, &[]).raise();
        }
    }
    /// `own` is like the type `of` that impl `im` of `tr` is for. Do its parts have an impl of the trait where that one
    /// asks for it?
    fn parts_implement(&self, tr: TraitId, im: &TImpl, of: Ty, own: Ty) -> bool {
        let g = self.g;
        let parts_of_impl: Vec<Ty> = match g.kind(of) {
            Tk::Tuple(parts) | Tk::App(_, parts) => g.list(parts).to_vec(),
            Tk::Array(part, _) | Tk::Slice(part) => vec![part],
            _ => return true,
        };
        let parts: Vec<Ty> = match self.lk_any(own) {
            Lt::Tuple(parts) | Lt::App(_, parts) => self.telems(parts).collect(),
            Lt::Array(part, _) | Lt::Slice(part) => vec![part],
            _ => return true,
        };
        let bounds = g.bounds.slice(im.b0 as usize, im.nb as usize);
        let asks = |part: Ty| bounds.iter().any(|b| b.tr == tr && g.bself(b) == part);
        let mut both = parts_of_impl.into_iter().zip(parts);
        both.all(|(part, own)| {
            // `impl PartialEq<ByteStr> for Vec<u8>` is for none but that.
            let is_other = !g.hasp(part) && !own.is_local() && part != own;
            !is_other && (!asks(part) || self.implements_any(tr, own))
        })
    }
    /// Is `own` a tuple of as many as the type `of` of an impl is?
    fn is_tuple_like(&self, of: Ty, own: Ty) -> bool {
        match (self.g.kind(of), self.lk_any(own)) {
            (Tk::Tuple(of), Lt::Tuple(own)) => of.len() == own.len(),
            _ => false,
        }
    }
    /// What bounds of the impl say that its parameter `t` is, without settling it: `I: Iterator<Item = &T>`.
    #[cold]
    fn said_of(&mut self, im: &TImpl, gv: u32, t: Ty, tk: u32) -> Option<Ty> {
        for b in self.g.bounds.slice(im.b0 as usize, im.nb as usize) {
            if b.tr.as_item().is_none() {
                continue;
            }
            let a = self.inst(b.args, gv);
            let (x, mut w) = self.pair(a);
            let x = self.norm(x, false);
            let Some(mut y) = self.try_proj(b.tr.expect_item(), x, tk) else {
                continue;
            };
            loop {
                let ((k, i), (l, j)) = (self.deref_ty(w), self.deref_ty(y));
                if k == 0 || k != l {
                    break;
                }
                (w, y) = (i, j);
            }
            if self.sh(w) == self.sh(t) && self.sh(y) != self.sh(t) {
                return Some(self.norm(y, false));
            }
        }
        None
    }
    /// `None`: inference must get further first.
    fn try_proj(&mut self, it: ATyId, a: Ty, tk: u32) -> Option<Ty> {
        let g = self.g;
        let tr = g.trait_of(it);
        if self.projd > 256 {
            fail(tk, format!("overflow evaluating the requirement `{}`", g.brname(tr.into(), a)));
        }
        if !self.spec {
            self.fuel = FUEL;
        }
        // What was left open counts only while nothing is decided: whoever decides asks again, and that settles its
        // variable.
        if !self.spec || self.projd == 0 {
            while let Some(k) = self.loose.1.pop() {
                self.projs.remove(&k);
            }
        }
        let mut a = a;
        let (ta, own) = self.own_split(it, a);
        // Deep in others, as in `a.chain(b).chain(c)`: each asks twice for what is in it.
        let key = if self.projd != 0 && own.is_none() {
            let (mut k, mut top) = (vec![it.bits()], 0);
            // what a parameter is depends on the bounds, of which more may come
            let ok = self.spell(a, &mut k, &mut top);

            if top & PARAMS != 0 {
                k.push(self.env.len() as u32);
            }
            ok.then_some((k, top))
        } else {
            None
        };
        if let Some((k, t)) = key.as_ref().and_then(|k| Some((&k.0, self.projs.get(&k.0)?.0))) {
            // What depends on an open one is open, too.
            if self.loose.1.contains(k) {
                self.loose.0 += 1;
            }
            self.turned_up(t);
            return Some(t);
        }
        self.projd += 1;
        let p = self.select(tr, ta, self.projd);
        let key = if matches!(p, Pick::No) { None } else { key };
        let loose = self.loose.0;
        let r = match p {
            Pick::Builtin if it == OUTPUT => {
                let (f, l) = self.pair(a);
                let (_, p, r) = self.callable(f).unwrap();
                if !self.spec {
                    self.unify(p, l);
                }
                Some(r)
            }
            Pick::Builtin if let Some(l) = g.innate(tr) => self.innate_type(l, it, ta),
            Pick::Builtin if let Some((kind, r, ret)) = self.flows(tr, a) => {
                if kind.is_coroutine() {
                    let l = self.pair(a).1;
                    if !self.spec {
                        self.unify(r, l);
                    }
                }
                Some(if !kind.is_coroutine() {
                    ret
                } else {
                    let (y, r) = self.pair(ret);
                    if it == g.traits[tr].t0 {
                        y
                    } else {
                        r
                    }
                })
            }
            Pick::No | Pick::Builtin => Some(self.noproj(it, a, tk)),
            Pick::Maybe => {
                if own.is_none() {
                    self.agreed(it, tr.into(), a)
                } else {
                    None
                }
            }
            Pick::Env(i) => {
                if !self.spec {
                    let b = self.env[i].args;
                    self.unify(b, ta);
                    a = self.norm(a, false);
                }
                if own.is_some()
                    && a.is_local()
                    && !self.norm(ta, false).is_local()
                    && !self
                        .env
                        .iter()
                        .any(|b| b.tr == Asks::item(it) && self.same(self.pair(b.args).0, a) != Answer::No)
                {
                    Some(self.rigid(it, a))
                } else if a.is_local() {
                    self.bound_to(it, |s, x| s.same(x, a) == Answer::Yes)
                } else {
                    let hit = self.bound_to(it, |s, x| x == a || x.is_local() && s.same(x, a) == Answer::Yes);
                    Some(hit.unwrap_or_else(|| self.opaque(it, a)))
                }
            }
            Pick::Impl(i, gv) => {
                let im = g.timpls[i];
                if !self.spec {
                    let t = self.inst(im.args, gv);
                    if !self.unify(t, ta) {
                        self.unproved(tr, ta, Written::at(tk));
                    }
                }
                let k = g.iitem(it.def(), tr);
                let mut v = g.iitems[(im.items + k) as usize];
                let (mut im, mut gv) = (im, gv);
                if im.dfl | im.par.is_some() {
                    if let Some(p) = im.par.get().filter(|_| v.is_none()) {
                        let (p, w) = g.climb(p, k);
                        (im, v, gv) = (g.timpls[p], w, self.ltl.len() as u32);
                        self.ltl.resize(self.ltl.len() + im.np as usize, Ty::NONE);
                        let old = self.mrlx.replace(im.rlx);
                        self.mat(im.args, ta, gv);
                        self.mrlx = old;
                        for i in gv..gv + im.np {
                            if self.ltl[i as usize] == Ty::NONE {
                                let v = self.newvar(false);
                                self.ltl[i as usize] = v;
                            }
                        }
                    }
                    // Another impl may say otherwise for some of the types.
                    if g.is_default(&im, k) {
                        self.projd -= 1;
                        let a = self.norm(a, false);
                        return if a.is_local() {
                            None
                        } else if self.conc(a) {
                            g.try_proj(it, a)
                        } else {
                            Some(self.opaque(it, a))
                        };
                    }
                }
                if v.is_none() {
                    if g.skips(&im, k) {
                        fail(tk, "the size for values of type `Self` cannot be known at compilation time");
                    }
                    g.no_type(it, &im)
                }
                let gw = if let Some(o) = own {
                    self.with_own(gv, im.np, o)
                } else {
                    gv
                };
                // A parameter that only a bound of the impl settles; first if the type is one of what it stands for.
                let settle = |f: &mut Self| {
                    for b in g.bounds.slice(im.b0 as usize, im.nb as usize) {
                        if !b.tr.is_trait() {
                            let a = f.inst(b.args, gv);
                            f.oblige(b.tr, a, Written::at(tk));
                        }
                    }
                };
                let first = !self.spec
                    && g.hasj(v.ty())
                    && (gv..gv + im.np).any(|i| {
                        let t = self.ltl[i as usize];
                        self.norm(t, false).is_local()
                    });
                if first {
                    settle(self);
                }
                let mut t = self.inst(v.ty(), gw);
                if !first && self.norm(t, false).is_local() {
                    if !self.spec {
                        settle(self);
                    } else if self.is_var(t) {
                        t = self.said_of(&im, gv, t, tk).unwrap_or(t);
                    }
                }
                // Only a bound could settle it, and nobody has asked for that yet.
                if self.spec
                    && key.is_some()
                    && ((gv..gv + im.np).any(|i| {
                        let v = self.ltl[i as usize];
                        self.is_var(v) && self.occurs(self.sh(v), t) && !self.occurs(self.sh(v), ta)
                    }) || self.has_new(t, ta))
                {
                    self.loose.0 += 1;
                }
                Some(self.norm(t, false))
            }
        };
        self.projd -= 1;
        if let (Some(k), Some(t)) = (key, r) {
            let t = self.norm(t, false);
            let (k, mut top) = k;
            let had = top & PARAMS;
            if self.spell(t, &mut vec![], &mut top) && top & PARAMS == had {
                (self.projt, self.projp) = (self.projt.max(top & !PARAMS), self.projp || top & PARAMS != 0);
                self.used = true;
                if self.spec && self.loose.0 != loose {
                    self.loose.1.push(k.clone());
                }
                self.projs.insert(k, (t, top));
            }
        }
        if let Some(t) = r {
            self.turned_up(t);
        }
        r
    }
    /// Spells type `t` out. A variable is there until it is solved. `top`: how many local types it needs; `PARAMS`: it
    /// has a parameter.
    #[cold]
    fn spell(&self, t: Ty, o: &mut Vec<u32>, top: &mut u32) -> bool {
        let t = self.sh(t);
        if !t.is_local() {
            o.push(t.bits());
            if self.g.hasp(t) {
                *top |= PARAMS;
            }
            return true;
        }
        *top = *top & PARAMS | (*top & !PARAMS).max(t.local_number() + 1);
        if mods(t) != 0 {
            let (k, x) = self.der(t);
            o.extend([NONE - 1, k as u32]);
            return self.spell(x, o, top);
        }
        let (d, s, n) = match self.lk(t) {
            Lt::App(d, s) => (d.bits(), s, s.len()),
            Lt::Tuple(s) => (NONE - 2, s, s.len()),
            Lt::Slice(e) => {
                o.push(NONE - 5);
                return self.spell(e, o, top);
            }
            Lt::FnPtr(e, _) => {
                o.push(NONE - 6);
                return self.spell(e, o, top);
            }
            Lt::Var | Lt::IntVar | Lt::FloatVar => {
                o.extend([NONE - 4, t.bits()]);
                return true;
            }
            _ => return false,
        };
        o.extend([NONE - 3, d, n]);
        (0..n).all(|i| self.spell(self.telem(s, i), o, top))
    }
    /// Variable `v` is a `to`.
    #[inline]
    pub(super) fn link(&mut self, v: Ty, to: Ty) {
        let i = v.local_number();
        if self.noting != 0 {
            self.noted.push((i, self.lt[i as usize]));
        }
        self.lt[i as usize] = Lt::Link(to);
    }
    /// Begins to note which variables get a type, for `undo_links` or `end_note`.
    fn note_links(&mut self) -> LinkNote {
        self.noting += 1;
        LinkNote {
            noted: self.noted.len(),
            types: self.lt.len(),
            sures: self.sures.len(),
            risks: self.lnt.as_ref().map_or(0, |facts| facts.risks.len()),
            copy: vec![],
        }
    }
    /// The same, to undo them. With DERUST_STRICT it is seen whether that brings all back; where there are many types
    /// only now and then, as each time costs a copy of them.
    fn links_to_undo(&mut self) -> LinkNote {
        let note = self.note_links();
        let n = note.types;
        if self.g.watched && (n < 1 << 10 || crate::util::mix(n as u64, self.p as u64) & 255 == 0) {
            return LinkNote { copy: self.lt.to_vec(), ..note };
        }
        note
    }
    /// Did a variable get a type that was there before `note`?
    fn end_note(&mut self, note: &LinkNote) -> bool {
        let any = self.noted[note.noted..].iter().any(|x| (x.0 as usize) < note.types);
        self.noting -= 1;
        // Who began to note before this one may still want to undo it.
        if self.noting == 0 {
            self.noted.clear();
        }
        any
    }
    /// The local types are what they were at `note`. Copying them all would cost far more than a trial does: a long fn
    /// has a hundred thousand of them, and a bound may be tried with hundreds of impls.
    fn undo_links(&mut self, note: &LinkNote) {
        self.cut_lt(note.types);
        while self.noted.len() > note.noted {
            let (i, old) = self.noted.pop().unwrap();
            if let Some(x) = self.lt.get_mut(i as usize) {
                *x = old;
            }
        }
        self.noting -= 1;
        // What the trial has noted for lints is about its types.
        self.sures.truncate(note.sures);
        if let Some(facts) = &mut self.lnt {
            facts.risks.truncate(note.risks);
        }
        // Something that writes to `lt` without `link` would show here.
        assert!(note.copy.is_empty() || *self.lt == note.copy, "a trial left something in the local types");
    }
    /// Forgets all local types from `n` on, and what is known by them.
    #[inline]
    fn cut_lt(&mut self, n: usize) {
        self.lt.truncate(n);
        while self.moving.last().is_some_and(|x| x.0.local_number() as usize >= n) {
            self.moving.pop();
        }
        let is_gone = |ty: Ty| ty.is_local() && ty.local_number() as usize >= n;
        while self.sures.last().is_some_and(|x| is_gone(x.2)) {
            self.sures.pop();
        }
        if !self.numeq.is_empty() {
            self.numeq.retain(|x| x.0.local_number().max(x.1.local_number()) < n as u32);
        }
        if self.projt as usize > n {
            self.cut_projs(n as u32);
        }
        if !self.wides.is_empty() {
            self.first_wide();
        }
        if self.telling {
            self.cut_told(n as u32);
        }
    }
    /// What is noted to explain an error is not about variables that are gone: others may get their numbers.
    #[cold]
    fn cut_told(&mut self, n: u32) {
        let is_there = |ty: Ty| !ty.is_local() || ty.local_number() < n;
        self.origins.retain(|x| is_there(x.var));
        self.let_types.retain(|x| is_there(x.1.base()));
        self.given_up.retain(|x| is_there(x.1.base()));
    }
    #[cold]
    #[inline(never)]
    fn cut_projs(&mut self, n: u32) {
        self.projs.retain(|_, v| v.1 & !PARAMS <= n);
        self.projt = self.projs.values().map(|v| v.1 & !PARAMS).max().unwrap_or(0);
    }
    /// Forgets the bounds from `n` on, and what they told.
    #[inline]
    fn cut_env(&mut self, n: usize) {
        if self.projp && self.env.len() > n {
            self.projs.retain(|_, v| v.1 & PARAMS == 0);
            self.projp = false;
        }
        self.env.truncate(n);
    }
    /// What bounds in scope say that associated type `it` is. Those that are written go before what a trait says of its
    /// associated types.
    #[inline]
    fn bound_to(&self, it: ATyId, f: impl Fn(&Self, Ty) -> bool) -> Option<Ty> {
        let mut r = None;
        for (i, b) in self.env.iter().enumerate() {
            if b.tr != Asks::item(it) {
                continue;
            }
            let (x, t) = self.pair(b.args);
            if r.is_some() && self.saids.binary_search(&(i as u32)).is_ok() || !f(self, x) {
                continue;
            }
            if !self.saids.binary_search(&(i as u32)).is_ok() {
                return Some(t);
            }
            r = Some(t);
        }
        r
    }
    /// `G::innate_type` for associated type `it` of a type that is not known all through. `None`: not yet.
    #[cold]
    fn innate_type(&mut self, la: La, it: ATyId, a: Ty) -> Option<Ty> {
        if self.conc(a) {
            return Some(self.g.innate_type(la, a));
        }
        let t = self.sh(a);
        if self.is_var(t) {
            return None;
        }
        let e = if mods(t) != 0 {
            t::U8
        } else if la == La::DISCR {
            if let Some(d) = self.adt_of(t) {
                let d = &self.g.adts[d];
                return Some(if !d.is_enum() {
                    t::U8
                } else if d.int_type().is_none() {
                    t::ISIZE
                } else {
                    d.int_type().unwrap()
                });
            }
            t
        } else {
            let mut e = self.end_var(t);
            while mods(e) == 0 && !e.is_local() && !e.is_prim() && self.g.tail(e) == OPEN_TAIL {
                e = self.g.tail_type(e);
            }
            e
        };
        if self.is_var(e) {
            return None;
        }
        if self.is_param(e) && (la == La::DISCR || self.may_open(e) || self.g.open_proj(e)) {
            let a = self.norm(e, false);
            return Some(self.opaque(it, a));
        }
        if la == La::DISCR {
            return Some(t::U8);
        }
        if e == t::STR || !self.unsized_(e) {
            return Some(if e == t::STR { t::USIZE } else { t::UNIT });
        }
        if self.dynamic(e) {
            let m = self.g.lang_adt(La::DYNMETA);
            if m.row() == 0 {
                self.err("unsupported: the metadata of a trait object: core has no `DynMetadata`");
            }
            return Some(self.apply(self.p, self.g.adts[m].ty, &[e]));
        }
        Some(t::USIZE)
    }
    /// An associated type that only an instance knows. What its trait says of it is assumed when it first turns up, but
    /// not for one that only another bound names: each of ndarray's `Dimension` brings ten more, and those ten each.
    fn opaque(&mut self, it: ATyId, a: Ty) -> Ty {
        let t = self.g.intern(Tk::Proj(it, a));
        if !self.implying {
            self.know_proj(t);
        } else if !self.unasked.contains(&t) {
            self.unasked.push(t);
        }
        t
    }
    /// Something is asked about type `t`: if only a bound has named it until now, its own come into `env`.
    #[inline]
    pub(super) fn ask_about(&mut self, t: Ty) {
        if !self.unasked.is_empty() && !t.is_local() && self.g.hasj(t) {
            self.know_unasked(t);
        }
    }
    #[cold]
    fn know_unasked(&mut self, t: Ty) {
        if !self.unasked.contains(&t) || self.seenp.contains(&t) {
            return;
        }
        // Whether `t` is known does not depend on what its bounds name.
        let missed = self.missed;
        self.know_proj(t);
        self.missed = missed;
    }
    /// An associated type is `t`. Where code meets it, not a bound, all may be asked about it and what is in it.
    #[inline]
    fn turned_up(&mut self, t: Ty) {
        if !self.implying && !self.unasked.is_empty() && !t.is_local() && self.g.hasj(t) {
            self.know_parts(t);
        }
    }
    #[cold]
    fn know_parts(&mut self, t: Ty) {
        for i in 0..self.unasked.len() {
            let x = self.unasked[i];
            if self.g.names_proj(t, &|part| part == x) {
                self.know_unasked(x);
            }
        }
    }
    /// Assumes what its trait says of the opaque associated type `t`.
    fn know_proj(&mut self, t: Ty) {
        let g = self.g;
        let Tk::Proj(it, a) = g.kind(t) else {
            return;
        };
        if (self.seenp.len() < 40 || self.nest < 2)
            && !self.seenp.contains(&t)
            && !g.projects(t, if self.said { DEEP } else { 64 })
        {
            self.seenp.push(t);
            self.nest += 1;
            let implying = std::mem::replace(&mut self.implying, true);
            let x = &g.atys[it];
            let (a, o) = g.own_split(it, a);
            let l = if o == t::UNIT {
                g.trargs(x.of.expect_trait(), &a).to_vec()
            } else {
                [g.trargs(x.of.expect_trait(), &a), g.tuple_of(o)].concat()
            };
            let old = std::mem::replace(&mut self.said, true);
            // First what its associated types are: supertraits may name them, and so on without end if they are not
            // known.
            for bind in [true, false] {
                for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                    if (!b.tr.is_trait()) == bind {
                        let args = g.subst(b.args, &l);
                        self.assume(Bound { tr: b.tr, args });
                    }
                }
            }
            self.said = old;
            self.implying = implying;
            self.nest -= 1;
        }
    }
    /// The same, asked by itself.
    #[cold]
    pub(super) fn may_implement(&mut self, tr: TraitId, args: Ty) -> bool {
        self.fuel = FUEL;
        self.may(tr.into(), args, 0)
    }
    /// Can `args: tr` be ruled out? Used on bounds of impls that are only considered.
    fn may(&mut self, tr: Asks, args: Ty, depth: u32) -> bool {
        if tr.is_trait() {
            // Deep down the same questions come again and again, as with the numbers of typenum: what is known is
            // remembered.
            if depth > 2 && !self.coh && self.g.ready.peek() >= 2 {
                let a = self.norm(args, false);
                if self.conc(a) {
                    return self.g.holds(tr, a, 0)
                        || self.env.iter().any(|b| b.tr == tr && self.same(b.args, a) == Answer::Yes);
                }
            }
            if matches!(self.select(tr.expect_trait(), args, depth), Pick::No) {
                return false;
            }
            let t = self.g.traits[tr.expect_trait()];
            if !self.coh || t.ns == 0 {
                return true;
            }
            // An impl elsewhere would need those of the supertraits too.
            let args = self.sh(args);
            let gv = self.ltl.len() as u32;
            if t.np == 1 {
                self.ltl.push(args);
            } else {
                for i in 0..t.np {
                    let Lt::Tuple(s) = self.lk(args) else { unreachable!() };
                    let a = self.telem(s, i);
                    self.ltl.push(a);
                }
            }
            return self.g.bounds.slice(t.b0 as usize, t.ns as usize).iter().all(|b| {
                let a = self.inst(b.args, gv);
                self.may(b.tr, a, depth + 1)
            });
        }
        let (a, t) = self.pair(args);
        let a = self.norm(a, false);
        match self.try_proj(tr.expect_item(), a, self.p) {
            Some(x) => self.same(x, t) != Answer::No,
            None => true,
        }
    }
    fn pair(&self, args: Ty) -> (Ty, Ty) {
        let args = self.sh(args);
        let Lt::Tuple(s) = self.lk(args) else { unreachable!() };
        (self.telem(s, 0), self.telem(s, 1))
    }
    /// Does a type contain itself? Nothing is of such a type.
    fn endless(&self, t: Ty, depth: u32) -> bool {
        if depth > 40 {
            return true;
        }
        let t = self.sh(t);
        if !t.is_local() {
            return false;
        }
        if mods(t) != 0 {
            return self.endless(t.base(), depth + 1);
        }
        match self.lk(t) {
            Lt::Array(e, _)
            | Lt::Slice(e)
            | Lt::FnDef(_, e)
            | Lt::FnPtr(e, _)
            | Lt::Ptr(e)
            | Lt::Opq(_, e)
            | Lt::Dyn(_, e, _) => self.endless(e, depth + 1),
            Lt::Tuple(s) | Lt::App(_, s) => (0..s.len()).any(|i| self.endless(self.telem(s, i), depth + 1)),
            _ => false,
        }
    }
    /// Could both impls apply to one type?
    pub fn conflict(&mut self, a: &TImpl, b: &TImpl) -> bool {
        self.exact = true;
        let r = self.conflict1(a, b);
        self.exact = false;
        r
    }
    /// Is each type of impl `t` one of impl `p`, whichever lifetimes they bind?
    pub fn holds_all_of(&mut self, p: &TImpl, t: &TImpl) -> bool {
        self.reset();
        self.used = true;
        self.inbody = true;
        self.p = t.tok;
        let x = self.fresh(p.np);
        let s = self.inst(p.args, x);
        self.unify(s, t.args)
    }
    /// Are they only for different types because these bind other lifetimes?
    pub fn near(&mut self, a: &TImpl, b: &TImpl) -> bool {
        (self.g.marked(a.args) || self.g.marked(b.args)) && self.conflict1(a, b)
    }
    fn conflict1(&mut self, a: &TImpl, b: &TImpl) -> bool {
        self.reset();
        self.used = true;
        self.inbody = true;
        self.spec = true;
        self.coh = true;
        self.fuel = FUEL;
        self.p = a.tok;
        if self.g.aliased.load(std::sync::atomic::Ordering::Relaxed) {
            self.any_alias();
        }
        let (x, y) = (self.fresh(a.np), self.fresh(b.np));
        let (s, t) = (self.inst(a.args, x), self.inst(b.args, y));
        self.unify(s, t)
            && ![(a, x), (b, y)].iter().any(|(m, gv)| {
                (0..m.np).any(|i| {
                    let t = self.ltl[(gv + i) as usize];
                    (i > 63 || m.rlx >> i & 1 == 0) && self.unsized_(t) || self.endless(t, 0)
                })
            })
            && self.may_all_hold(&[(a, x), (b, y)])
            && {
                // Auto traits came last: they look into types that the other bounds may rule out.
                let l = [(a, x), (b, y)]
                    .iter()
                    .flat_map(|(m, gv)| {
                        self.g
                            .bounds
                            .slice(m.b0 as usize, m.nb as usize)
                            .iter()
                            .map(|b| (b.tr, b.args, *gv))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let l = if self.hid.is_empty() {
                    l
                } else {
                    [l, self.alias_bounds().into_iter().map(|(tr, a)| (tr, a, NONE)).collect()].concat()
                };
                // With associated types in the heads the bounds are asked once more: only then it may be known what
                // these are, and with that what a parameter is.
                self.together(l.clone())
                    && (!(self.g.hasj(a.args) || self.g.hasj(b.args))
                        || self.still_same(a.args, x, b.args, y) && self.together(l))
            }
    }
    /// May each bound of these impls hold, whose parameters are from the given place on in `ltl`? Auto traits come
    /// last, as they look into types that the other bounds may rule out.
    fn may_all_hold(&mut self, impls: &[(&TImpl, u32); 2]) -> bool {
        // One bound may have no end while another one says no at once. So each gets a little first, and only those for
        // which that was not enough are asked again.
        const LITTLE: u32 = 200;
        let g = self.g;
        for auto in [false, true] {
            let mut hard = vec![];
            for (m, gv) in impls {
                for b in g.bounds.slice(m.b0 as usize, m.nb as usize) {
                    if g.is_auto(b.tr) != auto {
                        continue;
                    }
                    self.fuel = LITTLE;
                    let args = self.inst(b.args, *gv);
                    if !self.may(b.tr, args, 1) {
                        return false;
                    }
                    if self.fuel == 0 {
                        hard.push((b.tr, args));
                    }
                }
            }
            self.fuel = FUEL;
            if !hard.into_iter().all(|(tr, args)| self.may(tr, args, 1)) {
                return false;
            }
        }
        true
    }
    /// Are `a` and `b` the same now that more is known? They may be if one has no end.
    #[cold]
    fn still_same(&mut self, a: Ty, x: u32, b: Ty, y: u32) -> bool {
        guard(|| {
            let (s, t) = (self.inst(a, x), self.inst(b, y));
            self.unify(s, t)
        })
        .unwrap_or(true)
    }
    /// With `with_negative_coherence`: does a negative impl deny a bound of one of two impls, or what follows from it,
    /// for all types that both are for?
    #[cold]
    #[inline(never)]
    pub fn denied(&mut self, a: &TImpl, b: &TImpl) -> bool {
        let (g, a_, b_) = (self.g, a, b);
        if !g.feat(crate::mac::NEGCO) {
            return false;
        }
        self.reset();
        self.used = true;
        self.inbody = true;
        self.spec = true;
        self.fuel = FUEL;
        self.p = a.tok;
        let (x, y) = (self.fresh(a.np), self.fresh(b.np));
        let (s, t) = (self.inst(a.args, x), self.inst(b.args, y));
        if !self.unify(s, t) {
            return false;
        }
        // What is open is any type: a parameter, of which nothing is known.
        for (k, gv) in (x..x + a.np).chain(y..y + b.np).enumerate() {
            let t = self.ltl[gv as usize];
            if self.is_var(t) {
                self.unify(t, Ty::param(k as u32));
            }
        }
        // The bounds of an impl and what follows from them.
        let mut all = |m: &TImpl, gv: u32| {
            let mut l: Vec<Bound> = vec![];
            for b in g.bounds.slice(m.b0 as usize, m.nb as usize) {
                if b.tr.is_trait() {
                    let a = self.inst(b.args, gv);
                    let a = self.norm(a, false);
                    if !a.is_local() {
                        l.push(Bound { tr: b.tr, args: a });
                    }
                }
            }
            let mut i = 0;
            while i < l.len() && i < 1000 {
                let Bound { tr, args } = l[i];
                let (t, up) = (g.traits[tr.expect_trait()], g.trargs(tr.expect_trait(), &args).to_vec());
                for b in g.bounds.slice(t.b0 as usize, t.ns as usize) {
                    if b.tr.is_trait() {
                        let n = Bound { tr: b.tr, args: g.subst(b.args, &up) };
                        if !l.contains(&n) {
                            l.push(n);
                        }
                    }
                }
                i += 1;
            }
            l
        };
        let (l, m) = (all(a, x), all(b, y));
        let r = [(&l, &m), (&m, &l)].into_iter().any(|(env, l)| {
            self.cut_env(0);
            self.env.extend(env.iter().copied());
            l.iter().any(|b| {
                g.impls_of(b.tr.expect_trait()).into_iter().any(|j| {
                    let m = g.timpls[j];
                    m.neg
                        && self.is_for(&m, b.args, 0)
                        && !(g.head_lifes(m.tok) & 6 != 0 && (g.head_lifes(a_.tok) | g.head_lifes(b_.tok)) & 2 == 0)
                })
            })
        });
        r
    }
    /// The last word on a conflict: may all of these bounds hold together? Where one impl alone can prove a bound, its
    /// types are those of the impl.
    #[cold]
    #[inline(never)]
    fn together(&mut self, mut todo: Vec<(Asks, Ty, u32)>) -> bool {
        for _ in 0..200 {
            let (mut on, mut left) = (false, vec![]);
            for (tr, raw, gv0) in todo {
                // An associated type in it may be known by now.
                let args = if gv0 == NONE { raw } else { self.inst(raw, gv0) };
                if !tr.is_trait() {
                    let (a, t) = self.pair(args);
                    let a = self.norm(a, false);
                    if let Some((im, gv, x)) = self.left_to_bounds(tr.expect_item(), a) {
                        if !self.unify(x, t) {
                            return false;
                        }
                        for b in self.g.bounds.slice(im.b0 as usize, im.nb as usize) {
                            left.push((b.tr, b.args, gv));
                        }
                        on = true;
                        continue;
                    }
                    match self.try_proj(tr.expect_item(), a, self.p) {
                        Some(x) => {
                            if !self.unify(x, t) {
                                return false;
                            }
                            on = true;
                        }
                        None => left.push((tr, raw, gv0)),
                    }
                    continue;
                }
                let asked = tr.expect_trait();
                match self.select(asked, args, 1) {
                    Pick::No => return false,
                    Pick::Impl(i, gv) if self.knowable(asked, args) => {
                        let im = self.g.timpls[i];
                        let t = self.inst(im.args, gv);
                        if !self.unify(t, args) {
                            return false;
                        }
                        for b in self.g.bounds.slice(im.b0 as usize, im.nb as usize) {
                            left.push((b.tr, b.args, gv));
                        }
                        on = true;
                    }
                    Pick::Maybe if gv0 != NONE && self.only_one(asked, raw, args) => {
                        on = true;
                        left.push((tr, raw, gv0));
                    }
                    Pick::Maybe | Pick::Impl(..) => left.push((tr, raw, gv0)),
                    _ => {}
                }
            }
            if !on || left.is_empty() {
                return true;
            }
            todo = left;
        }
        true
    }
    /// Finds a waiting bound for which only one impl is left if each is asked for all its bounds together, and gives it
    /// the types of that. Was there one?
    #[cold]
    #[inline(never)]
    pub(super) fn settle_impls(&mut self) -> bool {
        for i in 0..self.pending.len() {
            let Ob { tr, args, tk, .. } = self.pending[i];
            if !tr.is_trait() || self.env.iter().any(|b| b.tr == tr && self.same(b.args, args) != Answer::No) {
                continue;
            }
            let me = self.trself(tr.expect_trait(), args);
            // For a type that nobody knows no impl is chosen, as with rustc, even if there is only one. Nor for an open
            // number, whose impls are those of many types: `head` names one of them.
            if self.is_var(me) || self.open_number(me) {
                continue;
            }
            let fit = self.fitting(tr.expect_trait(), args, Some(tk));
            if let [im] = fit[..] {
                if self.told_by_only(&im, args) {
                    return true;
                }
            }
        }
        false
    }
    /// Is `t` a number of which only that is known, or whether it is a float?
    pub(super) fn open_number(&self, t: Ty) -> bool {
        let t = self.sh(t);
        t.is_local() && mods(t) == 0 && matches!(self.lk(t), Lt::IntVar | Lt::FloatVar)
    }
    /// `im` is the only impl that `args` may mean: takes its types. Is more known now?
    #[cold]
    fn told_by_only(&mut self, im: &TImpl, args: Ty) -> bool {
        let note = self.note_links();
        let gv = self.ltl.len() as u32;
        self.told_by(im, args);
        self.items_told(im, args, gv);
        self.end_note(&note)
    }
    /// The bounds that wait for an associated type of `args`, for which only `im` is left, with its parameters from
    /// `gv` on: they get what `im` says.
    #[cold]
    fn items_told(&mut self, im: &TImpl, args: Ty, gv: u32) {
        let g = self.g;
        for i in 0..self.pending.len() {
            let Ob { tr, args: a, .. } = self.pending[i];
            if tr.as_item().is_none() {
                continue;
            }
            let it = tr.expect_item();
            if !g.atys[it].of.is_trait(im.tr) {
                continue;
            }
            let (a, t) = self.pair(a);
            let (ta, own) = self.own_split(it, a);
            if own.is_some() || self.same(ta, args) != Answer::Yes {
                continue;
            }
            let v = g.iitems[(im.items + g.iitem(it.def(), im.tr)) as usize];
            if v.is_none() || g.is_default(im, g.iitem(it.def(), im.tr)) {
                continue;
            }
            let x = self.inst(v.ty(), gv);
            self.unify(x, t);
        }
    }
    /// Makes `args` a type that `im` is for. Do all its bounds hold then, once those on associated types and on
    /// parameters of an `Fn` have said what they can?
    #[cold]
    fn told_by(&mut self, im: &TImpl, args: Ty) -> bool {
        let old = std::mem::replace(&mut self.spec, true);
        let ok = self
            .told_by_head(im, args)
            .is_some_and(|gv| self.items_say(im, gv) && self.may_hold(im, gv));
        self.spec = old;
        ok
    }
    /// The parameters of `im`, from where on in `ltl`, if it is for `args`.
    pub(super) fn told_by_head(&mut self, im: &TImpl, args: Ty) -> Option<u32> {
        let gv = self.ltl.len() as u32;
        for _ in 0..im.np {
            let v = self.newvar(false);
            self.ltl.push(v);
        }
        let head = self.inst(im.args, gv);
        self.fuel = FUEL;
        self.unify(head, args).then_some(gv)
    }
    /// Takes what the bounds of `im` on associated types say. Do they fit?
    pub(super) fn items_say(&mut self, im: &TImpl, gv: u32) -> bool {
        let bounds = self.g.bounds.slice(im.b0 as usize, im.nb as usize);
        bounds.iter().filter(|b| b.tr.as_item().is_some()).all(|b| {
            let a = self.inst(b.args, gv);
            let (a, t) = self.pair(a);
            let a = self.norm(a, false);
            if b.tr == Asks::item(OUTPUT) {
                let (f, l) = self.pair(a);
                return match self.callable(f) {
                    Some((_, p, r)) => self.unify(p, l) && self.unify(r, t),
                    None => true,
                };
            }
            match self.try_proj(b.tr.expect_item(), a, self.p) {
                Some(r) => self.unify(r, t),
                None => true,
            }
        })
    }
    pub(super) fn may_hold(&mut self, im: &TImpl, gv: u32) -> bool {
        let bounds = self.g.bounds.slice(im.b0 as usize, im.nb as usize);
        bounds.iter().all(|b| {
            let a = self.inst(b.args, gv);
            self.may(b.tr, a, 0)
        })
    }
    /// Is each type that impl `a` is for also one of impl `b`?
    #[cold]
    pub fn specializes(&mut self, a: &TImpl, b: &TImpl) -> bool {
        self.enter_wf(a.b0, a.nb, None, a.tok);
        self.spec = true;
        self.fuel = FUEL;
        let t = self.nz(a.args);
        self.is_for(b, t, a.rlx)
    }
    /// What `min_specialization` asks of impl `a`, which specializes one or is for a trait that others may specialize
    /// on: whether it applies must not depend on lifetimes, which are not known when one is chosen. See rustc's
    /// `impl_wf_check/min_specialization.rs`.
    #[cold]
    pub fn applies_always(&mut self, a: &TImpl) {
        let g = self.g;
        self.enter_wf(a.b0, a.nb, None, a.tok);
        self.spec = true;
        self.fuel = FUEL;
        let args = self.nz(a.args);
        let b = a.par.get().map(|p| g.timpls[p]);
        let t = g.traits[a.tr];
        // The arguments of the impl above, but for those that an associated type of others tells.
        let mut up = g.trargs(a.tr, &args).to_vec();
        let (mut has, mut tells) = (vec![], false);
        if let Some(b) = &b {
            if (0..t.nf + t.nc + t.nt).all(|k| g.iitems[(a.items + k) as usize].is_none()) {
                fail(a.tok, "specialization impl does not specialize any associated items");
            }
            let gv = self.ltl.len() as u32;
            if !self.is_for(b, args, a.rlx) {
                return;
            }
            up = (gv..gv + b.np).map(|i| self.norm(self.ltl[i as usize], false)).collect();
            if up.iter().any(|t| t.is_local()) {
                return;
            }
            let l = g.bounds.slice(b.b0 as usize, b.nb as usize);
            has = l.iter().map(|x| Bound { tr: x.tr, args: g.subst(x.args, &up) }).collect();
            let (mut free, mut told) = (vec![], vec![]);
            for x in l.iter().filter(|x| !x.tr.is_trait()) {
                let (x, y) = g.pair(x.args);
                g.params_in(x, &mut free);
                let mut l = vec![];
                g.params_in(y, &mut l);
                told.extend(l.into_iter().filter(|p| !free.contains(p)));
            }
            for i in 0..up.len() {
                if told.contains(&(i as u32)) {
                    up[i] = t::UNIT;
                }
            }
            tells = !told.is_empty();
        }
        let mut l = vec![];
        for t in &up {
            g.params_in(*t, &mut l);
        }
        l.sort_unstable();
        if let Some(w) = l.windows(2).find(|w| w[0] == w[1]) {
            fail(a.tok, format!("specializing impl repeats parameter `{}`", g.tyname(Ty::param(w[0]))));
        }
        self.lifes_once(a, b.as_ref(), tells);
        let clause = |s: &mut Self, l: &[Bound]| {
            let mut l: Vec<Bound> = l.iter().map(|b| Bound { tr: b.tr, args: s.nz(b.args) }).collect();
            g.supers(&mut l);
            l
        };
        let own = clause(self, g.bounds.slice(a.b0 as usize, a.nb as usize));
        // What the types in the head need holds too.
        let mut l = g.trargs(a.tr, &args).to_vec();
        while let Some(t) = l.pop() {
            let t = t.base();
            if let Some(Tk::App(d, ..)) = g.itself(t) {
                let x = &g.adts[d];
                for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                    has.push(Bound { tr: b.tr, args: g.subst(b.args, g.app_list(t)) });
                }
            }
            l.extend(g.parts_of(t));
        }
        has.extend(
            own.iter()
                .filter(|b| b.tr.is_trait() && g.traits[b.tr.expect_trait()].is_always()),
        );
        let has = clause(self, &has);
        // Constants are always `Copy`.
        let (mut q, mut vals) = (a.tok, vec![]);
        while g.tok(q) != kw(s::IMPL) {
            q -= 1;
        }
        if matches!(g.tok(q + 1), k::LT) {
            let mut i = 0;
            g.generics(q + 1, |_, at| {
                if g.tok(at - 1) == kw(s::CONST) {
                    vals.push(Ty::param(i));
                }
                i += 1;
            });
        }
        for b in own {
            if (b.tr == COPY || b.tr == CLONE) && vals.contains(&b.args) {
                continue;
            }
            let mut l = vec![];
            g.params_in(b.args, &mut l);
            if l.is_empty() || has.contains(&b) || b.tr.is_trait() && g.traits[b.tr.expect_trait()].is_mark() {
                continue;
            }
            if !b.tr.is_trait() {
                let (x, y) = g.pair(b.args);
                fail(
                    a.tok,
                    format!(
                        "cannot specialize on associated type `{} == {}`",
                        g.tyname(g.intern(Tk::Proj(b.tr.expect_item(), x))),
                        g.tyname(y)
                    ),
                );
            }
            fail(a.tok, format!("cannot specialize on trait `{}`", g.name(g.traits[b.tr.expect_trait()].name)));
        }
    }
    /// Types say nothing of lifetimes, so this looks at the text of the head: `'static`, or one twice, where the impl
    /// above does not have it. `tells`: an associated type tells parameters of that one, as in `I: Iterator<Item = &'a
    /// T>`; that may include the lifetime.
    fn lifes_once(&self, a: &TImpl, b: Option<&TImpl>, tells: bool) {
        let g = self.g;
        // An associated type in the bounds of `b` that tells a lifetime: the arguments of its trait do not count, since
        // they follow from the type.
        let told = b.is_some_and(|b| {
            let (mut q, mut eq) = (b.tok, false);
            loop {
                match g.tok(q).kind() {
                    k::LC | k::SEMI | k::EOF => return false,
                    k::EQ => eq = true,
                    k::COMMA => eq = false,
                    k::LIFE if eq => return true,
                    _ => {}
                }
                q += 1;
            }
        });
        let of = |im: &TImpl, told: bool| {
            let (mut q, mut own) = (im.tok, vec![]);
            while !matches!(g.tok(q), x if x == kw(s::IMPL)) {
                q -= 1;
                if g.tok(q).kind() == k::LIFE && matches!(g.tok(q - 1), k::LT | k::COMMA) {
                    own.push(g.tok(q));
                }
            }
            let (mut q, mut stat, mut twice, mut seen) = (im.tok, false, None, vec![]);
            if told {
                while g.tok(q) != kw(s::FOR) || g.tok(q + 1) == k::LT {
                    q += 1;
                }
            }
            while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) && g.tok(q) != kw(s::WHERE) {
                let t = g.tok(q);
                if t.kind() == k::LIFE {
                    if g.name(t.payload()).trim_start_matches('\'') == "static" {
                        stat = true;
                    }
                    if own.contains(&t) {
                        if seen.contains(&t) {
                            twice = Some(t);
                        }
                        seen.push(t);
                    }
                }
                q += 1;
            }
            (stat, twice)
        };
        let ((s, t), (s0, t0)) = (of(a, told), b.map_or((false, None), |b| of(b, told)));
        if s && !s0 {
            fail(a.tok, "cannot specialize on `'static` lifetime");
        }
        if let (Some(t), None, false) = (t, t0, tells) {
            fail(
                a.tok,
                format!("specializing impl repeats parameter `'{}`", g.name(t.payload()).trim_start_matches('\'')),
            );
        }
    }
    /// Is `b` an impl for `t`, without variables?
    #[cold]
    fn is_for(&mut self, b: &TImpl, t: Ty, rlx: u64) -> bool {
        let gv = self.ltl.len() as u32;
        self.ltl.resize(self.ltl.len() + b.np as usize, Ty::NONE);
        let old = self.mrlx.replace(b.rlx);
        let fits = self.mat(b.args, t, gv) != Answer::No;
        self.mrlx = old;
        if !fits {
            return false;
        }
        if rlx != 0 && (0..b.np.min(64)).any(|i| b.rlx >> i & 1 == 0 && self.open_in(self.ltl[(gv + i) as usize], rlx))
        {
            return false;
        }
        for i in gv..gv + b.np {
            if self.ltl[i as usize] == Ty::NONE {
                let v = self.newvar(false);
                self.ltl[i as usize] = v;
            }
        }
        let l = self.g.bounds.slice(b.b0 as usize, b.nb as usize);
        // Associated types first, they say what the parameters are that are only in bounds.
        for x in l.iter().filter(|x| !x.tr.is_trait()) {
            let y = self.inst(x.args, gv);
            let (y, t) = self.pair(y);
            let y = self.norm(y, false);
            if let Some(u) = self.try_proj(x.tr.expect_item(), y, self.p) {
                if !self.unify(u, t) {
                    return false;
                }
            }
        }
        l.iter().filter(|x| x.tr.is_trait()).all(|x| {
            let y = self.inst(x.args, gv);
            self.may(x.tr, y, 1)
        })
    }
    /// Requires what the definitions of the types in `t` require of their arguments.
    pub fn wf(&mut self, t: Ty, tk: u32) {
        let t = self.sh(t);
        let t = if mods(t) != 0 {
            let mut t = t;
            while mods(t) != 0 {
                t = self.deref_ty(t).1;
            }
            t
        } else {
            t
        };
        match self.lk(t) {
            Lt::App(a, s) => {
                self.wf_app(a, t, tk);
                for i in 0..s.len() {
                    let e = self.telem(s, i);
                    self.wf(e, tk);
                }
            }
            Lt::Tuple(s) => {
                for i in 0..s.len() {
                    let e = self.telem(s, i);
                    self.wf(e, tk);
                }
            }
            Lt::Array(e, _) | Lt::Slice(e) | Lt::FnPtr(e, _) => self.wf(e, tk),
            Lt::Dyn(_, e, _) => {
                self.wf(e, tk);
                if !t.is_local() {
                    self.wf_object(t, tk);
                }
            }
            _ => {
                if !t.is_local() && !t.is_prim() {
                    match self.g.tys[t] {
                        Tk::Proj(it, a) => {
                            let x = &self.g.atys[it];
                            if x.sized || x.nw != 0 {
                                self.own_where(it, a, tk);
                            }
                        }
                        Tk::Struct(a) | Tk::Enum(a) => self.wf_plain(a, tk),
                        _ => {}
                    }
                }
            }
        }
    }
    /// To an object type belongs also what the supertraits of its trait say of associated types. Where `T::V` is in
    /// that, `T` needs its trait: in `dyn Tr<T>` with `trait Tr<T: Has>: Fn(&T::V)`, which says what `Output` is. Of
    /// `trait Tr<T: Has>: Other<T::V>` rustc asks nothing.
    #[cold]
    #[inline(never)]
    fn wf_object(&mut self, t: Ty, tk: u32) {
        let g = self.g;
        let mut traits = self.dyn_parts(t, t);
        traits.retain(|b| b.tr.is_trait() && g.supers_name(b.tr, 0));
        let mut i = 0;
        while let Some(&b) = traits.get(i) {
            i += 1;
            let x = &g.traits[b.tr.expect_trait()];
            for sup in g.bounds.slice(x.b0 as usize, x.ns as usize) {
                let args = crate::glob::guard(|| g.subst(sup.args, g.trargs(b.tr.expect_trait(), &b.args)));
                // For a known `T` this looks for the impl.
                let args = args.unwrap_or_else(|e| fail(tk, e.msg));
                if !sup.tr.is_trait() {
                    self.wf_items(args, tk);
                } else if g.supers_name(sup.tr, 0) && !traits.iter().any(|other| other.tr == sup.tr) {
                    traits.push(Bound { tr: sup.tr, args });
                }
            }
        }
    }
    #[inline(never)]
    fn wf_app(&mut self, a: AdtId, t: Ty, tk: u32) {
        let x = &self.g.adts[a];
        if x.nb == 0 {
            return;
        }
        let gv = self.app_args(t);
        for b in self.g.bounds.slice(x.b0 as usize, x.nb as usize) {
            let a = self.inst(b.args, gv);
            self.oblige(b.tr, a, Written::at(tk));
        }
    }
    /// The same for struct or enum `a`, which has no parameters but maybe lifetimes: `where &'a u8: Tr`.
    #[inline]
    fn wf_plain(&mut self, a: AdtId, tk: u32) {
        let x = &self.g.adts[a];
        for b in self.g.bounds.slice(x.b0 as usize, x.nb as usize) {
            self.oblige(b.tr, b.args, Written::at(tk));
        }
    }
    /// Requires what the traits in bounds require besides their supertraits, which the bounds imply, and that all their
    /// types are well-formed.
    pub fn wf_bounds(&mut self, b0: u32, nb: u32, tk: u32) {
        let mut at = b0;
        let Err(mut e) = crate::glob::guard(|| {
            for i in b0..b0 + nb {
                at = i;
                self.piece(|fx| fx.wf_bound(i, tk));
            }
        }) else {
            return;
        };
        if e.tok == tk {
            let before = self.g.bounds.slice(b0 as usize, (at - b0) as usize);
            e.tok = self.clause(before, &self.g.bounds[at as usize], tk).unwrap_or(tk);
        }
        std::panic::resume_unwind(Box::new(e))
    }
    /// Where `bound` is written in the head of the item with its name at `tk`, which has those of `before` first: found
    /// by the name of its trait.
    #[cold]
    fn clause(&self, before: &[Bound], bound: &Bound, tk: u32) -> Option<u32> {
        let g = self.g;
        if !bound.tr.is_trait() {
            return None;
        }
        let name = tok(k::IDENT, g.traits[bound.tr.expect_trait()].name);
        let nth = before.iter().filter(|other| other.tr == bound.tr).count();
        let begins = |t: u32| {
            [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::IMPL, s::TYPE]
                .iter()
                .any(|w| t == kw(*w))
        };
        let from = (tk.saturating_sub(1000)..tk).rev().find(|q| begins(g.tok(*q)))?;
        // Behind `:`, `+`, `impl`, `for<'a>` or `[const]`, and maybe a path.
        let bounds = |q: &u32| {
            let mut p = *q - 1;
            while g.tok(p) == k::PATH {
                p -= 2;
            }
            let is_behind = matches!(g.tok(p).kind(), k::COLON | k::PLUS | k::GT | k::RB | k::RP | k::LP);
            p > from && (is_behind || g.tok(p) == kw(s::IMPL))
        };
        (from..cond::end(g, tk)).filter(|q| g.tok(*q) == name && bounds(q)).nth(nth)
    }
    fn wf_bound(&mut self, i: u32, tk: u32) {
        let g = self.g;
        for b in g.bounds.slice(i as usize, 1) {
            // As in rustc, nothing is asked of those with `for<'a>`.
            if g.binders.lock().unwrap().iter().any(|x| x.0 == *b) {
                continue;
            }
            let a = self.nz(b.args);
            self.wf(a, tk);
            self.wf_items(a, tk);
            // `Item<u8> = X`: what the associated type asks of its own arguments.
            if let Some(it) = b.tr.as_item().filter(|it| g.atys[*it].asks_of_own()) {
                let of = self.pair(a).0;
                self.own_where(it, of, tk);
            }
            if !b.tr.is_trait() || a.is_local() {
                continue;
            }
            let t = &g.traits[b.tr.expect_trait()];
            let me = if t.ns != t.nb {
                self.identity(b.tr.expect_trait())
            } else {
                Ty::NONE
            };
            for r in g.bounds.slice((t.b0 + t.ns) as usize, (t.nb - t.ns) as usize) {
                // What a trait says of its own associated types is implied too.
                if let Tk::Proj(it, a) = g.kind(g.bself(r)) {
                    if g.atys[it].of.is_trait(b.tr.expect_trait()) && self.own_split(it, a).0 == me {
                        continue;
                    }
                }
                let x = g.subst(r.args, g.trargs(b.tr.expect_trait(), &a));
                self.oblige(r.tr, x, Written::at(tk));
            }
        }
    }
    /// What is left of `<T as Tr>::Item` in the type `t` of a bound requires `T: Tr`.
    fn wf_items(&mut self, t: Ty, tk: u32) {
        let t = self.sh(t);
        if t.is_local() || !self.g.hasj(t) {
            return;
        }
        if mods(t) != 0 {
            let to = self.deref_ty(t).1;
            return self.wf_items(to, tk);
        }
        match self.lk(t) {
            Lt::App(_, s) | Lt::Tuple(s) => {
                for i in 0..s.len() {
                    let e = self.telem(s, i);
                    self.wf_items(e, tk);
                }
            }
            Lt::Array(e, _) | Lt::Slice(e) => self.wf_items(e, tk),
            _ => {
                if let Some(Tk::Proj(it, a)) = self.g.itself(t) {
                    if !self.g.opaque(it) {
                        let args = self.g.own_split(it, a).0;
                        self.oblige(self.g.trait_of(it).into(), args, Written::at(tk));
                    }
                }
            }
        }
    }
    /// `Self: Tr` in trait `tr` itself. Its supertraits may name associated types of its parameters.
    pub fn assume_self(&mut self, tr: TraitId) {
        let g = self.g;
        let t = &g.traits[tr];
        let l = g.bounds.slice(t.b0 as usize, t.nb as usize);
        let me = Bound { tr: tr.into(), args: self.identity(tr) };
        let (sup, rest) = l.split_at(t.ns as usize);
        // Also through others: `trait A<B: Body>: E<B>` with `trait E<B: Body>: D<B::Data>`.
        if !sup.iter().any(|b| g.hasj(b.args) || !rest.is_empty() && g.supers_name(b.tr, 0)) {
            return self.assume(me);
        }
        for b in rest {
            if !g.hasj(b.args) {
                self.assume(*b);
            }
        }
        if !rest.iter().any(|b| g.hasj(b.args)) || self.env.contains(&me) {
            return self.assume(me);
        }
        // And others about its own: `trait A: B<<(Self::T,) as C>::D> where (Self::T,): C`. What needs a supertrait
        // comes later.
        self.env.push(me);
        self.used = true;
        for b in rest {
            if g.hasj(b.args) {
                let old = std::mem::replace(&mut self.missed, 1);
                let args = self.nz(b.args);
                if std::mem::replace(&mut self.missed, old) == 1 {
                    self.assume(Bound { tr: b.tr, args });
                }
            }
        }
        for b in &l[..t.na as usize] {
            self.assume(*b);
        }
    }
    /// The bounds a fn may rely on.
    fn assume_fn(&mut self, f: &Func) {
        let g = self.g;
        self.scope_item(f.home);
        self.gather(f.of_trait(), g.bounds.slice(f.b0 as usize, f.nb as usize));
    }
    /// Takes into scope the bound of trait `tr` in itself, and `l`. In a crate where all fns have `T: ComplexField` a
    /// thousand bounds follow from that one, so what came of a long list is kept for the next place that says the same
    /// with the same bounds in scope before.
    fn gather(&mut self, tr: Option<TraitId>, l: &[Bound]) {
        use std::sync::atomic::Ordering;
        const LONG: usize = 64;
        let g = self.g;
        let steady = self.inbody && !self.spec && !self.said;
        let key = |env: &[Bound], saids: &[u32]| {
            let own = [tr.map_or(NONE, TraitId::bits), l.len() as u32];
            let bounds = l.iter().chain(env).flat_map(|b| [b.tr.bits(), b.args.bits()]);
            own.into_iter().chain(bounds).chain(saids.iter().copied()).collect::<Vec<u32>>()
        };
        // Most lists are short, and a key takes time: without a long one so far only what begins a scope is kept, and
        // that has its key made when it turns out to be long.
        let mut before = None;
        if steady && g.gathers.load(Ordering::Relaxed) {
            let key = key(&self.env, &self.saids);
            let known = g.gathered.read().unwrap().get(&key).cloned();
            if let Some(known) = known {
                self.env.clone_from(&known.0);
                self.saids.clone_from(&known.1);
                self.used = true;
                return;
            }
            before = Some(key);
        } else if steady && self.env.is_empty() {
            before = Some(vec![]);
        }
        let open = (self.lt.len(), self.pending.len());
        if let Some(tr) = tr {
            self.assume_self(tr);
        }
        self.assume_anew(l);
        let Some(mut before) = before.filter(|_| self.env.len() > LONG) else {
            return;
        };
        // Nothing may be left to find out, as that belongs to this fn.
        if open != (self.lt.len(), self.pending.len()) || self.env.iter().any(|b| b.args.is_local()) {
            return;
        }
        let all = std::sync::Arc::new((self.env.clone(), self.saids.clone()));
        if before.is_empty() {
            before = key(&[], &[]);
        }
        g.gathered.write().unwrap().insert(before, all);
        g.gathers.store(true, Ordering::Relaxed);
    }
    /// Has fn `f` a bound that never holds, as `where &'a mut (): Clone`? Then nobody can call it, and its body is not
    /// read.
    fn vain(&mut self, f: &Func) -> bool {
        let g = self.g;
        g.bounds.slice(f.b0 as usize, f.nb as usize).iter().any(|b| {
            if !b.tr.is_trait() || b.args.is_local() {
                return false;
            }
            if b.tr == self.lang_tr(La::TSIZED) {
                return self.never_sized(b.args);
            }
            g.plain(b.args) && !g.hasj(b.args) && !g.holds(b.tr, b.args, 0)
        })
    }
    fn never_sized(&self, t: Ty) -> bool {
        mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::Dyn(..) | Tk::Slice(_))) || t == t::STR
    }
    /// The body of fn `f`, that nobody can call, is of no use, but its types have to fit and its names to exist. With
    /// what it asks for beyond that a wrong error could come: the bound that never holds is taken for granted.
    #[cold]
    fn misfit(&self, f: FnId) {
        let mut fx = Fx::new(self.g);
        fx.trial = true;
        if let Err(e) = crate::glob::guard(|| fx.func(f)) {
            let of_bounds = ["E0271", "E0277", "E0282", "E0283"].iter().any(|code| e.has_code(code));
            // An associated type that is left as it is written may be what is wanted: only that bound tells which it
            // is.
            let of_open_type = e.texts().any(|text| text.contains("associated type"));
            let of_no_code = |text: &str| {
                text.starts_with("cannot find macro `") || text.starts_with("in expressions, `_` can only")
            };
            if !of_bounds && !of_open_type && (e.code().is_some() || of_no_code(&e.msg)) {
                std::panic::resume_unwind(Box::new(e));
            }
            // It may be that this is no Rust at all.
            if e.code().is_none() {
                if let Some(e) = crate::mac::syntax::first(self.g) {
                    std::panic::resume_unwind(Box::new(e));
                }
            }
        }
    }
    /// What item belongs to: `Func::home`.
    fn scope_item(&mut self, of: HomeBits) {
        self.used = true;
        match of.get() {
            Home::Own => {}
            Home::Trait(tr) => self.trown = Some(tr),
            Home::Impl(im) => {
                let im = &self.g.timpls[im];
                (self.own, self.owna) = (Some(im.tr), im.args);
            }
        }
    }
    pub fn enter_trait(&mut self, id: TraitId, t: &Trait) {
        self.reset();
        (self.module, self.self_ty) = (t.module, Ty::NONE);
        self.used = true;
        self.generics(t.gt, 0, true);
        (self.trown, self.pl, self.wh, self.supq) =
            (Some(id), t.gt, self.g.find_where(t.tok), if self.g.tok(t.tok) == k::COLON { t.tok + 1 } else { 0 });
    }
    /// The bounds in an impl's header, and its trait if known.
    pub fn enter_impl(&mut self, im: &Impl, tr: Option<TraitId>, args: Ty) {
        self.used = true;
        (self.own, self.owna, self.pl, self.wh) = (tr, args, im.gt, self.g.find_where(im.for_tok.max(im.ty_tok)));
    }
    pub fn enter_adt(&mut self, a: &Adt) {
        self.reset();
        self.used = true;
        let me = if a.np == 0 {
            a.ty
        } else {
            self.g
                .intern_app(self.adt_of(a.ty).unwrap(), &(0..a.np).map(|i| Ty::param(i)).collect::<Vec<Ty>>())
        };
        (self.module, self.self_ty, self.pl, self.wh) = (a.module, me, a.gt, a.wh);
        self.generics(a.gt, 0, false);
    }
    /// Enters the scope of a const, with the cursor after its name.
    /// Forgets the code that blocks in a constant's type left: local 0 is to be its value.
    pub fn no_code(&mut self) {
        if !self.b.locals.is_empty() || !self.b.insts.is_empty() {
            self.b.clear();
            self.marks.clear();
            if self.dr {
                self.reset_drops();
            }
        }
    }
    pub fn enter_const(&mut self, c: &Konst) {
        self.reset();
        self.inbody = true;
        // As for fns of an image: the same code whatever the program has.
        if crate::pre::Reading::of().is_some() {
            self.drops_on();
        }
        (self.p, self.module, self.self_ty, self.inner) = (c.tok, c.module, c.self_ty, true);
        if c.np == 0 && c.home.is_own() {
            return;
        }
        let tr = c.home.as_trait();
        self.gener = true;
        if c.np != 0 {
            self.generics(c.igt, 0, tr.is_some());
        }
        self.scope_item(c.home);
        if let Some(tr) = tr {
            let args = self.identity(tr);
            self.assume(Bound { tr: tr.into(), args });
        }
        self.assume_all(self.g.bounds.slice(c.b0 as usize, c.nb as usize));
    }
    /// Checks the type of a const of a trait impl.
    pub fn check_const(&mut self, c: ConstId) {
        let g = self.g;
        let k = g.consts[c].clone();
        if !k.home.is_impl() {
            return;
        }
        let im = g.timpls[k.home.expect_impl()];
        self.enter_const(&k);
        let tk = &g.consts[ConstId::of(g.names.get(Owner::of_trait(im.tr), k.name).val)];
        let want = self.nz(g.subst(tk.ty, g.trargs(im.tr, &im.args)));
        if want != k.ty && !g.but_marks(want, k.ty) {
            CompileError::new(
                k.tok,
                format!("implemented const `{}` has an incompatible type for trait", g.name(k.name)),
            )
            .label(g.mismatch_label(want, k.ty))
            .raise();
        }
        self.check_const_fits(c, ConstId::of(g.names.get(Owner::of_trait(im.tr), k.name).val));
    }
    /// What proves `args: tr`? Binds no inference variable; an impl's arguments are left in `ltl`.
    fn select(&mut self, tr: TraitId, args: Ty, depth: u32) -> Pick {
        let r = self.select_any(tr, args, depth);
        if matches!(r, Pick::No) && self.g.traits[tr].is(La::UNSIZE) {
            if let Some(l) = self.tail_pair(args) {
                return self.select(tr, l, depth + 1);
            }
        }
        // `derive(PartialEq)` implements it.
        if matches!(r, Pick::No)
            && self.g.traits[tr].is(La::STRUCTEQ)
            && self.adt_of(args).is_some_and(|a| self.g.adts[a].der & 1 != 0)
        {
            return Pick::Builtin;
        }
        if matches!(r, Pick::No) && self.g.traits[tr].is(La::TRIVIAL) {
            return self.trivially_cloned(tr, args, depth);
        }
        if matches!(r, Pick::No) && self.g.traits[tr].is(La::TRANSMUTE) {
            let a = self.norm(args, false);
            return if self.conc(a) && self.g.transmutes(a) {
                Pick::Builtin
            } else if a.is_local() {
                Pick::Maybe
            } else {
                r
            };
        }
        if self.coh && matches!(r, Pick::No) && !self.knowable(tr, args) {
            return Pick::Maybe;
        }
        r
    }
    /// `G::trivially_cloned` for a type in this body, for which there is no impl.
    #[cold]
    fn trivially_cloned(&mut self, tr: TraitId, t: Ty, depth: u32) -> Pick {
        let g = self.g;
        let t = self.sh(t);
        if mods(t) != 0 {
            return Pick::No;
        }
        let parts: Vec<Ty> = match self.lk_any(t) {
            Lt::FnDef(..) | Lt::FnPtr(_, _) => vec![],
            Lt::Tuple(s) => self.telems(s).collect(),
            _ if t == t::UNIT || self.adt_of(t).is_some_and(|a| g.derives_a_copy(a)) => vec![],
            _ if t.is_local() || g.coro(t).is_some() => return Pick::No,
            _ => match g.tys[t] {
                Tk::Closure(..) if !self.pclos.is_empty() => self.clo_of(t).caps.clone(),
                Tk::Closure(c, a) => {
                    let (c, a) = (&g.clos[c], g.tuple_of(a));
                    let captured = g.list(c.caps);
                    captured.iter().map(|t| g.subst(*t, a)).collect()
                }
                _ => return Pick::No,
            },
        };
        let mut all = Pick::Builtin;
        for part in parts {
            match self.select(tr, part, depth + 1) {
                Pick::No => return Pick::No,
                Pick::Maybe => all = Pick::Maybe,
                Pick::Builtin | Pick::Env(_) | Pick::Impl(..) => {}
            }
        }
        all
    }
    /// `S<.. T ..>: Unsize<S<.. U ..>>`, where the last field ends in that parameter, follows from `T: Unsize<U>`.
    #[cold]
    fn tail_pair(&mut self, args: Ty) -> Option<Ty> {
        let (a, b) = self.pair(args);
        let (a, b) = (self.sh(a), self.sh(b));
        if (mods(a) | mods(b)) != 0 {
            return None;
        }
        let (Lt::App(d, s), Lt::App(e, z)) = (self.lk_any(a), self.lk_any(b)) else {
            return None;
        };
        let i = self.g.adts[d].tail.param_number();
        if d != e || i >= s.len() || self.g.adts[d].is_enum() {
            return None;
        }
        for j in 0..s.len() {
            if j != i && self.same(self.telem(s, j), self.telem(z, j)) != Answer::Yes {
                return None;
            }
        }
        let l = [self.telem(s, i), self.telem(z, i)];
        Some(self.tuple(&l))
    }
    /// May another crate not add an impl for `args: tr`? As in rustc, one that uses this crate could for a type of its
    /// own, also behind references; and one that this crate uses could for its traits, `Copy` and `Clone` among them,
    /// and types that are not this crate's.
    fn knowable(&self, tr: TraitId, args: Ty) -> bool {
        let peel = |mut t: Ty| loop {
            let (k, i) = self.deref_ty(t);
            t = if k != 0 && k <= MUTREF {
                i
            } else {
                let u = self.sh(t);
                match self.lk_any(u) {
                    Lt::App(a, s) if self.g.funda(a) && a < self.g.base.adts => self.telem(s, 0),
                    _ => return u,
                }
            };
        };
        let own = |t: Ty| {
            let t = peel(t);
            self.adt_of(t).is_some_and(|a| a >= self.g.base.adts)
                || matches!(self.lk_any(t), Lt::Dyn(d, _, _)
                    if self.g.shape(d).0.is_some_and(|tr| tr >= self.g.base.traits))
        };
        if tr <= CLONE {
            return own(args);
        }
        if tr <= FN || self.g.fn_ptr_trait(tr) || self.g.innate(tr).is_some() {
            return true;
        } // no other impls can come up: they are `#[fundamental]`
          // `dyn A: Unsize<dyn B>` holds without an impl.
        if self.g.traits[tr].is(La::UNSIZE) {
            return false;
        }
        // The crate of the trait may add one unless a type of this crate is there.
        let old = tr < self.g.base.traits;
        if self.g.traits[tr].np == 1 {
            return if old { own(args) } else { !self.is_var(peel(args)) };
        }
        let a = self.sh(args);
        let Lt::Tuple(s) = self.lk(a) else { unreachable!() };
        (0..s.len()).all(|i| !self.is_var(peel(self.telem(s, i))))
            && (!old || (0..s.len()).any(|i| own(self.telem(s, i))))
    }
    fn select_any(&mut self, tr: TraitId, args: Ty, depth: u32) -> Pick {
        let g = self.g;
        let me = self.trself(tr, args);
        if self.is_var(me) {
            return Pick::Maybe;
        }
        let opq = self.opqs && matches!(self.lk_any(me), Lt::Opq(..));
        if opq {
            self.know(me);
        }
        if self.dynamic(me) {
            self.know_dyn(me);
        }
        self.ask_about(me);
        let (mut n, mut hit) = (0, Pick::No);
        for i in 0..self.env.len() {
            if self.env[i].tr == tr {
                match self.same(self.env[i].args, args) {
                    Answer::No => {}
                    Answer::Yes => return Pick::Env(i),
                    // What is known of an opaque type is not known of the same fn's with other arguments.
                    Answer::Maybe if opq && self.same(self.trself(tr, self.env[i].args), me) != Answer::Yes => {}
                    // The same opaque type may be there twice, once with a variable that was solved since.
                    _ => {
                        if !matches!(hit, Pick::Env(j) if self.same(self.env[j].args, self.env[i].args) == Answer::Yes)
                        {
                            n += 1;
                            hit = Pick::Env(i);
                        }
                    }
                }
            }
        }
        if n > 1 && !self.saids.is_empty() {
            if let Some(i) = self.asked(tr, args) {
                return Pick::Env(i);
            }
        }
        if n != 0 {
            return if n == 1 { hit } else { Pick::Maybe };
        }
        if g.traits[tr].lang.is_some() && mods(me) == 0 && !me.is_local() {
            if let Some((kind, r, _)) = self.flows(tr, args) {
                return if kind.is_coroutine() && {
                    let l = self.pair(args).1;
                    self.same(r, l) == Answer::No
                } {
                    Pick::No
                } else {
                    Pick::Builtin
                };
            }
        }
        if tr <= FN && !(tr <= CLONE && g.hc.peek() && self.by_hand(tr, me)) {
            return if tr <= CLONE {
                match self.builtin(tr, me) {
                    Answer::No => Pick::No,
                    Answer::Maybe => Pick::Maybe,
                    _ => Pick::Builtin,
                }
            } else {
                match self.fn_sel(tr, me, args) {
                    Pick::No if self.may_impl_fn(me) => self.select_impl(tr.into(), args, me, depth),
                    p => p,
                }
            };
        }
        if g.is_auto(tr) {
            match self.auto(tr, args) {
                Answer::No => return Pick::No,
                Answer::Maybe => return Pick::Maybe,
                _ => {}
            }
            let left = LEFT.take();
            if left.is_empty() {
                return Pick::Builtin;
            }
            if left != [(tr, self.norm(args, false))] {
                return Pick::Maybe;
            }
        }
        // With much open at each step (`U336: Sub<?N>` of typenum) there is no end to it in time: then what was only
        // asked is not ruled out.
        if self.fuel == 0 && self.spec && depth > 0 && depth <= g.deep() {
            let a = self.norm(args, false);
            return if self.conc(a) && g.ready.peek() >= 2 && !self.coh && !g.holds(tr.into(), a, 0) {
                Pick::No
            } else {
                Pick::Maybe
            };
        }
        if depth > g.deep() || self.fuel == 0 {
            let a = self.norm(args, false);
            self.err(format!("overflow evaluating the requirement `{}`", g.brname(tr.into(), a)));
        }
        self.fuel -= 1;
        // A goal that comes up again while it is being tried says nothing new.
        if let Some(k) = self.goals.iter().position(|x| {
            x.0 == tr
                && if !args.is_local() {
                    x.1 == args
                } else {
                    self.alike(x.1, args, &mut vec![])
                }
        }) {
            return if self.goals[k..].iter().all(|x| g.coind(x.0)) {
                Pick::Builtin
            } else if !args.is_local() {
                Pick::No
            } else {
                Pick::Maybe
            };
        }
        self.goals.push((tr, args));
        let r = self.select_impl(tr.into(), args, me, depth);
        self.goals.pop();
        r
    }
    /// Are two types equal but for the names of variables? `m` pairs those seen.
    fn alike(&self, a: Ty, b: Ty, m: &mut Vec<(Ty, Ty)>) -> bool {
        let (a, b) = (self.sh(a), self.sh(b));
        if !Ty::any_local([a, b]) {
            return a == b;
        }
        if mods(a) != 0 && mods(b) != 0 {
            let ((ka, ia), (kb, ib)) = (self.der(a), self.der(b));
            return ka == kb && self.alike(ia, ib, m);
        }
        if mods(a) | mods(b) != 0 {
            return false;
        }
        let mut list = |s: Elems, u: Elems| (0..s.len()).all(|i| self.alike(self.telem(s, i), self.telem(u, i), m));
        match (self.lk(a), self.lk(b)) {
            (Lt::Var, Lt::Var) | (Lt::IntVar, Lt::IntVar) | (Lt::FloatVar, Lt::FloatVar) => {
                for x in m.iter() {
                    if x.0 == a || x.1 == b {
                        return *x == (a, b);
                    }
                }
                m.push((a, b));
                true
            }
            (Lt::Array(x, n), Lt::Array(y, k)) => {
                (n == k || n.ty().zip(k.ty()).is_some_and(|(n, k)| self.alike(n, k, m))) && self.alike(x, y, m)
            }
            (Lt::Slice(x), Lt::Slice(y)) | (Lt::FnPtr(x, _), Lt::FnPtr(y, _)) => self.alike(x, y, m),
            (Lt::FnDef(f, x), Lt::FnDef(h, y)) => f == h && self.alike(x, y, m),
            (Lt::Opq(f, x), Lt::Opq(h, y)) => f == h && self.alike(x, y, m),
            (Lt::Dyn(f, x, _), Lt::Dyn(h, y, _)) => f == h && self.alike(x, y, m),
            (Lt::App(d, s), Lt::App(e, u)) => d == e && list(s, u),
            (Lt::Tuple(s), Lt::Tuple(u)) => s.len() == u.len() && list(s, u),
            _ => false,
        }
    }
    /// `G::head` of `t`; of a variable for numbers the first of their types.
    fn head(&self, t: Ty) -> u32 {
        let g = self.g;
        if mods(t) != 0 {
            g.head(t::UNIT.with_pointer(mods(t))) // what it leads to says nothing more
        } else if !t.is_local() {
            g.head(t)
        } else {
            match self.lk(t) {
                Lt::App(a, ..) => g.adts[a].ty.bits(),
                Lt::Tuple(l) => 1 << 24 | l.len(),
                Lt::Array(..) => 1 << 25,
                Lt::Slice(_) => 1 << 25 | 1,
                Lt::FnPtr(_, _) => 1 << 25 | 9,
                Lt::FnDef(..) => 1 << 25 | 10,
                Lt::Dyn(..) => 1 << 25 | 11,
                Lt::Opq(..) => ANY,
                Lt::FloatVar => t::F32.bits(),
                _ => t::I128.bits(),
            }
        }
    }
    /// The items of traits called `name`: all, or if they are very many those that type `x` may have.
    #[inline]
    fn named(&self, name: u32, x: Ty) -> Named {
        if self.g.crowded(name) {
            self.named_for(name, x)
        } else {
            self.named_here(name)
        }
    }
    /// Those that this code can name, and maybe others.
    #[inline]
    fn named_here(&self, name: u32) -> Named {
        if self.of_lib() {
            self.g.named(name)
        } else {
            self.g.named_outside(name)
        }
    }
    #[cold]
    #[inline(never)]
    fn named_for(&self, name: u32, x: Ty) -> Named {
        let g = self.g;
        let x = self.sh(x);
        let l = if g.is_dyn(x) && g.plain(x) {
            g.dyn_bounds(x)
        } else {
            &[]
        };
        // Variables and opaque types may have more than is known here, and before all impls are read one might be
        // missed.
        if g.ready.peek() < 3
            || self.coh
            || mods(x) == 0
                && matches!(self.lk(x), Lt::Var | Lt::IntVar | Lt::FloatVar | Lt::Opq(..) | Lt::Dyn(..))
                && l.is_empty()
        {
            return g.named(name);
        }
        g.named_for(name, self.head(x), self.env.iter().chain(l))
    }
    /// `G::second`, if that is known.
    #[cold]
    fn second(&self, tr: TraitId, args: Ty) -> Option<u32> {
        let me = self.trself(tr, args);
        let mut t = if mods(me) != 0 {
            me
        } else if self.g.traits[tr].np > 1 {
            self.pair(args).1
        } else {
            match self.lk(me) {
                Lt::App(_, s) | Lt::Tuple(s) if s.len() != 0 => self.telem(s, 0),
                Lt::Array(e, _) | Lt::Slice(e) => e,
                _ => return Some(ANY),
            }
        };
        loop {
            t = self.sh(t);
            if mods(t) == 0 {
                break;
            }
            t = self.der(t).1;
        }
        (!matches!(self.lk(t), Lt::Var | Lt::IntVar | Lt::FloatVar | Lt::Opq(..))).then(|| self.head(t))
    }
    /// The impl of `tr` for `args`, types without variables, and what its parameters are, also those that only its
    /// bounds tell.
    #[cold]
    pub(super) fn impl_for(&mut self, tr: Asks, args: Ty) -> Option<(TImplId, Vec<Ty>)> {
        let Pick::Impl(i, gv) = self.select(tr.expect_trait(), args, 0) else {
            return None;
        };
        let g = self.g;
        let im = g.timpls[i];
        for b in g.bounds.slice(im.b0 as usize, im.nb as usize) {
            if b.tr.as_item().is_none() {
                continue;
            }
            let l = self.inst(b.args, gv);
            let (of, is) = self.pair(l);
            let t = self.proj(b.tr.expect_item(), of, self.p);
            self.unify(is, t);
        }
        let l: Vec<Ty> = (gv..gv + im.np).map(|i| self.norm(self.ltl[i as usize], true)).collect();
        l.iter().all(|t| *t != Ty::NONE && !t.is_local()).then_some((i, l))
    }
    fn select_impl(&mut self, tr: Asks, args: Ty, me: Ty, depth: u32) -> Pick {
        let g = self.g;
        let (mut n, mut hit) = (0, Pick::No);
        let known = (self.env.len(), self.seenp.len());
        // An integer variable may be any integer type, one of floats either.
        let num = if me.is_local() && mods(me) == 0 {
            match self.lk(me) {
                Lt::IntVar => t::U128.bits(),
                Lt::FloatVar => t::F128.bits(),
                _ => 0,
            }
        } else {
            0
        };
        let h = self.head(me);
        let last = if num != 0 { num } else { h };
        for h in (h..=last).chain((h != ANY).then_some(ANY)) {
            let mut l = g.impls_for(tr.expect_trait(), h, || self.second(tr.expect_trait(), args));
            while let Some((c, im)) = l.next(g) {
                let (gv, lv) = (self.ltl.len() as u32, self.lt.len());
                self.ltl.resize(self.ltl.len() + im.np as usize, Ty::NONE);
                let old = self.mrlx.replace(im.rlx);
                let mut ok = self.mat(im.args, args, gv) != Answer::No;
                self.mrlx = old;
                if ok {
                    for i in gv..gv + im.np {
                        if self.ltl[i as usize] == Ty::NONE {
                            let v = self.newvar(false);
                            self.ltl[i as usize] = v;
                        }
                    }
                    let asy = self.async_fns(tr);
                    let lend = std::mem::replace(&mut self.lend_ok, asy);
                    let old = std::mem::replace(&mut self.spec, true);
                    ok = g.bounds.slice(im.b0 as usize, im.nb as usize).iter().all(|b| {
                        let a = self.inst(b.args, gv);
                        self.may(b.tr, a, depth + 1)
                    });
                    // `mat` takes `<T as Tr>::A` in the header for anything.
                    if ok && g.hasj(im.args) {
                        let a = self.inst(im.args, gv);
                        ok = self.same(a, args) != Answer::No;
                    }
                    (self.spec, self.lend_ok) = (old, lend);
                }
                if ok && n != 0 {
                    // Of several the one that specializes the others: like rustc even if that settles a variable. With
                    // none it must be proved.
                    let Pick::Impl(p, pgv) = hit else { unreachable!() };
                    if g.traits[tr.expect_trait()].may_overlap() {
                        if self.norm(args, false).is_local() {
                            return Pick::Maybe;
                        }
                        self.ltl.truncate(gv as usize);
                        self.cut_lt(lv);
                        continue;
                    }
                    let down = g.descends(c, p);
                    if !down && !g.descends(p, c) {
                        return Pick::Maybe;
                    }
                    let a = self.norm(args, false);
                    let special = if down { im } else { g.timpls[p] };
                    // Unless what it asks of a variable is still open: `I: TrustedLen`.
                    if a.is_local()
                        && g.bounds.slice(special.b0 as usize, special.nb as usize).iter().any(|b| {
                            b.tr.is_trait() && b.tr != g.lang_tr(La::TSIZED) && {
                                let x = self.inst(b.args, if down { gv } else { pgv });
                                let me = self.trself(b.tr.expect_trait(), x);
                                self.is_var(me)
                            }
                        })
                    {
                        return Pick::Maybe;
                    }
                    let old = std::mem::replace(&mut self.spec, true);
                    let is = a.is_local() || self.is_for(&special, a, 0);
                    self.spec = old;
                    ok = down == is;
                }
                if ok {
                    n = 1;
                    hit = Pick::Impl(c, gv);
                } else {
                    self.ltl.truncate(gv as usize);
                    self.cut_lt(lv);
                    self.cut_env(known.0);
                    self.seenp.truncate(known.1);
                }
            }
        }
        hit
    }
    /// Of several in `env` that may be `args: tr` the only one that is a bound of the fn: it goes before what traits
    /// say of their types.
    #[cold]
    fn asked(&self, tr: TraitId, args: Ty) -> Option<usize> {
        let mut l = (0..self.env.len()).filter(|i| {
            self.env[*i].tr == tr
                && self.saids.binary_search(&(*i as u32)).is_err()
                && self.same(self.env[*i].args, args) != Answer::No
        });
        l.next().filter(|_| l.next().is_none())
    }
    /// `G::auto` for a type in this body.
    #[cold]
    #[inline(never)]
    fn auto(&self, tr: TraitId, t: Ty) -> Answer {
        // Is it a tuple? Of all others the answer is yes.
        if self.g.innate(tr) == Some(La::TUPLE) {
            let t = self.sh(t);
            if t.is_local() {
                return if mods(t) != 0 {
                    Answer::No
                } else {
                    match self.lk(t) {
                        Lt::Var => Answer::Maybe,
                        Lt::Tuple(..) => Answer::Yes,
                        _ => Answer::No,
                    }
                };
            }
        }
        // Of other types it is known early that they are none.
        if self.g.fn_ptr_trait(tr) && t.is_local() {
            let t = self.sh(t);
            if t.is_local() {
                return if mods(t) != 0 {
                    Answer::No
                } else {
                    match self.lk(t) {
                        Lt::Var => Answer::Maybe,
                        Lt::FnPtr(_, _) => Answer::Yes,
                        _ => Answer::No,
                    }
                };
            }
        }
        let t = self.norm(t, false);
        let list = |l: &[Ty]| l.iter().map(|t| self.norm(*t, false)).collect::<Vec<Ty>>();
        let parts = |t: Ty| {
            if self.pclos.is_empty() {
                None
            } else if let Some(Tk::Closure(c, _)) = self.g.itself(t) {
                self.pclos
                    .binary_search_by_key(&c, |x| x.id)
                    .ok()
                    .map(|i| list(&self.pclos[i].real))
            } else if self.g.plain(t) {
                None
            } else if let Some(x) = self.held.iter().find(|x| x.0 == t) {
                Some(list(&x.1))
            } else {
                self.unheld.borrow_mut().push(t);
                Some(vec![Ty::local(0)])
            }
        };
        LEFT.take();
        self.g.auto(tr, t, &self.env, &parts, &mut vec![])
    }
    /// The same; finds the fields of types with a closure of this body in them, which `G` does not know yet: they may
    /// name what it returns.
    fn auto_in(&mut self, tr: TraitId, t: Ty) -> Answer {
        loop {
            self.unheld.get_mut().clear();
            let r = self.auto(tr, t);
            let l = std::mem::take(self.unheld.get_mut());
            if r == Answer::No || l.is_empty() {
                return r;
            }
            for t in l {
                if self.held.iter().any(|x| x.0 == t) {
                    continue;
                }
                let gv = self.app_args(t);
                let g = self.g;
                let a = self.adt_of(t).unwrap();
                crate::ceval::fields(g, a);
                let a = &g.adts[a];
                let vs: Vec<_> = if !a.is_enum() {
                    vec![(a.fields, a.nfields)]
                } else {
                    (a.variants..a.variants + a.nvariants)
                        .map(|v| (g.variants[v as usize].fields, g.variants[v as usize].nfields))
                        .collect()
                };
                let mut f = vec![];
                for (i, n) in vs {
                    for i in i..i + n {
                        f.push(self.inst(g.fields[i as usize].ty, gv));
                    }
                }
                self.held.push((t, f));
            }
        }
    }
    /// Is `tr` derived for `t`, and needs more than that its arguments have it?
    #[inline]
    fn asks_items(&self, tr: TraitId, t: Ty) -> bool {
        self.adt_of(t).is_some_and(|a| {
            let a = &self.g.adts[a];
            a.asks.len() != 0 && a.derive >> tr.bits() & 1 != 0
        })
    }
    /// `G::by_hand` with inference variables.
    fn by_hand(&self, tr: TraitId, t: Ty) -> bool {
        let Some(a) = self.adt_of(t) else { return false };
        let d = self.g.adts[a].derive;
        d >> (HAND + tr.bits()) & 1 != 0
            && (d >> tr.bits() & 1 == 0 || {
                let Lt::App(_, s) = self.lk(t) else { return false };
                (0..s.len()).any(|i| {
                    let x = self.sh(self.telem(s, i));
                    x == t::STR || mods(x) == 0 && matches!(self.lk_any(x), Lt::Slice(_) | Lt::Dyn(..))
                })
            })
    }
    /// `G::builtin` with inference variables and parameters.
    pub fn builtin(&self, tr: TraitId, t: Ty) -> Answer {
        let t = self.sh(t);
        if mods(t) != 0 {
            return Answer::sure(self.der(t).0 != MUTREF);
        }
        let by_hand = self.g.hc.peek() && self.by_hand(tr, t);
        if by_hand || self.asks_items(tr, t) {
            let t = self.norm(t, false);
            if t.is_local() {
                return Answer::Maybe;
            }
            if !self.g.unread(t) {
                return Answer::sure(self.g.follows(tr.into(), t, &self.env, 0));
            }
            if by_hand {
                return self.by_closures(tr, t);
            }
            // What a closure that is still being read makes items of is not known yet. Who looks for moves asks again.
        }
        let list = |s: Elems| self.telems(s).map(|x| self.builtin(tr, x)).min().unwrap_or(Answer::Yes);
        match self.lk(t) {
            Lt::Ptr(_) => unreachable!(),
            Lt::Var => Answer::Maybe,
            Lt::IntVar | Lt::FloatVar => Answer::Yes,
            Lt::Slice(_) | Lt::Dyn(..) => Answer::No,
            Lt::Array(e, _) => self.builtin(tr, e),
            Lt::Tuple(s) => list(s),
            Lt::App(d, s) => {
                let a = &self.g.adts[d];
                let r = if a.derive >> tr.bits() & 1 == 0 {
                    Answer::No
                } else if a.repr & crate::attr::PACKED != 0 {
                    (0..s.len())
                        .map(|i| self.builtin(COPY, self.telem(s, i)))
                        .min()
                        .unwrap_or(Answer::Yes)
                } else {
                    list(s)
                };
                if r != Answer::No {
                    r
                } else {
                    Answer::sure(self.env.iter().any(|b| b.tr == tr && self.same(b.args, t) == Answer::Yes))
                }
            }
            Lt::FnDef(..) | Lt::FnPtr(_, _) => Answer::Yes,
            Lt::Opq(..) => Answer::sure(self.env.iter().any(|b| b.tr == tr && self.same(b.args, t) == Answer::Yes)),
            // A future is neither, whatever it holds.
            Lt::Link(_) if self.g.coro(t).is_some() => Answer::No,
            // The body is done, see `finish_closures`.
            Lt::Link(_) if self.pclos.is_empty() && matches!(self.g.itself(t), Some(Tk::Closure(..))) => {
                let Some(Tk::Closure(c, a)) = self.g.itself(t) else {
                    unreachable!()
                };
                let (c, a) = (&self.g.clos[c], self.g.tuple_of(a));
                self.g
                    .list(c.caps)
                    .iter()
                    .map(|t| self.builtin(tr, self.g.subst(*t, a)))
                    .min()
                    .unwrap_or(Answer::Yes)
            }
            Lt::Link(_) if matches!(self.g.itself(t), Some(Tk::Closure(..))) => self
                .clo_of(t)
                .caps
                .iter()
                .map(|c| self.builtin(tr, *c))
                .min()
                .unwrap_or(Answer::Yes),
            Lt::Link(_) => {
                if self.is_param(t) {
                    Answer::sure(self.env.iter().any(|b| b.tr == tr && b.args == t))
                } else {
                    Answer::sure(self.g.builtin(tr, t))
                }
            }
        }
    }
    /// The same for a type with closures of this body in it, whose captures only `pclos` has.
    #[cold]
    fn by_closures(&self, tr: TraitId, t: Ty) -> Answer {
        let g = self.g;
        let (mut l, mut env, mut open) = (vec![], self.env.clone(), false);
        g.closures_in(t, &mut l);
        for (c, a) in l {
            let args = g.intern(Tk::Closure(c, a));
            for tr in [COPY, CLONE] {
                match self.builtin(tr, args) {
                    Answer::No => {}
                    Answer::Maybe => open = true,
                    _ => env.push(Bound { tr: tr.into(), args }),
                }
            }
        }
        if g.follows(tr.into(), t, &env, 0) {
            Answer::Yes
        } else {
            Answer::maybe(open)
        }
    }
    /// Associated type `it` with these arguments is `is` and should have been `wanted`.
    #[cold]
    fn other_result(&self, it: ATyId, args: Ty, wanted: &str, is: &str) -> String {
        let g = self.g;
        let x = &g.atys[it];
        let me = self.sh(self.trself(x.of.expect_trait(), args));
        let mut name = crate::typenames::for_label(g, || self.tn(me));
        if x.of.expect_trait() < g.base.traits {
            match (g.name(g.traits[x.of.expect_trait()].name), g.name(x.name)) {
                ("FnOnce", "Output") => {
                    if let (0, true, Tk::FnDef(f, _)) = (mods(me), !me.is_local(), g.kind(me)) {
                        name = g.name(g.fns[f].name).into();
                    }
                    return format!("expected `{name}` to return `{wanted}`, but it returns `{is}`");
                }
                ("Future", "Output") => {
                    return format!(
                        "expected `{name}` to be a future that resolves to `{wanted}`, but it resolves to `{is}`"
                    );
                }
                ("Iterator", "Item") => {
                    return format!("expected `{name}` to be an iterator that yields `{wanted}`, but it yields `{is}`");
                }
                _ => {}
            }
        }
        format!("type mismatch resolving `{} == {wanted}`", self.projection(it, args))
    }
    /// `<A as Trait>::Name`
    #[cold]
    fn projection(&self, it: ATyId, args: Ty) -> String {
        let x = &self.g.atys[it];
        let (of, name) = (self.g.name(self.g.traits[x.of.expect_trait()].name), self.g.name(x.name));
        if !args.is_local() {
            return self.g.tyname(self.g.intern(Tk::Proj(it, args)));
        }
        format!("<{} as {of}>::{name}", self.tn(self.trself(x.of.expect_trait(), args)))
    }
    /// Proves a bound, unifying it with what proves it; false if inference must get further first.
    fn prove(&mut self, tr: Asks, args: Ty, site: Written) -> bool {
        let (g, tk) = (self.g, site.raised_at());
        let a = self.norm(args, false);
        let a = if !a.is_local() { self.nz(a) } else { a };
        if !tr.is_trait() {
            if let Some(op) = tr.as_operator() {
                return self.prove_op(op, a, tk);
            }
            let (x, t) = self.pair(a);
            let x = self.norm(x, false);
            let Some(r) = (if self.conc(x) {
                Some(self.proj_conc(tr.expect_item(), x, tk))
            } else {
                self.try_proj(tr.expect_item(), x, tk)
            }) else {
                return false;
            };
            if !self.unify(r, t) {
                self.guessed(args, r);
                let mut unlike = self.unlike(tk, t, r);
                let (t, r) = (self.tn(t), self.tn(r));
                let item = tr.expect_item();
                let other = if self.conc(x) {
                    OtherType::of_concrete(g, item, x, &t)
                } else {
                    OtherType::unplaced(item, &t)
                };
                let resolving = format!("{} == {t}", self.projection(item, x));
                unlike.msg = self.other_result(item, x, &t, &r);
                unlike.with_code(271).with_other_type(other, &resolving).raise();
            }
            return true;
        }
        if g.is_auto(tr) {
            GRANTED.set(false);
            let r = self.auto_in(tr.expect_trait(), a);
            if r == Answer::No {
                self.unproved(tr.expect_trait(), a, site);
            }
            if r == Answer::Yes && GRANTED.get() {
                let env = self
                    .env
                    .iter()
                    .map(|b| Bound { tr: b.tr, args: self.norm(b.args, false) })
                    .filter(|b| !b.args.is_local())
                    .collect();
                g.leaks.lock().unwrap().push((tk, tr, a, env));
            }
            let left = LEFT.take();
            if r != Answer::Yes || left.is_empty() {
                return r == Answer::Yes;
            }
            // An impl asks what a closure of this body takes and returns.
            let me = self.norm(a, false);
            if left.iter().any(|x| tr != x.0 || x.1 != me) || left.len() != 1 {
                for x in left {
                    self.oblige(x.0.into(), x.1, site);
                }
                return true;
            }
        }
        if g.has_dyn() && self.dyn_self(tr, a) {
            self.dyn_items(tr, a, tk);
        }
        if a.is_local() && tr == self.lang_tr(La::UNSIZE) {
            if self.known_unsize(a) {
                return true;
            }
            let (f, o) = self.pair(a);
            if self.is_var(f) || self.is_var(o) {
                return false;
            }
        }
        let p = if self.conc(a) {
            if g.holds(tr, a, 0) || self.env.iter().any(|b| b.tr == tr && self.same(b.args, a) == Answer::Yes) {
                return true;
            }
            Pick::No
        } else {
            self.fuel = FUEL;
            self.select(tr.expect_trait(), a, 0)
        };
        match p {
            // What comes later may tell that it is no object.
            Pick::No => {
                if self.about_object(tr.expect_trait(), args) {
                    return false;
                }
                if !self.dyns.is_empty() {
                    self.closure_of_object(tr.expect_trait(), a);
                }
                self.unproved(tr.expect_trait(), a, site)
            }
            Pick::Maybe => return false,
            Pick::Builtin => {
                if is_fn_trait(tr) {
                    let (f, l) = self.pair(a);
                    let (_, p, _) = self.callable(f).unwrap();
                    if !self.unify(p, l) {
                        self.unproved(tr.expect_trait(), a, site);
                    }
                } else if tr == self.lang_tr(La::COROUTINE) {
                    if let Some((_, r, _)) = self.flows(tr.expect_trait(), a) {
                        let l = self.pair(a).1;
                        if !self.unify(r, l) {
                            self.unproved(tr.expect_trait(), a, site);
                        }
                    }
                }
            }
            Pick::Env(i) => {
                let b = self.env[i].args;
                self.unify(b, a);
                if g.has_dyn() && g.traits[tr.expect_trait()].nt != 0 {
                    self.dyn_types(tr.expect_trait(), a, tk);
                }
            }
            Pick::Impl(i, gv) => {
                let im = g.timpls[i];
                let t = self.inst(im.args, gv);
                if !self.unify(t, a) {
                    self.unproved(tr.expect_trait(), a, site);
                }
                if im.nb == 0 {
                    return true;
                }
                self.used = true;
                self.proofs.push((tr, a));
                self.projd += 1;
                if self.projd > 256 {
                    fail(tk, format!("overflow evaluating the requirement `{}`", g.brname(tr, self.norm(a, false))));
                }
                for b in g.bounds.slice(im.b0 as usize, im.nb as usize) {
                    let a = self.inst(b.args, gv);
                    if (b.tr == FNMUT || b.tr == FN) && self.async_fns(tr) && self.lending(self.pair(a).0) {
                        continue;
                    }
                    if g.coind(b.tr) && self.proofs.iter().any(|x| x.0 == b.tr && self.same(x.1, a) == Answer::Yes) {
                        continue;
                    }
                    // One that needs itself waits: something else may say more of it. A few times.
                    if a.is_local() && self.proofs.iter().any(|x| x.0 == b.tr && self.alike(x.1, a, &mut vec![])) {
                        self.waits += 1;
                        if self.waits > 4096 || self.proofs.iter().any(|x| *x == (b.tr, a)) {
                            fail(tk, "type annotations needed");
                        }
                        let watch = self.open_var(a);
                        self.used = true;
                        self.pending.push(Ob { tr: b.tr, args: a, watch, tk: site, tried: 0 });
                    } else {
                        self.oblige(b.tr, a, site);
                    }
                }
                self.proofs.pop();
                self.projd -= 1;
            }
        }
        true
    }
    /// Most bounds are about a known type, or are literally one of those in scope. Not for those
    /// on associated types.
    #[inline]
    /// Is `a: tr` what a `dyn` type is by itself, and may its associated types say more than that?
    fn dyn_self(&self, tr: Asks, a: Ty) -> bool {
        let g = self.g;
        !a.is_local()
            && tr.is_trait()
            && !g.is_auto(tr)
            && {
                let t = &g.traits[tr.expect_trait()];
                t.nt | t.ns != 0
            }
            && g.virt(tr.expect_trait(), a)
    }
    /// The types that `dyn` names must be what the trait and those above it ask of them.
    #[cold]
    #[inline(never)]
    fn dyn_items(&mut self, tr: Asks, a: Ty, tk: u32) {
        if self.proofs.contains(&(tr, a)) {
            return;
        }
        self.proofs.push((tr, a));
        let g = self.g;
        let mut l = vec![Bound { tr, args: a }];
        g.supers(&mut l);
        for b in l.into_iter().filter(|b| b.tr.is_trait() && !g.is_auto(b.tr)) {
            let t = g.traits[b.tr.expect_trait()];
            let args = g.trargs(b.tr.expect_trait(), &b.args);
            for it in t.t0.run(t.nt) {
                let x = g.atys[it].clone();
                if x.np != 0 || x.sized || x.name == s::IMPL {
                    continue;
                }
                if !x.rlx {
                    let v = self.nz(g.intern(Tk::Proj(it, b.args)));
                    if self.unsized_(v) || self.may_open(v) && !self.env_asks_size(v) {
                        self.no_size(v, tk);
                    }
                }
                for y in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                    let v = self.nz(g.subst(y.args, args));
                    self.oblige(y.tr, v, Written::at(tk));
                }
            }
        }
        self.proofs.pop();
    }
    /// Has `t` a variable that is not one of `of`, from which it was found?
    fn has_new(&self, t: Ty, of: Ty) -> bool {
        let v = self.open_var(t);
        v != NONE && !self.occurs(Ty::local(v), of)
    }
    fn plainly(&self, tr: Asks, a: Ty) -> bool {
        !a.is_local()
            && tr.is_trait()
            && !self.g.hasj(a)
            && if self.g.hasp(a) {
                self.env.iter().any(|b| (b.tr, b.args) == (tr.into(), a))
                    && !(self.g.has_dyn() && self.g.traits[tr.expect_trait()].nt != 0)
            } else {
                self.g.plain(a) && self.g.holds(tr.into(), a, 0) && !(self.g.has_dyn() && self.dyn_self(tr.into(), a))
            }
    }
    fn oblige(&mut self, tr: Asks, args: Ty, site: Written) {
        let args = self.sh(args);
        if !self.plainly(tr, args) && !self.prove(tr.into(), args, site) {
            self.used = true;
            let watch = self.open_var(args);
            self.pending.push(Ob { tr: tr.into(), args, watch, tk: site, tried: 0 });
        }
    }
    /// The first unsolved variable in a type.
    fn open_var(&self, t: Ty) -> u32 {
        let t = self.sh(t);
        if !t.is_local() {
            return NONE;
        }
        let t = if mods(t) != 0 { self.sh(t.base()) } else { t };
        if mods(t) != 0 {
            return self.open_var(t);
        }
        match self.lk(t) {
            Lt::Var | Lt::IntVar | Lt::FloatVar => t.local_number(),
            Lt::Array(e, n) => {
                let v = self.open_var(e);
                match n.ty() {
                    Some(n) if v == NONE => self.open_var(n),
                    _ => v,
                }
            }
            Lt::Slice(e) | Lt::FnDef(_, e) | Lt::FnPtr(e, _) | Lt::Ptr(e) | Lt::Opq(_, e) | Lt::Dyn(_, e, _) => {
                self.open_var(e)
            }
            Lt::Tuple(s) | Lt::App(_, s) => (0..s.len())
                .map(|i| self.open_var(self.telem(s, i)))
                .find(|v| *v != NONE)
                .unwrap_or(NONE),
            _ => NONE,
        }
    }
    /// Can what a call of `f` requires tell more than one type?
    fn tells(&self, f: &Func) -> bool {
        let two = |tr: Asks| !tr.is_trait() || self.g.traits[tr.expect_trait()].np > 1;
        f.of_trait().is_some_and(|tr| two(tr.into()))
            || self.g.bounds.slice(f.b0 as usize, f.nb as usize).iter().any(|b| two(b.tr))
    }
    /// What a call of `f` requires of its type arguments at `ltl[gv..]`.
    #[inline(never)]
    fn oblige_call(&mut self, id: FnId, gv: u32) {
        let (g, site) = (self.g, self.opat.or(Written::before(self.p)));
        let f = &g.fns[id];
        if let Some(tr) = f.of_trait() {
            let a = self.trref(tr, gv);
            self.oblige(tr.into(), a, site);
        }
        // Those of an inherent impl are of the type that the fn is called on.
        self.asker = (f.home.is_own() && f.nib != 0).then_some((id.bits(), gv));
        let mut unmet = vec![];
        for (k, b) in g.bounds.slice(f.b0 as usize, f.nb as usize).iter().enumerate() {
            if k == f.nib as usize {
                self.asker = None;
            }
            let i = b.args.param_number();
            let a = if i < t::NPARAM {
                self.ltl[(gv + i) as usize]
            } else {
                self.inst(b.args, gv)
            };
            if self.telling {
                unmet.extend(guard(|| self.oblige(b.tr, a, site)).err().map(|e| (b.tr, e)));
            } else {
                self.oblige(b.tr, a, site);
            }
        }
        if !unmet.is_empty() {
            self.tell_all_unmet(unmet);
        }
        self.asker = None;
    }
    /// Raises the first of the errors `unmet` of one call, and keeps the others that do not follow from one.
    #[cold]
    fn tell_all_unmet(&mut self, unmet: Vec<(Asks, CompileError)>) -> ! {
        let follows = |i: usize| {
            let of = |i: usize| unmet[i].0;
            let is_super = |j: usize| {
                matches!((of(j).as_trait(), of(i).as_trait()), (Some(j), Some(i))
                if self.g.has_super(j, i, 0))
            };
            (0..unmet.len()).any(|j| j != i && is_super(j))
        };
        let own: Vec<bool> = (0..unmet.len()).map(|i| !follows(i)).collect();
        let mut own = own.into_iter();
        let mut errors = unmet.into_iter().filter(|_| own.next() == Some(true)).map(|x| x.1);
        let first = errors.next().unwrap();
        // Of closures and fns one of the bounds says all; and of what a type is the first does.
        let is_plain = |e: &CompileError| {
            let of_fn = e.msg.contains("closure") || e.msg.contains("signature") || e.msg.contains("Fn");
            e.has_code("E0277") && !of_fn
        };
        if is_plain(&first) {
            self.others.extend(errors.filter(is_plain));
        }
        first.raise()
    }
    /// The same for inherent constant `c`, whose name is before the cursor.
    #[inline(never)]
    fn oblige_const(&mut self, c: ConstId, gv: u32) {
        let k = self.g.consts[c].clone();
        self.asker = Some((c.bits() | unsatisfied::IN_CONST, gv));
        let site = Written::before(self.p);
        for b in self.g.bounds.slice(k.b0 as usize, k.nb as usize) {
            let args = self.inst(b.args, gv);
            self.oblige(b.tr, args, site);
        }
        self.asker = None;
    }
    /// The waiting bounds are to be tried again, whatever they wait for.
    #[cold]
    fn rewatch(&mut self) {
        for o in &mut self.pending {
            o.watch = NONE;
        }
    }
    /// Retries the waiting bounds whose variable was solved, or `all`, until nothing changes.
    fn poll(&mut self, all: bool) {
        let mut i = 0;
        while i < self.pending.len() {
            self.polls = true;
            let o = self.pending[i];
            let waits = !all && o.watch != NONE && !matches!(self.lt[o.watch as usize], Lt::Link(_));
            if waits
                || !(if self.telling {
                    self.try_with_others(i)
                } else {
                    self.try_again(i)
                })
            {
                i += 1;
                continue;
            }
            self.pending.remove(i);
            i = 0;
        }
        self.polls = false;
    }
    /// `try_again`; if that is an error, those of the other bounds of the same call are kept too.
    #[cold]
    fn try_with_others(&mut self, i: usize) -> bool {
        let first = match guard(|| self.try_again(i)) {
            Ok(proved) => return proved,
            Err(first) => first,
        };
        let call = self.pending[i].tk;
        let mut unmet = vec![(self.pending[i].tr, first)];
        for ob in self.pending.split_off(i + 1).into_iter().filter(|ob| ob.tk == call) {
            unmet.extend(guard(|| self.prove(ob.tr, ob.args, ob.tk)).err().map(|e| (ob.tr, e)));
        }
        self.tell_all_unmet(unmet)
    }
    /// `prove` for the waiting bound `i`, unless its types are as open as when that was last in vain. A long fn may
    /// have a thousand bounds that wait for its end, and each call in it asks for all of them.
    fn try_again(&mut self, i: usize) -> bool {
        let o = self.pending[i];
        let open = self.openness(o.args);
        if open != 0 && open == o.tried {
            // With DERUST_STRICT, of a sample that is the same in each run: a long fn skips millions.
            if self.g.watched && crate::util::mix(open, o.tk.raised_at() as u64) & 255 == 0 {
                self.check_vain(o);
            }
            return false;
        }
        if self.prove(o.tr, o.args, o.tk) {
            return true;
        }
        // The attempt may have told something of its own types.
        self.pending[i].tried = self.openness(o.args);
        false
    }
    /// Does `o`, which is not tried again, really tell nothing?
    #[cold]
    #[inline(never)]
    fn check_vain(&mut self, o: Ob) {
        let waiting = self.pending.len();
        let note = self.note_links();
        let proved = self.prove(o.tr, o.args, o.tk);
        let told = self.end_note(&note);
        assert!(
            !proved && !told && self.pending.len() == waiting,
            "a waiting bound was not tried although it tells something"
        );
    }
    /// A number for the variables in `t` that are still open: another one once any of them is known better.
    /// 0 if there are none, or if `t` has closures or opaque types, of which more may become known elsewhere.
    fn openness(&self, t: Ty) -> u64 {
        let open = self.open_after(t, 1);
        if open == 1 {
            0
        } else {
            open
        }
    }
    /// `h` with the open variables in `t`; 0 stays 0.
    fn open_after(&self, t: Ty, h: u64) -> u64 {
        let mut t = self.sh(t);
        // `NONE` has all the bits of a pointer, too.
        while t != Ty::NONE && mods(t) != 0 {
            t = self.deref_ty(t).1;
        }
        if h == 0 || t == Ty::NONE {
            return h;
        }
        if !t.is_local() {
            return if self.g.hasc(t) || self.g.hasj(t) { 0 } else { h };
        }
        let with = |v: u32| crate::util::mix(h ^ 0x9E37_79B9_7F4A_7C15, v as u64 + 1) | 1;
        match self.lk(t) {
            Lt::Var => with(t.bits()),
            // A number may be asked for as such before it is known which.
            Lt::IntVar => with(t.bits() ^ 1 << 30),
            Lt::FloatVar => with(t.bits() ^ 1 << 29),
            Lt::Array(e, n) => {
                let h = self.open_after(e, h);
                if h != 0 && n.ty().is_some() {
                    crate::util::mix(h ^ 0x243f_6a88_85a3_08d3, n.bits() as u64) | 1
                } else {
                    h
                }
            }
            Lt::Slice(e) | Lt::FnDef(_, e) | Lt::FnPtr(e, _) | Lt::Ptr(e) | Lt::Dyn(_, e, _) => self.open_after(e, h),
            Lt::Tuple(s) | Lt::App(_, s) => self.telems(s).fold(h, |h, x| self.open_after(x, h)),
            Lt::Opq(..) | Lt::Link(_) => 0,
        }
    }
    /// The head of type `t` is needed but unknown: can bounds tell?
    #[inline]
    fn learn(&mut self, t: Ty) -> bool {
        t.is_local() && !self.pending.is_empty() && self.is_var(t) && {
            self.poll(true);
            !self.is_var(t) || self.learn_more(t)
        }
    }
    /// End of the body: decides all remaining bounds.
    #[inline(never)]
    fn drain(&mut self) {
        self.poll(true);
        // In `s == 0; 2usize + s` the second tells the type for which the first waits.
        if !self.opens.is_empty() {
            self.settle_opens();
            if !self.pending.is_empty() {
                self.poll(true);
            }
        }
        if !self.reps.is_empty() {
            for (n, t, tk) in std::mem::take(&mut self.reps) {
                let n = self.ln(n);
                if Self::ln_open(n) {
                    fail(tk, "type annotations needed: the length of an array");
                }
                if n.or_many() > 1 {
                    self.oblige(COPY.into(), t, Written::at(tk));
                }
            }
        }
        if !self.numeq.is_empty() {
            self.settle_numeq(false);
            self.poll(true);
        }
        if !self.pending.is_empty() && self.lt.iter().any(|x| matches!(x, Lt::FloatVar)) {
            self.single();
        }
        for x in self.lt.iter_mut() {
            match x {
                Lt::IntVar => *x = Lt::Link(t::I32),
                Lt::FloatVar => *x = Lt::Link(t::F64),
                _ => {}
            }
        }
        if !self.numeq.is_empty() {
            self.settle_numeq(true);
        }
        if !self.hid.is_empty() {
            self.settle_hid();
        }
        if !self.divs.is_empty() {
            self.fall_to_never();
        }
        self.poll(true);
        if !self.opens.is_empty() {
            self.settle_opens();
        }
        if !self.anys.is_empty() {
            self.settle_anys();
            // What a cast has told an opaque type may be.
            if !self.hid.is_empty() && self.casts.is_empty() {
                self.settle_hid();
            }
        }
        // The body is read again, and then more is known.
        if !self.casts.is_empty() {
            self.try_casts();
            self.casts_stay();
            self.pending.clear();
            self.opens.clear();
            return;
        }
        // An impl may ask for the like of what it is for, with ever new types.
        let mut left = self.pending.len() + self.g.limit() as usize;
        while !self.pending.is_empty()
            && left > 0
            && (self.settle_impls() || self.settle_nearby() || self.settle_last())
        {
            left -= 1;
            self.poll(true);
        }
        if let Some(&Ob { tr, args, tk, .. }) = self.pending.first() {
            if let Some(tr) = tr.as_trait().filter(|tr| self.about_object(*tr, args)) {
                let a = self.norm(args, false);
                self.unproved(tr, a, tk);
            }
            CompileError::on(tk, "type annotations needed").raise();
        }
        if let Some(o) = self.opens.first() {
            fail(o.2, "type annotations needed");
        }
    }
    /// Casts of which nothing said more: each stays what it is, a pointer perhaps of another kind.
    #[cold]
    fn casts_stay(&mut self) {
        for i in 0..self.casts.len() {
            let (to, _, from) = self.casts[i];
            if from == Ty::NONE || !self.norm(to, false).is_local() {
                continue;
            }
            let (to, from) = (self.sh(to), self.sh(from));
            if mods(to) != 0 && mods(from) != 0 {
                let (a, b) = (self.der(to).1, self.der(from).1);
                self.unify(a, b);
            } else {
                self.unify(to, from);
            }
        }
    }
    /// Both sides of an operator have one type, once that of the right one is known.
    #[cold]
    fn settle_opens(&mut self) {
        loop {
            let n = self.opens.len();
            for (r, l, tk) in std::mem::take(&mut self.opens) {
                if self.is_var(r) {
                    self.opens.push((r, l, tk));
                } else {
                    self.must(l, r);
                }
            }
            if self.opens.len() == n {
                return;
            }
        }
    }
    /// Does fn `f` of a trait impl have the signature that the trait asks for?
    #[inline(never)]
    fn check_impl_fn(&mut self, f: &Func) {
        let g = self.g;
        let im = g.timpls[f.home.expect_impl()];
        let tf = &g.fns[FnId::of(g.names.get(Owner::of_trait(im.tr), f.name).val)];
        let bad = |m: &str| {
            let kind = if f.has_self { "method" } else { "associated function" };
            fail(crate::spans::generics_of(g, f.sig), format!("{kind} `{}` {m}", g.name(f.name)))
        };
        let incompatible = |label: &str| {
            let first = format!("method `{}` has an incompatible type for trait", g.name(f.name));
            CompileError::new(f.sig - 1, first).label(label).raise()
        };
        if g.feat(crate::mac::UNBOXED) && !f.derived() && g.rust_call(tf) != g.rust_call(f) {
            incompatible("only one of them is `extern \"rust-call\"`");
        }
        if tf.np - tf.nig != f.np - f.nig {
            let count = |f: &Func| f.np - f.nig;
            let word = |n: u16| if n == 1 { "parameter" } else { "parameters" };
            bad(&format!(
                "has {} type {} but its trait declaration has {} type {}",
                count(f),
                word(count(f)),
                count(tf),
                word(count(tf))
            ));
        }
        if tf.anon != f.anon {
            bad(
                "has an incompatible signature for its trait: one of them has `impl Trait` where the other has a type \
                parameter",
            );
        }
        crate::life::same_early(g, tf, f);
        if (tf.gt | f.gt) & GC != 0 && self.cpars(tf.gt, tf.module) != self.cpars(f.gt, f.module) {
            let msg = format!(
                "{} `{}` has an incompatible generic parameter for trait `{}`",
                crate::wording::kind_of_fn(f),
                g.name(f.name),
                g.name(g.traits[im.tr].name)
            );
            CompileError::new(f.gt & !GC, msg).with_code(53).raise();
        }
        if f.feat && !tf.unsaf {
            fail(
                crate::attr::attr_of(g, f.sig - 1, "target_feature"),
                "cannot be applied to safe trait method: `#[target_feature(..)]`",
            );
        }
        if f.unsaf != tf.unsaf && !f.feat {
            incompatible("one of them is `unsafe`");
        }
        if tf.has_self != f.has_self {
            let with = if f.has_self { f } else { tf };
            let mut written = String::new();
            let mut end = with.sig + 1;
            while g.tok(end) != kw(s::SELF) {
                end += 1;
            }
            g.write_text(with.sig + 1, end + 1, &mut written);
            let (here, there) = if f.has_self {
                ("impl", "trait")
            } else {
                ("trait", "impl")
            };
            let msg = format!(
                "method `{}` has a `{}` declaration in the {here}, but not in the {there}",
                g.name(f.name),
                written.replace(' ', "").replace("mut", "mut ")
            );
            fail(crate::attr::head_of(g, f.sig - 1), msg);
        }
        if (tf.cabi || f.cabi) && (g.fn_marks(tf) ^ g.fn_marks(f)) & !6 != 0 {
            incompatible("they have different ABIs");
        }
        if g.feat(crate::mac::SPLAT) && !f.derived() && g.splat(tf, false) != g.splat(f, false) {
            incompatible("only one of them has `rustc_splat`");
        }
        if tf.params.len() != f.params.len() {
            fail(
                match f.params.len() {
                    0 => f.sig - 1,
                    _ if f.has_self => f.sig + 1,
                    _ => crate::spans::sig_type(g, f.sig, 0),
                },
                {
                    let (name, tr) = (g.name(f.name), g.name(g.traits[im.tr].name));
                    let (own, asked) = (f.params.len(), tf.params.len());
                    let plural = if own == 1 { "" } else { "s" };
                    format!(
                        "method `{name}` has {own} parameter{plural} but the declaration in trait `{tr}::{name}` has \
                        {asked}"
                    )
                },
            );
        }
        if g.hasj(tf.ret) {
            self.refines(&im, tf, f);
        }
        let mut l = g.trargs(im.tr, &im.args).to_vec();
        l.extend((f.nig..f.np).map(|i| Ty::param(i as u32)));
        let list = |f: &Func| g.list(f.params);
        // Types that match as they are, and no bounds of its own: nothing to prove.
        if f.nb as u32 == im.nb
            && list(tf)
                .iter()
                .chain([&tf.ret])
                .zip(list(f).iter().chain([&f.ret]))
                .all(|(a, b)| !g.hasj(*a) && g.subst(*a, &l) == *b)
        {
            return;
        }
        let mut sig = vec![];
        if f.nb == 0 || !self.vain(f) {
            for (a, b) in list(tf).iter().chain([&tf.ret]).zip(list(f).iter().chain([&f.ret])) {
                sig.push((g.subst(*a, &l), *b));
            }
        }
        // Its own bounds may ask no more than the trait's do.
        let mut env = g.bounds.slice(im.b0 as usize, im.nb as usize).to_vec();
        // Not those of the trait itself: that they hold is asked of the impl, and they would hide what an associated
        // type is there.
        let t = &g.traits[im.tr];
        env.extend(
            g.bounds.slice(tf.b0 as usize, tf.nb as usize)[(t.nb - t.na) as usize..]
                .iter()
                .map(|b| Bound { tr: b.tr, args: g.subst(b.args, &l) }),
        );
        self.assume_all(&env);
        for b in &g.bounds.slice(f.b0 as usize, f.nb as usize)[im.nb as usize..] {
            // `[T]: Sized` holds here if the trait says it, though it never does

            if !(self.env.contains(b)
                || g.hasj(b.args) && {
                    let args = self.nz(b.args);
                    self.env.contains(&Bound { tr: b.tr, args })
                }
                || tf.sized && b.tr == g.lang_tr(La::TSIZED) && b.args == l[0])
            {
                self.prove(b.tr, b.args, Written::at(f.sig));
            }
        }
        for (i, (a, b)) in sig.into_iter().enumerate() {
            let (a, b) = (self.nz(a), self.nz(b));
            if a != b && !g.but_marks(a, b) {
                let first = format!("method `{}` has an incompatible type for trait", g.name(f.name));
                CompileError::new(crate::spans::sig_type(g, f.sig, i as u32), first)
                    .label(g.mismatch_label(a, b))
                    .raise();
            }
        }
        self.cut_env(0);
        self.seenp.clear();
    }
    /// Proves a bound on associated type `it` for impl `im`. An error is where the impl gives the type.
    fn prove_item(&mut self, tr: Asks, args: Ty, im: &TImpl, it: ATyId) {
        let g = self.g;
        if tr.is_trait() && !args.is_local() && !g.hasp(args) && !g.hasj(args) && g.holds(tr, args, 0) {
            return;
        }
        let at = self.g.given_at(im, it);
        // Behind a `default` it could be any type; the one that is given counts too.
        if im.dfl && g.atys[it].np == 0 {
            let t = &g.traits[im.tr];
            let k = t.nf + t.nc + it.behind(t.t0);
            let v = g.iitems[(im.items + k) as usize];
            if v.is_some() && g.is_default(im, k) {
                let v = self.nz(v.ty());
                let on = |tr: TraitId, a: Ty| g.on_self(v, &g.trargs(tr, &a)[1..]);
                let args = if tr.is_trait() {
                    on(tr.expect_trait(), args)
                } else {
                    let (a, y) = g.pair(args);
                    g.intern_tuple(&[on(g.trait_of(tr.expect_item()), a), y])
                };
                // Within its bounds the associated type is that one.
                let args = g.swap(args, g.intern(Tk::Proj(it, im.args)), v);
                self.prove(tr, args, Written::at(at));
            }
        }
        // `T: Tr` is known by a trait below, so that `T::X` is not taken for what this impl gives. But that is meant.
        if self.env.contains(&Bound { tr: im.tr.into(), args: im.args }) {
            let t = &g.traits[im.tr];
            let own: Vec<Ty> = (0..g.atys[it].np).map(|i| Ty::param(im.np + i)).collect();
            let all = if own.is_empty() {
                im.args
            } else {
                g.intern_tuple(&[im.args, g.intern_tuple(&own)])
            };
            let v = g.iitems[(im.items + t.nf + t.nc + it.behind(t.t0)) as usize];
            if v.is_some() {
                let v = self.nz(v.ty());
                self.prove(tr, g.swap(args, g.intern(Tk::Proj(it, all)), v), Written::at(at));
                return;
            }
        }
        self.prove(tr, args, Written::at(at));
    }
    /// An impl must also satisfy its trait's supertraits and other bounds.
    pub fn check_impl(&mut self, id: TImplId, im: &TImpl) {
        self.given_item = None;
        let Err(mut e) = crate::guard(|| self.check_impl0(id, im)) else {
            return;
        };
        if let Some(it) = self.given_item.filter(|_| matches!(e.tok, x if x == im.tok || x == 0)) {
            e.tok = self.g.given_at(im, it);
        }
        std::panic::resume_unwind(Box::new(e));
    }
    fn check_impl0(&mut self, id: TImplId, im: &TImpl) {
        let g = self.g;
        let t = g.traits[im.tr];
        if im.neg {
            return;
        }
        if g.ready.peek() >= 3 {
            self.sized_head(im);
        }
        if !g.feat(crate::mac::SPECIAL) {
            for k in 0..t.nf + t.nc + t.nt {
                if g.iitems[(im.items + k) as usize].is_none()
                    && (k < t.nf && {
                        let f = &g.fns[t.f0.nth(k)];
                        !f.has_body() && f.sized
                    } || k >= t.nf + t.nc && g.atys[t.t0.nth(k - t.nf - t.nc)].sized)
                    && !g.skips(im, k)
                {
                    fail(
                        im.tok,
                        format!(
                            "not all trait items implemented, missing: `{}`",
                            g.name(if k < t.nf {
                                g.fns[t.f0.nth(k)].name
                            } else {
                                g.atys[t.t0.nth(k - t.nf - t.nc)].name
                            })
                        ),
                    );
                }
            }
        }
        if t.nb | t.nt == 0 {
            return;
        }
        self.reset();
        self.p = im.tok;
        self.inbody = true;
        self.head_rlx = im.rlx_said();
        self.assume_all(g.bounds.slice(im.b0 as usize, im.nb as usize));
        for (i, v) in g
            .iitems
            .slice((im.items + t.nf + t.nc) as usize, t.nt as usize)
            .iter()
            .enumerate()
        {
            if v.is_some() && g.atys[t.t0.nth(i as u32)].np == 0 {
                self.given_item = Some(t.t0.nth(i as u32));
                self.piece(|fx| {
                    fx.nz(v.ty());
                });
            }
        }
        self.given_item = None;
        for b in g.bounds.slice(t.b0 as usize, t.nb as usize) {
            let a = g.subst(b.args, g.trargs(im.tr, &im.args));
            // `trait Tr: Iterator<Item = Self::X>`: it is the `X` that is wrong.
            let is = if b.tr.as_item().is_some() {
                g.pair(b.args).1
            } else {
                Ty::NONE
            };
            self.given_item = match is {
                Ty::NONE => None,
                is if mods(is) != 0 => None,
                is => match g.tys[is] {
                    Tk::Proj(it, _) if g.atys[it].of.is_trait(im.tr) => Some(it),
                    _ => None,
                },
            };
            let of = if b.tr.is_trait() && mods(g.bself(b)) == 0 {
                g.tys[g.bself(b)]
            } else {
                Tk::Prim
            };
            // With a type that the impl gives the error is there: see `check_impl`.
            let given = self.given_item.is_some();
            let place = || {
                if g.bself(b) == t::PARAM0 && !given {
                    crate::spans::self_type(g, im.tok)
                } else {
                    im.tok
                }
            };
            self.piece_at(im.tok, place, |fx| {
                match of {
                    Tk::Proj(it, _) if g.atys[it].of.is_trait(im.tr) => {
                        fx.prove_item(b.tr, a, im, it);
                    }
                    _ => {
                        fx.prove(b.tr, a, Written::at(im.tok));
                    }
                }
                fx.demand_supers(b.tr, a, im.tok);
            });
        }
        self.given_item = None;
        if im.konst && g.feat(crate::mac::CONSTT) {
            self.cimpl(id, im);
        }
        // Is there a `where` at a type of this impl?
        let says = t.nt != 0 && g.wheres.lock().unwrap().iter().any(|w| w.0 == id);
        for it in t.t0.run(t.nt) {
            let x = g.atys[it].clone();
            self.given_item = Some(it);
            let (e, s) = (self.env.len(), self.seenp.len());
            if g.iitems[(im.items + t.nf + t.nc + it.behind(t.t0)) as usize].is_none()
                && g.skips(im, t.nf + t.nc + it.behind(t.t0))
            {
                continue;
            }
            if x.name == s::IMPL {
                let f = g
                    .fn_around(&t, &x)
                    .map_or(Def::NONE, |f| g.iitems[(im.items + f.behind(t.f0)) as usize].def());
                if f.is_some() {
                    let f = &g.fns[FnId::of(f)];
                    self.assume_all(g.bounds.slice(f.b0 as usize, f.nb as usize));
                }
            }
            let l = if x.np | x.nw != 0 || x.gt != 0 || x.sized || says {
                self.gat_impl(id, im, it)
            } else {
                g.trargs(im.tr, &im.args).to_vec()
            };
            for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                let args = g.subst(b.args, &l);
                self.piece(|fx| {
                    fx.prove_item(b.tr, args, im, it);
                    fx.demand_supers(b.tr, args, im.tok);
                });
            }
            // None: the impl does not give it, or it is wrong there, which is told.
            let given = g.iitems[(im.items + t.nf + t.nc + it.behind(t.t0)) as usize];
            if x.np != 0 && given.is_some() {
                self.nz(given.ty());
            }
            self.cut_env(e);
            self.seenp.truncate(s);
        }
    }
    /// `args: tr` was proved: do the supertraits hold too? The impl that gives it was asked for them itself. They need
    /// a proof only if an impl of one leans on a trait below it: with `trait P: Copy`, `trait C: P` and `impl<T: C> P
    /// for T` the impls of `P` and `C` take `Copy` from each other, and nobody has it.
    #[inline]
    fn demand_supers(&mut self, tr: Asks, args: Ty, tk: u32) {
        // A trait without supertraits passes nothing on.
        if tr.is_trait() && self.g.traits[tr.expect_trait()].ns != 0 {
            let me = self.trself(tr.expect_trait(), args);
            if self.one_leans(tr, me, 0) {
                self.supers(tr, args, tk, 0);
            }
        }
    }
    /// `leans` of `tr` or a supertrait.
    fn one_leans(&mut self, tr: Asks, me: Ty, depth: u32) -> bool {
        let g = self.g;
        let t = &g.traits[tr.expect_trait()];
        let supers = g.bounds.slice(t.b0 as usize, t.ns as usize);
        depth < 16
            && t.ns != 0
            && (self.leans(tr.expect_trait(), me)
                || supers.iter().any(|b| b.tr.is_trait() && self.one_leans(b.tr, me, depth + 1)))
    }
    /// Is there an impl of trait `tr` for types like `me` with a bound on the same type by a trait that has `tr` as a
    /// supertrait? Or one for an associated type, whose trait may say the same: `impl<T: Has> P for T::It`.
    fn leans(&mut self, tr: TraitId, me: Ty) -> bool {
        let g = self.g;
        let head = self.head(me);
        if let Some(known) = self.leaning.get(&(tr, head)) {
            return *known;
        }
        let mut leans = false;
        for h in [ANY, head] {
            let mut l = g.impls_for(tr, h, || None);
            while let Some((_, im)) = l.next(g) {
                let own = g.trargs(im.tr, &im.args)[0];
                leans |= g.hasj(own);
                leans |= g.bounds.slice(im.b0 as usize, im.nb as usize).iter().any(|b| {
                    b.tr.is_trait()
                        && g.traits[b.tr.expect_trait()].ns != 0
                        && g.bself(b) == own
                        && g.has_super(b.tr.expect_trait(), tr, 0)
                });
            }
        }
        self.leaning.insert((tr, head), leans);
        leans
    }
    #[cold]
    fn supers(&mut self, tr: Asks, a: Ty, tk: u32, depth: u32) {
        let g = self.g;
        let t = &g.traits[tr.expect_trait()];
        for b in g.bounds.slice(t.b0 as usize, t.ns as usize) {
            let a = self.nz(g.subst(b.args, g.trargs(tr.expect_trait(), &a)));
            self.oblige(b.tr, a, Written::at(tk));
            if b.tr.is_trait() && depth < 16 {
                self.supers(b.tr, a, tk, depth + 1);
            }
        }
    }
    /// The scope of a type outside bodies that must be well-formed, see `wf`.
    pub fn enter_wf(&mut self, b0: u32, nb: u32, f: Option<&Func>, tk: u32) {
        self.reset();
        self.inbody = true;
        self.p = tk + 1;
        if let Some(f) = f {
            self.assume_fn(f);
        } else {
            self.assume_all(self.g.bounds.slice(b0 as usize, nb as usize));
        }
    }
    /// That of trait impl `im`.
    pub fn enter_wf_impl(&mut self, im: &TImpl) {
        self.enter_wf(im.b0, im.nb, None, im.tok);
        self.head_rlx = im.rlx_said();
    }
    /// That of struct or enum `i`.
    pub fn enter_wf_adt(&mut self, i: AdtId) {
        let a = &self.g.adts[i];
        self.enter_wf(a.b0, a.nb, None, a.tok - 1);
        self.head_rlx = (0..a.np.min(64)).fold(0, |r, k| r | u64::from(self.relaxed(i, k)) << k);
    }
    /// The header of trait impl `x` with its associated types replaced; one that nothing is known of leaves a variable.
    #[cold]
    pub fn head_as_bound(&mut self, x: &TImpl) -> Ty {
        let m = self.module;
        self.enter_wf(x.b0, x.nb, None, x.tok);
        (self.module, self.spec, self.fuel) = (m, true, FUEL);
        let t = self.nz(x.args);
        self.norm(t, false)
    }
    /// Fails unless `args: tr` follows from the bounds in scope.
    pub fn demand(&mut self, tr: Asks, args: Ty, tk: u32) {
        self.oblige(tr, args, Written::at(tk));
    }
    /// Item `sym` of a trait that `ty` implements, by a bound or a trait in scope.
    #[cold]
    fn trait_item(&mut self, ty: Ty, sym: u32, tk: u32) -> Def {
        // `<_>::f(x)`: if only one trait here has an `f`, that is meant.
        let open = self.is_var(ty);
        for env in [true, false] {
            if open && env {
                continue;
            }
            let mut hit = Def::NONE;
            let mut l = self.named(sym, ty);
            while let Some((tr, x)) = l.next(self.g) {
                if dk(x) == d::ATYPE || !self.applies(tr, ty, env) {
                    continue;
                }
                // An unstable constant of the library is no reason for doubts.
                let new = |x: Def| dk(x) == d::CONST && crate::collect::unstable_const(self.g, ConstId::of(x), tk);
                if hit.is_some() && !open {
                    if new(x) {
                        continue;
                    }
                    if new(hit) {
                        hit = Def::NONE;
                    }
                }
                if hit.is_some() {
                    fail(
                        tk,
                        if open {
                            "type annotations needed"
                        } else {
                            "multiple applicable items in scope"
                        },
                    );
                }
                hit = x;
            }
            if hit.is_some() {
                return hit;
            }
        }
        if open {
            fail(tk, "type annotations needed");
        }
        Def::NONE
    }
    /// `n` fresh inference variables in `ltl`; returns where they start.
    fn fresh(&mut self, n: u32) -> u32 {
        let s = self.ltl.len() as u32;
        self.fresh_more(n);
        s
    }
    /// Arguments for a trait's item: `x` as `Self`, and `n - 1` variables.
    fn fresh_on(&mut self, x: Ty, n: u32) -> u32 {
        let s = self.ltl.len() as u32;
        self.ltl.push(x);
        self.fresh_more(n - 1);
        s
    }
    /// Instantiates a global type with the arguments at `ltl[gv..]`.
    #[inline]
    fn inst(&mut self, t: Ty, gv: u32) -> Ty {
        if t == Ty::NONE || !self.g.hasv(t) {
            t
        } else {
            self.inst_open(t, gv)
        }
    }
    fn inst_open(&mut self, t: Ty, gv: u32) -> Ty {
        let mut l = Few::new();
        // Puts the arguments there. Are all of them known?
        let mut list = |s: &mut Self, a: List| {
            l.fill(s.g.list(a).iter().map(|e| {
                let e = s.inst(*e, gv);
                s.norm(e, false)
            }));
            l.iter().all(|x| !x.is_local())
        };
        let r = match self.g.kind(t) {
            Tk::Param(i) => {
                let v = self.ltl[(gv + i) as usize];
                self.sh(v)
            }
            Tk::Array(e, n) => {
                let e = self.inst(e, gv);
                let n = n.ty().map_or(n, |n| Len::of_ty(self.inst(n, gv)));
                self.mkarr(e, n)
            }
            Tk::Slice(e) => {
                let e = self.inst(e, gv);
                self.mkslice(e)
            }
            Tk::Ptr(e) => {
                let e = self.inst(e, gv);
                if e.is_local() {
                    self.ptr_deep(e)
                } else {
                    e
                }
            }
            Tk::FnPtr(o, m) => {
                let e = self.inst(o, gv);
                let now = if m == t::UNMARKED {
                    m
                } else {
                    self.mark_with(m, o, e, NONE)
                };
                let t = self.mkfnptr(e, now);
                if m == t::UNMARKED {
                    t
                } else {
                    self.marks_later(t, m, o)
                }
            }
            Tk::FnDef(f, e) => {
                let e = self.inst(e, gv);
                self.mkfndef(f, e)
            }
            Tk::Dyn(d, o, m) => {
                let e = self.inst(o, gv);
                let now = if m == t::UNMARKED {
                    m
                } else {
                    self.mark_with(m, o, e, d)
                };
                let t = self.mkdyn(d, e, now);
                if m == t::UNMARKED {
                    t
                } else {
                    self.marks_later(t, m, o)
                }
            }
            Tk::Tuple(a) => {
                if list(self, a) {
                    self.intern_tuple(&l)
                } else {
                    let s = self.ltl.len() as u32;
                    self.ltl.extend(l.iter());
                    self.newlt(Lt::Tuple(Elems::own(s, a.len())))
                }
            }
            Tk::App(d, a) => {
                if list(self, a) {
                    self.intern_app(d, &l)
                } else {
                    let s = self.ltl.len() as u32;
                    self.ltl.extend(l.iter());
                    self.newlt(Lt::App(d, Elems::own(s, a.len())))
                }
            }
            Tk::Proj(it, a) => {
                if self.hiding {
                    let it = self.g.defined(it);
                    if let Some(h) = self.hid.iter().find(|h| h.0 == it && h.2 == Ty::NONE) {
                        return self.remod(h.1, mods(t));
                    }
                    if self.defs.contains(&it) {
                        let a = self.inst(a, gv);
                        let v = self.alias_var(it, a);
                        return self.remod(v, mods(t));
                    }
                }
                let a = self.inst(a, gv);
                if self.bare && !self.hiding {
                    if let Some(v) = self.own_rpitit(it, a) {
                        return self.remod(v, mods(t));
                    }
                }
                self.proj(it, a, self.p.saturating_sub(1))
            }
            _ => t.base(),
        };
        self.remod(r, mods(t))
    }
    /// Type arguments in `ltl` for a call of `f`, a generic fn of an impl, on type `own`; false if the impl is not for
    /// that type.
    fn callee_args(&mut self, f: &Func, own: Ty) -> (u32, bool) {
        if mods(f.self_ty) == 0 && self.g.canon(f.self_ty) {
            // `impl<A, B> X<A, B>`: the parameters are the type's own arguments.
            let own = self.sh(own);
            if let (Tk::App(d, l), Lt::App(e, a)) = (self.g.tys[f.self_ty], self.lk(own)) {
                if d != e {
                    return (0, false);
                }
                let gv = self.ltl.len() as u32;
                for i in 0..l.len() {
                    let t = self.telem(a, i);
                    self.ltl.push(t);
                }
                self.fresh_more(f.np as u32 - l.len());
                return (gv, true);
            }
        }
        let gv = self.fresh(f.np as u32);
        let st = self.inst(f.self_ty, gv);
        (gv, self.unify(st, own))
    }
    /// Can header type `p` of an impl, whose parameters are bound in `ltl[gv..]` (`NONE` = not yet), be `t`?
    /// Changes nothing but those bindings.
    fn mat(&mut self, p: Ty, t: Ty, gv: u32) -> Answer {
        let t = self.sh(t);
        if !Ty::any_local([p, t]) && !self.g.hasv(p) {
            return Answer::sure(p == t);
        }
        if mods(p) != 0 {
            if mods(t) == 0 {
                return Answer::maybe(self.is_var(t));
            }
            let ((kp, ip), (kt, it)) = (self.der(p), self.der(t));
            return if kp == kt { self.mat(ip, it, gv) } else { Answer::No };
        }
        if let Some(Tk::Param(i)) = self.g.itself(p) {
            let s = (gv + i) as usize;
            if (self.lacking(t) || self.inbody && t.is_param() && self.may_open(t) && !self.env_asks_size(t))
                && self.mrlx.is_none_or(|r| i > 63 || r >> i & 1 == 0)
            {
                return Answer::No;
            }
            if self.ltl[s] == Ty::NONE {
                self.ltl[s] = t;
                return Answer::Yes;
            }
            let r = self.same(self.ltl[s], t);
            // What is known goes on, for the bounds: `Vec<_>: Extend<&S>` is not the impl for `T: Copy` if `S` is not.
            if r == Answer::Maybe && self.is_var(self.ltl[s]) {
                self.ltl[s] = t;
            }
            return r;
        }
        if let Some(Tk::Proj(..)) = self.g.itself(p) {
            return Answer::Maybe;
        }
        if mods(t) != 0 {
            return Answer::No;
        }
        let (a, b, n) = match (self.lk(p), self.lk(t)) {
            (_, Lt::Var) => return Answer::Maybe,
            (_, Lt::IntVar) => return Answer::maybe(is_int(p)),
            (_, Lt::FloatVar) => return Answer::maybe(is_float(p)),
            (Lt::Array(e, n), Lt::Array(f, m)) => {
                let r = if Len::are_numbers(n, m) {
                    Answer::sure(n == m)
                } else {
                    let m = self.g.len_ty(m);
                    if let Some(n) = n.ty() {
                        self.mat(n, m, gv)
                    } else {
                        let n = self.g.len_ty(n);
                        self.same(n, m)
                    }
                };
                return if r == Answer::No {
                    Answer::No
                } else {
                    r.min(self.mat(e, f, gv))
                };
            }
            (Lt::Slice(e), Lt::Slice(f)) => return self.mat(e, f, gv),
            (Lt::FnPtr(e, x), Lt::FnPtr(f, y)) => return if x == y { self.mat(e, f, gv) } else { Answer::No },
            (Lt::Dyn(x, e, m), Lt::Dyn(y, f, n)) => {
                return if x == y && m == n {
                    self.mat(e, f, gv)
                } else {
                    Answer::No
                }
            }
            (Lt::App(d, a), Lt::App(e, b)) if d == e => (a, b, a.len()),
            (Lt::Tuple(a), Lt::Tuple(b)) if a.len() == b.len() => (a, b, a.len()),
            _ => return Answer::sure(p == t),
        };
        let mut r = Answer::Yes;
        for i in 0..n {
            let (e, f) = (self.telem(a, i), self.telem(b, i));
            r = r.min(self.mat(e, f, gv));
            if r == Answer::No {
                break;
            }
        }
        r
    }
    /// Are two types equal?
    fn same(&self, a: Ty, b: Ty) -> Answer {
        let (a, b) = (self.sh(a), self.sh(b));
        if a == b {
            return Answer::Yes;
        }
        if !Ty::any_local([a, b]) {
            return Answer::No;
        }
        if mods(a) != 0 && mods(b) != 0 {
            let ((ka, ia), (kb, ib)) = (self.der(a), self.der(b));
            return if ka == kb { self.same(ia, ib) } else { Answer::No };
        }
        // No type contains itself, so other crates can add nothing here.
        if self.is_var(a) || self.is_var(b) {
            return Answer::maybe(
                !(self.coh && (self.is_var(a) && self.occurs(a, b) || self.is_var(b) && self.occurs(b, a))),
            );
        }
        if mods(a) | mods(b) != 0 {
            return Answer::No;
        }
        let (s, u, n) = match (self.lk(a), self.lk(b)) {
            (Lt::IntVar, Lt::IntVar) | (Lt::FloatVar, Lt::FloatVar) => return Answer::Maybe,
            (Lt::IntVar, _) => return Answer::maybe(is_int(b)),
            (_, Lt::IntVar) => return Answer::maybe(is_int(a)),
            (Lt::FloatVar, _) => return Answer::maybe(is_float(b)),
            (_, Lt::FloatVar) => return Answer::maybe(is_float(a)),
            (Lt::Array(x, n), Lt::Array(y, m)) => {
                let r = if n == m {
                    Answer::Yes
                } else if Len::are_numbers(n, m) {
                    Answer::No
                } else {
                    let (n, m) = (self.g.len_ty(n), self.g.len_ty(m));
                    self.same(n, m)
                };
                return if r == Answer::No {
                    Answer::No
                } else {
                    r.min(self.same(x, y))
                };
            }
            (Lt::Slice(x), Lt::Slice(y)) => return self.same(x, y),
            (Lt::FnPtr(x, m), Lt::FnPtr(y, n)) => {
                return if m == n || self.marks_agree((a, x, m), (b, y, n)) {
                    self.same(x, y)
                } else {
                    Answer::No
                };
            }
            (Lt::FnDef(f, x), Lt::FnDef(h, y)) => return if f == h { self.same(x, y) } else { Answer::No },
            (Lt::Opq(f, x), Lt::Opq(h, y)) => return if f == h { self.same(x, y) } else { Answer::No },
            (Lt::Dyn(f, x, _), Lt::Dyn(h, y, _)) => return if f == h { self.same(x, y) } else { Answer::No },
            (Lt::App(d, s), Lt::App(e, u)) if d == e => (s, u, s.len()),
            (Lt::Tuple(s), Lt::Tuple(u)) if s.len() == u.len() => (s, u, s.len()),
            _ => return Answer::No,
        };
        (0..n)
            .map(|i| self.same(self.telem(s, i), self.telem(u, i)))
            .min()
            .unwrap_or(Answer::Yes)
    }
    /// Could two impl headers, each over its own parameters, be the same type?
    pub fn overlap(&mut self, a: Ty, b: Ty) -> bool {
        self.overlap_of(a, b, t::params())
    }
    fn overlap_of(&mut self, a: Ty, b: Ty, n: u32) -> bool {
        self.cut_lt(0);
        self.kept.clear();
        self.ltl.clear();
        let (x, y) = (self.fresh(n), self.fresh(n));
        let (a, b) = (self.inst(a, x), self.inst(b, y));
        // Which lifetimes the types bind does not count.
        self.unify(a, b)
    }
    /// The same for the types of impls with their `Func::igt`: `T` is not `[U]` unless it is `?Sized`.
    pub fn overlap_sized(&mut self, a: (Ty, u32), b: (Ty, u32)) -> bool {
        let n = t::params();
        self.overlap_of(a.0, b.0, n)
            && ![(a.1, 0), (b.1, n as usize)].iter().any(|&(igt, gv)| {
                igt != 0
                    && (0..n as usize).any(|i| {
                        let t = self.ltl[gv + i];
                        t != Ty::NONE && self.unsized_(t) && (i > 63 || self.relaxed_by(igt) >> i & 1 == 0)
                    })
            })
    }
    /// `t` with these types for the parameters. `NONE` if something in it stays open.
    pub(super) fn with_args(&mut self, t: Ty, args: &[Ty]) -> Ty {
        let (gv, lv, known) = (self.ltl.len(), self.lt.len(), (self.env.len(), self.seenp.len()));
        let waiting = self.pending.len();
        self.ltl.extend(args);
        let t = self.inst(t, gv as u32);
        let t = self.told_by_waiting(t);
        let t = self.norm(t, true);
        // Its variables are gone after this, and so are the bounds that wait for them.
        let t = if t.is_local() { Ty::NONE } else { t };
        self.pending.truncate(waiting);
        self.ltl.truncate(gv);
        self.cut_lt(lv);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        t
    }
    /// Do the bounds of the impl that `x` is of allow type `ty`, as far as that is known?
    #[cold]
    #[inline(never)]
    fn rules(&mut self, x: Def, ty: Ty) -> bool {
        if ty == Ty::NONE {
            return true;
        }
        let (g, gv) = (self.g, self.ltl.len());
        let (st, b0, nb) = if dk(x) == d::FN {
            let f = &g.fns[FnId::of(x)];
            (f.self_ty, f.b0, f.nib as u32)
        } else {
            let c = &g.consts[ConstId::of(x)];
            (c.self_ty, c.b0, c.nb)
        };
        self.ltl.resize(gv + t::params() as usize, Ty::NONE);
        let old = self.mrlx.replace(u64::MAX);
        self.mat(st, ty, gv as u32);
        self.mrlx = old;
        let (lv, known) = (self.lt.len(), (self.env.len(), self.seenp.len()));
        for i in gv..self.ltl.len() {
            if self.ltl[i] == Ty::NONE {
                let v = self.newvar(false);
                self.ltl[i] = v;
            }
        }
        let old = std::mem::replace(&mut self.spec, true);
        self.fuel = FUEL;
        let ok = g
            .bounds
            .slice(b0 as usize, nb as usize)
            .iter()
            .filter(|b| b.tr.is_trait())
            .all(|b| {
                let a = self.inst(b.args, gv as u32);
                if a.is_local() {
                    self.may(b.tr, a, 0)
                } else {
                    g.follows(b.tr, a, &self.env, 0)
                }
            });
        self.spec = old;
        self.ltl.truncate(gv);
        self.cut_lt(lv);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        ok
    }
    /// May `ty` be the type `st` of an impl?
    fn may_be(&mut self, st: Ty, ty: Ty) -> bool {
        let gv = self.ltl.len() as u32;
        self.ltl.resize(self.ltl.len() + t::params() as usize, Ty::NONE);
        // Whether the impl says `?Sized` is asked where the call is settled.
        let old = self.mrlx.replace(u64::MAX);
        let ok = self.mat(st, ty, gv) != Answer::No;
        self.mrlx = old;
        self.ltl.truncate(gv as usize);
        ok
    }
    /// The one candidate in list `x` that is defined for type `ty` (`NONE`: not known).
    #[cold]
    fn pick(&mut self, x: Def, ty: Ty, tk: u32) -> Def {
        // One that is private here counts only if there is no other.
        let (mut r, mut hid) = (Def::NONE, Def::NONE);
        let mut c = di(x) as u32 + 1;
        while c != 0 {
            let Cand { def, next } = self.g.cands[c as usize - 1];
            let st = if dk(def) == d::FN {
                self.g.fns[FnId::of(def)].self_ty
            } else {
                self.g.consts[ConstId::of(def)].self_ty
            };
            if ty == Ty::NONE || self.may_be(st, ty) {
                if !self.usable(def) {
                    hid = def;
                } else {
                    if r.is_some() && !self.rules(def, ty) {
                        c = next;
                        continue;
                    }
                    if r.is_some() && self.rules(r, ty) {
                        if !self.bounds_allow(def, ty) {
                            c = next;
                            continue;
                        }
                        if self.bounds_allow(r, ty) {
                            match (self.bounds_agree(r, ty), self.bounds_agree(def, ty)) {
                                (true, false) => {
                                    c = next;
                                    continue;
                                }
                                (false, true) => {}
                                _ => fail(tk, "multiple applicable items in scope"),
                            }
                        }
                    }
                    r = def;
                }
            }
            c = next;
        }
        // Nor does one that is not for this type hide it.
        if r.is_none() || hid.is_some() && !self.rules(r, ty) && self.rules(hid, ty) {
            hid
        } else {
            r
        }
    }
    /// Two inherent items of the same name fit `ty`: does the impl of `def` allow that type?
    #[cold]
    fn bounds_allow(&mut self, def: Def, ty: Ty) -> bool {
        self.fn_for(def, ty).is_none_or(|f| self.reaches(&f, ty))
    }
    /// `def` if its bounds can be asked for: it is a fn, and the type is known for which it is wanted.
    fn fn_for(&self, def: Def, ty: Ty) -> Option<Func> {
        (dk(def) == d::FN && ty != Ty::NONE).then(|| self.g.fns[FnId::of(def)])
    }
    /// `bounds_allow` has asked for one bound after the other. Can they all hold at once, if what `Trait<It = U>` says
    /// of a type that is still open counts for the others?
    #[cold]
    fn bounds_agree(&mut self, def: Def, ty: Ty) -> bool {
        let Some(f) = self.fn_for(def, ty) else {
            return true;
        };
        let g = self.g;
        let bounds = g.bounds.slice(f.b0 as usize, f.nib as usize);
        self.fuel = FUEL;
        let below = self.ltl.len();
        let agree = self.tried(|s| {
            let gv = s.fresh(f.np as u32);
            let of = s.inst(f.self_ty, gv);
            s.unify(of, ty)
                && bounds.iter().filter_map(|b| Some((b, b.tr.as_item()?))).all(|(b, item)| {
                    let args = s.inst(b.args, gv);
                    let (from, is) = s.pair(args);
                    let from = s.norm(from, false);
                    match s.try_proj(item, from, s.p) {
                        Some(told) => s.unify(is, told),
                        None => true,
                    }
                })
                && bounds.iter().filter(|b| b.tr.is_trait()).all(|b| {
                    let args = s.inst(b.args, gv);
                    s.may(b.tr, args, 0)
                })
        });
        self.ltl.truncate(below);
        agree
    }
    /// Does the impl of fn `f`, an inherent one that fits `x`, allow for its parameters what stands there? If not, a
    /// trait may have a method of that name.
    #[inline]
    fn reaches(&mut self, f: &Func, x: Ty) -> bool {
        if f.np == 0 {
            return true;
        }
        if f.nib == 0 && mods(f.self_ty) == 0 {
            // What a slice or an array holds has a size.
            if matches!(self.g.itself(f.self_ty), Some(Tk::Slice(_) | Tk::Array(..))) {
                return true;
            }
            if self.g.canon(f.self_ty) {
                let Lt::App(_, a) = self.lk(x) else { return true };
                if !(0..a.len()).any(|i| {
                    let t = self.telem(a, i);
                    self.unsized_(t)
                }) {
                    return true;
                }
            }
        }
        let (what, own) = ((f.self_ty, f.np as u32, f.igt), (f.b0, f.nib as u32));
        if x.is_local() {
            return self.reaches1(what, own, x);
        }
        let (key, at) = ((f.igt, x, self.cur.filter(|_| self.g.hasp(x))), (f.igt ^ x.bits()) as usize & 15);
        if self.reached[at] == key {
            return true;
        }
        let ok = self.reaches1(what, own, x);
        if ok {
            self.reached[at] = key;
        }
        ok
    }
    /// Has the inherent impl of `r`, a fn or constant, parameters, so that it may have bounds?
    fn asks_more(&self, r: Def) -> bool {
        match dk(r) {
            d::FN => {
                let f = &self.g.fns[FnId::of(r)];
                f.home.is_own() && f.nig != 0
            }
            d::CONST => {
                let c = &self.g.consts[ConstId::of(r)];
                c.home.is_own() && c.np != 0
            }
            _ => false,
        }
    }
    /// `reaches` for `r`, a fn or constant.
    #[cold]
    #[inline(never)]
    fn item_reaches(&mut self, r: Def, x: Ty) -> bool {
        if dk(r) == d::FN {
            let f = self.g.fns[FnId::of(r)];
            return self.reaches(&f, x);
        }
        let c = &self.g.consts[ConstId::of(r)];
        self.reaches1((c.self_ty, c.np, c.igt), (c.b0, c.nb), x)
    }
    /// The parameters at `igt` that are `?Sized`.
    #[cold]
    fn relaxed_by(&self, igt: u32) -> u64 {
        let (g, mut r, mut s, mut l) = (self.g, 0, 0, vec![]);
        g.generics(igt, |n, _| l.push(n));
        let q = igt & !GC;
        self.relaxed_in(&l, &[(q, 0), (g.find_where(g.skip_angles(q)), u32::MAX)], &mut r, &mut s);
        r & !s
    }
    #[cold]
    #[inline(never)]
    fn reaches1(&mut self, (of, np, igt): (Ty, u32, u32), (b0, nb): (u32, u32), x: Ty) -> bool {
        let g = self.g;
        let (gv, lv, known) = (self.ltl.len(), self.lt.len(), (self.env.len(), self.seenp.len()));
        self.ltl.resize(gv + t::params() as usize, Ty::NONE);
        let old = self.mrlx.replace(u64::MAX);
        self.mat(of, x, gv as u32);
        self.mrlx = old;
        let mut rlx = None;
        let mut ok = true;
        for i in gv..gv + np as usize {
            let t = self.ltl[i];
            if t == Ty::NONE {
                let v = self.newvar(false);
                self.ltl[i] = v;
                continue;
            }
            if self.unsized_(t)
                && (i - gv > 63 || *rlx.get_or_insert_with(|| self.relaxed_by(igt)) >> (i - gv) & 1 == 0)
            {
                ok = false;
            }
        }
        // Only a trial: nothing waits for what is cut off below.
        let old = std::mem::replace(&mut self.spec, true);
        self.fuel = FUEL;
        ok = ok
            && g.bounds.slice(b0 as usize, nb as usize).iter().all(|b| {
                let a = self.inst(b.args, gv as u32);
                if !b.tr.is_trait() {
                    self.learn_own(b.tr.expect_item(), a, lv);
                }
                self.may(b.tr, a, 0)
            });
        self.spec = old;
        self.ltl.truncate(gv);
        self.cut_lt(lv);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        ok
    }
    /// `args` of a bound `Trait<it = V>`: is `V` a variable from `lv` on, made only to ask whether an impl fits, then
    /// it becomes what `it` is.
    #[cold]
    fn learn_own(&mut self, it: ATyId, args: Ty, lv: usize) {
        let (a, v) = self.pair(args);
        let v = self.sh(v);
        if !self.is_var(v) || (v.local_number() as usize) < lv {
            return;
        }
        let a = self.norm(a, false);
        if let Some(x) = self.try_proj(it, a, self.p) {
            self.unify(v, x);
        }
    }
    /// Does type `t` name an associated type of what a parameter stands for?
    fn asks(&self, t: Ty) -> bool {
        let g = self.g;
        g.hasp(t)
            && match g.kind(t) {
                Tk::Proj(it, _) => !g.opaque(it),
                Tk::App(_, a) | Tk::Tuple(a) => g.list(a).iter().any(|i| self.asks(*i)),
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.asks(e),
                _ => false,
            }
    }
    /// Is there what the type names that method `f` of an inherent impl returns, for `x`? If not, rustc does not see
    /// the method, and looks on in what `x` derefs to.
    #[cold]
    #[inline(never)]
    fn returns(&mut self, f: &Func, x: Ty) -> bool {
        let g = self.g;
        let (gv, lv, known) = (self.ltl.len(), self.lt.len(), (self.env.len(), self.seenp.len()));
        self.ltl.resize(gv + t::params() as usize, Ty::NONE);
        let old = self.mrlx.replace(u64::MAX);
        self.mat(f.self_ty, x, gv as u32);
        self.mrlx = old;
        for i in gv..gv + f.np as usize {
            if self.ltl[i] == Ty::NONE {
                let v = self.newvar(false);
                self.ltl[i] = v;
            }
        }
        let old = std::mem::replace(&mut self.spec, true);
        self.fuel = FUEL;
        let (mut l, mut ok) = (vec![f.ret], true);
        while let Some(t) = l.pop() {
            if !self.asks(t) {
                continue;
            }
            // Of one in another only the inner one is asked for: the outer one has no type to be of without it.
            if let Tk::Proj(it, a) = g.kind(t) {
                if !self.asks(a) {
                    let (own, tr) = (self.own_split(it, a).0, g.trait_of(it));
                    let a = self.inst(own, gv as u32);
                    ok = ok && self.may(tr.into(), a, 0);
                    continue;
                }
            }
            l.extend(g.parts_of(t.base()));
        }
        self.spec = old;
        self.ltl.truncate(gv);
        self.cut_lt(lv);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        ok
    }
    /// Is `def` in an impl for `self.pty`, not for other arguments of the same type?
    fn of_pty(&mut self, def: Def) -> bool {
        let st = match dk(def) {
            d::FN => self.g.fns[FnId::of(def)].self_ty,
            d::CONST => self.g.consts[ConstId::of(def)].self_ty,
            _ => return true,
        };
        if st == self.pty || st >= Ty::NONE || mods(st) != 0 {
            return true;
        }
        let gv = self.ltl.len();
        self.ltl.resize(gv + t::params() as usize, Ty::NONE);
        let old = self.mrlx.replace(u64::MAX);
        let ok = self.mat(st, self.pty, gv as u32) != Answer::No;
        self.mrlx = old;
        self.ltl.truncate(gv);
        ok
    }
    fn fresh_more(&mut self, n: u32) {
        for _ in 0..n {
            let v = self.newvar(false);
            self.ltl.push(v);
        }
    }
    /// Copies the arguments of applied type `t` to consecutive `ltl` slots.
    fn app_args(&mut self, t: Ty) -> u32 {
        let t = self.sh(t);
        match self.lk(t) {
            Lt::App(_, a) => a.as_own().unwrap_or_else(|| {
                let s = self.ltl.len() as u32;
                for i in 0..a.len() {
                    self.ltl.push(self.telem(a, i));
                }
                s
            }),
            _ => 0,
        }
    }
    /// The nominal type definition behind `t`, if any.
    pub(crate) fn adt_of(&self, t: Ty) -> Option<AdtId> {
        if mods(t) != 0 {
            return None;
        }
        if t.is_local() {
            return match self.lt[t.local_number() as usize] {
                Lt::App(a, ..) => Some(a),
                _ => None,
            };
        }
        match self.g.tys[t] {
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => Some(a),
            _ => None,
        }
    }
    /// Is the (nominal) type an enum without fields, held in a register?
    fn is_cenum(&self, ty: Ty) -> bool {
        !ty.is_local() && self.g.is_cenum(ty)
    }
    /// Notes that `to`, of type `fty`, is part of `of`, of type `ty`, if that is packed or in something packed.
    #[cold]
    #[inline(never)]
    fn in_packed(&mut self, of: (Ref, u32), ty: Ty, to: (Ref, u32), fty: Ty) {
        let ty = self.sh(ty);
        let mut al = self.unaligned(ty, of.0, of.1);
        if let Some(a) = self.adt_of(ty) {
            let r = self.g.adts[a].repr;
            if r & crate::attr::PACKED != 0 {
                al = al.min(r & crate::attr::LOG);
            }
        }
        if al != NONE {
            self.unal.push((to.0, to.1, fty, al));
        }
    }
    /// log2 of what the place of type `ty` at `p + o` is aligned to, if it is in something packed.
    #[cold]
    #[inline(never)]
    pub(super) fn unaligned(&self, ty: Ty, p: Ref, o: u32) -> u32 {
        let ty = self.sh(ty);
        self.unal
            .iter()
            .rev()
            .find(|u| (u.0, u.1) == (p, o) && self.sh(u.2) == ty)
            .map_or(NONE, |u| u.3)
    }
    /// A reference to `e` is to be made.
    #[cold]
    #[inline(never)]
    fn aligned(&mut self, e: E) {
        let (L(p, o), ty) = (e.v(), self.sh(e.ty())) else {
            return;
        };
        let al = self.unaligned(ty, p, o);
        if al == NONE {
            return;
        }
        let n = self.norm(ty, false);
        if if self.conc(n) {
            self.g.layout(n).lg as u32 > al
        } else {
            n.is_local() || self.g.needs_lg(n, 0).is_none_or(|l| l > al)
        } {
            self.err("reference to field of packed struct is unaligned");
        }
    }
    /// Another body begins, whose instructions and locals have the same numbers: what is noted of those of this one,
    /// for `this_body` to put back.
    pub(super) fn other_body(&mut self) -> About {
        self.last_text.0 = NOREF;
        {
            use std::mem::take;
            (
                take(&mut self.raws),
                take(&mut self.good),
                take(&mut self.unal),
                take(&mut self.kept),
                take(&mut self.roots),
            )
        }
    }
    pub(super) fn this_body(&mut self, a: About) {
        self.last_text.0 = NOREF;
        (self.raws, self.good, self.unal, self.kept, self.roots) = a;
    }
    /// The instructions from `n` on are thrown away, and others will have their numbers.
    #[cold]
    #[inline(never)]
    fn cut_notes(&mut self, n: u32) {
        let old = |r: Ref| rk(r) != TMP || (ri(r) as u32) < n;
        self.raws.retain(|x| old(x.0));
        self.good.retain(|x| x.2 <= n);
        self.unal.retain(|x| old(x.0));
    }
    /// The type of a field or constant without parameters: it may have opaque types.
    #[inline]
    fn plain_ty(&mut self, t: Ty) -> Ty {
        if !t.is_local() && self.g.hasj(t) {
            self.nz(t)
        } else {
            t
        }
    }
    /// Type and place of field `fi` (global index) of nominal type `ty` at `p + off`.
    fn fplace(&mut self, ty: Ty, p: Ref, off: u32, fi: u32) -> (Ty, Ref, u32) {
        let f = self.g.fields[fi as usize];
        let ty = self.sh(ty);
        if self.pk {
            let r = self.fplace1(ty, p, off, fi);
            self.in_packed((p, off), ty, (r.1, r.2), r.0);
            if self.dr {
                self.note_field((p, off), ty, fi, r.0, (r.1, r.2));
            }
            return r;
        }
        if self.dr {
            let r = self.fplace1(ty, p, off, fi);
            self.note_field((p, off), ty, fi, r.0, (r.1, r.2));
            return r;
        }
        if !ty.is_local() && self.g.plain(ty) && !matches!(self.g.itself(ty), Some(Tk::App(..))) {
            return (self.plain_ty(f.ty), p, off + f.off);
        }
        self.fplace1(ty, p, off, fi)
    }
    /// The same in a type with one of `impl Trait` in it, whose layout is not known.
    #[cold]
    fn unlaid(&mut self, ty: Ty, p: Ref, off: u32, fi: u32) -> (Ty, Ref, u32) {
        let q = self.addr(p, off);
        (self.plain_ty(self.g.fields[fi as usize].ty), self.e1(op::FIELD, ty, q, fi), 0)
    }
    #[inline]
    pub(crate) fn fplace1(&mut self, ty: Ty, p: Ref, off: u32, fi: u32) -> (Ty, Ref, u32) {
        let f = self.g.fields[fi as usize];
        if !ty.is_local() && self.g.plain(ty) && !matches!(self.g.itself(ty), Some(Tk::App(..))) {
            return (self.plain_ty(f.ty), p, off + f.off);
        }
        if !ty.is_local() && self.g.canon(ty) {
            let q = self.addr(p, off);
            return (self.nz(f.ty), self.e1(op::FIELD, ty, q, fi), 0);
        }
        if !ty.is_local() && !matches!(self.g.itself(ty), Some(Tk::App(..))) {
            return self.unlaid(ty, p, off, fi);
        }
        let gv = self.app_args(ty);
        let fty = self.inst(f.ty, gv);
        let n = self.norm(ty, false);
        if self.conc(n) {
            return (fty, p, off + self.g.field_off(n, fi) as u32);
        }
        let q = self.addr(p, off);
        (fty, self.e1(op::FIELD, n, q, fi), 0)
    }
    /// Definition to look names up in for type `t`; applied types also set `pty`.
    fn tdef(&mut self, t: Ty) -> Def {
        if mods(t) == 0 && !t.is_local() {
            if let Some(Tk::App(a, ..)) = self.g.itself(t) {
                self.pty = t;
                return self.g.adts[a].ty.def();
            }
        }
        t.def()
    }
    /// The same for a type that may be open; none if it has no definition.
    fn nominal(&mut self, t: Ty) -> Option<Def> {
        if !t.is_local()
            && mods(t) == 0
            && (t.is_prim() || matches!(self.g.itself(t), Some(Tk::Struct(_) | Tk::Enum(_) | Tk::App(..))))
        {
            return Some(self.tdef(t));
        }
        let t = self.sh(t);
        let a = self.adt_of(t)?;
        self.pty = t;
        Some(self.g.adts[a].ty.def())
    }
    /// Which `sym` in `cur` has the arguments that follow, if some may be constants, whose types it tells.
    fn arg_owner(&self, cur: Def, sym: u32) -> Def {
        let g = self.g;
        if !(self.p + 1..g.skip_angles(self.p)).any(|q| matches!(g.tok(q).kind(), k::LC | k::NTO)) {
            return Def::NONE;
        }
        if dk(cur) == d::TYPE {
            return g.names.get(Owner::of_type(cur.ty()), sym).val;
        }
        if dk(cur) != d::MOD {
            return Def::NONE;
        }
        match g.member(cur, sym, 0, self.module) {
            x if matches!(dk(x), d::TYPE | d::TRAIT | d::ALIAS) => x,
            _ => g.member(cur, sym, 1, self.module),
        }
    }
    /// What `td` stands for in front of `{`, with the arguments that the path had at its end.
    #[inline]
    fn unalias(&mut self, td: Def) -> Def {
        if dk(td) != d::ALIAS {
            return td;
        }
        let l = std::mem::take(&mut self.targs);
        let t = self.applied_alias(AliasId::of(td), l, self.p - 1, true);
        self.nominal(t).unwrap_or(Def::NONE)
    }
    /// `<` type arguments `>` with the cursor at `<`.
    fn targ_list(&mut self) -> Vec<Ty> {
        let of = std::mem::take(&mut self.argof);
        let (at, nb) = (self.p, self.binds.len());
        self.open_lt();
        let mut l = vec![];
        while !matches!(self.t(), k::GT | k::SHR | k::GE | k::SHREQ) {
            if self.t().kind() == k::LIFE {
                if !l.is_empty() {
                    self.err("type provided when a lifetime was expected");
                }
                self.life();
                if self.marking {
                    let n = self.g.tok(self.p - 1).payload();
                    self.slot(n);
                }
            } else if self.t().kind() == k::IDENT
                && (matches!(self.peek(1), k::EQ | k::COLON) || self.gat_bind().is_some())
            {
                let n = self.ident();
                self.eat(k::PATH);
                let node = self.trees.on.then(|| self.trees.begin());
                let own = if self.at_lt(0) { self.bind_args() } else { t::UNIT };
                self.p += 1;
                self.used = true;
                if self.g.tok(self.p - 1) == k::COLON {
                    if let Some(node) = node {
                        self.trees.is(said::Of::Bind(n));
                        self.trees.end(node);
                    }
                    self.binds.push((n, Ty::NONE, own, self.p));
                    self.skip_bounds();
                    if !self.eat(k::COMMA) {
                        break;
                    }
                    continue;
                }
                let im = self.impls;
                self.impls &= 3 | opaque::ALI;
                let t = self.ty_unsized();
                self.impls = im | self.impls & opaque::MET;
                if let Some(node) = node {
                    self.trees.is(said::Of::Bind(n));
                    self.trees.end(node);
                }
                self.binds.push((n, t, own, 0));
            } else if self.binds.len() != nb {
                self.err("generic arguments must come before the first constraint")
            } else if self.at_carg() {
                let saying = self.trees.hush();
                let t = self.carg(of, l.len());
                self.trees.go_on(saying);
                self.trees.constant();
                l.push(t);
            } else {
                (self.argat, self.argin) = (self.p, (of, l.len()));
                let t = self.ty_unsized();
                l.push(t);
            }
            if !self.eat(k::COMMA) {
                break;
            }
        }
        self.close_gt();
        // Not that of a list within this one, which may end with it.
        self.ltat = 0;
        if self.g.tok(at + 1).kind() == k::LIFE && self.inbody {
            self.ltat = at;
            crate::life::of_type(self.g, of, at);
        }
        l
    }
    /// Lifetimes were given in the last list: if that is the one of fn `f`, which is called or used here, it must take
    /// them.
    #[cold]
    fn lifes_given(&mut self, f: &Func, method: bool) {
        let at = std::mem::take(&mut self.ltat);
        if self.g.skip_angles(at) == self.p {
            crate::life::given(self.g, f, at, method);
        }
    }
    /// The same for `V::<'a>` of an enum.
    #[cold]
    fn variant_lifes(&mut self, v: Def, ty: Ty) {
        let at = std::mem::take(&mut self.ltat);
        if dk(v) == d::VARIANT && self.g.skip_angles(at) == self.p {
            let a = &self.g.adts[self.adt_of(ty).unwrap()];
            crate::life::of_type(self.g, a.ty.def(), at);
        }
    }
    /// Fails if parameter `t` of this fn, which may have no size, is argument `i` of fn `f`, which needs one. `own`:
    /// the parameters of this fn like that, once known.
    #[inline(never)]
    fn passes(&self, t: Ty, f: FnId, i: u32, own: &mut Option<u64>) {
        // Provided methods: see `check_unsized`.
        let own = *own.get_or_insert_with(|| {
            if self.cur.is_none() {
                0
            } else {
                self.relaxed_of(self.cur.unwrap().into()) & !(self.g.fns[self.cur.unwrap()].of_trait().is_some() as u64)
            }
        });
        if t.param_number() < 64 && own >> t.param_number() & 1 == 0 || i < 64 && self.relaxed_of(f) >> i & 1 != 0 {
            return;
        }
        if self.env_asks_size(t) {
            return;
        }
        let close = self.p.saturating_sub(1);
        self.no_size(t, sizes::argument_with(self.g, f, i, close).unwrap_or(close));
    }
    /// Rejects `r` as argument `i` of fn `f` if that needs a size and `r` has none.
    #[inline]
    fn sized_arg(&self, f: FnId, i: u32, r: Ty, own: &mut Option<u64>) {
        if r.param_number() < 64 || self.g.open_proj(r) {
            self.passes(r, f, i, own);
        }
        if self.g.lacking(r)
            && (i > 63
                || self.relaxed_of(f) >> i & 1 == 0
                || !self.g.no_size(r) && f >= NBF.into() && !self.g.any_pointee(&self.g.fns[f]))
        {
            let close = self.p.saturating_sub(1);
            let at = sizes::argument_with(self.g, f, i, close);
            self.no_size(
                r,
                at.unwrap_or_else(|| crate::spans::argument(self.g, close, Some(self.lang_tr(La::TSIZED).into()))),
            );
        }
    }
    /// The same for all arguments `e` of a fn that is only named.
    pub(super) fn sized_named(&self, f: FnId, e: Ty) {
        if e.is_local() || e == t::UNIT || !self.inbody {
            return;
        }
        let x = &self.g.fns[f];
        let (skip, mut own) = ((x.of_trait().is_some() && !x.sized) as usize, None);
        for (i, r) in self.g.tuple_of(e).iter().enumerate().skip(skip) {
            self.sized_arg(f, i as u32, *r, &mut own);
        }
    }
    /// Which parameters of fn `f` may stand for types without a size?
    #[cold]
    #[inline(never)]
    pub fn relaxed_of(&self, f: FnId) -> u64 {
        let g = self.g;
        if f < NBF {
            return u64::MAX;
        }
        let fun = &g.fns[f];
        if fun.derived() {
            return if fun.home.is_impl() {
                g.timpls[fun.home.expect_impl()].rlx
            } else if let (true, Some(a)) = (fun.home.is_own(), self.adt_of(fun.self_ty)) {
                // A tuple struct or variant as a fn.
                // What a field ends in has to be a value.
                let tail = g.adts[a].tail.param_number();
                (0..fun.np.min(64) as u32).fold(0, |r, i| r | ((self.relaxed(a, i) && i != tail) as u64) << i)
            } else {
                0
            };
        }
        // These two may not be known yet when it is asked for the first time. The rest is in the text.
        let known = match fun.of_trait() {
            Some(t) => (!fun.sized && !g.self_sized(t)) as u64,
            None if fun.home.is_impl() => g.timpls[fun.home.expect_impl()].rlx,
            None => 0,
        };
        let mut kept = self.rlx_read.take();
        if kept.is_empty() {
            kept.resize(256, (FCLONE, 0, 0));
        }
        let k = &mut kept[f.row() % 256];
        if k.0 != f {
            let (r, szd) = self.relaxed_read(fun);
            *k = (f, r, szd);
        }
        let r = (known | k.1) & !k.2;
        self.rlx_read.set(kept);
        r
    }
    /// What the text of fn `fun` says of its parameters: which are `?Sized`, and which `Sized`. Each argument of a call
    /// may ask, hence `rlx_read`.
    fn relaxed_read(&self, fun: &Func) -> (u64, u64) {
        let g = self.g;
        let (mut r, mut l) = (0, vec![]);
        if fun.of_trait().is_some() {
            l.push(s::SELFTY);
        }
        for q in [fun.igt, fun.gt] {
            if q != 0 {
                g.generics(q, |n, _| l.push(n));
            }
        }
        // The head of a trait impl has been read.
        let head = if fun.home.is_impl() { 0 } else { fun.igt & !GC };
        // Parameters that are `Sized` elsewhere, which outdoes `?Sized`.
        let mut szd = 0;
        // What follows the signature, up to the body.
        let wh = if fun.sig != 0 {
            fun.sig + g.tok(fun.sig).payload() + 1
        } else {
            0
        };
        // The `where` of an impl without a trait.
        let iw = if head == 0 {
            0
        } else {
            let mut q = g.skip_angles(head);
            loop {
                match g.tok(q).kind() {
                    k::LC => break 0,
                    k::LT | k::SHL => q = g.skip_angles(q),
                    k::LP | k::LB => q += g.tok(q).payload() + 1,
                    _ if g.tok(q) == kw(s::WHERE) => break q,
                    _ => q += 1,
                }
            }
        };
        let own = fun.of_trait().map_or(0, |t| g.traits[t].tok);
        // `Self` is a parameter as well in `impl<T: ?Sized> Tr for T`.
        let (n, me) = (l.len(), fun.self_ty.param_number());
        let alias = fun.of_trait().is_none() && (me as usize) < n && n < 64;
        if alias {
            l.push(s::SELFTY);
        }
        self.relaxed_in(
            &l,
            &[(head, 0), (iw, u32::MAX), (own, u32::MAX), (fun.gt & !GC, 0), (wh, u32::MAX)],
            &mut r,
            &mut szd,
        );
        if alias {
            szd = szd & !(1 << n) | (szd >> n & 1) << me;
        }
        if fun.anon {
            self.relaxed_impls(fun, n as u32, &mut r, &mut szd);
        }
        (r, szd)
    }
    /// What the bounds in `at` (from, to: 0 for the end of the list in `<>`, `u32::MAX` for a body) say of the
    /// parameters `l`: which are `?Sized`, which `Sized`.
    fn relaxed_in(&self, l: &[u32], at: &[(u32, u32)], r: &mut u64, szd: &mut u64) {
        let g = self.g;
        for (mut q, end) in at.iter().copied() {
            if q == 0 {
                continue;
            }
            let (q0, end) = (q, if end == 0 { g.skip_angles(q) } else { end });
            let mut on = None;
            while q < end {
                let t = g.tok(q);
                match t.kind() {
                    k::LC | k::SEMI | k::EOF if end == u32::MAX => break,
                    k::IDENT | k::KW if g.tok(q + 1) == k::COLON => on = l.iter().position(|n| *n == t.payload()),
                    k::COMMA => on = None,
                    k::LT | k::SHL if q > q0 => {
                        q = g.skip_angles(q);
                        continue;
                    }
                    k::LP | k::LB | k::LC => q += t.payload(),
                    k::ODD | k::IDENT if g.relaxing(q) => {
                        if t == odd::QUEST {
                            q = unasked(g, q);
                        }
                        if let Some(i) = on {
                            if i < 64 {
                                *r |= 1 << i;
                            }
                        }
                    }
                    k::IDENT if t.payload() == s::SIZED => {
                        if let Some(i) = on {
                            if i < 64 {
                                *szd |= 1 << i;
                            }
                        }
                    }
                    _ => {}
                }
                q += 1;
            }
        }
    }
    /// The arguments of a trait in the head of an impl must have a size, unless the trait says otherwise.
    fn sized_head(&self, im: &TImpl) {
        let g = self.g;
        let args = g.trargs(im.tr, &im.args);
        let Some(i) = args.iter().position(|t| g.lacking(*t)) else {
            return;
        };
        let t = &g.traits[im.tr];
        if t.gt | t.tok == 0 {
            return;
        }
        let (mut r, mut szd, mut l) = (0, 0, vec![s::SELFTY]);
        if t.gt != 0 {
            g.generics(t.gt, |n, _| l.push(n));
        }
        self.relaxed_in(&l, &[(t.gt & !GC, 0), (t.tok, u32::MAX)], &mut r, &mut szd);
        let own = g.bounds.slice(im.b0 as usize, im.nb as usize);
        for i in i..args.len() {
            if g.lacking(args[i])
                && !own.iter().any(|b| b.tr == self.lang_tr(La::TSIZED) && b.args == args[i])
                && if i == 0 {
                    g.self_sized(im.tr)
                } else {
                    i > 63 || r & !szd & 1 << i == 0
                }
            {
                self.no_size(args[i], im.tok);
            }
        }
    }
    /// Those that `impl A + ?Sized` in the parameters at `sig` stands for, which are numbered from `i` on.
    fn relaxed_impls(&self, fun: &Func, mut i: u32, r: &mut u64, szd: &mut u64) {
        let (g, sig) = (self.g, fun.sig);
        // In the order in which they became parameters.
        let gt = if fun.gt == 0 { sig } else { fun.gt & !GC };
        for q in (sig + 1..sig + g.tok(sig).payload()).chain(gt..sig) {
            if g.tok(q) != kw(s::IMPL) {
                continue;
            }
            if i > 63 {
                return;
            }
            let mut p = q + 1;
            loop {
                let t = g.tok(p);
                match t.kind() {
                    k::LT | k::SHL => {
                        p = g.skip_angles(p);
                        continue;
                    }
                    k::LP if g.tok(p + 1) != odd::QUEST => p += t.payload(),
                    k::ODD | k::IDENT if g.relaxing(p) => {
                        *r |= 1 << i;
                        if t == odd::QUEST {
                            p = unasked(g, p);
                        }
                    }
                    k::IDENT if t.payload() == s::SIZED => *szd |= 1 << i,
                    k::COMMA | k::GT | k::SHR | k::RP | k::RB | k::EQ | k::SEMI | k::EOF => break,
                    _ => {}
                }
                p += 1;
            }
            i += 1;
        }
    }
    pub fn relaxed(&self, a: AdtId, i: u32) -> bool {
        relaxed(self.g, a, i)
    }
    /// `use` in a body, its tree at `q`: a path must not begin with a type parameter, nor be the name of a variable.
    #[cold]
    #[inline(never)]
    fn local_use(&mut self, q: u32) {
        let g = self.g;
        if g.edition_of(q) < "2018" || self.of_lib() {
            return;
        }
        let many = g.tok(q).kind() == k::LC;
        let end = if many { q + g.tok(q).payload() } else { q + 1 };
        let mut a = if many { q + 1 } else { q };
        while a < end {
            let t = g.tok(a);
            if t.kind() == k::IDENT {
                let sym = t.payload();
                let var = g.tok(a + 1) != k::PATH && self.var_at(a, sym) != 0;
                if var || self.psc.iter().any(|x| x.0 == sym && x.2 == cgen::NO_CONST) {
                    fail(
                        a,
                        if var {
                            "imports cannot refer to local variables"
                        } else {
                            "imports cannot refer to type parameters"
                        },
                    );
                }
            }
            while a < end && g.tok(a) != k::COMMA {
                a += if g.tok(a).kind() == k::LC {
                    g.tok(a).payload() + 1
                } else {
                    1
                };
            }
            a += 1;
        }
    }
    /// Applies nominal type `ty` (a definition) to arguments.
    fn apply(&mut self, tk: u32, ty: Ty, l: &[Ty]) -> Ty {
        let np = if mods(ty) == 0 {
            match self.g.tys[ty] {
                Tk::Struct(a) | Tk::Enum(a) => {
                    let a = &self.g.adts[a];
                    if a.lt != 0 {
                        self.lf |= 1;
                    }
                    a.np
                }
                _ => 0,
            }
        } else {
            0
        };
        let full;
        let l = if l.len() < np as usize {
            let a = self.g.adts[self.adt_of(ty).unwrap()];
            let mut v = l.to_vec();
            self.defaults(a.gt, a.module, None, &mut v);
            full = v;
            &full
        } else {
            l
        };
        if np as usize != l.len() {
            let Some(a) = self.adt_of(ty) else {
                fail(tk + 2, format!("type arguments are not allowed on builtin type `{}`", self.g.tyname(ty)));
            };
            let a = &self.g.adts[a];
            let (kind, name) = (crate::wording::adt_kind(a), self.g.name(a.name));
            let takes = crate::wording::takes(self.g, a.gt);
            crate::wording::wrong_count(tk, kind, name, "generic", takes, l.len() as u32).raise();
        }
        if np == 0 {
            if self.inbody && self.g.adtb.peek() {
                self.wf(ty, tk);
            }
            return ty;
        }
        let a = self.adt_of(ty).unwrap();
        for (i, &x) in l.iter().enumerate() {
            if x >= t::STR
                && self.lacking(x)
                && !self.relaxed(a, i as u32)
                && !self.granted(self.lang_tr(La::TSIZED), x)
            {
                self.no_size_here(x, tk);
            }
        }
        if self.inbody && self.cur.is_some() {
            self.open_args(a, l, tk);
        }
        let (gt, m) = {
            let a = &self.g.adts[a];
            (a.gt, a.module)
        };
        let mut fit;
        let l = if gt & GC != 0 || self.cargs {
            fit = l.to_vec();
            self.fit(gt, m, &mut fit, tk);
            &fit[..]
        } else {
            l
        };
        let r = if l.iter().all(|x| !x.is_local()) {
            self.intern_app(a, l)
        } else {
            let s = self.ltl.len() as u32;
            self.ltl.extend(l);
            self.newlt(Lt::App(a, Elems::own(s, np)))
        };
        if self.g.adtb.peek() {
            if self.inbody {
                self.wf_app(a, r, tk);
            } else if self.g.adts[a].nb != 0 {
                self.g.wfs.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        r
    }
    /// In a body: rejects parameters of the fn that may have no size as arguments `l` of the type `a`, if it needs one.
    #[inline]
    fn open_args(&mut self, a: AdtId, l: &[Ty], tk: u32) {
        for (i, &x) in l.iter().enumerate() {
            if x.param_number() >= 64 {
                continue;
            }
            if self.own_rlx.0 != self.cur {
                self.own_rlx = (self.cur, self.relaxed_of(self.cur.unwrap()));
            }
            if self.own_rlx.1 >> x.param_number() & 1 != 0 && !self.relaxed(a, i as u32) && !self.env_asks_size(x) {
                self.no_size(x, tk);
            }
        }
    }
    /// `T::<u8>::f` with `trait T<A, B = A>`, whose parameters are the variables from `gv` on.
    fn path_defaults(&mut self, tr: TraitId, gv: u32, l: &mut Vec<Ty>) {
        let t = self.g.traits[tr];
        if (l.len() as u32) + 1 < t.np {
            let me = self.ltl[gv as usize];
            self.defaults(t.gt, t.module, Some(me), l);
        }
    }
    /// Adds the default values of the type parameters in the list at `gt` that `l` leaves out.
    #[cold]
    #[inline(never)]
    pub(crate) fn defaults(&mut self, gt: u32, module: u32, me: Option<Ty>, l: &mut Vec<Ty>) {
        if me != Some(t::NEVER) {
            return self.defaults1(gt, module, me, l);
        }
        // It stands for the `Self` that a trait object hides, see `dyn_ty`.
        let (at, n) = (self.p - 1, l.len());
        let Err(e) = guard(|| self.defaults1(gt, module, me, l)) else {
            return;
        };
        if e.code().is_none_or(|code| code != "E0277") {
            std::panic::resume_unwind(Box::new(e));
        }
        let (mut i, mut name) = (0, s::SELFTY);
        self.g.generics(gt, |sym, _| {
            if i == n {
                name = sym;
            }
            i += 1;
        });
        fail(at, format!("the type parameter `{}` must be explicitly specified", self.g.name(name)))
    }
    fn defaults1(&mut self, gt: u32, module: u32, me: Option<Ty>, l: &mut Vec<Ty>) {
        let g = self.g;
        let (all, gt) = (gt, gt & !GC);
        let (mut names, mut vals) = (vec![], vec![]);
        let end = g.skip_angles(gt);
        let (mut q, mut head, mut d) = (gt, true, 0);
        while q < end {
            let t = g.tok(q);
            match t.kind() {
                k::HASH if head => {
                    q = g.generic_attrs(q);
                    continue;
                }
                k::LT => d += 1,
                k::GT | k::GE => d -= 1,
                k::SHR | k::SHREQ => d -= 2,
                k::SHL => d += 2,
                k::LP | k::LB | k::LC => q += t.payload(),
                k::COMMA if d == 1 => {
                    head = true;
                    q += 1;
                    continue;
                }
                k::IDENT if head => {
                    names.push((t.payload(), g.tok(q - 1) == kw(s::CONST)));
                    vals.push(0);
                }
                _ => {}
            }
            match t {
                k::EQ | k::ADDEQ | k::GE | k::SHREQ if d == 1 => {
                    if let Some(v) = vals.last_mut() {
                        *v = q + 1;
                    }
                }
                _ => {}
            }
            if q + 1 < end && t != k::LT && t != kw(s::CONST) {
                head = false;
            }
            q += 1;
        }
        let psc: Vec<(u32, Ty, Ty)> = me
            .map(|m| (s::SELFTY, m, cgen::NO_CONST))
            .into_iter()
            .chain(names.iter().zip(l.iter()).map(|(n, t)| (n.0, *t, cgen::said_const(n.1))))
            .collect();
        let psc = std::mem::replace(&mut self.psc, psc);
        let saying = self.trees.hush();
        // The list that leaves them out may end in a `>>=`, and they have lists of their own.
        let save = (self.p, self.module, self.self_ty, self.half, self.halfo, self.eqp);
        (self.module, self.self_ty, self.half, self.halfo) = (module, Ty::NONE, false, false);
        let dfl = std::mem::replace(&mut self.dfl, (gt, 0));
        // An `impl Trait` is not allowed there, whoever leaves the argument out.
        let impls = self.impls;
        self.impls = 0;
        // The lifetimes in them are read by `record_defaults`, where `T` stands for itself.
        let marks = (std::mem::take(&mut self.marking), std::mem::take(&mut self.slo.rec));
        while l.len() < names.len() && vals[l.len()] != 0 {
            self.p = vals[l.len()];
            let (n, c) = names[l.len()];
            let i = l.len();
            let t = if c {
                self.carg_as(|f| {
                    f.cpars(all, module)
                        .get(i)
                        .copied()
                        .filter(|t| *t != cgen::NO_CONST)
                        .unwrap_or(Ty::NONE)
                })
            } else {
                self.ty_unsized()
            };
            self.psc.push((n, t, cgen::said_const(c)));
            l.push(t);
        }
        (self.marking, self.slo.rec) = marks;
        self.trees.go_on(saying);
        (self.dfl, self.impls) = (dfl, impls);
        (self.p, self.module, self.self_ty, self.half, self.halfo, self.eqp) = save;
        self.psc = psc;
    }
    /// Brings the parameters of up to two generic parameter lists into scope, in a trait after `Self`.
    pub fn generics(&mut self, igt: u32, gt: u32, tr: bool) -> (u32, u32) {
        self.psc.clear();
        if tr {
            self.psc.push((s::SELFTY, t::PARAM0, cgen::NO_CONST));
        }
        let g = self.g;
        let mut nig = 0;
        for (i, q) in [igt, gt].into_iter().enumerate() {
            if q != 0 {
                g.generics(q, |sym, at| {
                    let n = self.psc.len() as u32;
                    if n >= 64 {
                        if n >= t::NPARAM {
                            fail(at, "too many generic parameters");
                        }
                        t::one_more(n);
                    }
                    if self.psc.iter().any(|x| x.0 == sym) {
                        fail(
                            at,
                            format!(
                        "the name `{}` is already used for a generic parameter in this item's generic parameters",
                            g.name(sym)),
                        );
                    }
                    let c = if g.tok(at - 1) == kw(s::CONST) {
                        g.mark(sym, 1);
                        self.cpar_ty(at)
                    } else {
                        cgen::NO_CONST
                    };
                    self.psc.push((sym, Ty::param(n), c));
                });
            }
            if i == 0 {
                nig = self.psc.len() as u32;
            }
        }
        (nig, self.psc.len() as u32)
    }
    fn lk_any(&self, t: Ty) -> Lt {
        let t = self.sh(t);
        if mods(t) != 0 {
            Lt::Link(t)
        } else {
            self.lk(t)
        }
    }
    /// A body returns a `b`, but a `?` in it has made it return an `a`: rustc tells of the `?`.
    #[cold]
    fn untried(&self, a: Ty, b: Ty) {
        let Some(at) = self.tried.iter().find(|x| self.sh(x.0) == self.sh(a)).map(|x| x.1) else {
            return;
        };
        self.wrong_try(at, a, b, false)
    }
    /// `&{ e }` or `&e.await` for a `&want`: the value of the block has to be a `want`, unless that is not sized.
    #[cold]
    fn block_tail(&mut self, want: Ty, e: E) -> E {
        if self.g.tok(self.p - 1).kind() != k::RC && self.g.tok(self.p - 1) != kw(s::AWAIT) {
            return e;
        }
        let (a, b) = (self.sh(want), self.sh(e.ty()));
        if a == b || b == t::NEVER || self.is_var(a) || self.is_var(b) || self.unsized_(a) || self.may_open(a) {
            return e;
        }
        self.coerce(e, a)
    }
    fn must(&mut self, a: Ty, b: Ty) {
        if !self.unify(a, b) {
            self.untried(a, b);
            if !self.dyns.is_empty() {
                self.no_object(a, b);
            }
            self.uncover_for(a, b);
            let types = self.unlike(0, a, b);
            self.miscounted(self.p - 1);
            let unit = self.sh(b) == t::UNIT;
            let mut at = self.place_of_branch(unit).unwrap_or_else(|| {
                if self.p == self.tail && !unit {
                    crate::spans::innermost_tail(self.g, self.p)
                } else if self.g.tok(self.p - 1).kind() == k::RC && self.is_closure(b) {
                    crate::attr::start_of(self.g, crate::spans::closure_end(self.g, self.p))
                } else if self.g.tok(self.p - 1).kind() == k::RC && self.is_block(b) {
                    crate::attr::start_of(self.g, self.p)
                } else {
                    crate::attr::expr_start(self.g, self.p, unit)
                }
            });
            // Of a range it is the end that does not fit the start.
            let is_range = self
                .adt_of(b)
                .is_some_and(|a| self.g.name(self.g.adts[a].name).starts_with("Range"));
            if !is_range {
                let mut q = at;
                while q < self.p && !matches!(self.g.tok(q), k::DOT2 | k::DOT2EQ | k::SEMI | k::COMMA) {
                    q = self.g.behind_tree(q);
                }
                if q + 1 < self.p && matches!(self.g.tok(q), k::DOT2 | k::DOT2EQ) {
                    at = q + 1;
                }
            }
            let mut types = types;
            if unit && self.assigned_value != self.p {
                let value = crate::attr::start_of(self.g, self.p);
                if let Some(start) = crate::attr::assignment(self.g, value - 1) {
                    at = start;
                    types = types.marking(crate::marks::Extent::UpTo(self.p));
                }
            }
            // A pattern.
            if self.g.tok(at) == kw(s::LET) && self.p > at + 1 {
                at += 1;
            }
            // `return;`
            if unit && self.g.tok(self.p - 1) == kw(s::RETURN) {
                at = self.p - 1;
            }
            CompileError { tok: at, msg: self.mismatch_at(at).into(), ..types }.raise();
        }
    }
    /// The right operand of `sign`, which ends at the cursor, must have the type of the left one.
    #[inline]
    fn must_as_left(&mut self, left: Ty, right: Ty, sign: u32) {
        if !self.unify(left, right) {
            self.unlike_left(left, right, sign);
        }
    }
    /// What is said at `at` of a value of another type than wanted.
    #[cold]
    fn mismatch_at(&self, at: u32) -> &'static str {
        let g = self.g;
        if self.branch.1 == at && self.branch.0 != 0 && (self.p == self.branch.0 || self.p == self.branch.0 + 1) {
            return if g.tok(at - 1).kind() == k::FATARROW {
                "`match` arms have incompatible types"
            } else {
                "`if` and `else` have incompatible types"
            };
        }
        if crate::spans::is_free_arm(g, at) {
            "`match` arms have incompatible types"
        } else if crate::spans::is_free_else(g, at) {
            "`if` and `else` have incompatible types"
        } else if g.tok(at) == kw(s::RETURN) && g.tok(at + 1) == k::SEMI {
            "`return;` in a function whose return type is not `()`"
        } else {
            "mismatched types"
        }
    }
    /// Is it the type of a block like `async {}`?
    #[cold]
    fn is_block(&self, t: Ty) -> bool {
        let t = self.sh(t);
        let Some(Tk::Closure(c, _)) = (mods(t) == 0 && !t.is_local()).then(|| self.g.tys[t]) else {
            return false;
        };
        let of = &self.g.clos[c];
        matches!(of.kind, CloKind::Async | CloKind::Gen | CloKind::AsyncGen)
            && !of.asy
            && of.tok != 0
            && self.g.own(of.tok)
    }
    #[cold]
    fn is_closure(&self, t: Ty) -> bool {
        let t = self.sh(t);
        mods(t) == 0 && !t.is_local() && matches!(self.g.itself(t), Some(Tk::Closure(..))) && self.g.coro(t).is_none()
    }
    /// Where a branch at the cursor is told to have another type than those before it: an `else if` as a whole, a block
    /// without a value at its last statement.
    #[cold]
    fn place_of_branch(&self, unit: bool) -> Option<u32> {
        let (close, at) = self.branch;
        if close == 0 || self.p != close && self.p != close + 1 {
            return None;
        }
        if at != 0 {
            return Some(at);
        }
        (unit && self.g.tok(close - 1) == k::SEMI).then(|| crate::attr::start_of(self.g, close - 1))
    }
    /// The branch at the cursor follows others, whose type it must have.
    #[inline]
    fn next_branch(&mut self, m: &Merge, at: u32) {
        if (m.any && m.want == Ty::NONE || m.want == t::UNIT) && self.t().kind() == k::LC {
            self.branch = (self.p + self.t().payload(), if m.want == Ty::NONE { at } else { 0 });
        }
    }
    #[inline(never)]
    fn cls_ptr(&self, t: Ty) -> Cls {
        if self.is_open_ptr(t) {
            return Cls::Agg;
        }
        if !t.is_local() && self.g.hasj(t) {
            self.note_open(t);
        }
        Cls::Scalar
    }
    fn cls(&self, t: Ty) -> Cls {
        let t = self.sh(t);
        if mods(t) != 0 {
            return if self.is_fat(t) {
                Cls::Fat
            } else if self.gener {
                self.cls_ptr(t)
            } else {
                Cls::Scalar
            };
        }
        if t.is_local() {
            return match self.lt[t.local_number() as usize] {
                Lt::IntVar | Lt::FloatVar => Cls::Scalar,
                Lt::Var => {
                    if self.opent.get() == 0 {
                        self.opent.set(self.p);
                    }
                    Cls::Agg
                }
                Lt::FnPtr(_, _) => Cls::Scalar,
                _ => Cls::Agg,
            };
        }
        if t.is_prim() {
            return if t <= t::NEVER {
                Cls::Unit
            } else if is_wide(t) {
                Cls::Agg
            } else {
                Cls::Scalar
            };
        }
        match self.g.tys[t] {
            Tk::Enum(_) if self.g.is_cenum(t) => Cls::Scalar,
            Tk::FnPtr(_, _) => Cls::Scalar,
            _ => Cls::Agg,
        }
    }
    pub(crate) fn kind(&self, t: Ty) -> u8 {
        let t = self.sh(t);
        if mods(t) != 0 {
            self.g.pk
        } else if t.is_local() || !self.g.plain(t) {
            0
        } else {
            self.g.layout(t).kind
        }
    }

    // ------------------------------------------------------------ IR building
    #[inline]
    pub fn pos(&self) -> u32 {
        self.b.insts.len() as u32
    }
    pub fn imm(&mut self, v: i64) -> Ref {
        if (-(1 << 28)..1 << 28).contains(&v) {
            mk(IMM, v as u32 & 0x1fff_ffff)
        } else {
            self.b.bigs.push(v);
            mk(BIG, self.b.bigs.len() as u32 - 1)
        }
    }
    fn newlocal(&mut self, ty: Ty, flags: u8) -> u32 {
        let l = self.b.locals.len() as u32;
        let p = self.pos();
        self.b.locals.push(Local {
            ty,
            start: p,
            end: 0,
            weight: 0,
            call_s: self.b.ncalls,
            call_e: self.b.ncalls,
            last_mod: 0,
            loopid: 0,
            depth: self.loopstack.len() as u8,
            flags,
        });
        l
    }
    #[inline]
    fn use_local(&mut self, l: usize) {
        let p = self.pos();
        let depth = self.loopstack.len();
        let nc = self.b.ncalls;
        let x = &mut self.b.locals[l];
        x.end = p;
        x.call_e = nc;
        x.weight = x.weight.saturating_add(1 << (3 * depth.min(5)));
        if depth > x.depth as usize {
            x.loopid = self.loopstack[x.depth as usize];
        }
    }
    /// Registers an operand use at the current position.
    #[inline]
    fn u(&mut self, r: Ref) {
        match rk(r) {
            TMP => {
                let i = ri(r) as u32;
                let e = &mut self.b.insts[i as usize];
                e.uses = e.uses.saturating_add(1);
                if e.x & CROSS != 0 {
                    let l = self.cross_local(i);
                    self.use_local(l as usize);
                } else if i < self.block_start || i < self.last_call {
                    self.make_cross(i);
                }
            }
            LOC => self.use_local(ri(r)),
            ADDR => {
                let x = &mut self.b.locals[ri(r)];
                x.flags |= MEM;
                x.end = u32::MAX;
            }
            _ => {}
        }
    }
    fn cross_local(&self, i: u32) -> u32 {
        let h = self.b.insts[i as usize].x & HINT;
        if h != HINT {
            h as u32
        } else {
            self.b.bigcross.iter().find(|c| c.0 == i).unwrap().1
        }
    }
    /// What is at `p` or behind it has to be found from here if a panic comes up: in the frame or in a register that
    /// calls keep.
    #[cold]
    pub(super) fn findable(&mut self, p: Ref) -> Option<u32> {
        let l = match rk(p) {
            ADDR => {
                let x = &mut self.b.locals[ri(p)];
                x.flags |= MEM;
                x.end = u32::MAX;
                return None;
            }
            LOC => ri(p) as u32,
            TMP => {
                let i = ri(p);
                if self.b.insts[i].x & CROSS == 0 {
                    self.make_cross(i as u32);
                }
                self.b.insts[i].uses = 255;
                self.cross_local(i as u32)
            }
            _ => return None,
        };
        self.stays(l);
        Some(l)
    }
    /// A panic here reads local `l`.
    pub(super) fn stays(&mut self, l: u32) {
        self.use_local(l as usize);
        self.b.locals[l as usize].call_s = u32::MAX;
    }
    #[cold]
    fn make_cross(&mut self, i: u32) {
        let n = self.b.insts[i as usize];
        let l = self.newlocal(
            if n.ty != Ty::NONE
                && self.g.opt.has(crate::opt::FLOATS)
                && (n.op <= op::SUB
                    || matches!(n.op, op::NEG | op::CAST | op::LOAD | op::FCONST | op::CALL | op::UN | op::BITS))
                && self.is_flo(n.ty)
            {
                n.ty
            } else {
                Ty::NONE
            },
            0,
        );
        let depth = self
            .loopstack
            .iter()
            .take_while(|&&x| self.b.loops[x as usize].start <= i)
            .count();
        let x = &mut self.b.locals[l as usize];
        x.start = i;
        x.call_s = u32::MAX;
        x.depth = depth as u8;
        x.weight = 1 << (3 * depth.min(5));
        self.b.unsorted = true;
        if l >= HINT as u32 {
            self.b.bigcross.push((i, l));
        }
        self.b.insts[i as usize].x = CROSS | l.min(HINT as u32) as u16;
        self.use_local(l as usize);
    }
    /// `st` in the source. Tokens of macros are only there while the body is read, but instances are made later.
    #[inline]
    pub(super) fn told(&self) -> u32 {
        let st = if self.g.tok(self.st.max(1) - 1).kind() == k::LP && matches!(self.t().kind(), k::RP | k::RB) {
            self.parens(self.st)
        } else {
            self.st
        };
        if st < crate::load::X0 {
            st
        } else {
            self.g.callpos(st)
        }
    }
    /// An expression in parentheses begins with these. This one began at `q`, and its end is before the cursor.
    #[cold]
    #[inline(never)]
    fn parens(&self, mut q: u32) -> u32 {
        let g = self.g;
        let mut p = self.p + (self.t().kind() == k::RB) as u32;
        while q > 2
            && g.tok(p).kind() == k::RP
            && g.tok(q - 1).kind() == k::LP
            && q - 1 + g.tok(q - 1).payload() == p
            && self.groups(q - 2)
        {
            q -= 1;
            p += 1;
        }
        q
    }
    /// Is a `(` behind the token at `q` one that only groups?
    fn groups(&self, q: u32) -> bool {
        let g = self.g;
        let t = g.tok(q);
        match t.kind() {
            k::IDENT | k::RP | k::RB | k::MACID => false,
            k::KW => !matches!(t.payload(), s::SELF | s::SELFTY | s::SUPER | s::CRATE),
            k::BANG => !matches!(g.tok(q - 1).kind(), k::MACID | k::IDENT),
            // `f::<T>(x)` or `a > (x)`.
            k::GT | k::SHR => {
                let mut open = 0;
                for i in (q.saturating_sub(256).max(1)..=q).rev() {
                    match g.tok(i).kind() {
                        k::GT => open += 1,
                        k::SHR => open += 2,
                        k::LT => open -= 1,
                        k::SHL => open -= 2,
                        _ => continue,
                    }
                    if open <= 0 {
                        return g.tok(i - 1) != k::PATH;
                    }
                }
                true
            }
            _ => t != odd::QUEST,
        }
    }
    /// The code from instruction `i` on, the next one or that before it, comes from the token `q`.
    #[cold]
    #[inline(never)]
    pub(super) fn line(&mut self, q: u32, i: u32) {
        if let Some(s) = self.g.spot(q) {
            crate::lines::note(&mut self.b.notes.lines, i as usize, s, 0);
        }
    }
    /// The last instruction may panic, with a message of this kind.
    #[inline]
    pub(super) fn tell(&mut self, kind: u32) {
        if self.g.loud {
            if self.g.lines {
                self.tell_line();
            }
            let i = self.pos() - 1;
            let tok = self.told();
            self.b.at.push(At { i, tok, kind });
        }
    }
    #[cold]
    #[inline(never)]
    fn tell_line(&mut self) {
        let i = self.pos() - 1;
        let st = self.parens(self.st);
        self.line(st, i);
    }
    /// The same for instruction `i`, one of the last.
    pub(super) fn tell_at(&mut self, i: u32, kind: u32) {
        if self.g.loud {
            let tok = self.told();
            self.tell_place(At { i, tok, kind });
        }
    }
    fn tell_place(&mut self, at: At) {
        let l = &mut self.b.at;
        let n = l.iter().rposition(|a| a.i < at.i).map_or(0, |n| n + 1);
        l.insert(n, at);
    }
    /// The call `i` of a value of type `t` by the trait `by` may lead to a fn with `#[track_caller]`: that sees the
    /// method of the trait, also if this body has a caller to tell of.
    #[cold]
    pub(super) fn tell_method(&mut self, i: u32, t: Ty, by: CallBy) {
        // What is behind a reference here an instance finds out, see `places::told_place`.
        let tok = self.g.place_of_method(if t.is_local() { t::UNIT } else { t }, by);
        self.tell_place(At { i, tok, kind: pn::MAY | crate::places::HERE });
    }
    #[inline]
    fn raw(&mut self, op: u8, x: u16, ty: Ty, a: u32, b: u32) -> Ref {
        self.b.insts.push(Inst { op, uses: 0, x, ty, a, b });
        if self.unw {
            self.may_unwind(op);
        }
        self.pos() - 1
    }
    #[inline]
    fn e1(&mut self, op: u8, ty: Ty, a: Ref, b: u32) -> Ref {
        self.u(a);
        self.raw(op, 0, ty, a, b)
    }
    #[inline]
    fn e2(&mut self, op: u8, ty: Ty, a: Ref, b: Ref) -> Ref {
        self.u(a);
        self.u(b);
        self.raw(op, 0, ty, a, b)
    }
    fn set(&mut self, l: u32, v: Ref) {
        if rk(v) == TMP && ri(v) as u32 + 1 == self.pos() && self.b.insts[ri(v)].uses == 0 && l < (HINT - HLOC) as u32 {
            let i = &mut self.b.insts[ri(v)];
            if i.x & (CROSS | FUSED) == 0 && i.op != op::RET2 {
                i.x = HLOC + l as u16;
            }
        }
        self.u(v);
        self.use_local(l as usize);
        self.raw(op::SET, 0, t::UNIT, l, v);
        self.b.locals[l as usize].last_mod = self.pos();
    }
    /// An operand that was read at position `t0` is about to be consumed: was the variable behind it
    /// changed in between? If so redo the whole function with eager copies (vanishingly rare).
    #[inline]
    fn hz(&mut self, r: Ref, t0: u32) {
        if rk(r) == LOC && self.pos() > t0 {
            if self.last_side > t0 {
                self.b.locals[ri(r)].flags |= HELD;
            }
            if self.b.locals[ri(r)].last_mod > t0 {
                self.need_safe = true;
            }
        }
    }
    fn hzv(&mut self, v: V, t0: u32) {
        match v {
            S(a) | M(a, _) | L(a, _) | J(a, ..) => self.hz(a, t0),
            F(a, b) => {
                self.hz(a, t0);
                self.hz(b, t0)
            }
            _ => {}
        }
    }
    fn load(&mut self, ty: Ty, p: Ref, off: u32) -> Ref {
        self.e1(op::LOAD, ty, p, off)
    }
    fn store(&mut self, ty: Ty, p: Ref, off: u32, v: Ref) {
        let (p, off) = if off > 65535 {
            (self.e1(op::PADD, t::UNIT, p, off), 0)
        } else {
            (p, off)
        };
        self.u(p);
        self.u(v);
        self.raw(op::STORE, off as u16, ty, p, v);
        self.last_side = self.pos();
    }
    fn copy(&mut self, ty: Ty, dp: Ref, doff: u32, sp: Ref, soff: u32) {
        if dp == sp && doff == soff {
            return;
        }
        self.u(dp);
        self.u(sp);
        let x = self.b.extra.len() as u32;
        self.b.extra.extend([dp, doff, sp, soff]);
        self.raw(op::COPY, 0, ty, x, 0);
        self.last_side = self.pos();
    }
    /// The address of a place. Of what a variable points to at offset 0, it is the variable, which may change before
    /// the address is used.
    fn addr(&mut self, p: Ref, off: u32) -> Ref {
        if off == 0 && (rk(p) != LOC || !self.safe) {
            p
        } else {
            self.e1(op::PADD, t::UNIT, p, off)
        }
    }
    fn label(&mut self) -> u32 {
        self.b.labels.push(Lab { refs: 0, alias: 0 });
        self.b.labels.len() as u32 - 1
    }
    fn lref(&mut self, l: u32) {
        if !self.dead {
            self.b.labels[l as usize].refs += 1;
        }
    }
    fn bind(&mut self, l: u32) {
        if self.b.labels[l as usize].refs > 0 {
            (self.dead, self.ghost) = (false, false);
            self.raw(op::LABEL, 0, t::UNIT, l, 0);
            self.block_start = self.pos();
        } else if self.dead && l == self.never {
            self.dead_branch();
        }
    }
    /// What follows is not reached because a condition is known.
    fn dead_branch(&mut self) {
        self.cold = self.pos();
        // A body of the library is the same for all programs: its code may be there already.
        let strict = self.g.strict.peek() && !self.g.in_lib(self.module);
        if self.gener || strict {
            self.raw(op::NOP, DEADB, t::UNIT, 0, 0);
            self.b.deadb = true;
            self.ghost = strict;
        }
    }
    fn jmp(&mut self, l: u32) {
        self.lref(l);
        self.raw(op::JMP, 0, t::UNIT, l, 0);
        self.dead = true;
    }
    fn br(&mut self, sense: bool, c: Ref, l: u32) {
        if let Some(v) = self.b.cval(c) {
            if let Some(l) = &mut self.lnt {
                l.folded = true;
            }
            if (v != 0) == sense {
                let live = !self.dead;
                self.jmp(l);
                if live {
                    self.dead_branch();
                }
            } else if self.gener && !self.dead {
                self.never = l;
            }
            return;
        }
        self.lref(l);
        if rk(c) == TMP && ri(c) as u32 + 1 == self.pos() {
            let i = &mut self.b.insts[ri(c)];
            if ((op::EQ..=op::GE).contains(&i.op) || i.op == op::ISVAR) && i.uses == 0 {
                i.x = FUSED;
            }
        }
        self.u(c);
        self.raw(if sense { op::BRT } else { op::BRF }, 0, t::UNIT, c, l);
    }
    /// Branch away when the condition is false (resp. true); returns the label to bind there.
    fn unless(&mut self, e: E) -> u32 {
        match self.boolv(e) {
            J(c, l) => {
                let (t, f) = self.jl[l as usize];
                let f = if f == 0 { self.label() } else { f };
                self.br(false, c, f);
                if t != 0 {
                    self.bind(t);
                }
                f
            }
            _ => unreachable!(),
        }
    }
    /// A pending bool.
    fn pend(&mut self, c: Ref, t: u32, f: u32) -> V {
        if t | f == 0 {
            return J(c, 0);
        }
        self.jl.push((t, f));
        J(c, self.jl.len() as u32 - 1)
    }
    fn when(&mut self, e: E) -> u32 {
        match self.boolv(e) {
            J(c, l) => {
                let (t, f) = self.jl[l as usize];
                let t = if t == 0 { self.label() } else { t };
                self.br(true, c, t);
                if f != 0 {
                    self.bind(f);
                }
                t
            }
            _ => unreachable!(),
        }
    }
    /// An operand of `&&` or `||` in a constant.
    fn truth(&mut self, e: E) -> E {
        if self.sh(e.ty()) != t::NEVER {
            self.must(t::BOOL, e.ty());
        }
        self.rv(e)
    }
    fn boolv(&mut self, e: E) -> V {
        if self.sh(e.ty()) != t::NEVER {
            self.must(t::BOOL, e.ty());
        }
        match self.pre(e).v() {
            S(c) => J(c, 0),
            v @ J(..) => v,
            _ => J(self.imm(0), 0),
        }
    }
    fn alias(&mut self, from: u32, to: u32) {
        let r = self.b.labels[from as usize].refs;
        self.b.labels[from as usize].alias = to;
        self.b.labels[to as usize].refs += r;
    }
    fn not(&mut self, c: Ref) -> Ref {
        if let Some(v) = self.b.cval(c) {
            return self.imm(1 - v);
        }
        if rk(c) == TMP && ri(c) as u32 + 1 == self.pos() {
            let i = self.b.insts[ri(c)];
            let nan = i.op > op::NE && i.op <= op::GE && (self.is_flo(i.ty) || self.is_var(i.ty));
            let i = &mut self.b.insts[ri(c)];
            if i.uses == 0 && !nan {
                const N: [u8; 6] = [op::NE, op::EQ, op::GE, op::LE, op::GT, op::LT];
                if (op::EQ..=op::GE).contains(&i.op) {
                    i.op = N[(i.op - op::EQ) as usize];
                    return c;
                }
            }
        }
        let one = self.imm(1);
        self.e2(op::XOR, t::BOOL, c, one)
    }

    // ------------------------------------------------------------ values
    /// In `r[i]`, a reference `r` is read after `i` is evaluated (but before the bounds of a range).
    fn lazy_base(&self) -> bool {
        let t = self.t();
        if t.kind() != k::LB {
            return false;
        }
        let (mut q, end) = (self.p + 1, self.p + t.payload());
        while q < end {
            let x = self.g.tok(q);
            match x.kind() {
                k::LP | k::LB | k::LC => q += x.payload(),
                k::DOT2 | k::DOT2EQ => return false,
                _ => {}
            }
            q += 1;
        }
        true
    }
    /// Reads a place; pending bools stay pending.
    #[inline]
    fn pre(&mut self, e: E) -> E {
        if self.dr {
            match e.v() {
                L(p, o) => self.moved(p, o, e.ty()),
                Var(l) if self.b.locals[l as usize].flags & MEM != 0 => self.moved(mk(ADDR, l), 0, e.ty()),
                _ => {}
            }
        }
        self.pre0::<true>(e)
    }
    /// The same, whoever uses the value: the place keeps it.
    pub(super) fn pre0<const MOVE: bool>(&mut self, e: E) -> E {
        let v = match e.v() {
            Var(l) => {
                let mem = self.b.locals[l as usize].flags & MEM != 0;
                match self.cls(e.ty()) {
                    Cls::Fat => {
                        if mem {
                            let a = mk(ADDR, l);
                            F(self.load(t::USIZE, a, 0), self.load(t::USIZE, a, self.g.pw))
                        } else if self.safe && !self.lazy_base() {
                            let z = self.imm(0);
                            F(
                                self.e2(op::WADD, t::USIZE, mk(LOC, l), z),
                                self.e2(op::WADD, t::USIZE, mk(LOC, l + 1), z),
                            )
                        } else {
                            F(mk(LOC, l), mk(LOC, l + 1))
                        }
                    }
                    Cls::Unit => Unit,
                    Cls::Agg if mem => M(mk(ADDR, l), 0),
                    _ => {
                        if mem {
                            S(self.load(e.ty(), mk(ADDR, l), 0))
                        } else if self.safe && !self.lazy_base() {
                            if self.is_flo(e.ty()) {
                                S(self.e1(op::CAST, e.ty(), mk(LOC, l), e.ty().bits()))
                            } else {
                                let z = self.imm(0);
                                S(self.e2(op::OR, e.ty(), mk(LOC, l), z))
                            }
                        } else {
                            S(mk(LOC, l))
                        }
                    }
                }
            }
            M(..) if self.opent.get() == 0 => return e,
            v @ (L(p, off) | M(p, off)) => {
                if MOVE && !self.raws.is_empty() && matches!(v, L(..)) {
                    self.raw_ok(p, e.ty(), false);
                }
                if MOVE && !e.ty().is_prim() && mods(e.ty()) == 0 && !self.dead && matches!(v, L(..)) {
                    self.unowned(p, off, e.ty());
                }
                match self.cls(e.ty()) {
                    Cls::Unit => Unit,
                    Cls::Scalar => S(self.load(e.ty(), p, off)),
                    Cls::Fat => {
                        let a = self.load(if self.incl { e.ty() } else { t::USIZE }, p, off);
                        F(a, self.load(t::USIZE, p, off + self.g.pw))
                    }
                    Cls::Agg => M(p, off),
                }
            }
            _ => return e,
        };
        E::new(e.ty(), v)
    }
    #[inline(never)]
    fn rv(&mut self, e: E) -> E {
        let e = self.pre(e);
        debug_assert!(!matches!(e.v(), F(..)) || !self.is_open_ptr(e.ty()));
        match e.v() {
            J(..) => self.rare(e),
            _ => e,
        }
    }
    /// A value made by jumps, for `rv`.
    #[inline(never)]
    fn rare(&mut self, e: E) -> E {
        if let J(c, l) = e.v() {
            if l == 0 {
                return E::new(e.ty(), S(c));
            }
            let (t, f) = self.jl[l as usize];
            let r = self.newlocal(t::BOOL, 0);
            let end = self.label();
            if t != 0 {
                let one = self.imm(1);
                if f != 0 {
                    self.br(false, c, f);
                    self.bind(t);
                    self.set(r, one);
                } else {
                    self.set(r, c);
                    self.jmp(end);
                    self.bind(t);
                    self.set(r, one);
                }
            } else {
                self.set(r, c);
            }
            if f != 0 {
                self.jmp(end);
                self.bind(f);
                let z = self.imm(0);
                self.set(r, z);
            }
            self.bind(end);
            return E::new(e.ty(), S(mk(LOC, r)));
        }
        e
    }
    fn s(&mut self, e: E) -> Ref {
        match self.rv(e).v() {
            S(r) => r,
            _ if self.dead || self.sh(e.ty()) == t::NEVER => self.imm(0),
            L(p, o) | M(p, o) if self.is_var(e.ty()) => self.load(e.ty(), p, o),
            _ => {
                let m = format!("expected scalar value, found `{}`", self.tn(e.ty()));
                self.err(m)
            }
        }
    }
    /// Writes a value to memory.
    fn put(&mut self, d: Dst, e: E) {
        match self.rv(e).v() {
            Unit | Done => {}
            S(r) => self.store(e.ty(), d.p, d.off, r),
            F(a, b) => {
                self.has_size(e); // two words, or the halves of 128 bits

                let (t, n) = if self.g.pw == 4 && self.wide(e.ty()) {
                    (t::U64, 8)
                } else {
                    (t::USIZE, self.g.pw)
                };
                self.store(t, d.p, d.off, a);
                self.store(t, d.p, d.off + n, b)
            }
            M(p, o) | L(p, o) => self.copy(e.ty(), d.p, d.off, p, o),
            _ => unreachable!(),
        }
    }
    /// Two words are a pointer or, not to be moved, a place without a known size.
    fn has_size(&self, e: E) {
        let t = self.sh(e.ty());
        if mods(t) == 0 && self.lacking(t) {
            self.no_size(t, self.p.saturating_sub(1));
        }
    }
    fn memlocal(&mut self, ty: Ty) -> Dst {
        let l = self.newlocal(ty, MEM);
        Dst { p: mk(ADDR, l), off: 0 }
    }
    fn temp(&mut self, e: E) -> E {
        let d = self.memlocal(e.ty());
        self.put(d, e);
        E::new(e.ty(), L(d.p, 0))
    }
    /// Every use of a `const` is a new value, though all read one object: gives places inside it their
    /// own copy before they are changed.
    fn own(&mut self, e: E) -> E {
        let (L(mut p, _) | M(mut p, _) | F(mut p, _)) = e.v() else {
            return e;
        };
        if !self.b.shared.is_empty() {
            if let Some(i) = self.shared(p) {
                self.b.shared.swap_remove(i);
                return e;
            }
        }
        let fat = matches!(e.v(), F(..));
        if fat && mods(self.sh(e.ty())) != 0 {
            return e;
        }
        // Is the place behind a pointer that is in the one looked at? Then that does not change itself.
        let mut behind = false;
        loop {
            if rk(p) == LOC && !behind {
                let Some(x) = self.kept.iter().find(|x| x.0 == ri(p) as u32) else {
                    break;
                };
                p = x.1;
                continue;
            }
            if rk(p) != TMP {
                break;
            }
            let i = &self.b.insts[ri(p)];
            match i.op {
                op::ELEM | op::PADD | op::FIELD => p = i.a,
                _ if self.d.through.contains(&p) => (p, behind) = (i.a, true),
                op::ACADDR | op::PICK if behind => return e,
                op::ACADDR | op::PICK => return if fat { self.fat_copy(e, p) } else { self.new_copy(e) },
                op::CALL | op::CALLG if self.on() => {
                    p = self.mutably(ri(p), behind);
                    if p == NOREF {
                        return e;
                    }
                }
                _ => return e,
            }
        }
        if !behind && rk(p) == OBJ && self.g.ob(ri(p)).cst {
            if fat {
                self.fat_copy(e, p)
            } else {
                self.new_copy(e)
            }
        } else {
            e
        }
    }
    /// The slice `e` of what is in the constant at `root`: the same of a copy of all of it.
    #[cold]
    fn fat_copy(&mut self, e: E, root: Ref) -> E {
        let F(p, n) = e.v() else { return e };
        let ty = if rk(root) == OBJ {
            let o = self.g.ob(ri(root));
            let (el, z) = if !o.relocs.is_empty() {
                (t::USIZE, self.g.pw as usize)
            } else if o.align > 8 {
                (t::U128, 16)
            } else if o.bytes.len() % 8 == 0 {
                (t::U64, 8)
            } else {
                (t::U8, 1)
            };
            self.intern(Tk::Array(el, Len::of((o.bytes.len() / z) as u32)))
        } else {
            let i = self.b.insts[ri(root)];
            let a = if i.op == op::PICK { i.a } else { root };
            self.roots.iter().rev().find(|x| x.0 == a).unwrap().1
        };
        let S(q) = ({
            let c = self.new_copy(E::new(ty, L(root, 0)));
            self.addr_of(c)
        }) else {
            unreachable!()
        };
        let d = self.e2(op::WSUB, t::USIZE, p, root);
        let r = self.e2(op::WADD, t::USIZE, q, d);
        E::new(e.ty(), F(r, n))
    }
    /// It may be given a value that needs drop.
    fn new_copy(&mut self, e: E) -> E {
        if self.dr && !self.cmode && self.nd(e.ty()) {
            self.own_temp(e, false)
        } else {
            self.temp(e)
        }
    }
    /// Is the place `p` in one of `Body::shared`?
    #[cold]
    fn shared(&self, mut p: Ref) -> Option<usize> {
        while rk(p) == TMP {
            let i = &self.b.insts[ri(p)];
            if !matches!(i.op, op::FIELD | op::PADD | op::ELEM) {
                return None;
            }
            p = i.a;
        }
        if rk(p) == ADDR {
            self.b.shared.iter().position(|x| x.0 == ri(p) as u32)
        } else {
            None
        }
    }
    /// Address of a place, spilling rvalues to a function-long temporary.
    #[inline]
    fn addr_of(&mut self, e: E) -> V {
        if !self.raws.is_empty() {
            if let L(p, _) = e.v() {
                self.raw_ok(p, e.ty(), true);
            }
        }
        self.addr_of0(e)
    }
    fn addr_of0(&mut self, e: E) -> V {
        match e.v() {
            // Halves of 128 bits are no address of what has a length.
            F(..) if self.wide(e.ty()) => {
                let e = self.wmem(e);
                self.addr_of(e)
            }
            // An async body asks what is there at an `.await`.
            M(..) if self.dr && (self.nd(e.ty()) || self.coro.out != Ty::NONE) => {
                let e = self.own_temp(e, false);
                self.addr_of0(e)
            }
            L(p, o)
                if !self.b.shared.is_empty()
                    && let Some(i) = self.shared(p) =>
            {
                // The same place in the const itself, should nothing in it need drop.
                let (l, q) = self.b.shared[i];
                let (x, l) = (self.addr(p, o), mk(ADDR, l));
                let y = self.e2(op::PICK, t::USIZE, q, l);
                if x == l {
                    return S(y);
                }
                let d = self.e2(op::WSUB, t::USIZE, y, l);
                S(self.e2(op::WADD, t::USIZE, x, d))
            }
            L(p, o) | M(p, o) => S(self.addr(p, o)),
            Var(l) => {
                let p = self.pos();
                let fat = self.cls(e.ty()) == Cls::Fat;
                let x = &mut self.b.locals[l as usize];
                if x.flags & MEM == 0 {
                    if x.flags & HELD != 0 && !self.loopstack.is_empty() {
                        self.need_safe = true;
                    }
                    x.last_mod = p + 1;
                    x.flags |= MEM | (fat as u8) * PAIR;
                    x.end = u32::MAX;
                    if fat {
                        x.ty = t::USIZE; // else it has room for both, after `let s;`

                        let y = &mut self.b.locals[l as usize + 1];
                        y.last_mod = p + 1;
                        y.flags |= MEM;
                        y.end = u32::MAX;
                    }
                }
                S(mk(ADDR, l))
            }
            F(a, b) if mods(self.sh(e.ty())) == 0 => {
                if self.wide {
                    self.pack_ref(e)
                } else {
                    F(a, b)
                }
            }
            Unit | Done
                if self.cmode
                    && self.g.tok(self.p - 1).kind() == k::IDENT
                    && self.g.tok(self.p).kind() != k::PATH
                    && matches!(self.g.tok(self.p - 2), k::AND)
                    && self.scope[self.g.tok(self.p - 1).payload() as usize] != 0
                    && !self.of_lib() =>
            {
                let d = self.memlocal(e.ty());
                if let ADDR = rk(d.p) {
                    self.b.locals[ri(d.p)].flags |= NAMED;
                }
                S(d.p)
            }
            Unit | Done => {
                let one = self.sh(e.ty()) == t::UNIT;
                S(self.imm(if one { 1 } else { 8 }))
            }
            _ => {
                let d = self.memlocal(e.ty());
                self.put(d, e);
                S(d.p)
            }
        }
    }
    fn deref(&mut self, e: E) -> E {
        let (_, inner) = self.deref_ty(e.ty());
        if self.tl_on {
            self.tl_deref(e.ty());
        }
        let e = match e.v() {
            F(..) => e,
            L(p, _) => self.pointer_in(e, p),
            _ => self.rv(e),
        };
        match e.v() {
            // As another type than it has: that goes on being a pointer, see `ir::PAST`.
            S(p) if rk(p) == ADDR && self.b.locals[ri(p)].ty != inner && self.der(self.sh(e.ty())).0 > MUTREF => {
                E::new(inner, L(self.e1(op::PADD, t::UNIT, p, 0), 0))
            }
            S(p) => E::new(inner, L(p, 0)),
            F(a, b) => E::new(inner, F(a, b)),
            _ if self.is_open_ptr(e.ty()) => {
                let v = self.unpack(e).v();
                E::new(inner, v)
            }
            _ => E::new(inner, L(self.imm(8), 0)),
        }
    }
    /// Reads the pointer in the place `e` at `p`, to go on to what it leads to.
    #[inline]
    pub(super) fn pointer_in(&mut self, e: E, p: Ref) -> E {
        if rk(p) == TMP && !self.b.gcalls.is_empty() {
            self.step_through(e, p)
        } else {
            self.rv(e)
        }
    }
    /// The same if there were calls. If the place was found by `Deref` or
    /// `Index`, a change there calls the other fn of these, too.
    #[cold]
    #[inline(never)]
    fn step_through(&mut self, e: E, mut p: Ref) -> E {
        let r = self.rv(e);
        while rk(p) == TMP {
            let i = &self.b.insts[ri(p)];
            match i.op {
                op::ELEM | op::PADD | op::FIELD => p = i.a,
                op::CALL | op::CALLG => break,
                _ if self.d.through.contains(&p) => break,
                _ => return r,
            }
        }
        if let (TMP, S(q) | F(q, _)) = (rk(p), r.v()) {
            self.d.through.push(q);
        }
        r
    }
    /// Strips references (not raw pointers) off a place.
    fn autoderef(&mut self, mut e: E) -> E {
        loop {
            let t = self.sh(e.ty());
            e.set_ty(t);
            if mods(t) == 0 {
                return e;
            }
            if self.der(t).0 > MUTREF {
                return e;
            }
            e = self.deref(e);
        }
    }
    #[inline]
    fn coerce(&mut self, e: E, want: Ty) -> E {
        if self.tl_on {
            return self.coerce_said(e, want);
        }
        self.coerce0(e, want)
    }
    #[cold]
    #[inline(never)]
    fn coerce_said(&mut self, e: E, want: Ty) -> E {
        // The same type: only a pointer is lent on.
        if want == Ty::NONE || want == e.ty() && (mods(want) == 0 || self.tl.pend.is_none()) {
            return e;
        }
        if self.sh(e.ty()) == t::NEVER && self.sh(want) != t::NEVER {
            self.tl_ends(t::NEVER);
        }
        // Both may be known better by now than when they were noted: `s.get_unchecked(i)`.
        let same = |x: Ty| x == e.ty() || self.sh(x) == self.sh(e.ty());
        if self.tl.pend.is_some()
            || mods(self.sh(want)) != 0 && self.tl.nodes.get(self.tl.val as usize).is_some_and(|n| same(n.ty))
        {
            // Of `let x;` the first assignment has told the type: the next ones lend a `&mut` on.
            self.tl_coerce(self.sh(want));
        }
        let none = self.tl.pend.is_none();
        let co = std::mem::replace(&mut self.tl.co, true);
        let was = self.tl.pend;
        let val = (self.tl.val, self.tl.val_tk);
        let r = self.coerce0(e, want);
        self.tl.co = co;
        if let (Some(a), Some(b)) = (was, self.tl.pend) {
            if a.tk == b.tk && a.node != b.node {
                let w = self.sh(want);
                if mods(w) != 0 {
                    let m = self.der(w).0;
                    self.tl_relent(m == MUTREF, if m > MUTREF { w } else { Ty::NONE });
                }
            }
        }
        if none && self.tl.pend.is_some_and(|p| self.tl.is_temp(p.node)) {
            let p = self.tl.pend.take();
            self.tl.unsaid(p);
        }
        // `&st` as a `&dyn Fn(&u8)`: neither the fn nor the pointer has lifetimes, but what it takes is asked for.
        let (w, f) = (self.sh(want), self.sh(e.ty()));
        if mods(w) != 0 && mods(f) != 0 {
            let (to, of) = (self.sh(self.der(w).1), self.sh(self.der(f).1));
            if let (Lt::FnDef(f, a), Lt::Dyn(..)) = (self.lk_any(of), self.lk_any(to)) {
                if self.life_slots(to) > 1 {
                    let (_, p, gives) = self.callable(of).unwrap();
                    let types = self.elems(p);
                    self.tl_reified(f, a, &types, gives, to);
                    self.tl.val = NONE;
                }
            }
        }
        // By which steps it became the other type is for regions.rs. But a fn item had no value before.
        if none && self.tl.pend.is_none() && !self.tl.is_reified() {
            (self.tl.val, self.tl.val_tk) = val;
        }
        r
    }
    fn coerce0(&mut self, e: E, want: Ty) -> E {
        if want == Ty::NONE || want == e.ty() {
            return e;
        }
        let (w, f) = (self.sh(want), self.sh(e.ty()));
        if w == f {
            return e.typed(w);
        }
        if f == t::NEVER {
            if self.is_var(w) {
                self.divs.push(w);
            }
            return E::new(w, self.poison(w));
        }
        self.gives(e, w);
        if mods(w) != 0 && mods(f) != 0 {
            if let Some(e) = self.coerce_refs(e, w, f) {
                return e;
            }
        } else if mods(w) | mods(f) == 0 && !w.is_prim() && !f.is_prim() && self.coerces(w, f) {
            return self.coerce_struct(e, w, f);
        }
        if !self.unify(want, e.ty()) {
            return self.coerce_fn(e, w, f);
        }
        // `fn(&u8)` as a `fn(&'static u8)`: these are the same to `unify`, but not to regions.rs.
        let e = if !w.is_local() { e.typed(w) } else { e };
        if let M(..) = e.v() {
            self.pre(e)
        } else {
            e
        }
    }
    /// The pointer `e`, of type `f`, as one of type `w`, if it can become that.
    #[inline]
    pub(super) fn coerce_refs(&mut self, e: E, w: Ty, f: Ty) -> Option<E> {
        let ((kw_, iw), (kf, i_f)) = (self.der(w), self.der(f));
        if kw_ != kf {
            if !matches!((kf, kw_), (MUTREF, REF) | (REF, CPTR) | (MUTREF, MPTR) | (MUTREF, CPTR) | (MPTR, CPTR)) {
                return None;
            }
        }
        let (iw, i_f) = (self.sh(iw), self.sh(i_f));
        let i_f = if self.dynamic(iw) && self.diverges(i_f) {
            t::NEVER
        } else {
            i_f
        };
        if self.dynamic(iw) && iw != i_f && !self.is_var(i_f) {
            return self.to_dyn(e, w, iw, i_f);
        }
        if mods(iw) == 0 && mods(i_f) == 0 {
            if let (Lt::Slice(el), Lt::Array(fe, n)) = (self.lk(iw), self.lk(i_f)) {
                if !self.unify(el, fe) {
                    return None;
                }
                let p = self.s(e);
                return Some(E::new(w, F(p, self.len_val(n))));
            }
            if let (Lt::App(x, ..), Lt::App(y, ..)) = (self.lk(iw), self.lk(i_f)) {
                if x == y && self.g.adts[x].tail != t::UNIT && self.shrinks(iw, i_f) {
                    let v = self.unsize_app(e, iw, i_f)?;
                    return Some(E::new(w, v));
                }
            }
        }
        if self.dynamic(iw) {
            if kf >= CPTR && self.is_var(i_f) {
                if let Some(of) = self.pointee_before_cast(i_f) {
                    self.unify(i_f, of);
                    return self.to_dyn(e, w, iw, of);
                }
            }
            self.guess_dyn(i_f);
        }
        if self.unify(iw, i_f) {
            return Some(e.typed(w));
        }
        if self.by_unsize(i_f, iw) {
            return self.to_param(e, w, iw, i_f);
        }
        if kw_ <= MUTREF {
            self.coerce_ref(e, w)
        } else {
            None
        }
    }
    /// The argument of the struct `t` that is its last field, or `NONE`.
    fn end_arg(&mut self, t: Ty) -> Ty {
        let Lt::App(d, s) = self.lk(t) else { return Ty::NONE };
        let x = self.g.adts[d].tail;
        if !x.is_param() {
            return if self.g.ends_open(d) {
                self.last_ty(t).unwrap_or(Ty::NONE)
            } else {
                Ty::NONE
            };
        }
        let t = self.telem(s, x.param_number());
        self.sh(t)
    }
    /// Is the open type `f` that of a value that is never there, as in `Box::new(todo!())`? Then it is `!` from now on.
    #[cold]
    pub(super) fn diverges(&mut self, f: Ty) -> bool {
        self.is_var(f) && self.divs.iter().any(|d| self.sh(*d) == f) && self.unify(f, t::NEVER)
    }
    /// Does the struct `f` end in an array where `w`, the same struct, ends in a slice, or in anything where that ends
    /// in an object?
    #[cold]
    fn shrinks(&mut self, mut w: Ty, mut f: Ty) -> bool {
        loop {
            (w, f) = (self.end_arg(w), self.end_arg(f));
            if w == Ty::NONE || f == Ty::NONE || mods(w) != 0 {
                return false;
            }
            if mods(f) != 0 {
                return self.dynamic(w);
            }
            if self.dynamic(w) && self.diverges(f) {
                return true;
            }
            match (self.lk(w), self.lk(f)) {
                (Lt::Slice(_), Lt::Array(..)) => return true,
                (Lt::Dyn(x, _, _), Lt::Dyn(y, _, _)) => return x != y,
                (Lt::Dyn(..), Lt::Var) => {
                    self.guess_dyn(f);
                    return false;
                }
                (Lt::Dyn(..), _) => return true,
                (Lt::App(x, ..), Lt::App(y, ..)) if x == y => {}
                _ => return false,
            }
        }
    }
    /// The pointer `e` to `f` with the metadata of `w`, whose other arguments must be the same.
    #[cold]
    fn unsize_app(&mut self, e: E, w: Ty, f: Ty) -> Option<V> {
        if self.dynamic(w) {
            let t = self.ptr_to(f, REF);
            return Some(self.to_dyn(e.typed(t), t, w, f)?.v());
        }
        match (self.lk(w), self.lk(f)) {
            (Lt::Slice(x), Lt::Array(y, n)) => {
                if !self.unify(x, y) {
                    return None;
                }
                let p = self.s(e);
                Some(F(p, self.len_val(n)))
            }
            (Lt::App(d, a), Lt::App(_, b)) => {
                if !self.g.ends_alone(d) {
                    return None;
                }
                for j in 0..a.len() {
                    if !self.g.in_tail(d, j) {
                        let (x, y) = (self.telem(a, j), self.telem(b, j));
                        if !self.unify(x, y) {
                            return None;
                        }
                    }
                }
                let (w, f) = (self.end_arg(w), self.end_arg(f));
                self.unsize_app(e, w, f)
            }
            _ => None,
        }
    }
    /// A value that something of any type is made of: `!` becomes a type of which nothing is known yet.
    #[inline]
    fn given(&mut self, e: E) -> E {
        if self.sh(e.ty()) == t::NEVER {
            let v = self.newvar(false);
            return self.coerce(e, v);
        }
        e
    }
    /// In a closure, where the value `e` goes is no type known yet: then a `&mut` is given away, as by `let y = x`, and
    /// not lent on.
    #[inline]
    fn gives(&mut self, e: E, want: Ty) {
        if self.incl && (want == Ty::NONE || self.is_var(want)) {
            let t = self.sh(e.ty());
            if mods(t) != 0 && self.der(t).0 == MUTREF {
                self.note_value(e);
            }
        }
    }
    /// Some value of type `t` in unreachable code.
    fn poison(&mut self, t: Ty) -> V {
        let z = self.imm(0);
        match self.cls(t) {
            Cls::Unit => Unit,
            Cls::Scalar => S(z),
            Cls::Fat => F(z, z),
            Cls::Agg => M(z, 0),
        }
    }
    fn unit() -> E {
        E::new(t::UNIT, Unit)
    }
    fn never() -> E {
        E::new(t::NEVER, Unit)
    }

    // ------------------------------------------------------------ operators
    /// Calls routine `r` of the runtime.
    #[cold]
    fn rt(&mut self, r: u32, args: &[E], ret: Ty) -> E {
        let base = self.args.len();
        for a in args {
            self.push_arg(*a);
        }
        self.rt_call(r, ret, base)
    }
    fn rt_call(&mut self, r: u32, ret: Ty, base: usize) -> E {
        self.b.gcalls.push((FRT.nth(r).into(), self.b.gargs.len() as u32, 1));
        self.b.gargs.push(t::UNIT);
        self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, ND, 0)
    }
    /// `%` of floats: always that of `f64`, for which exact is exact.
    #[cold]
    pub(super) fn frem(&mut self, ty: Ty, a: Ref, b: Ref) -> Ref {
        let t = self.sh(ty);
        let v = [a, b].map(|x| {
            E::new(
                t::F64,
                S(if t == t::F64 {
                    x
                } else {
                    self.e1(op::CAST, t::F64, x, ty.bits())
                }),
            )
        });
        let r = self.rt(crate::routines::FMOD, &v, t::F64);
        let r = self.s(r);
        if t == t::F64 {
            r
        } else {
            self.e1(op::CAST, ty, r, t::F64.bits())
        }
    }
    fn bin(&mut self, o: u8, ty: Ty, a: Ref, b: Ref) -> Ref {
        if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
            let mut kd = self.kind(ty);
            if kd == 0 && (op::EQ..=op::GE).contains(&o) {
                kd = 8 | 7;
            }
            if kd != 0 {
                if let Some(v) = fold(o, x, y, kd) {
                    return self.imm(v);
                }
                if self.cmode && !self.dead {
                    if self.nochk() {
                        let y = if matches!(o, op::SHL | op::SHR) {
                            y & ((8 << (kd & 3)) - 1)
                        } else {
                            y
                        };
                        if let Some(v) = fold(crate::cg::wraps(o), x, y, kd) {
                            return self.imm(v);
                        }
                    }
                    if self.prom {
                        self.doubt(o, ty, x, y);
                    }
                    self.fails(|f| crate::ir::unfolded(o, x, y, kd, &f.tn(ty)));
                    return self.imm(0);
                }
            }
            self.doubt(o, ty, x, y);
        } else if o <= op::SHR && (!self.cmode || self.prom && ty.is_local()) {
            self.may_fail(o, ty, a, b);
        }
        if o == op::REM && !self.cmode && self.is_flo(ty) {
            return self.frem(ty, a, b);
        }
        let r = self.e2(o, ty, a, b);
        if o <= op::SHR {
            self.tell(pn::OP);
        }
        r
    }
    /// A left operand in memory: its type must be known here, the other operand does not settle it.
    #[cold]
    fn known(&mut self, l: E) -> E {
        if self.wide(l.ty()) {
            return self.wread(l);
        }
        if !self.is_var(l.ty()) {
            return l;
        }
        // Every type that has operators is scalar; which one it is can wait, but not when the value is read.
        if !self.learn(l.ty()) {
            self.narrow_(l.ty());
            return E::new(l.ty(), S(self.s(l)));
        }
        if self.wide(l.ty()) {
            return self.wread(l);
        }
        self.rv(l)
    }
    fn arith(&mut self, tk: u32, l: E, r: E, t0: u32) -> E {
        let o = (tk - k::STAR) as u8;
        self.hzv(l.v(), t0);
        if l.ty().is_local() && self.is_var(l.ty())
            || self.is_untold(r.ty()) && self.is_number(l.ty()) && !self.wide(l.ty())
        {
            return self.open_op(o, l, r);
        }
        if o == op::SHL || o == op::SHR {
            if r.ty().is_local() && self.is_var(r.ty()) {
                let v = self.newvar(true);
                self.unify(r.ty(), v);
            }
            self.need_num(l.ty(), false);
            self.need_num(r.ty(), false);
        } else {
            if self.strict && self.is_var(r.ty()) {
                self.opens.push((r.ty(), l.ty(), self.p - 1));
                let v = self.poison(l.ty());
                return E::new(l.ty(), v);
            }
            self.must_as_left(l.ty(), r.ty(), tk);
            if self.operand_is_no_number(l.ty(), o) {
                self.no_operator_for(l.ty(), tk);
            }
            if !((o == op::AND || o == op::OR || o == op::XOR) && self.sh(l.ty()) == t::BOOL)
                && self.need_num(l.ty(), o <= op::SUB)
            {
                let (a, b) = (self.s(l), self.s(r));
                return E::new(t::F16, S(self.half_op(o, a, b)));
            }
        }
        if !matches!(l.v(), S(_)) && self.wide(l.ty()) {
            return self.warith(o, l, r);
        }
        let (a, b) = (
            self.s(l),
            if (o == op::SHL || o == op::SHR) && self.wide(r.ty()) {
                self.wamount(
                    r,
                    if o == op::SHL {
                        crate::places::pn::SHL
                    } else {
                        crate::places::pn::SHR
                    },
                )
            } else {
                self.s(r)
            },
        );
        if o == op::SHL || o == op::SHR {
            // Shift amounts have their own type: range-check here unless constant.
            if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
                let kd = self.kind(l.ty());
                if kd != 0 {
                    if let Some(v) = fold(o, x, y, kd) {
                        return E::new(l.ty(), S(self.imm(v)));
                    }
                }
            }
        }
        E::new(l.ty(), S(self.bin(o, l.ty(), a, b)))
    }
    /// The operand of a `-` or `!` that ends here is of type `t`: if nothing says which, a `?` (a `match`, for rustc)
    /// is of the type that is wanted.
    fn as_wanted(&mut self, t: Ty, want: Ty) {
        if t.is_local()
            && want != Ty::NONE
            && self.is_var(t)
            && self.g.tok(self.p - 1) == odd::QUEST
            && !self.is_var(want)
        {
            self.unify(t, want);
        }
    }
    /// The loop with the pattern at `pat` goes over a range of values of type `ty`, which cannot be counted: `e` says
    /// that in other words.
    #[cold]
    fn no_steps(&mut self, ty: Ty, pat: u32, e: CompileError) -> ! {
        let g = self.g;
        let is_step = |t: &&TraitId| g.name(g.traits[**t].name) == "Step" && g.in_lib(g.traits[**t].module);
        let Some(step) = g.all(&g.traits).collect::<Vec<_>>().iter().find(is_step).copied() else {
            e.raise()
        };
        let mut e = guard(|| self.unproved(step, ty, Written::at(pat))).err().unwrap_or(e);
        let end = guard(|| g.skip_alts(pat)).unwrap_or(pat);
        let is_closed = (end..self.p + 64)
            .find(|q| matches!(g.tok(*q).kind(), k::LC | k::EOF) || matches!(g.tok(*q), k::DOT2 | k::DOT2EQ))
            .is_some_and(|q| g.tok(q) == k::DOT2EQ);
        let range = if is_closed { "RangeInclusive" } else { "Range" };
        for of in ["Iterator", "IntoIterator"] {
            let me = self.tn(ty);
            e = e.note(format!("required for `std::ops::{range}<{me}>` to implement `{of}`"));
        }
        e.raise()
    }
    /// Does the operator `o` take no value of type `ty`, as a `char`?
    #[inline]
    fn operand_is_no_number(&self, ty: Ty, o: u8) -> bool {
        let ty = self.sh(ty);
        ty == t::CHAR || mods(ty) != 0 || ty == t::BOOL && !matches!(o, op::AND | op::OR | op::XOR)
    }
    /// `fl`: a float will do too. Is it `f16`?
    fn need_num(&mut self, t: Ty, fl: bool) -> bool {
        let t = self.sh(t);
        if is_int(t) || t.is_local() && mods(t) == 0 && matches!(self.lt[t.local_number() as usize], Lt::IntVar) {
            return false;
        }
        if fl && self.is_flo(t) {
            return t == t::F16;
        }
        let before = self.g.tok(self.p.max(2) - 2);
        let is_binary = crate::spans::ends_operand(self.g.tok(self.p.max(3) - 3));
        if matches!(before, k::BANG | k::MINUS) && !is_binary {
            self.no_unary(t, self.p - 1);
        }
        let m = format!(
            "this operator takes {}, and has no implementation for `{}`",
            if fl { "numbers" } else { "integers" },
            self.tn(t)
        );
        self.err(m)
    }
    fn is_flo(&self, t: Ty) -> bool {
        let t = self.sh(t);
        is_float(t) || t.is_local() && mods(t) == 0 && matches!(self.lt[t.local_number() as usize], Lt::FloatVar)
    }
    /// A cast from or to a float.
    #[inline(never)]
    fn fcast(&mut self, e: E, from: Ty, to: Ty) -> E {
        if is_soft(from) || is_soft(to) {
            return self.soft_cast(e, from, to);
        }
        let (int, var) = (matches!(self.lk_any(from), Lt::IntVar), self.is_var(from));
        if to == t::NEVER && (from == to || self.divs.iter().any(|d| self.sh(*d) == from)) {
            self.unify(from, to);
            return E::new(to, e.v());
        }
        if !(int || var || is_int(from) || self.is_flo(from)) || !(is_int(to) || self.is_flo(to)) {
            return self.bad_cast(from, to);
        }
        if var {
            self.narrow_(from);
            self.later.push((from, self.p - 1, 1));
        }
        let r = self.s(e);
        // As with integers, a literal takes the target type.
        let mut l = r;
        while rk(l) == TMP && self.b.insts[ri(l)].op == op::NEG {
            l = self.b.insts[ri(l)].a;
        }
        if from.is_local() && rk(l) == TMP && self.b.insts[ri(l)].op == op::FCONST && self.is_flo(to) {
            self.must(to, from);
        }
        if self.sh(from) == to {
            return E::new(to, S(r));
        }
        let (kf, kt) = (if int { KPTR | 4 } else { self.kind(from) }, self.kind(to));
        if let Some(v) = self.b.cval(r) {
            if kf != 0 && kt != 0 {
                return E::new(to, S(self.imm(fcast(v, kf, kt))));
            }
        }
        E::new(to, S(self.e1(op::CAST, to, r, from.bits())))
    }
    /// The literal at `tk` is infinite as a `ty`.
    #[cold]
    fn no_float(&self, ty: Ty, tk: u32) {
        let ty = if ty.is_local() { t::F64 } else { ty };
        if self.judged(tk) {
            denied::found(
                self.g,
                tk,
                crate::lint::l::overflowing_literals,
                format!("literal out of range for `{}`", self.g.tyname(ty)),
            );
        }
    }
    fn float(&mut self, want: Ty, tk: u32, sym: u32) -> E {
        let Some((s, suf)) = float_lit(self.g.lit(sym), 0) else {
            fail(tk, "invalid suffix for float literal")
        };
        if suf.wrapping_sub(s::F16) < 2 {
            self.g.needs(
                tk,
                if suf == s::F16 {
                    crate::mac::FF16
                } else {
                    crate::mac::FF128
                },
            );
        }
        let ty = if suf != 0 {
            t::F32.nth(suf - s::F32)
        } else if want != Ty::NONE && self.is_flo(want) {
            self.sh(want)
        } else if let Some(to) = if matches!(self.t().kind(), k::RP | k::NTC | k::RC) || self.t() == kw(s::AS) {
            self.cast_around(tk).filter(|t| is_float(*t))
        } else {
            None
        } {
            to
        } else if self.lt.len() as u32 == self.wnext {
            self.forced()
        } else {
            self.newlt(Lt::FloatVar)
        };
        if is_soft(ty) {
            let v = soft::parse(&s, if ty == t::F16 { soft::HALF } else { soft::QUAD });
            if v == if ty == t::F16 { 0x7c00 } else { 0x7fff << 112 } {
                self.no_float(ty, tk);
            }
            return if ty == t::F16 {
                let v = self.imm(v as i64);
                E::new(ty, S(v))
            } else {
                self.wlit(ty, v)
            };
        }
        let (a, b) = (s.parse::<f64>().unwrap().to_bits() as i64, s.parse::<f32>().unwrap().to_bits() as i64);
        if b == f32::INFINITY.to_bits() as i64 && (ty == t::F32 || a == f64::INFINITY.to_bits() as i64) {
            self.no_float(ty, tk);
        }
        if !ty.is_local() {
            return E::new(ty, S(self.imm(if ty == t::F32 { b } else { a })));
        }
        let (a, b) = (self.imm(a), self.imm(b));
        E::new(ty, S(self.raw(op::FCONST, 0, ty, a, b)))
    }
    /// The type is written at `q`.
    #[cold]
    fn cast_said(&mut self, e: E, to: Ty, q: u32) -> E {
        let named = self.tl_named(q);
        if self.tl_on {
            self.tl_clo_told();
        }
        let from = self.sh(e.ty());
        let lent = mods(from) != 0 && self.der(from).0 <= MUTREF;
        let r = if !to.is_prim() && e.ty().is_local() {
            self.cast_open(e, to)
        } else {
            self.cast(e, to)
        };
        self.tl_cast(to, named, lent);
        r
    }
    fn cast(&mut self, e: E, to: Ty) -> E {
        if self.tl_on {
            self.tl_coerce(to);
            self.tl_value(e.ty());
        }
        let e = self.rv(e);
        let from = self.sh(e.ty());
        let to = self.sh(to);
        if from == t::NEVER || to == t::NEVER && self.is_var(from) && self.unify(from, to) {
            return E::new(to, self.poison(to));
        }
        if is_wide(from) || is_wide(to) {
            return self.wcast(e, from, to);
        }
        if self.is_flo(to) || self.is_flo(from) {
            return self.fcast(e, from, to);
        }
        if from.is_local() && mods(from) == 0 {
            if let Lt::IntVar = self.lk(from) {
                // What `big` makes where literals may be too large: it is of the type `to`.
                if let (S(r), true) = (e.v(), is_int(to)) {
                    let mut l = r;
                    while rk(l) == TMP && matches!(self.b.insts[ri(l)].op, op::NEG | op::NOT) {
                        l = self.b.insts[ri(l)].a;
                    }
                    if rk(l) == TMP {
                        let i = self.b.insts[ri(l)];
                        if i.op == op::CAST && i.b == t::I64.bits() && self.b.cval(i.a).is_some() {
                            self.must(to, from);
                            return E::new(to, S(r));
                        }
                    }
                }
                // A constant takes the target type; a variable keeps its own, which is still open.
                if let S(r) = e.v() {
                    if let Some(v) = self.b.cval(r) {
                        if is_int(to) || to == t::CHAR || mods(to) != 0 && self.cls(to) != Cls::Fat {
                            let kd = if to == t::CHAR {
                                self.must(t::U8, from);
                                self.g.layout(t::U8).kind
                            } else {
                                self.kind(to)
                            };
                            if is_int(to) {
                                self.must(to, from);
                            }
                            return E::new(to, S(self.imm(wrap(v, kd))));
                        }
                    }
                }
                if to == t::CHAR {
                    self.must(t::U8, from);
                }
                if is_int(to) || to == t::CHAR {
                    let S(r) = e.v() else { return e.typed(to) };
                    return E::new(to, S(self.e1(op::CAST, to, r, from.bits())));
                }
                // `!0 as *mut T`: the literal is a `usize`; the type of a variable is still open.
                if mods(to) != 0 && self.der(to).0 >= CPTR && self.cls(to) == Cls::Scalar {
                    let S(r) = e.v() else { return e.typed(to) };
                    let mut l = r;
                    while rk(l) == TMP && matches!(self.b.insts[ri(l)].op, op::NEG | op::NOT) {
                        l = self.b.insts[ri(l)].a;
                    }
                    if self.b.cval(l).is_some() {
                        self.must(t::USIZE, from);
                        return E::new(to, S(r));
                    }
                    return E::new(to, S(self.e1(op::CAST, to, r, from.bits())));
                }
            }
        }
        let (fp, tp) = (mods(from) != 0, mods(to) != 0);
        if fp && tp && from.is_local() {
            if let Some(e) = self.cast_later(e, from, to) {
                return e;
            }
        }
        let ok = if fp && tp {
            let (kf, i_f) = self.der(from);
            let (kt, it) = self.der(to);
            if kf == REF && kt >= CPTR {
                self.ref_cast(i_f);
            }
            // `null() as *const u8`: that of `null` is the same if nothing else says what it is.
            if kf >= CPTR && kt >= CPTR && i_f.is_local() && self.is_var(i_f) && !self.is_var(it) {
                self.anys.push((from, to, self.p - 1));
            }
            if self.is_open_ptr(from)
                && !self.is_open_ptr(to)
                && self.cls(to) == Cls::Scalar
                && kf >= CPTR
                && kt >= CPTR
            {
                if self.is_var(it) {
                    self.anys.push((from, to, self.p - 1));
                }
                let F(a, _) = self.unpack(e).v() else { unreachable!() };
                return E::new(to, S(a));
            }
            if self.cls(from) == Cls::Fat
                && kf <= MUTREF
                && kt >= CPTR
                && (kf == MUTREF || kt == CPTR)
                && self.is_var(it)
                && self.unify(it, i_f)
            {
                return e.typed(to);
            }
            let is_known = |fx: &Self| !fx.is_var(i_f) || fx.is_told_by_cast(i_f);
            if kf >= CPTR && kt >= CPTR && it.is_local() && self.is_var(it) && is_known(self) {
                if let Some(e) = self.cast_any(e, from, to) {
                    return e;
                }
            }
            // `&[1, 2] as *const _`: to an element or to the array, what comes later tells.
            let later = self.t() != kw(s::AS)
                && kf <= MUTREF
                && kt >= CPTR
                && (kf == MUTREF || kt == CPTR)
                && it.is_local()
                && self.is_var(it)
                && mods(self.sh(i_f)) == 0
                && matches!(self.lk_any(i_f), Lt::Array(..));
            if later {
                if let Some(e) = self.cast_any(e, from, to) {
                    return e;
                }
            }
            // `p as *const _` with a length: to what else that has one, comes later.
            if kf >= CPTR
                && kt >= CPTR
                && it.is_local()
                && self.is_var(it)
                && mods(i_f) == 0
                && self.cls(to) == Cls::Fat
                && self.cls(from) == Cls::Fat
            {
                return e.typed(to);
            }
            if kf >= CPTR
                && kt >= CPTR
                && (self.cls(to) == Cls::Fat
                    || self.is_open_ptr(to)
                    || self.may_open(it) && self.lacks_size(it)
                    || !self.opaque_sized(it))
            {
                return self.cast_wide(e, from, to);
            }
            if self.cls(from) == Cls::Fat && self.cls(to) != Cls::Fat {
                if let (true, F(a, _)) = (kf >= CPTR && kt >= CPTR, e.v()) {
                    return E::new(to, S(a));
                }
                if kf <= MUTREF && self.is_var(it) && (kf == MUTREF || kt == CPTR) {
                    self.unify(i_f, it);
                    let to = self.sh(to);
                    return self.cast(e, to);
                }
                return self.bad_cast(from, to);
            }
            if self.cls(to) == Cls::Fat && self.cls(from) != Cls::Fat {
                return self.cast_fn(e, from, to);
            }
            kf >= CPTR && kt >= CPTR
                || later
                || kf <= MUTREF
                    && kt >= CPTR
                    && (kf == MUTREF || kt == CPTR)
                    && (self.unify(i_f, it) || self.array_ptr(i_f, it))
                || kf == kt && self.unify(i_f, it)
        } else if fp {
            is_int(to) && self.is_thin_raw(from)
        } else if tp {
            is_int(from) && self.is_thin_raw(to)
        } else {
            self.cls(from) == Cls::Scalar && (is_int(to) || from == to || to == t::CHAR && from == t::U8)
        };
        if !ok {
            if from == to {
                return e;
            }
            return self.cast_fn(e, from, to);
        }
        if self.kctx && !self.of_lib() && !tp && is_int(to) && (fp || matches!(self.lk_any(from), Lt::FnPtr(_, _))) {
            self.err("pointers cannot be cast to integers during const eval");
        }
        if !from.is_prim() && !fp && is_int(to) {
            self.open_enum(from);
        }
        let S(r) = e.v() else { return e.typed(to) };
        let kt = self.kind(to);
        if let Some(v) = self.b.cval(r) {
            return E::new(to, S(self.imm(wrap(v, kt))));
        }
        let kf = self.kind(from);
        // Same-width, or a widening whose register form is already canonical.
        if kf == kt || kf & 3 == 3 && kt & 3 == 3 {
            return E::new(to, S(r));
        }
        E::new(to, S(self.e1(op::CAST, to, r, from.bits())))
    }
    /// Is `ptr` a raw pointer that is an address and nothing else, in each instance?
    pub(super) fn is_thin_raw(&mut self, ptr: Ty) -> bool {
        let ptr = self.sh(ptr);
        let (kind, inner) = self.der(ptr);
        kind >= CPTR
            && self.cls(ptr) != Cls::Fat
            && (self.is_var(inner)
                || mods(self.sh(inner)) != 0
                || !(self.may_open(inner) && self.lacks_size(inner)) && self.opaque_sized(inner))
    }
    /// The left operand of an operator is `&_`, of which the rest of the body tells more. Only of numbers can that be
    /// used, so it is taken for one here.
    #[cold]
    fn known_ref(&mut self, e: E) -> E {
        let (kd, i) = self.der(self.sh(e.ty()));
        if kd > MUTREF || !self.on() || !self.is_var(i) || self.learn(i) {
            return e;
        }
        let e = self.rv(e);
        let e = self.deref(e);
        self.rv(e)
    }
    /// `cast` of what has numbers of an open type in it, `Box::new(300) as Box<dyn A>` or `&x as &dyn A`: rustc looks
    /// at casts when all else is known and these are `i32` and `f64` if nothing said more. So the cast gets variables
    /// of its own for them, which must turn out to be the same.
    #[cold]
    #[inline(never)]
    fn cast_open(&mut self, e: E, to: Ty) -> E {
        let mut l = vec![];
        if !matches!(self.lk_any(e.ty()), Lt::Array(..)) {
            self.numbers_in(e.ty(), &mut l);
        }
        let at = |v: Ty| v.local_number() as usize;
        let old: Vec<Lt> = l.iter().map(|v| self.lt[at(*v)]).collect();
        for (v, o) in l.iter().zip(&old) {
            let n = self.newvar(true);
            self.lt[at(n)] = *o;
            self.lt[at(*v)] = Lt::Link(n);
            self.numeq.push((*v, n, self.p - 1, (e.ty(), to)));
        }
        let r = self.cast(e, to);
        for (v, o) in l.iter().zip(&old) {
            self.lt[at(*v)] = *o;
        }
        r
    }
    /// What `cast_open` has set apart: if `end`, all that is known without the casts is known.
    #[cold]
    fn settle_numeq(&mut self, end: bool) {
        for (v, n, tk, cast) in std::mem::take(&mut self.numeq) {
            let t = self.sh(v);
            if !t.is_local() && t.is_prim() || end {
                if !self.unify(t, n) {
                    self.wrong_cast(cast.0, cast.1, self.start_of_cast(tk));
                }
            } else {
                self.numeq.push((v, n, tk, cast));
            }
        }
    }
    /// The variables for numbers in the type `t`.
    fn numbers_in(&self, t: Ty, l: &mut Vec<Ty>) {
        let t = self.sh(t);
        let t = if mods(t) != 0 { self.sh(t.base()) } else { t };
        if t == Ty::NONE || !t.is_local() {
            return;
        }
        if mods(t) != 0 {
            return self.numbers_in(t, l);
        }
        match self.lk(t) {
            Lt::IntVar | Lt::FloatVar => {
                if !l.contains(&t) {
                    l.push(t)
                }
            }
            Lt::Array(e, _)
            | Lt::Slice(e)
            | Lt::FnDef(_, e)
            | Lt::FnPtr(e, _)
            | Lt::Ptr(e)
            | Lt::Opq(_, e)
            | Lt::Dyn(_, e, _) => self.numbers_in(e, l),
            Lt::Tuple(s) | Lt::App(_, s) => {
                for i in 0..s.len() {
                    self.numbers_in(self.telem(s, i), l);
                }
            }
            _ => {}
        }
    }
    /// Is `pointee` the `_` of a cast to `*const _`, for which `settle_anys` or another reading finds a type?
    #[cold]
    pub(super) fn is_told_by_cast(&self, pointee: Ty) -> bool {
        let pointee = self.sh(pointee);
        let leads_there = |ptr: Ty| {
            let ptr = self.sh(ptr);
            mods(ptr) != 0 && self.sh(self.der(ptr).1) == pointee
        };
        self.anys.iter().any(|(_, to, _)| leads_there(*to)) || self.casts.iter().any(|(to, ..)| leads_there(*to))
    }
    /// What `p` of a cast `p as *mut _` points to, if `pointee` is this `_` and `p` is thin: where a `*mut dyn Trait`
    /// is wanted, the first may already be one or not, the value is the same.
    #[cold]
    fn pointee_before_cast(&self, pointee: Ty) -> Option<Ty> {
        let leads_there = |ptr: Ty| mods(ptr) != 0 && self.sh(self.der(ptr).1) == pointee;
        let from = self.anys.iter().find(|x| leads_there(self.sh(x.1))).map(|x| self.sh(x.0))?;
        let of = self.sh(self.der(from).1);
        (!self.is_var(of) && !self.is_open_ptr(from) && self.cls(from) == Cls::Scalar).then_some(of)
    }
    /// The raw pointer `e` as `*mut _`: what comes later may say what `_` is, and else it is what `e` points to.
    #[cold]
    #[inline(never)]
    fn cast_any(&mut self, e: E, from: Ty, to: Ty) -> Option<E> {
        self.anys.push((from, to, self.p - 1));
        let i = self.der(from).1;
        if self.cls(to) != Cls::Fat || mods(i) != 0 {
            return None;
        }
        let Lt::Array(_, n) = self.lk(i) else { return None };
        let p = self.s(e);
        Some(E::new(to, F(p, self.len_val(n))))
    }
    #[cold]
    #[inline(never)]
    fn settle_anys(&mut self) {
        for (from, to, tk) in std::mem::take(&mut self.anys) {
            // `p as _`, see `open_cast`.
            if self.is_var(to) {
                self.unify(to, from);
                continue;
            }
            let l = self.sh(to);
            if is_int(l) {
                continue;
            }
            // `p as *mut _`, and it is one with a vtable: the next reading knows.
            if mods(l) != 0
                && self.der(l).0 >= CPTR
                && self.cls(from) == Cls::Scalar
                && self.cls(l) == Cls::Fat
                && !matches!(self.lk_any(self.der(from).1), Lt::Array(..))
                && !self.castv.iter().any(|x| x.0 == tk)
            {
                self.casts.push((to, tk, from));
                continue;
            }
            if mods(l) == 0
                || self.der(l).0 < CPTR
                || self.cls(from) == Cls::Scalar
                    && self.cls(l) == Cls::Fat
                    && !matches!(self.lk_any(self.der(from).1), Lt::Array(..))
            {
                self.wrong_cast(from, to, tk);
            }
            let ((kf, i), (kt, t)) = (self.der(from), self.der(to));
            let (i, t) = (self.sh(i), self.sh(t));
            if self.is_var(t) {
                self.unify(t, i);
                continue;
            }
            if self.is_var(i) {
                self.unify(i, t);
                continue;
            }
            if kf <= MUTREF && !matches!(self.lk_any(t), Lt::Slice(_)) {
                let Lt::Array(x, _) = self.lk(i) else { continue };
                if !self.unify(i, t) && !self.unify(x, t) {
                    self.wrong_cast(from, to, tk);
                }
                continue;
            }
            let is_wide = self.cls(to) == Cls::Fat || !self.is_thin_raw(to);
            if is_wide
                && kf >= CPTR
                && !self.dynamic(t)
                && !matches!(self.lk_any(i), Lt::Array(..))
                && !self.same_metadata(i, t)
            {
                self.wrong_cast(from, to, self.start_of_cast(tk));
            }
            if mods(i) != 0 || mods(t) != 0 {
                continue;
            }
            if let (Lt::Array(x, _), Lt::Slice(y)) = (self.lk(i), self.lk(t)) {
                if kf == CPTR && kt == MPTR || !self.unify(x, y) {
                    self.wrong_cast(from, to, tk);
                }
            }
        }
        self.poll(true);
    }
    /// No cast of an enum of which a variant with parentheses or braces has a discriminant.
    #[cold]
    fn open_enum(&mut self, from: Ty) {
        if let Some(a) = self.adt_of(from) {
            let x = &self.g.adts[a];
            if (x.variants..x.variants + x.nvariants).any(|v| self.closed(mkdef(d::VARIANT, v))) {
                self.bad_cast(from, t::ISIZE);
            }
            if x.repr >> crate::attr::INT != 0
                && self
                    .g
                    .variants
                    .slice(x.variants as usize, x.nvariants as usize)
                    .iter()
                    .any(|v| v.kind != Form::Unit && v.tok != 0)
            {
                self.bad_cast(from, t::ISIZE);
            }
        }
    }
    /// `e as T` where `T` has a `_`: what is around it says more, if the cast is all there is, or else `e` does.
    #[cold]
    fn open_cast(&mut self, e: E, ty: Ty, want: Ty, min: u8) -> E {
        let alone = self.t() != kw(s::AS) && (self.t() >= 64 || PREC[self.t() as usize] < min.max(1));
        if !self.is_var(ty) {
            // `*const _`
            if mods(ty) != 0 {
                let (k, i) = self.der(ty);
                if self.is_var(i) {
                    // `p as *mut _` that has turned out to be a `*mut dyn Trait`: `settle_anys`.
                    if let Some(x) = self.castv.iter().find(|x| x.0 == self.p - 1) {
                        let to = x.1;
                        self.unify(ty, to);
                        return self.cast(e, ty);
                    }
                    let w = if want == Ty::NONE { want } else { self.sh(want) };
                    if w != Ty::NONE
                        && mods(w) != 0
                        && self.der(w).0 == k
                        && !self.is_var(self.der(w).1)
                        && !self.is_open_ptr(w)
                        && alone
                    {
                        self.hinted += 1;
                        self.unify(ty, w);
                    }
                    // `null() as *const _`: perhaps nothing else tells what the first pointer is to, and it does not
                    // matter.
                    let f = self.sh(e.ty());
                    if mods(f) != 0 {
                        let (j, f1) = self.der(f);
                        if j >= CPTR && self.is_var(f1) && !self.is_told_by_cast(f1) {
                            self.divs.push(f1);
                        }
                        // A `*mut [u8]` may become a `*mut [MaybeUninit<u8>]`.
                        if k >= CPTR && j >= CPTR && self.is_var(i) && !self.is_open_ptr(f) && self.cls(f) == Cls::Fat {
                            return self.late_cast(e, ty);
                        }
                        // `r as &_`: perhaps a `&dyn Trait`, as rustc looks at casts last.
                        if k < CPTR && j == k && self.is_var(i) && !self.is_var(f1) {
                            return self.late_cast(e, ty);
                        }
                    }
                }
            }
            if self.tl_on {
                self.tl_clo_told();
            }
            // `Box::new(f) as Box<_>`: perhaps a `Box<dyn Trait>`.
            let from = self.sh(e.ty());
            if mods(ty) == 0 && mods(from) == 0 && self.open_box(ty, from) {
                let w = if want == Ty::NONE || !alone {
                    Ty::NONE
                } else {
                    self.sh(want)
                };
                if w != Ty::NONE && !self.open_box(w, from) && self.same_adt(w, from) {
                    self.hinted += 1;
                    self.unify(ty, w);
                    return self.cast(e, ty);
                }
                return self.late_cast(e, ty);
            }
            return self.cast(e, ty);
        }
        let want = if want != Ty::NONE && self.is_var(want) {
            match self.hint(want, 0) {
                Ty::NONE => want,
                w => w,
            }
        } else {
            want
        };
        // A number, of a type that is still open.
        let num = want != Ty::NONE && alone && {
            let w = self.sh(want);
            mods(w) == 0 && matches!(self.lk_any(w), Lt::IntVar)
        };
        if num {
            self.unify(ty, want);
            if self.sh(e.ty()) == t::CHAR {
                self.later.push((ty, self.p - 1, 2));
                let r = self.s(e);
                return E::new(ty, S(self.e1(op::CAST, ty, r, t::CHAR.bits())));
            }
        }
        let want = if num { Ty::NONE } else { want };
        let mut from = self.sh(e.ty());
        // A literal: nothing else can tell its type.
        if let (S(r), true) = (e.v(), from.is_local() && matches!(self.lk_any(from), Lt::IntVar)) {
            if self.lit(r).is_some_and(|v| v as i32 as i64 == v) {
                self.unify(from, t::I32);
                from = t::I32;
            }
        }
        if want != Ty::NONE && !self.is_var(want) && alone {
            self.hinted += 1;
            self.unify(ty, want);
            // `*mut T` for a `*mut [u8]`: which of the pointers with a length it is comes later.
            let to = self.sh(want);
            let open = mods(to) != 0
                && self.is_var(self.der(to).1)
                && mods(from) != 0
                && self.der(from).0 >= CPTR
                && self.cls(from) == Cls::Fat;
            return if open {
                self.late_cast(e, ty)
            } else if self.tl_on {
                self.cast_said(e, ty, self.p)
            } else {
                self.cast(e, ty)
            };
        }
        // A thin raw pointer may become another one, or a number.
        let raw =
            mods(from) != 0 && self.der(from).0 >= CPTR && !self.is_open_ptr(from) && self.cls(from) == Cls::Scalar;
        let fat = mods(from) != 0 && self.der(from).0 >= CPTR && self.cls(from) == Cls::Fat;
        // `|v| v as _`: neither is known yet.
        if self.is_var(from) {
            return if matches!(self.lk_any(from), Lt::IntVar | Lt::FloatVar) {
                self.cast(e, ty)
            } else {
                self.late_cast(e, ty)
            };
        }
        // `&x as _` may be a `&dyn Trait`.
        if mods(from) != 0 && !raw && !fat {
            return self.late_cast(e, ty);
        }
        // What is done with it later on tells the number that it is.
        if !(raw || is_int(from) && !is_wide(from) || is_float(from) && !is_soft(from) || from == t::BOOL) {
            return self.late_cast(e, ty);
        }
        self.narrow_(ty);
        if raw {
            self.anys.push((from, ty, self.p - 1));
        } else {
            self.later.push((ty, self.p - 1, 2 + (from != t::BOOL) as u8));
        }
        let r = self.s(e);
        E::new(ty, S(self.e1(op::CAST, ty, r, from.bits())))
    }
    fn same_adt(&self, a: Ty, b: Ty) -> bool {
        mods(a) == 0
            && mods(b) == 0
            && matches!((self.lk_any(a), self.lk_any(b)), (Lt::App(a, ..), Lt::App(b, ..)) if a == b)
    }
    /// Is `t` a `Box<_>`, or the like, or `Rc<RefCell<_>>`, and `from` another one?
    #[cold]
    fn open_box(&self, t: Ty, from: Ty) -> bool {
        self.same_adt(t, from)
            && matches!(self.lk_any(t), Lt::App(_, l)
                if !l.is_empty()
                    && { let x = self.telem(l, 0); self.is_var(x) || x.is_local() && self.is_var(self.end_var(x)) })
    }
    /// `e as _`, where only what comes later says what is wanted: a fn pointer, or a `Box<dyn Trait>`. The first
    /// reading of the body finds that out, see `late_fat`.
    #[cold]
    fn late_cast(&mut self, e: E, ty: Ty) -> E {
        let (at, from) = (self.p - 1, self.sh(e.ty()));
        if let Some(x) = self.castv.iter().find(|x| x.0 == at) {
            let to = x.1;
            self.unify(ty, to);
            return self.cast(e, ty);
        }
        self.casts.push((self.sh(ty), at, from));
        let x = self.poison(ty);
        E::new(ty, x)
    }
    /// Is `r as &dyn Trait` a cast of a reference to something of which nothing is known yet? It says nothing of that.
    #[cold]
    fn untold_object(&mut self, from: Ty, to: Ty) -> bool {
        let (f, t) = (self.sh(from), self.sh(to));
        if mods(f) == 0 || mods(t) == 0 || self.der(f).0 > MUTREF {
            return false;
        }
        let (i, d) = (self.sh(self.der(f).1), self.sh(self.der(t).1));
        mods(d) == 0
            && matches!(self.lk_any(d), Lt::Dyn(..))
            && self.is_var(i)
            && !self.learn(i)
            && matches!(self.lk_any(i), Lt::Var)
    }
    /// Such a cast: the body is read once more with what the rest of it tells, as for `late_cast`.
    #[cold]
    fn late_cast_of(&mut self, e: E, ty: Ty) -> E {
        let (at, i) = (self.p - 1, self.sh(self.der(self.sh(e.ty())).1));
        if let Some(x) = self.castv.iter().find(|x| x.0 == at) {
            let is = x.1;
            self.unify(i, is);
            return self.cast(e, ty);
        }
        self.casts.push((i, at, Ty::NONE));
        let x = self.poison(ty);
        E::new(ty, x)
    }
    /// The casts of `late_cast` whose types are known now, only for what follows from them: in `Box::new(W::new(1)) as
    /// _` the bounds of an impl may tell the other parameters of `W`.
    #[cold]
    #[inline(never)]
    fn try_casts(&mut self) {
        for i in 0..self.casts.len() {
            let (v, at, from) = self.casts[i];
            let to = self.norm(v, false);
            if from == Ty::NONE || to.is_local() {
                continue;
            }
            let p = std::mem::replace(&mut self.p, at + 1);
            let x = self.poison(from);
            self.cast(E::new(from, x), to);
            self.p = p;
        }
        self.poll(true);
    }
    /// Is the expression at `q`, which never ends, one with blocks whose value is that of an expression in them? Its
    /// type is open then, not `!`.
    #[cold]
    fn yields(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::LP {
            q += 1;
        }
        let t = self.g.tok(q);
        if t.kind() == k::LIFE {
            return true;
        }
        if matches!(t, x if x == kw(s::IF) || x == kw(s::MATCH)) {
            return true;
        }
        // `panic!()` was a block before 2021.
        if t.kind() == k::MACID
            && !self.g.syms.strict
            && self.g.name(t.payload()) == "panic"
            && self.g.tok(q + 2).payload() == 1
        {
            return true;
        }
        let lp = t == kw(s::LOOP);
        if lp || t == kw(s::UNSAFE) {
            q += 1;
        }
        let end = q + self.g.tok(q).payload();
        self.g.tok(q).kind() == k::LC
            && if lp {
                (q..end).any(|q| self.g.tok(q) == kw(s::BREAK))
            } else {
                self.g.tok(end - 1) != k::SEMI && end - 1 != q
            }
    }
    fn array_ptr(&mut self, f: Ty, t: Ty) -> bool {
        let f = self.sh(f);
        if mods(f) != 0 {
            return false;
        }
        match self.lk(f) {
            Lt::Array(e, _) => self.unify(e, t),
            _ => false,
        }
    }
    #[cold]
    /// Does a value of type `t` end in a parameter or associated type that may have no size here?
    fn lacks_size(&mut self, t: Ty) -> bool {
        let e = self.end_ty(t);
        !self.env_asks_size(e)
    }
    #[cold]
    pub(super) fn bad_cast(&mut self, f: Ty, t: Ty) -> E {
        self.uncover_for(f, t);
        self.wrong_cast(f, t, self.cast_start())
    }
    /// Where the expression begins whose cast ends at the cursor.
    #[cold]
    fn cast_start(&self) -> u32 {
        let g = self.g;
        let found = (self.p.saturating_sub(256).max(1)..self.p)
            .rev()
            .find(|q| g.tok(*q) == kw(s::AS) || matches!(g.tok(*q).kind(), k::SEMI | k::LC | k::RC | k::EOF));
        match found {
            Some(q) if g.tok(q) == kw(s::AS) => self.cast_operand(crate::attr::start_of(g, q), q),
            _ => self.p - 1,
        }
    }
    // ------------------------------------------------------------ expressions
    fn mark(&self) -> Mark {
        Mark {
            p: self.p,
            n: self.pos(),
            x: self.b.extra.len(),
            bs: self.block_start,
            dead: self.dead,
            due: self.due(),
            recs: if self.dr { self.recs() } else { 0 },
            drops: self.b.ndrops,
            trail: self.tl.l.len(),
        }
    }
    /// Back to `m`: what was made since is dropped, to be made again another way.
    #[cold]
    fn rewind(&mut self, m: &Mark) {
        if self.dr {
            self.forget(m.due);
            self.trim_recs(m.recs);
            self.trim_paths(m.n);
            let n = self.b.ndrops - m.drops;
            self.b.ndrops -= n;
            self.b.ncalls -= n;
        }
        self.d.el.0 = NOREF;
        self.again_due();
        self.b.cut(m.n);
        self.b.extra.truncate(m.x);
        self.block_start = m.bs;
        self.dead = m.dead;
        self.last_call = self.last_call.min(m.n);
        self.last_side = self.last_side.min(m.n);
        while self.b.loops.last().is_some_and(|l| l.start >= m.n && l.end != 0) {
            self.b.loops.pop();
        }
        if self.incl {
            self.trim(m.n);
        }
        if self.tl_on {
            self.tl.cut(m.trail as u32);
        }
        // What this text asks for it will ask for again, of new variables: nothing would tell the old ones any more.
        let again = m.p..self.p;
        self.pending.retain(|o| !o.tk.token().is_some_and(|tok| again.contains(&tok)));
        self.p = m.p;
    }
    /// Do the tokens from `p0` to the cursor name a variable or a field, and not a fn?
    #[cold]
    fn names_place(&self, p0: u32) -> bool {
        let sym = self.g.tok(self.p - 1).payload() as usize;
        if p0 + 1 == self.p {
            self.scope[sym] != 0
        } else {
            self.g.tok(self.p - 2) == k::DOT
        }
    }
    /// The start of a range was made in the place of the range: once more, on its own.
    #[cold]
    #[inline(never)]
    fn start_again(&mut self, m: &Mark) -> E {
        self.rewind(m);
        self.binary(1, Ty::NONE, ND)
    }
    /// Full expression, including assignment.
    #[inline]
    pub fn expr(&mut self, want: Ty, dst: Dst) -> E {
        if self.dr {
            self.expr1::<true>(want, dst)
        } else {
            self.expr1::<false>(want, dst)
        }
    }
    /// `DR`: the value of `dr`. The way from here to `primary` is the hottest, and the same without it.
    fn expr1<const DR: bool>(&mut self, want: Ty, dst: Dst) -> E {
        let ev0 = if self.tl_on { self.tl.at() as usize } else { usize::MAX };
        let (p0, n0, x0, bs, dead) = (self.p, self.pos(), self.b.extra.len(), self.block_start, self.dead);
        let d0 = if DR {
            (self.due(), self.recs(), self.b.ndrops)
        } else {
            (0, 0, 0)
        };
        let mut e = self.binary1::<DR>(1, want, dst);
        let t = self.t();
        if t.wrapping_sub(k::EQ) > k::OREQ - k::EQ {
            if (t == k::DOT2 || t == k::DOT2EQ) && self.on() {
                if matches!(e.v(), Done) {
                    let m = Mark { p: p0, n: n0, x: x0, bs, dead, due: d0.0, recs: d0.1, drops: d0.2, trail: ev0 };
                    e = self.start_again(&m);
                }
                self.range_from(&mut e, want);
            }
            return e;
        }
        // Assignment. The right side is evaluated before the place, so if parsing the place emitted
        // code, drop that code and parse the place again afterwards.
        if !matches!(e.v(), Var(_) | L(..) | F(..) | Unit)
            || matches!(e.v(), Unit)
                && (matches!(self.lk_any(e.ty()), Lt::FnDef(..)) && !self.names_place(p0)
                    || self.g.tok(self.p - 1).kind() == k::RP && !matches!(self.g.tok(p0).kind(), k::LP | k::STAR))
        {
            self.err("invalid left-hand side of assignment");
        }
        let lty = e.ty();
        let clean = self.pos() == n0;
        self.p += 1;
        let at = self.p;
        if t != k::EQ && self.on() && !self.prim(lty) {
            return self.over_assign(t, e);
        }
        let pl0 = if self.tl_on {
            let p = self.tl.pend.take();
            if clean {
                p
            } else {
                self.tl.cut(ev0 as u32);
                None
            }
        } else {
            None
        };
        let mut path = if DR { self.path_at(e) } else { NONE };
        if !clean && DR {
            self.forget(d0.0);
            self.trim_recs(d0.1);
            self.trim_paths(n0);
            let n = self.b.ndrops - d0.2;
            self.b.ndrops -= n;
            self.b.ncalls -= n;
        }
        if !clean {
            self.whalf.0 = NOREF;
            if !self.raws.is_empty() || !self.unal.is_empty() {
                self.cut_notes(n0);
            }
            self.b.cut(n0);
            self.again_due();
            self.b.extra.truncate(x0);
            self.block_start = bs;
            self.dead = dead;
            self.last_call = self.last_call.min(n0);
            self.last_side = self.last_side.min(n0);
            if self.incl {
                self.trim(n0);
            }
        }
        let agg = self.cls(lty) == Cls::Agg;
        let shift = t == k::SHLEQ || t == k::SHREQ;
        let (t0, hints) = (self.pos(), self.hinted);
        let mut r = self.expr1::<DR>(
            if shift || t != k::EQ && (self.strict || self.on() && self.is_blocklike(self.p)) {
                Ty::NONE
            } else {
                lty
            },
            ND,
        );
        if t != k::EQ && (self.hinted != hints || self.is_var(r.ty())) {
            self.guess = true;
        }
        // What stands in a variable may change while the place on the left is evaluated: by a call, a block or an
        // assignment in there.
        let var = agg
            && !clean
            && self.is_place(r)
            && (p0..at - 1).any(|q| match self.g.tok(q).kind() {
                k::LC | k::NTO | k::EQ..=k::OREQ => true,
                k::LP => {
                    q > p0 && matches!(self.g.tok(q - 1).kind(), k::IDENT | k::KW | k::GT | k::SHR | k::RP | k::RB)
                }
                _ => false,
            });
        if self.incl {
            r = self.lent_on(r, lty);
            self.note_value(r);
        }
        r = self.rv(r);
        if t == k::EQ {
            // Of the same type, too: a reference is lent on there.
            self.assigned_value = if r.ty() != lty { self.p } else { 0 };
            r = self.coerce(r, lty);
            self.assigned_value = 0;
        }
        if self.tl_on {
            self.tl.flush();
        }
        // Only the value says what is there: `*p.cast() = 1u8`.
        let (lty, agg, var) = if lty.is_local() && t == k::EQ {
            let l = self.sh(lty);
            (l, self.cls(l) == Cls::Agg, true)
        } else {
            (lty, agg, var)
        };
        if agg {
            if let M(p, o) = r.v() {
                if !clean && (rk(p) != ADDR || var) {
                    let d = self.memlocal(lty);
                    self.copy(lty, d.p, 0, p, o);
                    r.set_v(M(d.p, 0));
                }
            }
        }
        let t1 = self.pos();
        let pl = if clean {
            let _ = t0;
            e
        } else {
            let m = if DR { self.due() } else { 0 };
            if DR {
                if let M(p, o) = r.v() {
                    self.part(lty, p, o);
                }
            }
            let given = self.tl.val;
            let end = std::mem::replace(&mut self.p, p0);
            let e = self.binary1::<DR>(1, Ty::NONE, ND);
            self.p = end;
            self.tl.val = given;
            if e.ty().is_local() {
                let t = self.sh(e.ty());
                if t.is_local() {
                    self.unify(t, lty);
                }
            }
            if DR {
                self.land(m);
                path = self.path_at(e);
            }
            e
        };
        if self.tl_on {
            if clean {
                self.tl.pend = pl0;
            }
            self.tl.take_as(if t == k::EQ { trail::K::Set } else { trail::K::Change });
        }
        let pl = self.own(pl);
        self.hzv(r.v(), t1);
        if t == k::EQ {
            if DR {
                r = self.drop_old(pl, path, r);
            }
            self.assign(pl, r);
            if DR {
                self.filled(path);
            }
        } else {
            if self.on() && !self.prim(r.ty()) {
                // Not builtin after all: the place comes first. What is there so far is made again in that order.
                self.rewind(&Mark { p: p0, n: n0, x: x0, bs, dead, due: d0.0, recs: d0.1, drops: d0.2, trail: ev0 });
                let e = self.binary1::<DR>(1, Ty::NONE, ND);
                self.p = at;
                self.st = p0;
                return self.over_assign(t, e);
            }
            let cur = self.pre(pl);
            self.st = p0;
            let v = self.arith(t - k::MULEQ + k::STAR, cur, r, u32::MAX);
            self.assign(pl, v);
        }
        Self::unit()
    }
    fn assign(&mut self, mut pl: E, r: E) {
        if let (Var(l), M(..) | Done) = (pl.v(), r.v()) {
            let y = &mut self.b.locals[l as usize];
            y.ty = pl.ty();
            y.flags |= MEM;
            pl.set_v(L(mk(ADDR, l), 0));
        }
        match pl.v() {
            Var(l) => {
                let mem = self.b.locals[l as usize].flags & MEM != 0;
                if mem {
                    return self.put(Dst { p: mk(ADDR, l), off: 0 }, r.typed(pl.ty()));
                }
                match self.rv(r).v() {
                    S(v) => self.set(l, v),
                    F(a, b) => {
                        if b == mk(LOC, l) {
                            let z = self.imm(0);
                            let b = self.e2(op::WADD, t::USIZE, b, z);
                            self.set(l, a);
                            self.set(l + 1, b);
                        } else {
                            self.set(l, a);
                            self.set(l + 1, b);
                        }
                    }
                    _ => {}
                }
            }
            L(p, off) => {
                if !self.raws.is_empty() {
                    self.raw_ok(p, pl.ty(), false);
                }
                self.put(Dst { p, off }, r.typed(pl.ty()));
            }
            F(..) => self.has_size(pl),
            _ => {}
        }
    }
    /// `<` at `q` is followed by `-`: together they are a token that nothing takes.
    #[cold]
    #[inline(never)]
    fn no_arrow(&self, q: u32) {
        if self.g.touches_next(q) {
            fail(q, "unexpected token: `<-`");
        }
    }
    #[inline]
    fn binary(&mut self, min: u8, want: Ty, dst: Dst) -> E {
        if self.dr {
            self.binary1::<true>(min, want, dst)
        } else {
            self.binary1::<false>(min, want, dst)
        }
    }
    fn binary1<const DR: bool>(&mut self, min: u8, want: Ty, dst: Dst) -> E {
        let m = if DR {
            (self.due(), self.tl.longer.len(), self.tl.brief.len())
        } else {
            (0, 0, self.tl.brief.len())
        };
        let st = self.p;
        let mut l = self.unary::<DR>(want, dst);
        if let Done = l.v() {
            if self.wide(l.ty()) {
                l.set_v(M(dst.p, dst.off));
            }
        }
        self.binary_since::<DR>(l, min, want, m, st)
    }
    /// `m`, `longer`, `brief`: `due` and how many there were of `Trail::longer` and `Trail::brief` when `l` began;
    /// `st`: where.
    fn binary_since<const DR: bool>(
        &mut self,
        mut l: E,
        min: u8,
        want: Ty,
        (m, longer, brief): (usize, usize, usize),
        st: u32,
    ) -> E {
        let mut made = false;
        loop {
            if made && self.tl_on {
                self.tl_made(l.ty());
            }
            let t = self.t();
            if t == kw(s::AS) {
                let at = self.p;
                self.p += 1;
                let from = if self.tl_on { self.tl.here() } else { NONE };
                let ty = self.ty();
                if mods(ty) != 0 && l.ty().is_local() {
                    self.address(at, l.ty());
                }
                if self.tl_on && mods(ty) != 0 && self.g.deref(ty).0 > MUTREF {
                    self.tl_made_raw(from, at);
                }
                if self.lnt.is_some() {
                    self.advise_as(at, l.ty(), ty);
                }
                if !ty.is_prim() && l.ty().is_local() && self.untold_object(l.ty(), ty) {
                    l = self.late_cast_of(l, ty);
                    continue;
                }
                l = if ty.is_local() {
                    let from = self.sh(l.ty());
                    let l = self.open_cast(l, ty, want, min);
                    if self.tl_on && mods(ty) != 0 && mods(from) != 0 && self.der(from).0 > MUTREF {
                        self.tl_cast(ty, 0, false);
                    }
                    l
                } else if self.tl_on {
                    self.cast_said(l, ty, at + 1)
                } else if !ty.is_prim() && l.ty().is_local() {
                    self.cast_open(l, ty)
                } else {
                    self.cast(l, ty)
                };
                if matches!(self.t(), k::LT | k::SHL)
                    && !matches!(self.g.tok(self.p - 1).kind(), k::RP | k::RB | k::NTC)
                {
                    self.err("`<` after a cast is parsed as generics");
                }
                continue;
            }
            if t >= 64 {
                return l;
            }
            let pr = PREC[t as usize];
            if pr < min || pr == 0 {
                return l;
            }
            self.p += 1;
            made = true;
            if DR {
                if self.due() > m {
                    self.unextend(m);
                }
                if self.tl.longer.len() > longer {
                    self.tl.not_longer(longer);
                }
                // Nor does the right one's.
                (self.d.ext, self.d.under) = (false, false);
            }
            match pr {
                1 | 2 => {
                    // The rest is for `let_chain_on`.
                    if t == k::ANDAND && self.t() == kw(s::LET) {
                        self.p -= 1;
                        return l;
                    }
                    // Short circuit: keep the result as pending jumps.
                    if self.cmode {
                        l = self.truth(l);
                        if let S(c) = l.v() {
                            if let Some(v) = self.b.cval(c) {
                                let (d, n0, x0, bs, skip) = (
                                    self.dead,
                                    self.pos(),
                                    self.b.extra.len(),
                                    self.block_start,
                                    (v != 0) == (pr == 1),
                                );
                                self.dead |= skip;
                                let r = self.binary1::<DR>(pr + 1, t::BOOL, ND);
                                let r = self.truth(r);
                                self.dead = d;
                                if skip {
                                    self.b.cut(n0);
                                    self.again_due();
                                    self.b.extra.truncate(x0);
                                    self.block_start = bs;
                                    self.whalf.0 = NOREF;
                                    self.last_call = self.last_call.min(n0);
                                    self.last_side = self.last_side.min(n0);
                                } else {
                                    l = r;
                                }
                                continue;
                            }
                        }
                    }
                    if DR && self.due() > m {
                        l = self.rv(l);
                        self.leave(m);
                    }
                    let div = self.div;
                    let lab = if pr == 2 { self.unless(l) } else { self.when(l) };
                    if self.tl_on {
                        // What the left side has made ends with it.
                        if self.tl.brief.len() > brief {
                            self.tl_past(brief as u32, true);
                        }
                        self.tl.put(trail::K::Logic, pr as u8, self.p, 0, 0);
                    }
                    let old = if DR {
                        (std::mem::replace(&mut self.d.tail, m as u32), self.term(NONE))
                    } else {
                        Default::default()
                    };
                    let b = self.tl.brief.len() as u32;
                    let mut r = self.binary1::<DR>(pr + 1, t::BOOL, ND);
                    if self.tl_on {
                        self.tl_past(b, true);
                    }
                    if DR {
                        (self.d.tail, self.d.term) = old;
                    }
                    if DR && self.due() > m {
                        r = self.rv(r);
                        self.leave(m);
                    }
                    if self.tl_on {
                        self.tl.put(trail::K::LogicEnd, 0, self.p, 0, 0);
                    }
                    let J(c, l1) = self.boolv(r) else { unreachable!() };
                    let (t, f) = self.jl[l1 as usize];
                    if self.sh(r.ty()) == t::NEVER {
                        (self.dead, self.ghost) = (true, false);
                    }
                    self.div = div;
                    let mine = if pr == 2 { f } else { t };
                    if mine != 0 {
                        self.alias(mine, lab);
                    }
                    l = E::new(
                        t::BOOL,
                        if pr == 2 {
                            self.pend(c, t, lab)
                        } else {
                            self.pend(c, lab, f)
                        },
                    );
                }
                3 => {
                    let at = self.p - 1;
                    // `None::<u8>= x`: the `>` of the `>=` ended the arguments.
                    if self.eqp == at {
                        fail(at, "invalid left-hand side of assignment");
                    }
                    if t == k::LT && self.t() == k::MINUS {
                        self.no_arrow(at);
                    }
                    if !self.castv.is_empty() {
                        self.told_op(at, l.ty());
                    }
                    if self.on() && !self.prim(l.ty()) {
                        self.st = st;
                        l = self.over_cmp(t, l);
                        continue;
                    }
                    let left = if self.tl_on {
                        self.tl_left(true)
                    } else {
                        Default::default()
                    };
                    // A place is only looked at if the type turns out to have a comparison of its own.
                    let held = matches!(l.v(), L(..)) && self.is_var(l.ty()) && !self.learn(l.ty());
                    if !held {
                        l = self.rv(l);
                    }
                    // One in memory, of a type that is not known yet: what is on the right may tell that it is no
                    // number.
                    let mut open = false;
                    if let M(..) = l.v() {
                        open = self.is_var(l.ty()) && !self.learn(l.ty());
                        if !open {
                            l = self.known(l);
                        }
                    }
                    if self.is_open_ptr(l.ty()) {
                        l = self.unpack(l);
                    }
                    let t0 = self.pos();
                    let r = self.binary1::<DR>(4, l.ty(), ND);
                    if self.tl_on {
                        self.tl_operands(left, at);
                    }
                    if !self.castv.is_empty() {
                        self.told_op(at | RIGHT, r.ty());
                    }
                    let late = r.ty().is_local() && self.compares_late((t - k::EQEQ) as u8 + op::EQ, l.ty(), r.ty());
                    if self.lnt.is_some() {
                        self.limits(t, st, at, l.ty());
                    }
                    // `key == "a"`: a `String` is only looked at, a `&str` is read, so what `key` is has to be known.
                    if held && self.on() && self.is_var(l.ty()) && mods(self.sh(r.ty())) != 0 {
                        let ty = l.ty();
                        self.casts.push((ty, at, Ty::NONE));
                    }
                    if held && (self.prim(r.ty()) || self.is_var(r.ty()) || !self.on() || mods(self.sh(r.ty())) != 0) {
                        l = self.rv(l);
                        open = matches!(l.v(), M(..));
                    }
                    if open && (self.prim(r.ty()) || self.is_var(r.ty()) || !self.on()) {
                        l = self.known(l);
                    }
                    if self.on()
                        && !self.prim(r.ty())
                        && !self.is_var(r.ty())
                        && mods(self.sh(l.ty())) == 0
                        && !matches!(self.lk_any(l.ty()), Lt::FnPtr(_, _))
                    {
                        let y = self.sh(r.ty());
                        let r = if mods(y) != 0 { self.rv(r) } else { self.at_place(r, y) };
                        self.hzv(l.v(), t0);
                        self.binat = at;
                        l = self.for_op(at, |f| f.cmp_places((t - k::EQEQ) as u8 + op::EQ, l, r));
                        continue;
                    }
                    let r = if self.sh(r.ty()) == t::NEVER
                        || !l.ty().is_prim() && {
                            let t = self.sh(l.ty());
                            if mods(t) != 0 {
                                self.der(t).0 >= CPTR
                            } else {
                                matches!(self.lk_any(t), Lt::FnPtr(_, _))
                            }
                        } {
                        self.coerce(r, l.ty())
                    } else {
                        r
                    };
                    if late || l.ty().is_local() && self.is_var(l.ty()) {
                        let r = self.rv(r);
                        self.hzv(l.v(), t0);
                        self.binat = at;
                        l = self.open_op((t - k::EQEQ) as u8 + op::EQ, l, r);
                        continue;
                    }
                    self.must_as_left(l.ty(), r.ty(), t);
                    let ty = self.sh(l.ty());
                    if is_odd(ty) {
                        self.hzv(l.v(), t0);
                        let o = (t - k::EQEQ) as u8 + op::EQ;
                        l = E::new(
                            t::BOOL,
                            S(if ty == t::F16 {
                                let (a, b) = (self.s(l), self.s(r));
                                self.half_op(o, a, b)
                            } else {
                                self.wcmp(o, l, r)
                            }),
                        );
                        if PREC[self.t().kind() as usize] == 3 {
                            self.err("comparison operators cannot be chained");
                        }
                        continue;
                    }
                    if mods(ty) != 0 && self.der(ty).0 > MUTREF && self.cls(ty) != Cls::Scalar {
                        self.hzv(l.v(), t0);
                        if self.kctx && !self.of_lib() {
                            self.err("pointers cannot be reliably compared during const eval");
                        }
                        let o = (t - k::EQEQ) as u8 + op::EQ;
                        l = self.fat_cmp(o, l, r);
                        if PREC[self.t().kind() as usize] == 3 {
                            self.err("comparison operators cannot be chained");
                        }
                        continue;
                    }
                    if mods(ty) != 0 && self.der(ty).0 <= MUTREF
                        || ty != t::NEVER && self.cls(ty) != Cls::Scalar
                        || !ty.is_prim() && !ty.is_local() && mods(ty) == 0
                    {
                        if !matches!(self.lk_any(ty), Lt::FnPtr(_, _)) {
                            let m = format!("type `{}` cannot be compared", self.tn(ty));
                            self.err(m);
                        }
                    }
                    if self.kctx && !self.of_lib() && (mods(ty) != 0 || matches!(self.lk_any(ty), Lt::FnPtr(_, _))) {
                        self.err("pointers cannot be reliably compared during const eval");
                    }
                    self.hzv(l.v(), t0);
                    let (a, b) = (self.s(l), self.s(r));
                    l = E::new(t::BOOL, S(self.bin((t - k::EQEQ) as u8 + op::EQ, ty, a, b)));
                    if PREC[self.t().kind() as usize] == 3 {
                        self.err("comparison operators cannot be chained");
                    }
                }
                _ => {
                    let at = self.p - 1;
                    let left = if self.tl_on {
                        self.tl_left(false)
                    } else {
                        Default::default()
                    };
                    if !self.castv.is_empty() {
                        self.told_op(at, l.ty());
                    }
                    l = self.rv(l);
                    if let M(..) = l.v() {
                        l = self.known(l);
                    }
                    self.learn(l.ty());
                    if l.ty().is_local() && mods(self.sh(l.ty())) != 0 {
                        l = self.known_ref(l);
                    }
                    let own = self.on() && !self.prim(l.ty());
                    let given = self.tl.given.len();
                    if own {
                        if self.tl_on {
                            self.tl.arg();
                        }
                        l = self.over_left(l);
                    }
                    // Whatever ends the right side early drops the left one.
                    let m0 = if DR && own {
                        let m = self.due();
                        if let L(p, o) | M(p, o) = l.v() {
                            self.part(l.ty(), p, o);
                            if self.d.term.st != 0 && self.due() > m {
                                self.left(st, pr);
                            }
                        }
                        m
                    } else {
                        usize::MAX
                    };
                    let (t0, hints) = (self.pos(), self.hinted);
                    let r = self.binary1::<DR>(
                        pr + 1,
                        if own || pr == 7 || self.strict || self.on() && self.is_blocklike(self.p) {
                            Ty::NONE
                        } else if self.sh(l.ty()) == t::NEVER {
                            want
                        } else {
                            l.ty()
                        },
                        ND,
                    );
                    if self.hinted != hints || r.ty().is_local() && self.is_var(r.ty()) {
                        self.guess = true;
                    }
                    let r = self.rv(r);
                    if !self.castv.is_empty() {
                        self.told_op(at | RIGHT, r.ty());
                    }
                    if DR && own {
                        self.land(m0);
                    }
                    self.st = st;
                    self.binat = at;
                    l = if own || self.on() && !self.prim(r.ty()) {
                        self.over_bin((t, at), l, r, t0, given)
                    } else {
                        if self.tl_on {
                            self.tl_operands(left, at);
                        }
                        self.arith(t, l, r, t0)
                    };
                }
            }
        }
    }
    #[cold]
    #[inline(never)]
    fn deep(&self) -> ! {
        self.err("nested too deeply")
    }
    fn unary<const DR: bool>(&mut self, want: Ty, dst: Dst) -> E {
        if crate::par::here() < self.low {
            self.deep();
        }
        self.tl.val = NONE;
        let t = self.t();
        match t.kind() {
            k::MINUS => {
                self.p += 1;
                if DR {
                    (self.d.ext, self.d.under) = (false, false);
                }
                let tk = self.p;
                let lit = self.under_minus(tk);
                let hint = if self.untold_operand(tk) { Ty::NONE } else { want };
                let e = self.unary::<DR>(hint, ND);
                let e = if self.sh(e.ty()) == t::NEVER {
                    self.coerce(e, want)
                } else {
                    e
                };
                self.as_wanted(e.ty(), want);
                self.st = tk - 1;
                if self.is_var(e.ty()) && !self.learn(e.ty()) {
                    if self.of_never(tk) {
                        return Self::never();
                    }
                    if self.told_late(e.ty(), tk) {
                        return self.over_un(La::NEG, e);
                    }
                }
                if self.on() && !self.prim(e.ty()) {
                    return self.over_un(La::NEG, e);
                }
                self.need_num(e.ty(), true);
                self.negs.push((e.ty(), tk));
                if self.tl_on {
                    self.tl_made(e.ty());
                }
                if self.wide(e.ty()) {
                    let e = self.rv(e);
                    return self.wneg(e, lit);
                }
                let a = self.s(e);
                if let Some(v) = self.b.cval(a) {
                    if is_float(self.sh(e.ty())) {
                        let v = self.fneg(e.ty(), v);
                        return E::new(e.ty(), S(self.imm(v)));
                    }
                    // The literal 2^(n-1) is only legal under a minus sign, so fold without a range check there.
                    let kd = self.kind(e.ty());
                    if self.g.tok(tk).kind() == k::INT
                        || self.g.tok(tk).kind() == k::INTBIG
                        || kd != 0 && v != wrap(1 << 63 >> (64 - (8 << (kd & 3))), kd)
                    {
                        return E::new(e.ty(), S(self.imm(v.wrapping_neg())));
                    }
                    if self.cmode && kd == 0 {
                        return E::new(e.ty(), S(self.imm(-v)));
                    }
                    if !self.cmode {
                        self.doubt(op::SUB, e.ty(), 0, v);
                    }
                }
                if self.sh(e.ty()) == t::F16 {
                    return E::new(t::F16, S(self.half_neg(a)));
                }
                if (rk(a) == LOC || e.ty().is_local()) && !self.cmode {
                    let z = self.imm(0);
                    self.may_fail(op::SUB, e.ty(), z, a);
                }
                let v = self.e1(op::NEG, e.ty(), a, 0);
                self.tell(pn::OP);
                E::new(e.ty(), S(v))
            }
            k::BANG => {
                self.p += 1;
                if DR {
                    (self.d.ext, self.d.under) = (false, false);
                }
                let tk = self.p;
                let hint = if self.untold_operand(tk) { Ty::NONE } else { want };
                let e = self.unary::<DR>(hint, ND);
                let e = self.pre(e);
                self.as_wanted(e.ty(), want);
                if self.tl_on {
                    self.tl.not(self.p);
                }
                if self.sh(e.ty()) == t::NEVER {
                    return e;
                }
                if self.tl_on && !(self.on() && !self.prim(e.ty())) {
                    self.tl_made(e.ty());
                }
                if self.sh(e.ty()) == t::BOOL {
                    let J(c, l) = self.boolv(e) else { unreachable!() };
                    let (t, f) = self.jl[l as usize];
                    let c = self.not(c);
                    return E::new(t::BOOL, if l == 0 { S(c) } else { self.pend(c, f, t) });
                }
                if self.is_var(e.ty()) && !self.learn(e.ty()) {
                    if self.of_never(tk) {
                        return Self::never();
                    }
                    if self.told_late(e.ty(), tk) {
                        return self.over_un(La::NOT, e);
                    }
                }
                if self.on() && !self.prim(e.ty()) {
                    return self.over_un(La::NOT, e);
                }
                self.need_num(e.ty(), false);
                if self.wide(e.ty()) {
                    return self.wnot(e);
                }
                let a = self.s(e);
                let kd = self.kind(e.ty());
                if let Some(v) = self.b.cval(a) {
                    if kd != 0 {
                        return E::new(e.ty(), S(self.imm(wrap(!v, kd))));
                    }
                }
                E::new(e.ty(), S(self.e1(op::NOT, e.ty(), a, 0)))
            }
            k::STAR => {
                let tk0 = self.p;
                let raw = self.rawp == tk0; // before the operand has others
                self.p += 1;
                let lent = matches!(self.g.tok(tk0 - 1).kind(), k::AND | k::ANDAND);
                self.lent_star = if lent { self.p } else { 0 };
                let under = DR && self.d.under;
                if DR {
                    self.d.ext = false;
                }
                let e = self.unary::<DR>(Ty::NONE, ND);
                let promoted = std::mem::take(&mut self.lent_star) == NONE;
                if self.p == tk0 + 2 || !self.is_place(e) {
                    self.begin(e);
                }
                if self.uasg == self.p {
                    self.risky(UREAD, tk0);
                }
                let mut ty = self.sh(e.ty());
                if mods(ty) == 0 && self.learn(ty) {
                    ty = self.sh(ty);
                }
                if mods(ty) == 0 {
                    self.ufld.0 = 0;
                    if DR {
                        self.d.extm = under;
                    }
                    if promoted || lent && self.tl_on && self.lasting_const(tk0 + 1, ty) {
                        self.lent_star = NONE;
                    }
                    self.st = tk0;
                    let e = self.over_deref(e);
                    self.lent_star = 0;
                    if DR {
                        self.d.extm = false;
                    }
                    if let Some(e) = e {
                        return e;
                    }
                    if self.is_var(ty) && !matches!(self.lk(ty), Lt::IntVar | Lt::FloatVar) {
                        self.untold_of(tk0 + 1, self.p - 1);
                    }
                    let m = format!("type `{}` cannot be dereferenced", self.tn(ty));
                    fail(tk0, m);
                }
                if self.der(ty).0 > MUTREF && !raw {
                    if !self.uns {
                        self.risky("dereference of raw pointer", tk0);
                        self.note_risk(tk0, fallen::Kind::Deref, self.der(ty).1);
                    }
                    self.starred(tk0, ty);
                    if let S(r) = e.v() {
                        if self.b.cval(r) == Some(0) {
                            let t = self.der(ty).1;
                            self.deref_null(tk0, t);
                        }
                    }
                }
                let raw = self.ub && self.der(ty).0 > MUTREF;
                if self.tl_on && self.tl.pend.is_none() {
                    self.tl.temp(tk0, ty);
                }
                let e = if self.incl && self.der(ty).0 > MUTREF {
                    self.raw_value(e)
                } else {
                    e
                };
                let e = self.deref(e);
                if raw {
                    self.note_raw(e, tk0)
                } else {
                    e
                }
            }
            k::AND | k::ANDAND => {
                let amp = self.p;
                self.p += 1;
                // `&raw const place`
                let raw = self.t().kind() == k::IDENT
                    && matches!(self.peek(1), x if x == kw(s::CONST) || x == kw(s::MUT))
                    && t == k::AND
                    && self.g.name(self.t().payload()) == "raw";
                if raw {
                    self.p += 1;
                    if self.eat(kw(s::CONST)) {}
                }
                let m = self.eat(kw(s::MUT));
                if raw {
                    self.rawp = self.raw_from(self.p);
                }
                if m {
                    self.mutp = self.p;
                }
                let kd = if m { MUTREF } else { REF };
                let mut iw = Ty::NONE;
                if want != Ty::NONE {
                    let w = self.sh(want);
                    if mods(w) != 0 {
                        let (_, i) = self.der(w);
                        let i = self.sh(i);
                        iw = if t == k::ANDAND {
                            if mods(i) != 0 {
                                self.der(i).1
                            } else {
                                Ty::NONE
                            }
                        } else {
                            i
                        };
                    }
                }
                if !m && !raw && !self.cmode && self.promotable() {
                    if t == k::ANDAND && !self.unsure {
                        self.p -= 1;
                        return self.promoted2(want);
                    }
                    let q = self.p;
                    if self.tl_on {
                        // The value that was read before is not what is lent.
                        self.tl.flush();
                        self.tl.val = NONE;
                    }
                    let e = self.promoted(iw);
                    let e = if iw != Ty::NONE && self.g.tok(q).kind() == k::LC {
                        self.block_tail(iw, e)
                    } else {
                        e
                    };
                    // What is promoted is no loan of a place that ends.
                    let n = self.tl.here();
                    if self.tl_on {
                        self.tl.lent(trail::K::Ref, amp);
                    }
                    let r = E::new(self.ptr_to(self.sh(e.ty()), REF), self.addr_of(e));
                    if self.tl_on {
                        self.tl.point(n, amp, r.ty());
                    }
                    if t != k::ANDAND {
                        return r;
                    }
                    let v = self.addr_of(r);
                    let r = E::new(self.ptr_to(r.ty(), REF), v);
                    if self.tl_on {
                        // The inner pointer is promoted, too: this one leads to no place that ends.
                        self.tl.flush();
                        let n = self.tl.root(trail::El::Temp, r.ty());
                        self.tl.made(n, amp);
                    }
                    return r;
                }
                let ext = DR && (self.d.ext || self.d.under);
                if DR {
                    self.d.under = ext;
                }
                let q = self.p;
                let e = self.unary::<DR>(iw, ND);
                let e = if iw != Ty::NONE
                    && !raw
                    && matches!(self.g.tok(q), t if t.kind() == k::LC || t == kw(s::MATCH) || t == kw(s::IF)
                        || t == kw(s::UNSAFE))
                    || iw != Ty::NONE && !raw && self.g.tok(self.p - 1) == kw(s::AWAIT)
                {
                    self.block_tail(iw, e)
                } else {
                    e
                };
                let e = if self.sh(e.ty()) == t::NEVER && self.yields(q) {
                    let v = self.newvar(false);
                    self.coerce(e, v)
                } else {
                    e
                };
                let n = if self.tl_on && !raw {
                    self.tl_placed(e.ty())
                } else {
                    NONE
                };
                let place = self.tl.pend.filter(|_| raw).map(|p| p.node);
                if self.tl_on {
                    self.tl_val(e);
                    if self.sh(e.ty()) == t::NEVER {
                        self.tl_ends(t::NEVER);
                    }
                    self.tl.lent(
                        if m {
                            trail::K::Mut
                        } else if raw {
                            trail::K::Look
                        } else {
                            trail::K::Ref
                        },
                        amp,
                    );
                }
                if DR {
                    self.d.extm = ext;
                }
                if raw && !self.raw_place(q) {
                    fail(q, "cannot take address of a temporary");
                }
                let e = if m && self.on() { self.own(e) } else { e };
                if self.pk && !raw {
                    self.aligned(e);
                }
                // A place that is lent is not read.
                if self.cmode && self.g.tok(self.p - 2) == k::DOT {
                    if let Some(i) = self.b.insts.last_mut().filter(|i| i.op == op::TRAP && i.x == 2) {
                        *i = Inst { op: op::NOP, uses: 0, x: 0, ty: t::UNIT, a: 0, b: 0 };
                    }
                }
                if self.cmode
                    && (m || {
                        let t = self.sh(e.ty());
                        t.is_local() || self.g.cells(t)
                    })
                {
                    self.cmut = true;
                }
                if raw && !self.is_place(e) && e.v() != Unit && self.sh(e.ty()) != t::NEVER {
                    self.p = q;
                    self.err("cannot take address of a temporary");
                }
                let v = if raw { self.addr_of0(e) } else { self.addr_of(e) };
                if DR && self.cmode && !raw && !ext && (m || self.d.unit != self.p) {
                    self.brief(e, v, m);
                }
                let v = if self.cmode && !m && !raw {
                    self.not_written(v, e.ty())
                } else {
                    v
                };
                if DR {
                    self.d.extm = false;
                }
                if self.incl {
                    self.note_ref(v, kd, e.ty());
                }
                if m && self.kctx {
                    if let S(a) = v {
                        let t = self.sh(e.ty());
                        if t.is_local() || self.g.needs_drop(t) {
                            self.lents.push(a);
                        }
                    }
                }
                let mut r = E::new(
                    self.ptr_to(
                        self.sh(e.ty()),
                        if raw {
                            if m {
                                CPTR + 1
                            } else {
                                CPTR
                            }
                        } else {
                            kd
                        },
                    ),
                    v,
                );
                if self.tl_on {
                    match place {
                        Some(place) => self.tl_raw_lent(place, amp, r.ty()),
                        None => self.tl.point(if raw { NONE } else { n }, amp, r.ty()),
                    }
                    if !raw && self.tl.passes(n) && !self.lasting(q, m) {
                        if ext {
                            self.tl.lasts(n)
                        } else {
                            self.tl.passing(n)
                        }
                    }
                }
                if t == k::ANDAND {
                    let v = self.addr_of(r);
                    r = E::new(self.ptr_to(r.ty(), REF), v);
                    if self.tl_on {
                        self.tl_twice(amp, r.ty(), ext);
                    }
                }
                r
            }
            // Half of all operands are variables and small numbers: no expected type or destination matters to the
            // first, and nothing to follow it needs a look ahead. The one keyword that is a variable is `self`:
            // `return` is none, also where there is an `r#return`. A name that came later than `G::nsym` has no place
            // in `scope`: that is only in an expansion, behind `fast`.
            k::IDENT | k::KW
                if self.scope.get(t.payload() as usize).is_some_and(|var| *var != 0)
                    && (t.kind() == k::IDENT || t == kw(s::SELF))
                    && !matches!(self.peek(1), n if n == k::PATH || n.kind() == k::LC && !self.nostruct)
                    && self.p < self.fast =>
            {
                self.p += 1;
                let i = self.scope[t.payload() as usize] - 1;
                if self.tl_on {
                    self.tl_var(self.p - 1, i);
                }
                let x = self.vars[i as usize];
                if DR {
                    self.d.extm = self.d.under;
                    (self.d.ext, self.d.under) = (false, false);
                }
                let e = self.postfix::<DR>(x, want, self.p - 1);
                if DR {
                    self.d.extm = false;
                }
                e
            }
            k::INT if !DR => {
                self.p += 1;
                let next = self.t();
                let ty = self.intty(if next == k::DOT || next == kw(s::AS) {
                    Ty::NONE
                } else {
                    want
                });
                let e = self.int(ty, t.payload() as u128, self.p - 1);
                self.postfix::<DR>(e, Ty::NONE, self.p - 1)
            }
            _ => {
                let st = self.p;
                self.st = st;
                if self.tl_on {
                    self.tl.flush();
                }
                // No destination for a number or a pointer: this may be the left side of an operator that makes one of
                // a struct.
                let whole = want;
                let (want, dst) = if dst.p != NOREF || want != Ty::NONE {
                    if self.reshaped(want) || self.lone() {
                        (Ty::NONE, ND)
                    } else if dst.p != NOREF && want != Ty::NONE && self.prim(want) {
                        (want, ND)
                    } else {
                        (want, dst)
                    }
                } else {
                    (want, dst)
                };
                if !DR {
                    let e = self.primary(want, dst);
                    return self.postfix::<DR>(e, whole, st);
                }
                let (ext, under) = (std::mem::take(&mut self.d.ext), std::mem::take(&mut self.d.under));
                if ext || under {
                    let more = !(ext && self.wrapped_path()) && self.more();
                    let t = self.t().kind();
                    (self.d.ext, self.d.under) = (
                        ext && !more
                            && (matches!(
                                t,
                                k::IDENT | k::PATH | k::LT | k::SHL | k::LP | k::LB | k::LC | k::MACID | k::NTO
                            ) || t == k::ODD
                                || t == k::LIFE && self.peek(2).kind() == k::LC
                                || t == k::KW
                                    && !matches!(
                                        self.t().payload(),
                                        s::MOVE | s::LOOP | s::WHILE | s::FOR | s::BREAK | s::RETURN | s::CONTINUE
                                    )),
                        under
                            && matches!(t, k::LP | k::MACID | k::NTO)
                            && (!more || t != k::MACID && self.only_fields(self.p + self.t().payload() + 1)),
                    );
                    if more {
                        self.d.ext = false;
                    }
                }
                let e = self.primary(want, dst);
                if DR {
                    self.d.extm = under;
                }
                let e = self.postfix::<DR>(e, whole, st);
                if DR {
                    self.d.extm = false;
                }
                e
            }
        }
    }
    /// Is there a name of one token, say `None`, before `.`, `?` or an operator?
    #[inline]
    fn lone(&self) -> bool {
        self.t().kind() == k::IDENT && {
            let u = self.peek(1);
            u == k::DOT || u == odd::QUEST || u < 64 && PREC[u as usize] >= 3
        }
    }
    /// Where the operand at `q` begins if it is in parentheses or an argument of a macro as a whole.
    #[cold]
    #[inline(never)]
    pub(super) fn raw_from(&self, mut q: u32) -> u32 {
        loop {
            let t = self.g.tok(q);
            if !matches!(t.kind(), k::LP | k::NTO) {
                return q;
            }
            let n = self.g.tok(q + t.payload() + 1);
            if matches!(n.kind(), k::DOT | k::LB | k::LP) || n == odd::QUEST {
                return q;
            }
            q += 1;
        }
    }
    /// Is the operand of a `&raw`, from `q` to the cursor, a place that has a name, or something behind a pointer?
    #[cold]
    #[inline(never)]
    fn raw_place(&mut self, mut q: u32) -> bool {
        let (g, mut end) = (self.g, self.p);
        while matches!(g.tok(q).kind(), k::LP | k::NTO) && q + g.tok(q).payload() + 1 == end {
            q += 1;
            end -= 1;
        }
        let after = |q: u32| q + g.tok(q).payload() + 1;
        let mut p = match g.tok(q).kind() {
            k::STAR => return true,
            k::MACID if after(q + 2) == end => return true,
            k::LP | k::NTO | k::LB | k::LC => after(q),
            k::LT | k::SHL => g.skip_angles(q),
            _ => q + 1,
        };
        while g.tok(p) == k::PATH {
            p = match g.tok(p + 1).kind() {
                k::LT | k::SHL => g.skip_angles(p + 1),
                _ => p + 2,
            };
        }
        if g.tok(p).kind() == k::NTC {
            p += 1;
        }
        // What begins with a name: is that one of a variable or static?
        let mut named = false;
        let (at, stop, ns) = (self.p, self.stop, self.nostruct);
        if matches!(g.tok(q).kind(), k::IDENT | k::PATH)
            || matches!(g.tok(q), x if x == kw(s::SELF) || x == kw(s::CRATE) || x == kw(s::SUPER))
        {
            let m = self.mark();
            self.p = q;
            named = match self.path() {
                P::Var(_) => true,
                P::Def(_, v) => dk(v) == d::CONST && g.consts[ConstId::of(v)].kind.is_static(),
                P::Mac => {
                    self.rewind(&m);
                    self.p = at;
                    return true;
                }
                _ => false,
            };
            self.rewind(&m);
        }
        if matches!(g.tok(q).kind(), k::LP | k::NTO) {
            self.p = p - 1;
            named = self.raw_place(q + 1);
            self.p = at;
        }
        if g.tok(q).kind() == k::MACID {
            let (a, b, after) = self.mac_ahead(q);
            (self.p, p) = (b, after);
            named = self.raw_place(a);
            self.p = at;
        }
        // Fields and elements of what comes before the first of them.
        let mut parts = vec![];
        while p < end {
            match g.tok(p).kind() {
                k::DOT
                    if matches!(g.tok(p + 1).kind(), k::INT | k::FLOAT)
                        || g.tok(p + 1).kind() == k::IDENT && !matches!(g.tok(p + 2).kind(), k::LP | k::PATH) =>
                {
                    parts.push(p);
                    p += 2;
                }
                k::LB => {
                    parts.push(p);
                    p = after(p);
                }
                _ => {
                    parts.clear();
                    named = false;
                    p = match g.tok(p).kind() {
                        k::DOT => {
                            p += 2;
                            if g.tok(p) == k::PATH {
                                p = g.skip_angles(p + 1);
                            }
                            if g.tok(p).kind() == k::LP {
                                after(p)
                            } else {
                                p
                            }
                        }
                        k::LP | k::LC => after(p),
                        _ if g.tok(p) == odd::QUEST => p + 1,
                        _ => {
                            self.p = at;
                            return false;
                        }
                    };
                }
            }
        }
        let ok = named
            || parts.iter().any(|&x| {
                let m = self.mark();
                (self.p, self.stop) = (q, x);
                let b = if self.dr {
                    self.unary::<true>(Ty::NONE, ND)
                } else {
                    self.unary::<false>(Ty::NONE, ND)
                };
                let t = self.sh(b.ty());
                self.rewind(&m);
                mods(t) != 0
                    || self.on()
                        && self.has_lang(La::DEREF, t)
                        && !(g.tok(x).kind() == k::LB && self.has_lang(La::INDEX, t))
            });
        (self.p, self.stop, self.nostruct) = (at, stop, ns);
        ok
    }
    /// Does a postfix operator follow the primary at the cursor?
    fn more(&self) -> bool {
        let q = if matches!(self.t().kind(), k::LP | k::LB | k::LC | k::NTO) {
            self.p + self.t().payload() + 1
        } else if self.is_blocklike(self.p) {
            self.stmt_end(self.p)
        } else {
            return self.reshaped(Ty::NONE);
        };
        // What the end of a block borrows ends with it if an operator takes that.
        let block = self.g.tok(q - 1).kind() == k::RC;
        self.follows(q) || block && PREC[self.g.tok(q) as usize & 63] != 0
    }
    fn follows(&self, q: u32) -> bool {
        let u = self.g.tok(q);
        u == k::DOT || u == odd::QUEST || matches!(u.kind(), k::LB | k::LP)
    }
    /// Is all that comes a call of a path in parentheses, `(Some)(&x)`? That extends what it borrows as `Some(&x)`
    /// does. The path is then next, and `Drops::wraps` behind the parentheses.
    fn wrapped_path(&mut self) -> bool {
        let g = self.g;
        if self.t().kind() != k::LP {
            return false;
        }
        let end = self.p + self.t().payload();
        let call = end + 1;
        if g.tok(call).kind() != k::LP
            || self.follows(call + g.tok(call).payload() + 1)
            || !trail::names_tuple(g, self.p + 1, end)
        {
            return false;
        }
        self.p += 1;
        self.d.wraps = call;
        true
    }
    /// Is there a `ref` in the pattern from `q` to `end` that is for a part of the value itself? One behind an `&` is
    /// for what that leads to.
    pub(super) fn binds_by_ref(&self, mut q: u32, end: u32) -> bool {
        let g = self.g;
        while q < end {
            let t = g.tok(q);
            q += 1;
            if t == kw(s::REF) {
                return true;
            }
            if !matches!(t, k::AND | k::ANDAND) {
                continue;
            }
            while matches!(g.tok(q), k::AND | k::ANDAND) || g.tok(q) == kw(s::MUT) {
                q += 1;
            }
            // A name, a path, and what is in brackets behind it.
            while q < end && matches!(g.tok(q).kind(), k::IDENT | k::KW | k::PATH) {
                q += 1;
            }
            if q < end && matches!(g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO) {
                q += g.tok(q).payload() + 1;
            }
        }
        false
    }
    /// Is there an `&` or a macro in the statement at `q`?
    fn may_borrow(&self, mut q: u32) -> bool {
        // Where the groups end that are open.
        let mut end = q;
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                k::AND | k::ANDAND | k::MACID => return true,
                k::LP | k::LB | k::LC | k::NTO => end = end.max(q + t.payload()),
                k::SEMI if q >= end => return false,
                k::EOF => return false,
                _ => {}
            }
            q += 1;
        }
    }
    /// Is all that follows at `q` fields and indices, up to an operator?
    #[cold]
    fn only_fields(&self, mut q: u32) -> bool {
        loop {
            let t = self.g.tok(q);
            if t.kind() == k::LB {
                q += t.payload() + 1;
                continue;
            }
            if t != k::DOT {
                return t.kind() != k::LP && t != odd::QUEST;
            }
            if !matches!(self.g.tok(q + 1).kind(), k::IDENT | k::INT | k::FLOAT)
                || matches!(self.g.tok(q + 2), k::PATH)
                || self.g.tok(q + 2).kind() == k::LP
            {
                return false;
            }
            q += 2;
        }
    }
    /// The position after the closure whose parameters begin at `q` if it has a return type, so that its body is a
    /// block; else 0.
    #[inline(never)]
    pub(crate) fn past_closure(&self, mut q: u32) -> u32 {
        let g = self.g;
        if g.tok(q) == k::OR {
            q += 1;
            while g.tok(q) != k::OR {
                match g.tok(q).kind() {
                    k::LP | k::LB | k::LC | k::NTO => q += g.tok(q).payload(),
                    k::EOF | k::RP | k::RC => return 0,
                    _ => {}
                }
                q += 1;
            }
        }
        if g.tok(q + 1) != k::ARROW {
            return 0;
        }
        q = g.skip_ty(q + 2);
        if g.tok(q).kind() == k::LC {
            q + g.tok(q).payload() + 1
        } else {
            0
        }
    }
    /// Does what follows the primary at the cursor (`.`, `[`, `as`, or an operator that a `bool` or, if it comes from
    /// an impl, anything else cannot come from) change its type? Then neither the expected type nor the destination of
    /// the whole expression applies to it.
    fn reshaped(&self, want: Ty) -> bool {
        let t = self.t();
        let mut q = self.p;
        match t.kind() {
            k::INT | k::INTBIG | k::FLOAT => return matches!(self.g.tok(q + 1), x if x == kw(s::AS) || x == k::DOT),
            k::LP | k::LB | k::LC | k::NTO => q += t.payload() + 1,
            k::MACID => q += self.peek(2).payload() + 3,
            k::LIFE => q = self.stmt_end(q + 2),
            k::OR | k::OROR => {
                q = self.past_closure(q);
                if q == 0 {
                    return false;
                }
            }
            k::KW
                if matches!(t.payload(), s::MOVE | s::ASYNC | s::STATIC) && {
                    q += 1;
                    if self.g.tok(q) == kw(s::MOVE) {
                        q += 1;
                    }
                    matches!(self.g.tok(q), k::OR | k::OROR)
                } =>
            {
                q = self.past_closure(q);
                if q == 0 {
                    return false;
                }
            }
            k::IDENT | k::KW | k::LT | k::SHL | k::PATH => {
                q = self.p;
                if t.kind() == k::KW && matches!(t.payload(), s::IF | s::MATCH | s::UNSAFE | s::LOOP | s::CONST) {
                    q = self.stmt_end(q);
                } else {
                    q = if t == k::LT || t == k::SHL {
                        self.g.skip_angles(q)
                    } else {
                        q + (t != k::PATH) as u32
                    };
                    let q0 = q;
                    while self.g.tok(q) == k::PATH {
                        if matches!(self.g.tok(q + 1), k::LT | k::SHL) {
                            q = self.g.skip_angles(q + 1);
                        } else {
                            q += 2;
                        }
                    }
                    let u = self.g.tok(q);
                    if u == k::BANG {
                        q += self.g.tok(q + 1).payload() + 2;
                    } else if u.kind() == k::LP || u.kind() == k::LC && !self.nostruct {
                        q += u.payload() + 1;
                    } else if q == q0 {
                        return false;
                    } // else maybe a variant
                }
            }
            _ => return false,
        }
        let u = self.g.tok(q);
        // A block must have the type that is expected of it. Before `>` it may be a constant argument.
        let blk = !matches!(u, k::GT | k::SHR)
            && (t.kind() == k::LC
                || matches!(t, x if x == kw(s::IF) || x == kw(s::MATCH) || x == kw(s::UNSAFE) || x == kw(s::LOOP)));
        u == k::DOT
            || u == odd::QUEST
            || u.kind() == k::LB
            || u.kind() == k::LP
            || u == kw(s::AS)
            || matches!(u, k::DOT2 | k::DOT2EQ) && !self.prim(want)
            || u < 64
                && PREC[u as usize] >= 3
                && (want == t::BOOL || want == Ty::NONE || blk && self.on() || {
                    let w = self.sh(want);
                    w == t::BOOL || self.on() && (!self.prim(w) || self.is_var(w))
                })
    }
    /// `want`: what is expected of the whole; `st`: where it begins.
    fn postfix<const DR: bool>(&mut self, mut e: E, want: Ty, st: u32) -> E {
        let ext = DR && std::mem::take(&mut self.d.extm);
        // A place in brackets goes on with what is in there.
        if matches!(self.t().kind(), k::DOT | k::LB)
            && !(self.is_place(e) && matches!(self.g.tok(self.p - 1).kind(), k::RP | k::NTC))
        {
            self.begin(e);
        }
        // The number was `0.`, with the dot of the next field or method in it.
        let mut dotted = false;
        loop {
            let t = if std::mem::take(&mut dotted) {
                self.p -= 1;
                k::DOT
            } else {
                self.t().kind()
            };
            match t {
                k::DOT => {
                    if self.p == self.stop {
                        return e;
                    }
                    self.p += 1;
                    let t = self.t();
                    self.p += 1;
                    if t.kind() == k::INT {
                        if DR {
                            self.d.extm = ext && self.only_fields(self.p);
                        }
                        e = self.field(e, t.payload(), true);
                        if DR {
                            self.d.extm = false;
                        }
                    } else if t.kind() == k::IDENT {
                        let at = self.p - 1;
                        self.targs.clear();
                        if self.t() == k::PATH && self.at_lt(1) {
                            self.p += 1;
                            let n = self.binds.len();
                            let was = self.tl.pend.take();
                            self.targs = self.targ_list();
                            self.tl.pend = was;
                            if self.binds.len() != n {
                                self.err("associated item constraints are not allowed here");
                            }
                        }
                        if self.t().kind() == k::LP {
                            self.st = at;
                            if want != Ty::NONE {
                                self.expect_call(want);
                            }
                            let from = e.ty();
                            self.tl.recv = st;
                            e = self.method(e, t.payload());
                            self.tl.recv = NONE;
                            self.mwant = Ty::NONE;
                            if self.lnt.is_some() {
                                self.advise_pointer(at, from);
                                self.advise_double(at, from, e.ty());
                            }
                        } else {
                            if DR {
                                self.d.extm = ext && self.only_fields(self.p);
                            }
                            e = self.field(e, t.payload(), false);
                            if DR {
                                self.d.extm = false;
                            }
                        }
                    } else if t.kind() == k::FLOAT {
                        if DR {
                            self.d.extm = ext && self.only_fields(self.p);
                        }
                        (e, dotted) = self.two_fields(e, t.payload());
                        if DR {
                            self.d.extm = false;
                        }
                    } else if t == kw(s::AWAIT) {
                        e = self.suspend(e);
                    } else if t == kw(s::YIELD) {
                        self.g.needs(self.p - 1, crate::mac::YIELDF);
                        e = self.yield_(Some(e));
                    } else {
                        self.p -= 1;
                        self.no_member(e.ty());
                    }
                    if !self.is_place(e) {
                        self.begin(e);
                    }
                }
                k::LB => {
                    if self.p == self.stop {
                        return e;
                    }
                    if DR {
                        self.d.extm = ext && self.only_fields(self.p);
                    }
                    e = self.index(e, st);
                }
                k::LP => {
                    if want != Ty::NONE && !self.at_var() {
                        self.expect_call(want);
                    }
                    e = self.call_val(e);
                    self.mwant = Ty::NONE;
                    self.begin(e);
                }
                k::ODD if self.t() == odd::QUEST && self.on() => {
                    self.p += 1;
                    e = self.question(e);
                    self.begin(e);
                }
                _ => return e,
            }
        }
    }
    /// Is what ends before the cursor just the name of a variable? For rustc the parameters and the result of what that
    /// holds are only related by subtyping, so what is expected of the one tells nothing of the other.
    fn at_var(&self) -> bool {
        let g = self.g;
        let mut q = self.p - 1;
        while g.tok(q).kind() == k::RP {
            q -= 1;
        }
        if g.tok(q).kind() != k::IDENT || matches!(g.tok(q - 1), k::DOT | k::PATH) {
            return false;
        }
        // `(x)`, not `f(x)`.
        let n = self.p - 1 - q;
        n == 0
            || (1..=n).all(|i| g.tok(q - i).kind() == k::LP)
                && !matches!(g.tok(q - n - 1).kind(), k::IDENT | k::RP | k::RB | k::GT | k::BANG)
    }
    /// Is it a place, and not a value?
    #[inline]
    fn is_place(&self, e: E) -> bool {
        match e.v() {
            Var(_) | L(..) => true,
            F(..) => mods(self.sh(e.ty())) == 0,
            _ => false,
        }
    }
    /// See `cut`.
    #[inline]
    fn begin(&mut self, e: E) {
        self.cut = (
            self.pos(),
            match e.v() {
                S(a) | F(a, _) | M(a, _) if rk(a) == LOC => a,
                _ => NOREF,
            },
        );
    }
    /// Has anything come since `t0` that may change what address `r` is loaded from?
    fn stale(&self, mut r: Ref, (cut, var): (u32, Ref), t0: u32) -> bool {
        if rk(r) != TMP || (ri(r) as u32) < cut {
            return r == var && r != NOREF && self.b.locals[ri(r)].last_mod > t0;
        }
        if self.last_side > t0 {
            return true;
        }
        while rk(r) == TMP && ri(r) as u32 >= cut {
            let i = &self.b.insts[ri(r)];
            if !matches!(i.op, op::LOAD | op::PADD | op::FIELD | op::ELEM | op::OR | op::WADD) {
                return false;
            }
            r = i.a;
        }
        rk(r) == LOC && self.b.locals[ri(r)].last_mod > t0
    }
    /// `r` again, with the loads that are part of the place. An index in it was read before.
    #[cold]
    fn again(&mut self, r: Ref, cut: (u32, Ref), t0: u32) -> Ref {
        if r == cut.1 && r != NOREF && self.b.locals[ri(r)].last_mod > t0 {
            self.need_safe = true;
        }
        if rk(r) != TMP || (ri(r) as u32) < cut.0 {
            return r;
        }
        let i = self.b.insts[ri(r)];
        match i.op {
            op::LOAD | op::PADD | op::FIELD | op::ELEM => {
                let a = self.again(i.a, cut, t0);
                if i.op == op::ELEM {
                    self.hz(i.b, ri(r) as u32);
                    self.e2(i.op, i.ty, a, i.b)
                } else {
                    self.e1(i.op, i.ty, a, i.b)
                }
            }
            // A variable that was copied because it changes.
            op::OR | op::WADD if rk(i.a) == LOC && i.b == self.imm(0) => self.e2(i.op, i.ty, i.a, i.b),
            _ => r,
        }
    }
    /// The method call with the arguments at the cursor is told what is expected of it, unless something follows that
    /// makes another type of it.
    #[inline]
    fn expect_call(&mut self, want: Ty) {
        let u = self.g.tok(self.p + self.t().payload() + 1);
        if !(matches!(u.kind(), k::DOT | k::LB | k::LP | k::DOT2 | k::DOT2EQ)
            || u == odd::QUEST
            || u == kw(s::AS)
            || u < 64 && PREC[u as usize] >= 3)
        {
            self.mwant = want;
        }
    }
    /// Place of component `i` of a tuple-like whose layout may not be known yet.
    fn sub(&mut self, p: Ref, off: u32, agg: Ty, i: u32, ty: Ty) -> E {
        let e = self.sub1(p, off, agg, i, ty);
        if self.pk {
            if let L(q, o) = e.v() {
                self.in_packed((p, off), agg, (q, o), ty);
            }
        }
        if self.dr {
            let L(q, o) = e.v() else { unreachable!() };
            self.note_field((p, off), agg, i, ty, (q, o));
        }
        e
    }
    #[inline]
    fn sub1(&mut self, p: Ref, off: u32, agg: Ty, i: u32, ty: Ty) -> E {
        let n = self.norm(agg, false);
        if self.conc(n) && matches!(self.g.itself(n), Some(Tk::Tuple(..))) {
            return E::new(ty, L(p, off + self.g.field_off(n, i) as u32));
        }
        let q = self.addr(p, off);
        E::new(ty, L(self.e1(op::FIELD, agg, q, i), 0))
    }
    /// Where `e` is, and the metadata of a place without a size, or `NOREF`.
    #[inline]
    fn base(&mut self, e: E) -> ((Ref, u32), Ref) {
        if let F(a, m) = e.v() {
            ((a, 0), m)
        } else {
            (self.place(e), NOREF)
        }
    }
    /// The place of a field of type `ty` at `p + o`, of a value with metadata `m`, which is that of its last field.
    #[inline]
    fn part_v(&mut self, of: Ty, ty: Ty, p: Ref, o: u32, m: Ref) -> V {
        if self.foreign && (self.lacking(ty) || self.may_lack(ty)) {
            self.thin_v(of);
        }
        if m != NOREF {
            return self.end_v(of, ty, p, o, m);
        }
        L(p, o)
    }
    /// May the last field, of type `ty`, have no size in some instance? Pointers to extern types are thin, so that this
    /// need not be a second body.
    #[cold]
    fn may_lack(&mut self, ty: Ty) -> bool {
        let old = self.openp;
        if let Some(f) = self.cur.filter(|_| !self.wide) {
            self.openp = self.relaxed_of(f);
        }
        let r = self.open_base(self.sh(ty));
        self.openp = old;
        r
    }
    /// The last field of a value of type `of` is wanted, which has no size: if it ends in an extern type its place
    /// cannot be told.
    #[cold]
    fn thin_v(&mut self, of: Ty) {
        let of = self.norm(of, false);
        let open = !self.conc(of);
        // The library has none.
        let mut end = if open {
            of
        } else {
            self.g.thin_end(of).unwrap_or(Ty::NONE)
        };
        if open {
            for _ in 0..200 {
                if mods(end) != 0 || end.is_local() || end.is_prim() {
                    break;
                }
                let t = self.g.tail_type(end);
                if t == t::UNIT {
                    break;
                }
                end = t;
            }
        }
        if crate::inside() || end == Ty::NONE || open && self.kctx {
            return;
        }
        if self.cmode || self.kctx {
            self.err(crate::ceval::NO_OFFSET);
        }
        let Some(f) = self.g.core_fn_at("intrinsics_", "no_offset") else {
            self.err("unsupported: the place of an extern type in a struct without the core of Rust")
        };
        let ok = self.label();
        if open {
            let c = self.raw(op::SIZEOF, 0, of, intr::THIN as u32, 0);
            self.br(false, c, ok);
        }
        let (gv, base) = (self.ltl.len() as u32, self.args.len());
        self.ltl.push(end);
        self.call_end(f, base, ND, gv, t::UNIT);
        self.bind(ok);
    }
    #[cold]
    fn end_v(&mut self, of: Ty, ty: Ty, p: Ref, o: u32, m: Ref) -> V {
        let t = self.sh(ty);
        if mods(t) == 0 && (self.unsized_(t) || self.wide && self.open_base(t)) {
            let a = self.addr(p, o);
            let pack = if self.pk {
                self.adt_of(of)
                    .map_or(u8::MAX, |a| self.g.field_align(u8::MAX, self.g.adts[a].repr))
            } else {
                u8::MAX
            };
            let a = self.end_at(t, pack, a, m);
            F(a, m)
        } else {
            L(p, o)
        }
    }
    fn place(&mut self, e: E) -> (Ref, u32) {
        match e.v() {
            M(..) if self.dr && self.nd(e.ty()) => {
                let e = self.own_temp(e, true);
                self.place(e)
            }
            L(p, o) | M(p, o) => (p, o),
            _ => match self.addr_of(e) {
                S(p) => (p, 0),
                _ => self.err("not a sized place"),
            },
        }
    }
    /// `e.0.1`, where `0.1` is one token. In `e.0. x` that is `0.`: is it, so that more must follow?
    #[cold]
    fn two_fields(&mut self, mut e: E, sym: u32) -> (E, bool) {
        let text = self.g.tok_text(tok(k::FLOAT, sym));
        let numbers = text.strip_suffix('.').unwrap_or(&text);
        for i in numbers.split('.') {
            let Ok(n) = i.parse() else {
                self.p -= 1;
                self.err("unexpected token after `.`")
            };
            if i != format!("{n}") {
                self.p -= 1;
                self.err("no such field");
            }
            e = self.field(e, n, true);
        }
        (e, numbers.len() < text.len())
    }
    fn field(&mut self, e: E, name: u32, idx: bool) -> E {
        if self.tl_on && self.tl.pend.is_none() && mods(self.sh(e.ty())) != 0 {
            self.tl.temp(self.p, e.ty());
        }
        let given = e;
        let was = e.ty();
        let e = self.autoderef(e);
        if e.ty() != was {
            self.behind = self.p;
        }
        let ty = e.ty();
        if mods(ty) == 0 {
            if let Some(a) = self.adt_of(ty) {
                if self.g.ready.peek() < 3 {
                    self.g.early(a);
                }
                let a = self.g.adts[a];
                if idx == (a.kind == Form::Tuple) && !a.is_enum() {
                    let i = if idx {
                        if name < a.nfields {
                            name
                        } else {
                            a.nfields
                        }
                    } else {
                        self.g
                            .fields
                            .slice(a.fields as usize, a.nfields as usize)
                            .iter()
                            .position(|f| f.name == name)
                            .map_or(a.nfields, |x| x as u32)
                    };
                    if i < a.nfields {
                        let f = &self.g.fields[(a.fields + i) as usize];
                        // One that is private does not hide those behind `Deref`.
                        if !self.g.open(f.vis) && f.vis != self.module && !self.g.sees(f.vis & !LEAK, self.module) {
                            if let Some(x) = self.over_deref(e) {
                                self.behind = self.p;
                                if self.base_of.0 != self.p {
                                    self.base_of = (self.p, given);
                                }
                                return self.field(x, name, idx);
                            }
                        }
                        self.see_field(f, self.p - 1);
                        if self.lnt.is_some() {
                            self.saw_field(a.tok);
                        }
                        if a.repr & crate::attr::UNION != 0 {
                            if self.tl_on {
                                let fty = self.tl_type(ty, a.fields + i);
                                self.tl_field(ty, a.fields + i, fty);
                            }
                            let (p, o) = self.place(e);
                            return self.union_field(ty, p, o, a.fields + i);
                        }
                        let ((p, o), m) = self.base(e);
                        let of = ty;
                        let (ty, p, o) = self.fplace(ty, p, o, a.fields + i);
                        let v = self.part_v(of, ty, p, o, m);
                        if self.tl_on {
                            self.tl_field(of, a.fields + i, ty);
                        }
                        return E::new(ty, v);
                    }
                }
            }
            if idx {
                if let Lt::Tuple(s) = self.lk(ty) {
                    if name < s.len() {
                        if self.lnt.is_some() {
                            self.saw_field(NONE);
                        }
                        let et = self.telem(s, name);
                        if self.tl_on {
                            self.tl_field(ty, trail::PART | name, et);
                        }
                        let ((p, o), m) = self.base(e);
                        let r = self.sub(p, o, ty, name, et);
                        if let (true, L(p, o)) = (m != NOREF, r.v()) {
                            let v = self.part_v(ty, et, p, o, m);
                            return E::new(et, v);
                        }
                        return r;
                    }
                }
            }
        }
        if self.learn(ty) {
            return self.field(e, name, idx);
        }
        self.st = self.p - 1;
        if let Some(x) = self.over_deref(e) {
            self.behind = self.p;
            if self.base_of.0 != self.p {
                self.base_of = (self.p, given);
            }
            return self.field(x, name, idx);
        }
        let given = if self.base_of.0 == self.p {
            self.base_of.1
        } else {
            given
        };
        self.p -= 1;
        self.untold(ty, self.p);
        self.no_such_part(given, ty, name, idx)
    }
    /// In a constant: a value of type `ty` is made of something else. If there are none, that is an error as it runs.
    #[cold]
    pub(super) fn never_read(&mut self, ty: Ty) {
        let ty = self.sh(ty);
        if !self.dead && !self.of_lib() && self.conc(ty) && mods(ty) == 0 && self.g.lx(ty).un {
            self.raw(op::TRAP, 2, t::UNIT, 0, 0);
        }
    }
    /// Field `fi` of the union of type `ty` at `p + off`. To read it is unsafe, not to assign to it or to a field of
    /// it, nor to take its raw address.
    #[cold]
    fn union_field(&mut self, ty: Ty, p: Ref, off: u32, fi: u32) -> E {
        let tk = self.p - 1;
        // A closure takes all of it.
        let (p, off) = if self.incl {
            self.note_all(p, off, ty);
            (self.addr(p, off), 0)
        } else {
            (p, off)
        };
        let (ty, p, o) = self.fplace(ty, p, off, fi);
        let mut e = E::new(ty, L(p, o));
        // Only what is written, or a variable, counts as the union itself, not what a reference or box leads to.
        let direct = self.behind != tk + 1;
        self.ufld.0 = if direct { self.p } else { 0 };
        if self.cmode && !matches!(self.t(), k::EQ | k::DOT) {
            self.never_read(ty);
        }
        if self.uns {
            return e;
        }
        self.note_risk(tk, fallen::Kind::Union, ty);
        self.see_field(&self.g.fields[fi as usize], tk);
        let g = self.g;
        let raw = self.rawp < self.p
            && (self.rawp..self.p)
                .all(|q| matches!(g.tok(q).kind(), k::IDENT | k::DOT | k::INT) || g.tok(q) == kw(s::SELF));
        let mut q = self.p;
        loop {
            match g.tok(q).kind() {
                k::DOT
                    if matches!(g.tok(q + 1).kind(), k::IDENT | k::INT)
                        && g.tok(q + 2).kind() != k::LP
                        && g.tok(q + 2) != k::PATH =>
                {
                    q += 2
                }
                _ => break,
            }
        }
        if if raw {
            matches!(g.tok(q).kind(), k::DOT | k::LB)
        } else {
            g.tok(q) != k::EQ
        } {
            self.risky(UREAD, tk);
        }
        while self.p < q {
            let (t, name) = (self.sh(e.ty()), g.tok(self.p + 1).payload());
            if mods(t) != 0 {
                self.risky(UREAD, tk);
            }
            // Not a field behind a `Deref`.
            let has = match self.adt_of(t) {
                Some(a) => {
                    let a = g.adts[a];
                    a.kind == Form::Tuple && name < a.nfields
                        || a.kind == Form::Named
                            && g.fields
                                .slice(a.fields as usize, a.nfields as usize)
                                .iter()
                                .any(|f| f.name == name)
                }
                None => true,
            };
            if !has {
                self.risky(UREAD, tk);
            }
            let idx = g.tok(self.p + 1).kind() == k::INT;
            self.p += 2;
            e = self.field(e, name, idx);
        }
        self.ufld.0 = if direct { q } else { 0 };
        if !raw {
            self.uasg = q;
        }
        e
    }
    #[inline]
    fn index(&mut self, e: E, st: u32) -> E {
        if self.tl_on {
            return self.index_said(e, st);
        }
        self.index0(e, st)
    }
    #[cold]
    #[inline(never)]
    fn index_said(&mut self, e: E, st: u32) -> E {
        let p = self.tl.pend.take();
        let n = self.tl.l.len();
        let lb = self.p;
        // A value without a place, which the index is read behind.
        let val = (self.tl.val, self.tl.val_tk);
        let ext = self.d.extm;
        let r = self.index0(e, st);
        self.tl_index((p, val), ext, e.ty(), r.ty(), n, lb);
        r
    }
    fn index0(&mut self, e: E, st: u32) -> E {
        let lb = self.p;
        let mut e = self.autoderef(e);
        if self.learn(e.ty()) {
            e = self.autoderef(e);
        }
        let ty = e.ty();
        let end = self.p + self.t().payload();
        self.p += 1;
        let ns = std::mem::replace(&mut self.nostruct, false);
        let (el, len) = match if mods(ty) == 0 { self.lk(ty) } else { Lt::Var } {
            Lt::Array(el, n) => (el, Some(n)),
            Lt::Slice(el) => (el, None),
            _ if self.on() => {
                self.p -= 1;
                self.nostruct = ns;
                let e = self.over_index(e, lb);
                self.begin(e);
                return e;
            }
            Lt::Var => self.untold_of(lb - 1, lb - 1),
            _ => {
                let m = format!("cannot index into a value of type `{}`", self.tn(ty));
                self.err(m)
            }
        };
        if len.is_some() {
            let (p, o) = self.place(e);
            e.set_v(L(p, o));
            if self.incl {
                self.note_all(p, o, ty);
                let a = self.addr(p, o);
                e.set_v(L(a, 0));
            }
        }
        if self.telling {
            self.results.push((lb, ty));
        }
        let (t0, cut) = (self.pos(), self.cut);
        self.d.extm = false;
        let parts = |s: &mut Self, v: V| match (v, len) {
            (L(p, o), Some(n)) => {
                let l = s.len_val(n);
                (p, o, l)
            }
            (F(p, l), _) => (p, 0, l),
            _ => {
                let z = s.imm(0);
                (z, 0, z)
            }
        };
        // Range index?
        let from = if self.macs { self.range_in() } else { vec![] };
        let (end0, end) = (end, from.last().map_or(end, |x| x.1));
        let mut lo = None;
        if !matches!(self.t(), k::DOT2 | k::DOT2EQ) {
            let w = if self.t().kind() == k::LP && self.has_comma(self.p + 1, self.p + self.t().payload()) {
                Ty::NONE
            } else {
                t::USIZE
            };
            let i = self.binary(1, w, ND);
            if self.on() && !self.prim(i.ty()) && self.sh(i.ty()) != t::NEVER {
                let i = self.rv(i);
                self.hzv(e.v(), t0);
                let (p, off, ln) = parts(self, e.v());
                let p = self.addr(p, off);
                self.nostruct = ns;
                self.range_out(from);
                if self.p != end0 {
                    self.err("expected `]`");
                }
                self.p += 1;
                let st = self.mkslice(el);
                self.st = lb;
                let e = self.index_by(E::new(st, F(p, ln)), i);
                self.begin(e);
                return e;
            }
            let given = self.sh(i.ty());
            if !given.is_local() && given != t::USIZE && self.prim(given) && given != t::NEVER {
                self.wrong_index(ty, given, lb + 1);
            }
            let i = self.coerce(i, t::USIZE);
            lo = Some(self.s(i));
        }
        let r = if self.t() == k::DOT2 || self.t() == k::DOT2EQ {
            self.gated("cannot call non-const operator");
            let incl = self.t() == k::DOT2EQ;
            self.p += 1;
            let t1 = self.pos();
            let mut hi = None;
            if self.p < end {
                let i = self.expr(t::USIZE, ND);
                let i = self.coerce(i, t::USIZE);
                hi = Some(self.s(i));
            }
            if let Some(l) = lo {
                self.hz(l, t1);
            }
            self.hzv(e.v(), t0);
            let (p, off, ln) = parts(self, e.v());
            let base = self.addr(p, off);
            let mut h = hi.unwrap_or(ln);
            self.st = lb;
            if hi.is_some() {
                self.chk(if incl { op::CHKIDX } else { op::CHKLE }, h, ln, pn::END);
            }
            if incl {
                let one = self.imm(1);
                h = self.bin(op::WADD, t::USIZE, h, one);
            }
            let mut v = (base, h);
            if let Some(l) = lo {
                self.chk(op::CHKLE, l, h, if hi.is_some() { pn::ORDER } else { pn::START });
                v.1 = self.bin(op::WSUB, t::USIZE, h, l);
                v.0 = self.e2(op::ELEM, el, base, l);
            }
            let e = E::new(self.mkslice(el), F(v.0, v.1));
            self.begin(e);
            e
        } else {
            let i = lo.unwrap();
            // The index comes first, then what lies between the variable and the element.
            if self.pos() > t0 {
                match e.v() {
                    L(p, o) if self.stale(p, cut, t0) => {
                        let p = self.again(p, cut, t0);
                        e.set_v(L(p, o));
                    }
                    F(p, l) if self.stale(p, cut, t0) => {
                        let (p, l) = (self.again(p, cut, t0), self.again(l, cut, t0));
                        e.set_v(F(p, l));
                    }
                    _ => {}
                }
            }
            self.cut = cut;
            let (p, off, ln) = parts(self, e.v());
            self.st = st;
            self.chk(op::CHKIDX, i, ln, pn::INDEX);
            let ne = self.norm(el, false);
            let (p, o) = match self.b.cval(i) {
                Some(c) if self.conc(ne) => {
                    let o = (c as u64).wrapping_mul(self.g.layout(ne).size as u64);
                    if o < 1 << 30 {
                        (p, off + o as u32)
                    } else {
                        (self.e2(op::ELEM, ne, p, i), off)
                    }
                }
                _ => (self.e2(op::ELEM, ne, p, i), off),
            };
            self.d.el = (p, o, ne);
            E::new(el, L(p, o))
        };
        self.nostruct = ns;
        self.range_out(from);
        if self.p != end0 {
            self.err("expected `]`");
        }
        self.p += 1;
        r
    }
    fn chk(&mut self, o: u8, a: Ref, b: Ref, kind: u32) {
        if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
            if (x as u64) < y as u64 || o == op::CHKLE && x == y {
                return;
            }
            if kind == pn::INDEX && !self.cmode {
                self.doubt(o, t::USIZE, x, y);
            }
        } else if kind == pn::INDEX && !self.cmode {
            self.may_miss(a, b);
        }
        self.e2(o, t::USIZE, a, b);
        self.tell(kind);
    }
    fn group_skip(&mut self) -> u32 {
        self.p += self.t().payload() + 1;
        self.p
    }

    /// Reads attributes in front of an element of a list, and skips it if they cut it out, and so on.
    #[cold]
    #[inline(never)]
    pub(crate) fn elem(&mut self) {
        while self.t() == k::HASH {
            let (q, r) = crate::collect::attrs(self.g, self.p);
            self.p = q;
            if matches!(self.t().kind(), k::RP | k::RB | k::RC | k::COMMA) {
                self.err("expected something after this attribute");
            }
            if r & crate::collect::OFF == 0 {
                return;
            }
            loop {
                // The parameters of a closure may have commas between them.
                if self.t() == k::OR
                    && (self.p == q
                        || !matches!(
                            self.g.tok(self.p - 1).kind(),
                            k::IDENT | k::INT..=k::BSTR | k::RP | k::RB | k::RC | k::NTC
                        ) && self.g.tok(self.p - 1) != kw(s::SELF))
                {
                    self.p += 1;
                    while !matches!(self.t().kind(), k::OR | k::EOF) {
                        self.p += if matches!(self.t().kind(), k::LP | k::LB | k::LC | k::NTO) {
                            self.t().payload()
                        } else {
                            0
                        } + 1;
                    }
                }
                match self.t().kind() {
                    k::RP | k::RB | k::RC | k::EOF => return self.g.cut_elem(q, self.p),
                    k::COMMA => {
                        self.p += 1;
                        break;
                    }
                    k::LP | k::LB | k::LC | k::NTO => self.p += self.t().payload() + 1,
                    k::PATH if self.at_lt(1) => self.p = self.g.skip_angles(self.p + 1),
                    _ => self.p += 1,
                }
            }
            self.g.cut_elem(q, self.p);
        }
    }

    /// The same for a parameter with its type, in a list that ends at `end`.
    #[cold]
    #[inline(never)]
    fn param_attrs(&mut self, end: u32) {
        let (q, r) = crate::collect::attrs(self.g, self.p);
        if matches!(self.g.tok(q).kind(), k::RP | k::COMMA) {
            fail(q, "expected something after this attribute");
        }
        if self.g.own(self.p) {
            crate::attr::of_param(self.g, self.p);
        }
        self.p = if r & crate::collect::OFF == 0 {
            q
        } else {
            self.g.skip_field(q, end)
        };
    }

    // ---- calls
    /// Evaluates one argument for a parameter of type `pt`, queueing its registers.
    /// `h`: where in `hints` those for this call begin.
    fn arg(&mut self, pt: Ty, h: usize) {
        // Taken whatever the type: what stayed would be read as that of a later call, perhaps in another body.
        let callee = self.tl.callee.take();
        if self.is_var(pt) {
            let w = self.hint(pt, h);
            let w = if w == Ty::NONE && self.has_clo() { pt } else { w };
            let e = self.expr(w, ND);
            // A number whose type is open is of the expected one.
            if w.is_prim() && e.ty().is_local() {
                let t = self.sh(e.ty());
                if t.is_local()
                    && mods(t) == 0
                    && matches!((self.lk_any(t), self.kind(w) != 0), (Lt::IntVar, true) | (Lt::Var, _))
                {
                    self.hinted += 1;
                    self.unify(t, w);
                }
            }
            if let Some((f, gv)) = callee {
                let of = self.asked_by_callee(f);
                self.told_before_coercion(of, gv, pt, e.ty());
            }
            let e = self.coerce(e, pt);
            let e = self.rv(e);
            if self.sh(e.ty()) == t::NEVER {
                return;
            }
            if self.cls(e.ty()) == Cls::Agg {
                let d = self.memlocal(e.ty());
                self.put(d, e);
                self.push_mem(d.p, e.ty());
            } else {
                self.push_arg(e);
            }
            return;
        }
        if self.unsz && self.sizeless(pt) {
            let e = self.expr(Ty::NONE, ND);
            let e = self.coerce(e, pt);
            return self.push_unsized(e, pt);
        }
        let c = self.cls(pt);
        if c == Cls::Agg {
            let d = self.memlocal(pt);
            let e = self.expr(pt, d);
            let e = self.coerce(e, pt);
            self.put(d, e);
            self.push_mem(d.p, pt);
        } else {
            let e = self.expr(pt, ND);
            if self.hints.len() != h && mods(pt) != 0 {
                self.leads_to(pt, e.ty(), h);
            }
            let e = self.coerce(e, pt);
            let e = self.rv(e);
            self.push_arg(e);
        }
    }
    /// The bounds that a call of fn `f` asks for itself: where they begin and how many. Those of a tuple struct are
    /// asked of its constructor.
    fn asked_by_callee(&self, f: FnId) -> (u32, u32) {
        let f = &self.g.fns[f];
        match self.adt_of(f.self_ty) {
            Some(a) if f.derived() && f.nb == 0 => {
                let a = &self.g.adts[a];
                (a.b0, a.nb)
            }
            _ => (f.b0, f.nb as u32),
        }
    }
    /// A value of type `from` goes where `to` is expected, a variable. What it turns into there may be known from the
    /// bounds `of`, whose types are at `gv`: with `I: Src<B>` and an `I` that has one impl of it, `B` is what that
    /// says, maybe a `&T` that a `&mut T` is made. If it stays open, a `&mut` moves.
    #[inline]
    fn told_before_coercion(&mut self, of: (u32, u32), gv: u32, to: Ty, from: Ty) {
        if of.1 != 0 {
            self.told_before_coercion1(of, gv, to, from);
        }
    }
    #[cold]
    #[inline(never)]
    fn told_before_coercion1(&mut self, (b0, nb): (u32, u32), gv: u32, to: Ty, from: Ty) {
        let (g, v, from) = (self.g, self.sh(to), self.sh(from));
        // Nothing else is ever made something of another type.
        let turns = match self.lk_any(from) {
            _ if mods(from) != 0 => true,
            Lt::FnDef(..) => true,
            Lt::App(a, ..) => self.g.is_lang(a, La::BOX),
            _ => false,
        };
        if !turns || !self.is_var(v) {
            return;
        }
        for b in g.bounds.slice(b0 as usize, nb as usize) {
            if !b.tr.is_trait() || is_fn_trait(b.tr) || g.traits[b.tr.expect_trait()].np < 2 {
                continue;
            }
            let a = self.inst(b.args, gv);
            let me = self.trself(b.tr.expect_trait(), a);
            if self.is_var(me) || !self.occurs(v, a) {
                continue;
            }
            self.fuel = FUEL;
            if matches!(self.select(b.tr.expect_trait(), a, 0), Pick::Impl(..) | Pick::Env(_)) {
                self.oblige(b.tr, a, Written::before(self.p));
                if !self.is_var(v) {
                    // Both are `&mut`: it is lent on, as where the type was known from the start.
                    let known = self.sh(v);
                    let is_mut = |t: Ty| mods(t) != 0 && self.der(t).0 == MUTREF;
                    if is_mut(known) && is_mut(from) && self.tl.pend.is_some() {
                        self.tl_deref(from);
                        self.tl_relent(true, Ty::NONE);
                    }
                    return;
                }
            }
        }
    }
    /// `take(&mut s)` where a `u8` is expected and `s` is a `&mut u8` or `Box<u8>`: the parameter `&mut T` is a `&mut
    /// u8`, and the argument leads to one.
    #[cold]
    fn leads_to(&mut self, pt: Ty, of: Ty, h: usize) {
        let t = self.der(self.sh(pt)).1;
        let w = if self.is_var(t) { self.hint(t, h) } else { Ty::NONE };
        let of = self.sh(of);
        if w == Ty::NONE || mods(of) == 0 {
            return;
        }
        let (w, mut x) = (self.sh(w), self.sh(self.der(of).1));
        if x == w || self.is_var(x) {
            return;
        }
        loop {
            x = match self.lk_any(x) {
                _ if mods(x) != 0 => {
                    if self.der(x).0 > MUTREF {
                        return;
                    }
                    self.der(x).1
                }
                Lt::App(a, s) if self.g.is_lang(a, La::BOX) => self.telem(s, 0),
                _ => return,
            };
            x = self.sh(x);
            if x == w {
                self.hinted += 1;
                self.unify(t, w);
                return;
            }
        }
    }
    /// The argument for a parameter `&Q` of fn `f`, where `Q` is not known yet. Of a reference to a reference, or to
    /// what has a `Deref`, the bounds tell how often it is followed: `map.get(&key)` with a `key: &K`, if `K:
    /// Borrow<Q>` holds for one type only. Were they asked?
    #[cold]
    #[inline(never)]
    fn arg_ref(&mut self, f: FnId, gv: u32, pt: Ty, h: usize) -> bool {
        let e = self.expr(pt, ND);
        if self.hints.len() != h {
            self.leads_to(pt, e.ty(), h);
        }
        let t = self.sh(e.ty());
        let to = if mods(t) != 0 && self.der(t).0 <= MUTREF {
            let i = self.der(t).1;
            self.sh(i)
        } else {
            t::NEVER
        };
        let asks = !self.is_var(to)
            && to != t::NEVER
            && (mods(to) != 0 && self.der(to).0 <= MUTREF
                || mods(to) == 0
                    && (self.adt_of(to).is_some() && self.has_lang(La::DEREF, to)
                        || matches!(self.lk_any(to), Lt::Array(..))));
        if asks {
            self.oblige_call(f, gv);
            self.rewatch();
            self.poll(false);
        }
        let e = self.coerce(e, pt);
        let e = self.rv(e);
        // Thin or fat by instance: such a pointer is in memory.
        if self.cls(e.ty()) == Cls::Agg {
            let d = self.memlocal(e.ty());
            self.put(d, e);
            self.push_mem(d.p, e.ty());
        } else {
            self.push_arg(e);
        }
        asks
    }
    /// An error about the number of arguments is at what is called: before the `(` that is still open here.
    #[cold]
    pub(super) fn call_err(&self, m: impl Into<String>) -> ! {
        fail(self.before(self.call_open()), m)
    }
    /// The bracket around the cursor.
    fn call_open(&self) -> u32 {
        let mut q = self.p - 1;
        while !matches!(self.g.tok(q).kind(), k::LP | k::LB | k::LC) || q + self.g.tok(q).payload() < self.p {
            q -= 1;
        }
        q
    }
    /// The call around the cursor has another number of arguments than the `n` that its fn has, without `self` of a
    /// method.
    #[cold]
    pub(super) fn arity(&mut self, n: u32) -> ! {
        self.miscalled(self.call_open(), n)
    }
    #[cold]
    pub(super) fn miscalled(&mut self, open: u32, n: u32) -> ! {
        let (mut given, mut q, close) = (0, open + 1, open + self.g.tok(open).payload());
        while q < close {
            given += 1;
            // The commas between the bars of a closure do not count.
            if self.g.tok(q) == kw(s::MOVE) {
                q += 1;
            }
            if self.g.tok(q) == k::OR {
                q = (q + 1..close).find(|q| self.g.tok(*q) == k::OR).unwrap_or(q);
            }
            q = self.comma(q, close) + 1;
        }
        let name = self.callee_from(self.before(open));
        let what = if self.g.tok(self.before(name)) == k::DOT {
            "method"
        } else {
            self.kind_called(name, open)
        };
        let count = |n: u32| {
            if n == 1 {
                "1 argument".to_string()
            } else {
                format!("{n} arguments")
            }
        };
        let msg = format!(
            "this {what} takes {} but {} {} supplied",
            count(n),
            count(given),
            if given == 1 { "was" } else { "were" }
        );
        let of_value = self.g.tok(open - 1).kind() != k::IDENT || self.g.tok(name - 1) != k::DOT && self.is_local(name);
        let e = CompileError::new(name, msg).with_code(if of_value { 57 } else { 61 });
        self.with_arguments(e, open).raise()
    }
    /// The last name of what is called before the cursor, and where its path begins.
    #[cold]
    pub(super) fn called(&self) -> (u32, u32) {
        let g = self.g;
        let close = (self.p - 1..self.p + 2).find(|q| g.tok(*q).kind() == k::RP).unwrap_or(self.p);
        let end = self.before(crate::attr::open_of(g, close));
        let start = self.callee_from(end);
        let mut last = end;
        while last > start && g.tok(last).kind() != k::IDENT
            || g.tok(last + 1) != k::PATH && last != end && last > start
        {
            last -= 1;
        }
        (g.tok(last).payload(), start)
    }
    /// Is the name at `q` that of a variable?
    #[cold]
    fn is_local(&self, q: u32) -> bool {
        self.g.tok(q + 1) != k::PATH
            && self.g.tok(q).kind() == k::IDENT
            && self.scope.get(self.g.tok(q).payload() as usize).is_some_and(|v| *v != 0)
    }
    /// What the path from `start` to the `(` at `open` names: "struct", "enum variant" or "function".
    #[cold]
    fn kind_called(&self, start: u32, open: u32) -> &'static str {
        let g = self.g;
        if g.tok(open - 1).kind() != k::IDENT {
            return "function";
        }
        let name = g.tok(open - 1).payload();
        if start + 1 != open {
            let variant = g
                .all(&g.variants)
                .any(|i| g.variants[i].name == name && g.variants[i].kind == Form::Tuple);
            return if variant && g.name(name).starts_with(char::is_uppercase) {
                "enum variant"
            } else {
                "function"
            };
        }
        match dk(self.scoped(self.module, name, 1)) {
            d::CTOR => "struct",
            d::VARIANT => "enum variant",
            _ => "function",
        }
    }
    /// Where the path begins that ends at `q`.
    fn callee_from(&self, mut q: u32) -> u32 {
        loop {
            if matches!(self.g.tok(q), k::GT | k::SHR) {
                let mut deep = 0i32;
                let mut p = q;
                loop {
                    match self.g.tok(p).kind() {
                        k::GT => deep += 1,
                        k::SHR => deep += 2,
                        k::LT => deep -= 1,
                        k::SHL => deep -= 2,
                        k::SEMI | k::EOF | k::LC | k::RC => return q,
                        _ => {}
                    }
                    if deep <= 0 {
                        break;
                    }
                    p -= 1;
                }
                q = p;
            }
            if self.g.tok(self.before(q)) != k::PATH || self.g.tok(q - 1) == k::EOF {
                return q;
            }
            let end = self.before(self.before(q));
            if !matches!(self.g.tok(end).kind(), k::IDENT | k::KW | k::GT | k::SHR) {
                return q;
            }
            q = end;
        }
    }
    /// If `fun` has a `#[rustc_splat]`, its arguments from `skip` on. Which parameter is next.
    #[cold]
    #[inline(never)]
    fn splat_args(&mut self, fun: &Func, skip: u32, gv: u32, h: usize) -> u32 {
        let n = self.g.splat(fun, false);
        if n == NONE {
            return skip;
        }
        let lp = self.p - 1;
        for i in skip..fun.params.len() {
            if i == n {
                self.splat(fun, i, gv, h, lp + self.g.tok(lp).payload());
                continue;
            }
            if self.t() == k::HASH {
                self.elem();
            }
            if self.t() == k::RP {
                self.arity(fun.params_behind(skip));
            }
            let pt = self.g.list(fun.params)[i as usize];
            let pt = if fun.np != 0 { self.inst(pt, gv) } else { pt };
            self.arg(pt, h);
            if !self.eat(k::COMMA) && self.t() != k::RP {
                self.err("expected `,` or `)`");
            }
        }
        fun.params.len()
    }
    /// Those arguments that are for parameter `i` of `fun`, `#[rustc_splat]`: a tuple of all that the others leave.
    #[cold]
    #[inline(never)]
    fn splat(&mut self, fun: &Func, i: u32, gv: u32, h: usize, close: u32) {
        let pt = self.g.list(fun.params)[i as usize];
        let pt = if fun.np != 0 { self.inst(pt, gv) } else { pt };
        let is = self.sh(pt);
        if mods(is) != 0
            || is.is_prim() && is != t::UNIT
            || !is.is_local()
                && matches!(self.g.itself(is), Some(Tk::App(..) | Tk::Struct(_) | Tk::Enum(_) | Tk::Array(..)))
        {
            fail(
                fun.sig,
                format!(
                    "cannot use `rustc_splat` attribute; the splatted argument type must be a tuple or unit, not a {}",
                    self.tn(is)
                ),
            );
        }
        let (mut at, mut q) = (vec![], self.p);
        while q < close {
            q = self.comma(q, close);
            at.push(q);
            if q < close {
                q += 1;
            }
        }
        let rest = (fun.params.len() - 1 - i) as usize;
        if at.len() < rest {
            self.call_err(format!("this function takes at least {} arguments", fun.params.len() - 1));
        }
        let end = if rest == 0 {
            close
        } else if at.len() == rest {
            self.p
        } else {
            at[at.len() - rest - 1]
        };
        let w = if self.is_var(pt) { self.hint(pt, h) } else { pt };
        let e = self.paren_to(end, true, w, ND);
        self.p = end;
        if rest != 0 && at.len() > rest {
            self.p += 1;
        }
        let e = self.coerce(e, pt);
        let e = self.rv(e);
        if self.cls(e.ty()) == Cls::Agg {
            let d = self.memlocal(e.ty());
            self.put(d, e);
            self.push_mem(d.p, e.ty());
        } else {
            self.push_arg(e);
        }
    }
    /// May a value of type `t` have no size?
    fn sizeless(&mut self, t: Ty) -> bool {
        self.unsized_(t) || self.may_open(t) && self.lacks_size(t)
    }
    /// Queues an argument of a type that may have no size: the place is passed, not a copy.
    #[cold]
    #[inline(never)]
    fn push_unsized(&mut self, e: E, pt: Ty) {
        if self.incl {
            self.err("unsupported: a value without a size in a closure");
        }
        match e.v() {
            L(p, o) => {
                self.moved(p, o, pt);
                let p = self.addr(p, o);
                self.push_mem(p, pt);
            }
            F(p, _) => {
                let (at, t, q) = self.d.held;
                if q == p && self.dr {
                    self.note_field(at, t, drops::CONTENT, pt, (p, 0));
                }
                self.moved(p, 0, pt);
                let (v, t) = (self.addr_of(e), self.ptr_to(pt, MUTREF));
                if self.wide {
                    self.b.open.get_mut().push(pt);
                }
                self.push_arg(E::new(t, v));
            }
            _ => self.err("unsupported: a value without a size that is not in a place"),
        }
    }
    /// What the type `want`, expected of the result `ret` of a call of fn `f`, says about its arguments: rustc's
    /// `expected_inputs_for_expected_output`. An argument is coerced to the type expected of it if that has a size, and
    /// then its parameter has this type. So type arguments that occur in one are known before the arguments are read.
    /// If not, it is only a hint for the argument itself, see `hint`.
    fn expect(&mut self, f: FnId, gv: u32, ret: Ty, want: Ty, skip: u32) {
        let (r, w) = (self.sh(ret), self.sh(want));
        if !r.is_local() || r == w || w == t::NEVER || self.is_var(w) || self.unsized_(w) {
            return;
        }
        // Perhaps only the type of the left operand.
        if self.is_var(r) {
            if w.is_prim() {
                self.hints.push((r, w));
            } else {
                self.expect_var(f, gv, r, w, skip);
            }
            return;
        }
        self.expect_in(f, gv, r, w, skip);
    }
    #[inline(never)]
    fn expect_in(&mut self, f: FnId, gv: u32, r: Ty, w: Ty, skip: u32) {
        for (r, w) in self.vars_in(r, w) {
            self.expect_var(f, gv, r, w, skip);
        }
    }
    /// The same for the call of a value with parameters `ps`.
    #[inline(never)]
    pub(super) fn expect_val(&mut self, ps: &[Ty], ret: Ty, want: Ty) {
        let (r, w) = (self.sh(ret), self.sh(want));
        if !r.is_local() || w == t::NEVER || self.unsized_(w) {
            return;
        }
        for (r, w) in self.vars_in(r, w) {
            let item = matches!(self.lk_any(w), Lt::FnDef(..));
            if !self.unsized_(w) && ps.iter().any(|p| if self.sh(*p) == r { !item } else { self.occurs(r, *p) }) {
                self.hinted += 1;
                self.unify(r, w);
            } else {
                self.hints.push((r, w));
            }
        }
    }
    /// The type variables in `r`, and what is in their places in `w`; nothing if the two do not fit.
    fn vars_in(&mut self, r: Ty, w: Ty) -> Vec<(Ty, Ty)> {
        let (mut l, mut found) = (vec![(r, w)], vec![]);
        while let Some((r, w)) = l.pop() {
            let (r, w) = (self.sh(r), self.sh(w));
            if r == w || self.is_var(w) {
                continue;
            }
            if self.is_var(r) {
                match found.iter().find(|x: &&(Ty, Ty)| x.0 == r) {
                    None => found.push((r, w)),
                    Some(x) if x.1 == w => {}
                    _ => return vec![],
                }
                continue;
            }
            if mods(r) != 0 || mods(w) != 0 {
                if mods(r) == 0 || mods(w) == 0 {
                    return vec![];
                }
                let ((a, r), (b, w)) = (self.der(r), self.der(w));
                if a != b {
                    return vec![];
                }
                l.push((r, w));
                continue;
            }
            let (a, b, n) = match (self.lk_any(r), self.lk_any(w)) {
                (Lt::App(d, a), Lt::App(e, b)) if d == e => (a, b, a.len()),
                (Lt::Tuple(a), Lt::Tuple(b)) if a.len() == b.len() => (a, b, a.len()),
                (Lt::Array(x, _), Lt::Array(y, _))
                | (Lt::Slice(x), Lt::Slice(y))
                | (Lt::FnPtr(x, _), Lt::FnPtr(y, _)) => {
                    l.push((x, y));
                    continue;
                }
                (Lt::Dyn(d, x, _), Lt::Dyn(e, y, _)) if d == e => {
                    l.push((x, y));
                    continue;
                }
                (Lt::Opq(d, x), Lt::Opq(e, y)) if d == e => {
                    l.push((x, y));
                    continue;
                }
                (Lt::IntVar | Lt::FloatVar, _) | (_, Lt::IntVar | Lt::FloatVar) => continue,
                _ => return vec![],
            };
            for i in 0..n {
                l.push((self.telem(a, i), self.telem(b, i)));
            }
        }
        found
    }
    fn expect_var(&mut self, f: FnId, gv: u32, r: Ty, w: Ty, skip: u32) {
        let fun = &self.g.fns[f];
        let mut hint = false;
        for i in skip..fun.params.len() {
            let t = self.g.list(fun.params)[i as usize];
            let whole = t.is_param();
            if whole {
                if self.sh(self.ltl[(gv + t.param_number()) as usize]) != r {
                    continue;
                }
            } else if !self.g.hasp(t) || {
                let t = self.inst(t, gv);
                !self.occurs(r, t)
            } {
                continue;
            }
            // The type of a fn item or closure is known from the place where it is expected, nothing is coerced to it.
            if whole && (self.unsized_(w) || matches!(self.lk_any(w), Lt::FnDef(..))) {
                hint = true;
                continue;
            }
            // rustc complains here; but `want` may come from the left side of a comparison, of which it says nothing.
            if self.unsized_(w)
                && !(0..fun.np as u32)
                    .any(|i| self.sh(self.ltl[(gv + i) as usize]) == r && i < 64 && self.relaxed_of(f) >> i & 1 != 0)
            {
                return;
            }
            self.hinted += 1;
            self.unify(r, w);
            return;
        }
        // Only what a closure gives may tell it: that counts for a cast to `_` there.
        if hint || fun.nb != 0 {
            self.hints.push((r, w));
        }
    }
    /// What is expected of an argument for a parameter of open type `pt`: found behind `h` in `hints`.
    #[inline]
    fn hint(&self, pt: Ty, h: usize) -> Ty {
        if self.hints.len() == h {
            return Ty::NONE;
        }
        let t = self.sh(pt);
        self.hints[h..].iter().find(|x| self.sh(x.0) == t).map_or(Ty::NONE, |x| x.1)
    }
    /// Queues an argument passed by address, or a value of open type living at `p`.
    fn push_mem(&mut self, p: Ref, ty: Ty) {
        if self.dr {
            self.part(ty, p, 0);
        }
        let t = if self.regs(ty) { ARGT | self.sh(ty).bits() } else { NONE };
        self.args.push((p, t));
    }
    fn push_arg(&mut self, mut e: E) {
        if let L(p, o) | M(p, o) = e.v() {
            if self.is_open_ptr(e.ty()) {
                let p = self.addr(p, o);
                return self.push_mem(p, e.ty());
            }
        }
        // Operands on a wasm stack have a type, which a constant alone does not tell.
        if self.g.pw == 4 {
            if let S(a) = e.v() {
                if matches!(rk(a), IMM | BIG) {
                    let a = self.raw(op::CAST, 0, e.ty(), a, e.ty().bits());
                    e.set_v(S(a));
                }
            }
        }
        let t0 = self.pos();
        match e.v() {
            S(a) => self.args.push((a, t0)),
            F(a, b) => {
                self.args.push((a, t0));
                self.args.push((b, t0));
            }
            _ => {}
        }
    }
    /// Parses `(args)` and emits the call. `base` marks where this call's queued arguments start.
    /// `gv`: the callee's type arguments in `ltl`, if it is generic.
    fn call(&mut self, f: FnId, base: usize, skip: u32, dst: Dst, gv: u32, want: Ty) -> E {
        if !self.tl_on {
            return self.call0(f, base, skip, dst, gv, want);
        }
        let e = self.call0(f, base, skip, dst, gv, want);
        self.tl_ends(e.ty());
        e
    }
    fn call0(&mut self, f: FnId, base: usize, skip: u32, dst: Dst, gv: u32, want: Ty) -> E {
        let g = self.g;
        if f < g.base.fns {
            self.leads(f);
        }
        let fun = &g.fns[f];
        let st = self.st;
        let ret = if fun.np != 0 || fun.opaques.is_some() {
            self.inst(fun.ret, gv)
        } else {
            fun.ret
        };
        if self.telling {
            self.results.push((self.p + self.t().payload(), ret));
            self.note_origins(f, gv);
            self.note_taken(f, skip, gv);
        }
        let ns = std::mem::replace(&mut self.nostruct, false);
        self.counted = (self.p, fun.params_behind(skip) | (fun.vari as u32) << 31);
        let gt = |t: u32| matches!(t, k::GT | k::SHR);
        let said = if self.tl_on
            && (gt(g.tok(self.p - 1))
                || g.tok(self.p - 2) == k::PATH && (gt(g.tok(self.p - 3)) || g.tok(self.p - 3) == kw(s::SELFTY)))
        {
            self.tl_said()
        } else {
            0
        };
        self.p += 1;
        // The receiver is an argument that was read already.
        let given = self.tl.given.len();
        if self.tl_on {
            for _ in 0..skip {
                self.tl.given.push(self.tl.here());
            }
            self.tl.flush();
        }
        let at = if skip != 0 && self.tl_on && self.tl.val != NONE {
            self.tl.val_tk
        } else {
            st
        };
        let h = self.hints.len();
        let want = if skip == 0 {
            want
        } else {
            std::mem::replace(&mut self.mwant, Ty::NONE)
        };
        if want != Ty::NONE && fun.np != 0 && skip < fun.params.len() {
            self.expect(f, gv, ret, want, skip);
        }
        // What the trait asks may tell the types of parameters, which arguments are then coerced to.
        let mut obliged = skip < fun.params.len()
            && !fun.home.is_own()
            && fun
                .of_trait()
                .is_some_and(|t| (1..g.traits[t].np).any(|i| self.is_var(self.ltl[(gv + i) as usize])))
            && !(fun.nb != 0 && self.has_clo());
        let own = self.pending.len();
        if obliged {
            self.oblige_call(f, gv);
        }
        // They may wait for another variable than the one that an argument gives.
        let mut early = obliged && self.pending.len() > own;
        let from = if g.feat(crate::mac::SPLAT) {
            self.counted.0 = 0;
            self.splat_args(fun, skip, gv, h)
        } else {
            skip
        };
        for i in from..fun.params.len() {
            if self.t() == k::HASH {
                self.elem();
            }
            if fun.nb != 0 && (self.has_clo() || self.holds_clo()) {
                self.clo_args(f, i, gv, h);
                obliged = true;
                break;
            }
            if self.t() == k::RP {
                self.arity(fun.params_behind(skip));
            }
            let mut pt = self.g.list(fun.params)[i as usize];
            if fun.np != 0 {
                pt = self.inst(pt, gv);
            }
            // An argument that has an expected type is made that, whatever the bounds say.
            if early && self.hint(pt, h) == Ty::NONE {
                self.rewatch();
                self.poll(false);
            }
            if fun.nb != 0 && !obliged && pt.is_local() && mods(pt) != 0 && self.is_var(self.der(pt).1) {
                obliged = self.arg_ref(f, gv, pt, h);
                early |= obliged;
            } else {
                if fun.nb != 0 || fun.derived() {
                    self.tl.callee = Some((f, gv));
                }
                self.arg(pt, h);
            }
            if self.tl_on {
                self.tl.arg();
            }
            if !self.eat(k::COMMA) && self.t() != k::RP {
                self.err("expected `,` or `)`");
            }
        }
        if self.t() == k::HASH {
            self.elem();
        }
        let rest = if fun.vari { self.c_rest() } else { vec![] };
        if !self.eat(k::RP) {
            self.arity(fun.params_behind(skip));
        }
        // Where such a fn is declared nobody asks for it.
        if fun.cabi && !fun.has_body() && self.unsized_(ret) {
            self.no_size(ret, st);
        }
        self.nostruct = ns;
        self.hints.truncate(h);
        if early {
            self.rewatch();
        }
        if fun.vari {
            self.tl.given.truncate(given);
            // Goes with the call like type arguments.
            let mut ret = ret;
            if fun.np != 0 || fun.nb != 0 {
                if !obliged {
                    self.oblige_call(f, gv);
                }
                if !self.pending.is_empty() {
                    self.poll(false);
                }
                self.learn(ret);
                ret = self.sh(ret);
            }
            let a = self.b.gargs.len() as u32;
            for i in 0..fun.np as u32 {
                let v = self.ltl[(gv + i) as usize];
                self.b.gargs.push(v);
            }
            self.b.gargs.extend(&rest);
            self.b.gcalls.push((f.into(), a, fun.np as u32 + rest.len() as u32));
            if fun.unsaf && !self.uns {
                self.unsafe_call(f, fun, gv);
            }
            if self.kctx && !fun.konst && !self.past() {
                self.non_const(fun);
            }
            self.c_open(fun);
            let fat = self.c_fats(fun, base, ret, gv);
            return self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, dst, CCALL | 1 | fat);
        }
        self.st = st;
        if self.tl_on {
            self.tl_called(Some(f), gv, given, at, ret, said);
        }
        self.call_fin(f, fun, ret, obliged, base, dst, gv, want)
    }
    /// The arguments behind the parameters of a variadic fn; their types.
    #[cold]
    #[inline(never)]
    pub(crate) fn c_rest(&mut self) -> Vec<Ty> {
        let mut l = vec![];
        while self.t() != k::RP {
            if self.t() == k::HASH {
                self.elem();
                if self.t() == k::RP {
                    break;
                }
            }
            let at = self.p;
            let e = self.expr(Ty::NONE, ND);
            let mut e = self.rv(e);
            let t = self.sh(e.ty());
            if t == t::NEVER {
                e = E::new(t::I32, S(self.imm(0)));
            }
            let to = |a: &str, b: &str| fail(at, format!("can't pass `{a}` to a variadic function: cast to `{b}`"));
            let n = self.tn(t);
            match n.as_str() {
                "f32" => to(&n, "c_double"),
                "bool" | "i8" | "i16" => to(&n, "c_int"),
                "u8" | "u16" => to(&n, "c_uint"),
                _ => {}
            }
            if self.is_var(t) && !matches!(self.lk(t), Lt::IntVar | Lt::FloatVar) {
                fail(at, "type annotations needed");
            }
            // What has no size is not passed.
            if self.cls(t) == Cls::Unit {
                if !self.eat(k::COMMA) && self.t() != k::RP {
                    self.err("expected `,` or `)`");
                }
                continue;
            }
            if let Lt::FnDef(..) = self.lk_any(t) {
                fail(at, "can't pass a function item to a variadic function");
            }
            if t != t::NEVER
                && !self.is_param(t)
                && (self.is_open(t) && !matches!(self.lk(t), Lt::IntVar | Lt::FloatVar)
                    || self.cls(t) != Cls::Scalar
                        && !(self.conc(t) && {
                            let k = self.g.layout(self.g.c_inner(t)).kind;
                            k != 0 && k & FL == 0
                                || self.cls(t) == Cls::Agg && self.g.target.arch != crate::target::Arch::Wasm32
                        }))
            {
                fail(at, format!("unsupported: `{}` as a variadic argument", n));
            }
            l.push(e.ty());
            if self.cls(e.ty()) == Cls::Agg {
                let d = self.memlocal(e.ty());
                self.put(d, e);
                self.push_mem(d.p, e.ty());
            } else {
                self.push_arg(e);
            }
            if !self.eat(k::COMMA) && self.t() != k::RP {
                self.err("expected `,` or `)`");
            }
        }
        // On wasm they are passed in memory.
        if self.g.target.arch == crate::target::Arch::Wasm32 {
            let t = self.mkarr(t::I64, Len::of(l.len().max(1) as u32));
            let d = self.memlocal(t);
            self.args.push((d.p, NONE));
        }
        l
    }
    /// Calls `f` with the arguments queued from `base` on.
    fn call_end(&mut self, f: FnId, base: usize, dst: Dst, gv: u32, want: Ty) -> E {
        let g = self.g;
        let fun = &g.fns[f];
        let ret = if fun.np != 0 || fun.opaques.is_some() {
            self.inst(fun.ret, gv)
        } else {
            fun.ret
        };
        self.call_fin(f, fun, ret, false, base, dst, gv, want)
    }
    #[inline(always)]
    fn call_fin(
        &mut self,
        f: FnId,
        fun: &Func,
        mut ret: Ty,
        obliged: bool,
        base: usize,
        dst: Dst,
        gv: u32,
        want: Ty,
    ) -> E {
        if self.kctx && (!fun.konst || !fun.home.is_own() || self.g.feat(crate::mac::CONSTT)) && !self.of_lib() {
            self.const_call(fun, gv);
        }
        if self.kctx
            && fun.konst
            && fun.home.is_own()
            && fun.inl & crate::collect::NEWFN != 0
            && f < self.g.base.fns
            && !self.of_lib()
        {
            self.const_stable(f);
        }
        if self.kctx && fun.konst && f >= self.g.base.fns && self.g.feat(crate::mac::STAGED) && !self.of_lib() {
            self.const_exposed(f);
        }
        // The expected type is only a hint, so it comes last, for results nothing else determines.
        if fun.np != 0 {
            let mut obliged = obliged;
            // No fn returns the `dyn D` that a `&dyn D` around the call asks for.
            if want != Ty::NONE && self.is_var(ret) && !self.is_var(want) && !self.unsized_(want) {
                // The bounds come before it: `T: A<u8>` of the fn around, though an impl of `A<u16>` for every type
                // would fit.
                if self.tells(fun) {
                    if !obliged {
                        self.oblige_call(f, gv);
                        obliged = true;
                    }
                    self.rewatch();
                    self.poll(false);
                }
                if self.is_var(ret) {
                    self.hinted += 1;
                    self.unify(ret, want);
                }
            }
            if !fun.home.is_own() || fun.nb != 0 {
                if !obliged {
                    self.oblige_call(f, gv);
                }
                if !self.pending.is_empty() {
                    self.poll(false);
                    self.learn(ret);
                }
            } else if ret.is_local() && !self.pending.is_empty() {
                self.learn(ret);
            }
            ret = self.sh(ret);
        } else if fun.nb != 0 {
            self.oblige_call(f, gv);
        }
        if fun.unsaf && !self.uns {
            self.unsafe_call(f, fun, gv);
        }
        if let Some(l) = &mut self.lnt {
            l.call(self.g, f, self.p - 1);
            self.advise_call(f.into(), fun, gv);
        }
        if fun.inl & crate::inline::LOOK != 0 {
            self.looked(fun, base, gv);
        }
        if (f) < NBF.into()
            || fun.home.as_trait() == Some(DROP)
                && !(if self.g.in_core(self.module) {
                    self.trown == Some(DROP)
                } else {
                    self.of_lib()
                })
            || fun.home.as_trait() == Some(CLONE) && self.g.traits[CLONE].f0 == f
        {
            if fun.home.as_trait() == Some(DROP) {
                self.explicit_drop();
            }
            return self.clone_(base, ret, dst);
        }
        if fun.intr != 0 {
            if let Some(e) = self.intrinsic(fun, ret, base, gv) {
                return if fun.intr == intr::TRANSMUTE && (self.ub || self.cmode) {
                    self.enum_ok(e, ND, gv)
                } else {
                    e
                };
            }
            if !fun.has_body() && !self.has_simd(fun) {
                return self.no_body(fun, ret, base);
            }
        }
        let target = if fun.np == 0 {
            f.bits()
        } else {
            let a = self.b.gargs.len() as u32;
            for i in 0..fun.np as u32 {
                let v = self.ltl[(gv + i) as usize];
                self.b.gargs.push(v);
            }
            self.b.gcalls.push((f.into(), a, fun.np as u32));
            GENF | (self.b.gcalls.len() as u32 - 1)
        };
        let how = if fun.cabi {
            self.g.no_custom(fun, self.p - 1);
            CCALL | self.c_open(fun) as u32 | self.c_fats(fun, base, ret, gv)
        } else if fun.intr == intr::OTHER && self.g.in_vectors(fun) {
            SIMDC | self.level()
        } else {
            0
        };
        // Which fn of a trait it is may only be known later.
        let track = self.g.loud && (fun.track || fun.home.as_trait().is_some());
        let e = self.emit_call(target, ret, base, dst, how);
        if track {
            let i = self.last_call;
            self.tell_at(i, if fun.track { pn::CALL } else { pn::MAY });
        }
        // A program can declare one without its two types.
        if fun.intr == intr::TRANSMUTE && fun.np > 1 && (self.ub || self.cmode) {
            return self.enum_ok(e, dst, gv);
        }
        e
    }
    /// Gets a call of the C fn `fun` ready, for which a pointer of two words is a struct. Returns 2 if the result is
    /// one.
    #[inline(never)]
    pub(super) fn is_win(&self, t: Ty) -> bool {
        if let Lt::FnPtr(l, _) = self.lk_any(t) {
            self.g.win_abi(marks(&self.elems(l)).1 as usize)
        } else {
            false
        }
    }
    /// An error if the program gets to this fn: there is a vector in what goes to or from C for which it does not have
    /// the feature.
    pub(super) fn c_vectors(&self, l: &[Ty], ret: Ty, tok: u32, call: bool) {
        let g = self.g;
        let near =
            |t: &Ty| mods(*t) == 0 && !t.is_prim() && !t.is_local() && matches!(g.itself(*t), Some(Tk::Struct(_)));
        if g.target.arch != crate::target::Arch::X64
            || !(near(&ret) || l.iter().any(near))
            || self.cur.is_none()
            || g.fns[self.cur.unwrap()].np != 0
            || g.in_lib(self.module)
        {
            return;
        }
        let Some((t, n)) = crate::cabi::lacking(g, l, ret, self.cur.unwrap()) else {
            return;
        };
        let msg = format!(
            "this function {} requires the `{n}` target feature, which is not enabled{}: `{}` is passed \
            in a vector register",
            if call { "call" } else { "definition" },
            if call { " in the caller" } else { "" },
            g.tyname(t)
        );
        let mut e = CompileError::new(tok, msg);
        g.blame(&mut e);
        g.unsure.lock().unwrap().push((CodeRef::of_fn(self.cur.unwrap()), e));
    }
    fn c_fats(&mut self, fun: &Func, base: usize, ret: Ty, gv: u32) -> u32 {
        let l = self.g.list(fun.params);
        if !fun.win && (!ret.is_prim() || l.iter().any(|t| !t.is_prim())) {
            self.c_vectors(l, ret, self.p - 1, true);
        }
        if l.iter().any(|t| *t >= t::STR) {
            let l: Vec<Ty> = l
                .iter()
                .map(|t| {
                    let t = if fun.np != 0 { self.inst(*t, gv) } else { *t };
                    self.sh(t)
                })
                .collect();
            // What a method of a trait object is called with is looked at where that is known.
            let me = fun.has_self && fun.of_trait().is_some() && mods(l[0]) != 0 && {
                let i = self.der(l[0]).1;
                matches!(self.lk_any(i), Lt::Dyn(..))
            };
            self.fat_args(&l, base, me);
        }
        (mods(self.sh(ret)) != 0 && self.is_fat(ret)) as u32 * 2
    }
    /// The arguments queued from `base` on are for parameters of the types `l` of a C fn: pairs go to memory. `me`: but
    /// the first.
    pub(super) fn fat_args(&mut self, l: &[Ty], base: usize, me: bool) {
        if !l.iter().skip(me as usize).any(|t| self.cls(*t) == Cls::Fat) {
            return;
        }
        if self.due() != 0 {
            self.take_args(base);
        }
        let old = self.args.split_off(base);
        let mut it = old.into_iter();
        for (i, t) in l.iter().enumerate() {
            match self.cls(*t) {
                Cls::Unit => {}
                Cls::Fat if i != 0 || !me => {
                    let (a, b) = (it.next().unwrap(), it.next().unwrap());
                    self.hz(a.0, a.1);
                    self.hz(b.0, b.1);
                    let d = self.memlocal(*t);
                    self.store(t::USIZE, d.p, d.off, a.0);
                    self.store(t::USIZE, d.p, d.off + self.g.pw, b.0);
                    self.args.push((d.p, NONE));
                }
                Cls::Fat => self.args.extend(it.by_ref().take(2)),
                _ => self.args.extend(it.next()),
            }
        }
        self.args.extend(it);
    }
    /// Emits a call with the arguments queued from `base` on. `any`: in the form that leaves register classes open.
    #[inline(always)]
    /// `how`: 1 if the types have to go along, 2 if a fat result is in memory, `CCALL`, `CHOICE`.
    fn emit_call(&mut self, target: u32, ret: Ty, base: usize, dst: Dst, how: u32) -> E {
        if self.due() != 0 {
            self.take_args(base);
        }
        let c = if how & 2 != 0 { Cls::Agg } else { self.cls(ret) };
        let gret = c == Cls::Agg && self.regs(ret);
        let typed = how & 1 != 0 || gret || self.args[base..].iter().any(|a| a.1 >= ARGT && a.1 != NONE);
        let (mut sret, mut res) = (NOREF, Done);
        if gret {
            let d = self.memlocal(ret);
            sret = d.p;
            res = M(d.p, 0);
            self.u(sret);
        } else if how & 2 != 0 {
            let d = self.memlocal(ret);
            sret = d.p;
            res = L(d.p, 0);
            self.u(sret);
        } else if c == Cls::Agg {
            if dst.p != NOREF {
                sret = self.addr(dst.p, dst.off);
            } else {
                let d = self.memlocal(ret);
                sret = d.p;
                res = M(d.p, 0);
            }
            self.u(sret);
        }
        let x = self.b.extra.len() as u32;
        let n = self.args.len() - base;
        self.b
            .extra
            .extend([n as u32 | how & (CCALL | CHOICE | SIMDC | 15 << LEVEL) | if gret { GRET } else { 0 }, sret]);
        for i in 0..n {
            let (a, t0) = self.args[base + i];
            if t0 < ARGT {
                self.hz(a, t0);
            }
            if i < 8 && rk(a) == TMP && !typed {
                let e = &mut self.b.insts[ri(a)];
                if e.uses == 0 && e.x == 0 {
                    e.x = HARG + i as u16;
                }
            }
            self.u(a);
            self.b.extra.push(a);
        }
        if typed {
            for i in 0..n {
                let t = self.args[base + i].1;
                self.b.extra.push(if t < ARGT || t == NONE { NONE } else { t & !ARGT });
            }
        }
        self.args.truncate(base);
        self.b.max_args = self.b.max_args.max((if typed { 2 * n } else { n }) as u32);
        if self.g.lines {
            let i = self.pos();
            let q = match std::mem::take(&mut self.ln) {
                0 => self.st,
                q => q,
            };
            let q = self.parens(q);
            self.line(q, i);
        }
        let r = self.raw(if typed { op::CALLG } else { op::CALL }, 0, ret, target, x);
        self.b.ncalls += 1;
        self.last_call = r;
        self.last_side = self.pos();
        // Nothing comes back, so what follows is no panic, only a trap: else each such call would lead to all that
        // panics need.
        if ret == t::NEVER {
            self.raw(op::TRAP, 0, t::UNIT, 0, 1);
            (self.dead, self.div) = (true, true);
            return Self::never();
        }
        let v = match c {
            Cls::Unit => Unit,
            Cls::Scalar => S(r),
            Cls::Fat => F(r, self.raw(op::RET2, 0, t::USIZE, r, 0)),
            Cls::Agg => res,
        };
        E::new(ret, v)
    }
    #[cold]
    fn flat(&self, t: Ty) -> bool {
        let t = self.norm(t, false);
        !t.is_local() && !self.g.hasp(t) && !self.g.hasc(t) && self.g.flat(t)
    }
    /// Calls `clone`, or copies the bits where that is all it does.
    #[inline(never)]
    fn clone_(&mut self, base: usize, ty: Ty, dst: Dst) -> E {
        if self.g.hc.peek() && !self.flat(ty) {
            self.b.gcalls.push((FCLONE.into(), self.b.gargs.len() as u32, 1));
            self.b.gargs.push(ty);
            return self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ty, base, dst, 0);
        }
        let (p, t0) = self.args[base];
        self.args.truncate(base);
        self.hz(p, t0);
        let e = self.pre0::<false>(E::new(ty, L(p, 0)));
        if let M(..) = e.v() {
            let d = self.memlocal(ty);
            self.put(d, e);
            if self.incl {
                self.peek_at(None);
            }
            return E::new(ty, M(d.p, 0));
        }
        if self.incl {
            self.peek_at(None);
        }
        e
    }
    /// Is this behind something that never ends, so that rustc does not look either? What is in `if false` it does look
    /// at.
    pub(super) fn past(&self) -> bool {
        self.dead && self.div
    }
    /// Is this body one of the library, or of another crate, which has been checked? Where the library does in
    /// constants what others may not, it says `rustc_do_not_const_check`.
    fn of_lib(&self) -> bool {
        self.module < self.g.root.peek() || self.g.in_core(self.module) || crate::inside()
    }
    /// May a constant call `fun`? One of a trait if the impl is `const`, which may show only when it runs. It may call
    /// anything behind a `return`.
    #[cold]
    fn const_call(&mut self, fun: &Func, gv: u32) {
        let g = self.g;
        if self.past() {
            return;
        }
        if matches!(fun.intr, intr::TYPE_NAME | intr::VARIANTS) {
            return;
        } // `rustc_comptime`
        if !fun.konst {
            if fun.home.is_impl() && g.in_core(fun.module) && self.ctraits() {
                return;
            }
            self.non_const(fun);
        }
        if g.feat(crate::mac::CONSTT) {
            self.ccall(fun, gv);
        }
        let Some(tr) = fun.of_trait() else { return };
        if !self.ctraits() && g.in_core(fun.module) {
            self.non_const(fun);
        }
        let np = g.traits[tr].np;
        let l = self.ltl[gv as usize..(gv + np) as usize].to_vec();
        let args = if np == 1 { l[0] } else { self.tuple(&l) };
        if self.plain_impl(tr, args) {
            self.non_const(fun);
        }
    }
    /// Rejects a call in a constant of the library's fn `f` if that is `const` only with a feature.
    #[cold]
    #[inline(never)]
    fn const_stable(&self, f: FnId) {
        if self.past()
            || !self.asked_once(f.bits(), NEWCONST, || crate::collect::const_unstable(self.g, f, self.p))
            || !crate::collect::by_hand(self.g, self.p - 1)
        {
            return;
        }
        fail(self.p - 1, format!("`{}` is not yet stable as a const fn", self.g.name(self.g.fns[f].name)));
    }
    /// In a crate that has `staged_api`: rejects a call of fn `f`, which is `const` only with a feature, in one that
    /// says of itself that it is so without. That this crate has the feature does not help those who call that one.
    #[cold]
    #[inline(never)]
    fn const_exposed(&self, f: FnId) {
        let Some(caller) = self.cur.filter(|_| !self.past()) else {
            return;
        };
        if let Some(feature) = crate::collect::exposes(self.g, caller, f) {
            fail(
                self.p - 1,
                format!(
                    "const function that might be (indirectly) exposed to stable cannot use `#[feature({feature})]`"
                ),
            );
        }
    }
    /// Is the impl of `tr` for `args` not `const`?
    fn plain_impl(&mut self, tr: TraitId, args: Ty) -> bool {
        let (old, n) = (
            std::mem::replace(&mut self.spec, true),
            (self.ltl.len(), self.lt.len(), self.env.len(), self.seenp.len()),
        );
        self.fuel = FUEL;
        let p = self.select(tr, args, 0);
        self.spec = old;
        self.ltl.truncate(n.0);
        self.cut_lt(n.1);
        self.cut_env(n.2);
        self.seenp.truncate(n.3);
        matches!(p, Pick::Impl(i, _) if !self.g.timpls[i].konst)
    }
    /// The comparison of an `a` with a `b` in a constant of a crate with const traits: do the impls allow that?
    #[cold]
    pub(super) fn const_cmp(&mut self, tr: TraitId, a: Ty, b: Ty) {
        let g = self.g;
        let std = g.names.get(0, s::STD).ty;
        if self.past() || !g.own(self.p) || self.of_lib() || dk(std) == d::MOD && di(std) as u32 == g.core.0 {
            return;
        }
        let args = self.tuple(&[a, b]);
        if !self.cholds(self.cur.is_none(), tr.into(), args, 0) {
            let (t, n) = (self.tn(a), g.name(g.traits[tr].name));
            fail(self.sign_at(tr, self.p - 1), format!("the trait bound `{t}: const {n}` is not satisfied"));
        }
    }
    #[cold]
    fn non_const(&self, f: &Func) -> ! {
        let g = self.g;
        let (kind, of) = match f.of_trait() {
            _ if f.home.is_impl() => ("method", format!("<{} as {}>::", self.tn(f.self_ty), self.trait_of(f))),
            Some(t) => ("associated function", format!("{}::", g.name(g.traits[t].name))),
            None if f.self_ty == Ty::NONE => ("function", String::new()),
            None => (if f.has_self { "method" } else { "associated function" }, format!("{}::", self.tn(f.self_ty))),
        };
        let place = self.const_context();
        let start = crate::attr::start_of(g, self.p);
        fail(start, format!("cannot call non-const {kind} `{of}{}` in {place}", g.name(f.name)))
    }
    #[cold]
    fn trait_of(&self, f: &Func) -> &str {
        self.g.name(self.g.traits[self.g.timpls[f.home.expect_impl()].tr].name)
    }
    /// "constants", "statics" or "constant functions"
    #[cold]
    pub(super) fn const_context(&self) -> &'static str {
        crate::wording::const_context(self.g, self.p - 1, self.cur.is_some())
    }
    #[cold]
    fn risky(&self, what: &str, tk: u32) {
        if self.uns || self.lnt.as_ref().is_some_and(|l| l.need()) || tk >= self.risk.0.get() {
            return;
        }
        if self.lnt.as_ref().is_some_and(|l| l.open) {
            self.g.lint.note(
                self.g,
                tk,
                crate::lint::l::unsafe_op_in_unsafe_fn,
                format!("{what} is unsafe and requires unsafe block"),
            );
            return;
        }
        self.risk.0.set(tk);
        self.risk
            .1
            .set(format!("{what} is unsafe and requires unsafe function or block"));
    }
    /// Is what has just been called a variable?
    fn calls_variable(&self) -> bool {
        let callee = self.g.tok(crate::attr::start_of(self.g, self.p));
        callee.kind() == k::IDENT && self.scope[callee.payload() as usize] != 0
    }
    #[cold]
    fn unsafe_call(&mut self, f: FnId, fun: &Func, gv: u32) {
        if self.lnt.is_some() && self.calls_variable() {
            // Its arguments are a matter of where it was named.
            let ret = self.inst(fun.ret, gv);
            self.note_risk(self.p - 1, fallen::Kind::Call, ret);
        } else if self.lnt.is_some() {
            for i in gv..gv + fun.np as u32 {
                self.note_risk(self.p - 1, fallen::Kind::Call, self.ltl[i as usize]);
            }
        }
        // `std::env::set_var` became unsafe with an edition.
        if !fun.feat
            && f < self.g.base.fns
            && self.g.edition_of(self.p - 1) < "2024"
            && crate::collect::fn_attr(self.g, f, "rustc_deprecated_safe_2024").is_some()
        {
            if let Some(l) = &self.lnt {
                if !l.need() {
                    self.safe_before(fun);
                }
            }
            return;
        }
        if !fun.feat {
            self.risky(&format!("call to unsafe function `{}`", self.g.name(fun.name)), self.p - 1);
        } else if !self.g.has_features(f, self.cur) {
            self.risky(&format!("call to function `{}` with `#[target_feature]`", self.g.name(fun.name)), self.p - 1);
        }
    }
    #[cold]
    fn explicit_drop(&self) -> ! {
        fail(self.p - 1, "explicit use of destructor method")
    }
    fn method(&mut self, e: E, name: u32) -> E {
        let nt = self.p - 1;
        let mut e = e.typed(self.sh(e.ty()));
        let (e0, plain) = (e, std::mem::take(&mut self.plain));
        if self.telling && !plain {
            self.calls_told.push(nomethod::Called { name: nt, on: e0.ty() });
        }
        if !plain && self.g.marks_of(name) & ODD != 0 {
            return self.probe(e0, name, nt);
        }
        let mut refs = 0;
        loop {
            let ty = e.ty();
            let own = if mods(ty) == 0 {
                match self.adt_of(ty) {
                    Some(a) => self.g.adts[a].ty,
                    _ if self.on() => self.own_prim(ty, name),
                    _ => Ty::NONE,
                }
            } else if self.on() && self.der(ty).0 > MUTREF {
                let i = self.der(ty).1;
                if i.is_local() && self.is_var(i) && !self.learn(i) {
                    fail(nt, "type annotations needed");
                }
                self.own_prim(ty, name)
            } else {
                Ty::NONE
            };
            {
                if own != Ty::NONE {
                    let mut x = self.assoc(own, name);
                    // One of another crate was alone when that was made, but a trait since then may have its name.
                    if dk(x) == d::CANDS
                        || dk(x) == d::FN && di(x) < self.g.base.fns.row() && !plain && self.in_traits(name)
                    {
                        if !plain && self.in_traits(name) {
                            x = self.at_once(x, e0.ty(), ty, name, nt);
                            if x.is_none() {
                                return self.probe(e0, name, nt);
                            }
                        } else {
                            x = self.pick(x, ty, nt);
                        }
                    }
                    if dk(x) == d::FN {
                        if !self.g.sigs.peek() {
                            crate::ceval::early_sig(self.g, FnId::of(x));
                        }
                        if !plain && self.in_traits(name) && self.unstable(FnId::of(x)) {
                            return self.probe(e0, name, nt);
                        }
                        let f = &self.g.fns[FnId::of(x)];
                        if !self.g.open(f.vis) && f.vis != self.module {
                            if !self.usable(x) {
                                if !plain && self.in_traits(name) {
                                    return self.probe(e0, name, nt);
                                }
                                if let Some(x) = self.over_deref(e) {
                                    return self.method_behind(x, name, e0, nt);
                                }
                                self.private(x, name, nt);
                            }
                            self.see_sig(FnId::of(x), nt);
                        }
                        if !f.has_self {
                            // rustc looks on, in what the type derefs to.
                            if !plain && self.in_traits(name) {
                                return self.probe(e0, name, nt);
                            }
                            if let Some(x) = self.over_deref(e) {
                                return self.method_behind(x, name, e0, nt);
                            }
                            self.no_method(e0, name, nt);
                        }
                        if f.inl & crate::collect::NEWFN != 0 {
                            self.using(x, nt);
                        }
                        // One for other arguments of the type, as in `impl A<u8>`, hides nothing.
                        if f.self_ty != ty
                            && (mods(f.self_ty) != 0 || !self.g.canon(f.self_ty))
                            && !self.may_be(f.self_ty, ty)
                        {
                            if !plain && self.in_traits(name) {
                                return self.probe(e0, name, nt);
                            }
                            if let Some(x) = self.over_deref(e) {
                                return self.method_behind(x, name, e0, nt);
                            }
                        }
                        // Nor is it there if the impl's bounds do not hold.
                        if (f.nib != 0 || self.telling) && !self.reaches(f, ty) {
                            if let Some(x) = self.over_deref(e) {
                                return self.method_behind(x, name, e0, nt);
                            }
                            if !self.lacks(&[ty], name).is_empty() {
                                self.no_method(e0, name, nt);
                            }
                        }
                        if f.np != 0 && self.g.hasj(f.ret) && self.asks(f.ret) && !self.returns(f, ty) {
                            if let Some(x) = self.over_deref(e) {
                                return self.method_behind(x, name, e0, nt);
                            }
                            if self.may_be(f.self_ty, ty) {
                                self.no_method(e0, name, nt);
                            }
                        }
                        if self.ltat != 0 {
                            self.lifes_given(f, true);
                        }
                        let mut pt = self.g.first_param(f);
                        let gv = if f.np != 0 {
                            let (gv, ok) = self.callee_args(f, ty);
                            if !ok {
                                self.uncover_for(f.self_ty, ty);
                                self.no_method(e0, name, nt);
                            }
                            self.bind_targs(nt, f, gv);
                            pt = self.inst(pt, gv);
                            gv
                        } else {
                            self.no_targs(nt);
                            if !self.unify(f.self_ty, ty) {
                                self.uncover_for(f.self_ty, ty);
                                self.no_method(e0, name, nt);
                            }
                            0
                        };
                        let base = self.args.len();
                        let by = self.g.by(f);
                        if self.tl_on {
                            self.tl_recv(by, e0, e);
                        }
                        if by != 0 {
                            if nt == self.smut {
                                self.static_lent(nt - 2, by == MUTREF);
                            }
                            let e = if by == MUTREF { self.own(e) } else { self.fixed(e) };
                            if self.pk {
                                self.aligned(e);
                            }
                            let v = self.addr_of(e);
                            if self.cmode {
                                self.brief(e, v, by == MUTREF);
                            }
                            if self.incl {
                                self.note_ref(v, by, e.ty());
                            }
                            let v = if self.cmode && by == REF {
                                self.not_written(v, e.ty())
                            } else {
                                v
                            };
                            self.push_arg(E::new(pt, v));
                        } else if self.cls(pt) == Cls::Agg {
                            let d = self.memlocal(pt);
                            self.put(d, e);
                            self.push_mem(d.p, pt);
                        } else {
                            let e = self.rv(e);
                            self.push_arg(e);
                        }
                        return self.call(FnId::of(x), base, 1, ND, gv, Ty::NONE);
                    }
                    break;
                }
            }
            if mods(ty) == 0 {
                if !plain && self.in_traits(name) && !(name == s::LEN && self.array_len(ty)) {
                    return self.probe(e0, name, nt);
                }
                let end = self.p + self.t().payload();
                if is_int(ty) {
                    self.mwant = Ty::NONE;
                    if is_wide(ty) && matches!(name, s::WADD | s::WSUB | s::WMUL | s::WNEG) {
                        let e = self.wread(e);
                        let v = self.wide_method(ty, name, e);
                        return self.close(end, v);
                    }
                    let o = match name {
                        s::WADD => op::WADD,
                        s::WSUB => op::WSUB,
                        s::WMUL => op::WMUL,
                        s::WNEG => op::WNEG,
                        _ => break,
                    };
                    let a = self.s(e);
                    let t0 = self.pos();
                    let v = if o == op::WNEG {
                        let z = self.imm(0);
                        self.p += 1;
                        self.bin(op::WSUB, ty, z, a)
                    } else {
                        let b = self.arg1(ty);
                        let b = self.s(b);
                        self.hz(a, t0);
                        self.bin(o, ty, a, b)
                    };
                    return self.close(end, E::new(ty, S(v)));
                }
                match self.lk(ty) {
                    Lt::Array(el, n)
                        if self.on() && {
                            let sl = self.mkslice(el);
                            self.own_prim(sl, name) != Ty::NONE
                        } =>
                    {
                        let v = self.addr_of(e);
                        let S(p) = v else { self.err("unsized value") };
                        if self.incl {
                            self.note_all(p, 0, ty);
                        }
                        let ty = self.mkslice(el);
                        e = E::new(ty, F(p, self.len_val(n)));
                        continue;
                    }
                    _ => break,
                }
            }
            let (kd, inner) = self.der(ty);
            if kd > MUTREF {
                if !plain && self.in_traits(name) {
                    return self.probe(e0, name, nt);
                }
                self.learn(inner);
                if self.is_var(inner) {
                    fail(nt, "type annotations needed");
                }
                break;
            }
            refs += 1;
            if refs > 3 && refs > self.g.limit() {
                fail(nt, format!("reached the recursion limit while auto-dereferencing `{}`", self.tn(inner)));
            }
            e = self.deref(e);
        }
        if self.learn(e.ty()) {
            return self.method(e0, name);
        }
        if plain || !self.in_traits(name) {
            if let Some(x) = self.over_deref(e) {
                return self.method_behind(x, name, e0, nt);
            }
        }
        if !plain && self.in_traits(name) {
            return self.probe(e0, name, nt);
        }
        self.untold(e.ty(), nt);
        self.no_method(e0, name, nt)
    }
    /// Is there an impl of `Deref` for `adt`, with whatever arguments?
    #[cold]
    fn derefs(&self, adt: &Adt) -> bool {
        let (g, deref) = (self.g, self.lang_tr(La::DEREF));
        g.impls_of(deref)
            .into_iter()
            .map(|i| &g.timpls[i])
            .any(|im| !im.args.is_local() && g.adt(g.trargs(im.tr, &im.args)[0]).is_some_and(|x| x.tok == adt.tok))
    }
    /// If struct or enum `ty` has no `name` with any arguments, rustc writes it with its parameters: `S<T>`.
    #[cold]
    fn unapplied(&self, ty: Ty, name: u32) -> Option<String> {
        let (g, a) = (self.g, self.adt_of(ty)?);
        let a = &g.adts[a];
        if a.gt == 0 && a.lt == 0 || g.names.get(Owner::of_type(a.ty), name).val.is_some() {
            return None;
        }
        let derefs = self.derefs(a);
        let path = g.trimmed_path(a.ty.def());
        (!derefs).then(|| format!("{path}<{}>", crate::wording::param_names(g, a.gt | a.lt).join(", ")))
    }
    /// Method `name` of `x`, which `e` derefs to and which has none itself.
    #[inline(never)]
    fn method_behind(&mut self, x: E, name: u32, e: E, tk: u32) -> E {
        guard(|| self.method(x, name)).unwrap_or_else(|error| self.none_behind(e, name, tk, error))
    }
    /// What `e` derefs to gave `error`: if that is that it has no method `name`, that is told of `e`.
    #[cold]
    fn none_behind(&mut self, e: E, name: u32, tk: u32, error: CompileError) -> ! {
        if error.tok == tk && (error.has_code("E0599") || error.has_code("E0689")) {
            self.no_method(e, name, tk);
        }
        error.raise()
    }
    /// The one candidate `x` of type `ty`, if no method of a trait can come before it when it is called for a value of
    /// type `t`: then `probe` need not look. Else 0. Its name is that of a method of a trait too, perhaps of one of
    /// core of which the program knows nothing.
    fn at_once(&mut self, x: Def, t: Ty, ty: Ty, name: u32, nt: u32) -> Def {
        let g = self.g;
        if dk(x) == d::CANDS && g.cands[di(x)].next != 0 || g.ready.peek() < 3 || self.dynamic(ty) {
            return Def::NONE;
        }
        let x = if dk(x) == d::CANDS {
            self.pick(x, ty, nt)
        } else {
            if !g.sigs.peek() && dk(x) == d::FN {
                crate::ceval::early_sig(g, FnId::of(x));
            }
            x
        };
        if dk(x) != d::FN {
            return Def::NONE;
        }
        let f = &g.fns[FnId::of(x)];
        if !f.has_self || g.odd_self(f) || !self.reaches(f, ty) {
            return Def::NONE;
        }
        let by = g.by(f);
        let c = self.sh(t);
        let kd = if mods(c) == 0 {
            0
        } else {
            let (kd, i) = self.der(c);
            if kd > MUTREF {
                return Def::NONE;
            }
            if self.sh(i) != ty {
                return Def::NONE;
            }
            kd
        };
        if by == kd {
            return x;
        }
        if kd != 0 {
            return Def::NONE;
        }
        // Methods that take less than this one come first.
        if g.crowded(name) {
            return Def::NONE;
        }
        let mut l = self.named_here(name);
        while let Some((_, m)) = l.next(g) {
            if dk(m) != d::FN {
                continue;
            }
            let f = &g.fns[FnId::of(m)];
            if f.has_self {
                let rm = mods(g.first_param(f));
                if rm == 0 || rm != by && by == MUTREF {
                    return Def::NONE;
                }
            }
        }
        x
    }
    /// Is `len` of the array type `ty` the one of slices? The traits of core have no such method for arrays.
    fn array_len(&self, ty: Ty) -> bool {
        let g = self.g;
        if !self.env.is_empty() || !matches!(self.lk(ty), Lt::Array(..)) {
            return false;
        }
        let mut l = self.named_here(s::LEN);
        while let Some((tr, _)) = l.next(g) {
            if !g.in_core(g.traits[tr].module) {
                return false;
            }
        }
        true
    }
    /// Has a trait that this code could name an item `name`?
    #[inline]
    fn in_traits(&self, name: u32) -> bool {
        self.g.in_traits(name) || self.g.tsym.row(name as usize).get() != 0 && self.of_lib()
    }
    /// Method lookup when a trait has a method of this name: SPEC 6.6 with 11.3.
    #[inline(never)]
    fn probe(&mut self, e0: E, name: u32, nt: u32) -> E {
        let mut e = e0;
        let odd = self.g.marks_of(name) & ODD != 0;
        let mut cp = false;
        if !self.divs.is_empty() {
            let mut t = self.sh(e.ty());
            while mods(t) != 0 {
                t = self.deref_ty(t).1;
                t = self.sh(t);
            }
            self.diverges(t);
        }
        loop {
            self.learn(e.ty());
            let c = self.sh(e.ty());
            e.set_ty(c);
            if self.is_var(c) {
                // The value of what never returns, of which nothing else is known.
                if self.divs.iter().any(|d| self.sh(*d) == c) {
                    self.unify(c, t::NEVER);
                    continue;
                }
                fail(nt, "type annotations needed");
            }
            if self.dynamic(c) {
                self.know_dyn(c);
            }
            if mods(c) != 0 {
                let (kd, i) = self.der(c);
                if self.dynamic(i) {
                    self.know_dyn(i);
                }
                // Before any trait is tried: `x.as_ref().len()` is that of slices, not of `ExactSizeIterator`.
                self.learn(i);
                if kd >= CPTR && self.is_var(i) {
                    fail(nt, "type annotations needed");
                }
            }
            for adj in [0, REF, MUTREF] {
                if cp && adj != 0 {
                    break;
                }
                // The types `Self` may be, each with the kind of receiver that fits this step.
                let mut ways = [(c, adj), (Ty::NONE, 0)];
                if adj != 0 {
                    ways[1] = (self.ptr_to(c, adj), 0);
                } else if mods(c) != 0 {
                    let (kd, i) = self.der(c);
                    if kd <= MUTREF {
                        ways[1] = (self.sh(i), kd);
                    }
                }
                for (x, rm) in ways {
                    if x != Ty::NONE && self.has_inherent(x, name, rm) {
                        if self.dynamic(x) && self.of_object(x, name, rm) {
                            fail(nt, "multiple applicable items in scope");
                        }
                        self.plain = true;
                        if self.tl_on {
                            self.tl_way(e0.ty(), e.ty());
                        }
                        return self.method(e, name);
                    }
                }
                if odd {
                    if let Some((f, x)) = self.odd_method(c, adj, name, nt, true) {
                        if self.tl_on {
                            self.tl_recv(adj, e0, e.typed(c));
                        }
                        let e = self.receiver(e, c, adj);
                        return self.odd_call(f, x, e, nt);
                    }
                }
                let mut hit = None;
                for env in [true, false] {
                    for (x, rm) in ways {
                        if x == Ty::NONE {
                            continue;
                        }
                        let mut l = self.named(name, x);
                        while let Some((tr, m)) = l.next(self.g) {
                            if dk(m) != d::FN || is_fn_trait(tr) && !self.fn_methods() {
                                continue;
                            }
                            if !self.g.sigs.peek() {
                                crate::ceval::early_sig(self.g, FnId::of(m));
                            }
                            let f = &self.g.fns[FnId::of(m)];
                            if !f.has_self
                                || mods(self.g.first_param(f)) != rm
                                || odd && self.g.odd_self(f)
                                || adj | rm == 0 && tr == self.lang_tr(La::INTO_ITER) && self.by_ref_before(x, nt)
                                || !self.applies(tr, x, env)
                            {
                                continue;
                            }
                            if self.passed_over(FnId::of(m), name, x) {
                                continue;
                            }
                            if let Some((old, old_x)) = hit {
                                let o = self.g.fns[old].of_trait().unwrap_or(COPY);
                                if o == tr && !env {
                                    continue;
                                }
                                if self.shadows(tr, o) {
                                    hit = Some((FnId::of(m), x));
                                } else if !self.shadows(o, tr) && self.has_impl(tr, x) {
                                    if !self.has_impl(o, old_x) {
                                        hit = Some((FnId::of(m), x));
                                        continue;
                                    }
                                    fail(nt, "multiple applicable items in scope");
                                }
                                continue;
                            }
                            hit = Some((FnId::of(m), x));
                        }
                    }
                    // What bounds say of a parameter goes before all else, but not what they say of an associated or
                    // opaque type.
                    if hit.is_some_and(|h| {
                        !self.g.is_proj(h.1)
                            && !(h.1.is_local() && mods(h.1) == 0 && matches!(self.lk(h.1), Lt::Opq(..)))
                    }) {
                        break;
                    }
                }
                if hit.is_none() && odd {
                    if let Some((f, x)) = self.odd_method(c, adj, name, nt, false) {
                        if self.tl_on {
                            self.tl_recv(adj, e0, e.typed(c));
                        }
                        let e = self.receiver(e, c, adj);
                        return self.odd_call(f, x, e, nt);
                    }
                    // `*mut T` will do for `*const T`.
                    if adj == 0 && mods(c) != 0 && self.der(c).0 == MPTR {
                        let i = self.der(c).1;
                        let k = self.ptr_to(i, CPTR);
                        if let Some((f, x)) = self
                            .odd_method(k, 0, name, nt, true)
                            .or_else(|| self.odd_method(k, 0, name, nt, false))
                        {
                            let e = self.rv(e).typed(k);
                            return self.odd_call(f, x, e, nt);
                        }
                    }
                }
                let Some((f, x)) = hit else { continue };
                let fun = &self.g.fns[f];
                if fun.inl & crate::collect::NEWFN != 0 {
                    self.using(f.def(), nt);
                }
                if fun.vis != 0 {
                    self.see_sig(f, nt);
                }
                if self.ltat != 0 {
                    self.lifes_given(fun, true);
                }
                let (f0, (f, gv)) = (
                    f,
                    match self.direct(f, x) {
                        Some(f) => (f, 0),
                        None => {
                            let gv = self.fresh_on(x, fun.np as u32);
                            self.bind_targs(nt, fun, gv);
                            (f, gv)
                        }
                    },
                );
                let r = self.receiver(e, c, adj);
                if self.tl_on {
                    self.tl_recv(adj, e0, e.typed(c));
                }
                if nt == self.smut && adj != 0 {
                    self.static_lent(nt - 2, adj == MUTREF);
                }
                let base = self.args.len();
                if self.unsz && adj == 0 && self.sizeless(r.ty()) {
                    self.push_unsized(r, r.ty());
                } else if self.cls(r.ty()) == Cls::Agg {
                    let d = self.memlocal(r.ty());
                    self.put(d, r);
                    self.push_mem(d.p, r.ty());
                } else {
                    let r = self.rv(r);
                    self.push_arg(r);
                }
                let r = self.call(f, base, 1, ND, gv, Ty::NONE);
                if fun.home.as_trait().is_some_and(|tr| is_fn_trait(tr)) && f == f0 {
                    self.fn_tuple(gv, nt);
                }
                return r;
            }
            if mods(c) != 0 {
                let (kd, i) = self.der(c);
                // `*mut T` will do for `*const T`, as it is and not by a reference to it.
                if kd == MPTR {
                    let t = self.ptr_to(i, CPTR);
                    e = self.rv(e).typed(t);
                    cp = true;
                    continue;
                }
                if kd > MUTREF {
                    break;
                }
                e = self.deref(e);
                continue;
            }
            if let Some(x) = self.over_deref(e) {
                e = x;
                continue;
            }
            let Lt::Array(el, n) = self.lk(c) else { break };
            let S(p) = self.addr_of(e) else { break };
            if self.incl {
                self.note_all(p, 0, c);
            }
            e = E::new(self.mkslice(el), F(p, self.len_val(n)));
        }
        self.untold(e0.ty(), nt);
        self.untold(e.ty(), nt);
        self.no_method(e0, name, nt)
    }
    /// Does `.into_iter()` at `tk` not know that `x` is an iterator by value, as that came later: for arrays in 2021,
    /// for boxed slices in 2024?
    #[cold]
    fn by_ref_before(&self, x: Ty, tk: u32) -> bool {
        let ed = self.g.edition_of(tk);
        match self.lk_any(x) {
            Lt::Array(..) => ed < "2021",
            Lt::App(a, s) => {
                self.g.is_lang(a, La::BOX) && ed < "2024" && {
                    let t = self.telem(s, 0);
                    mods(t) == 0 && matches!(self.lk_any(t), Lt::Slice(_))
                }
            }
            _ => false,
        }
    }
    /// The place `e` of type `c`, or if `adj` says so a reference to it.
    #[inline]
    fn receiver(&mut self, e: E, c: Ty, adj: u32) -> E {
        if adj == 0 {
            return e;
        }
        let e = if adj == MUTREF { self.own(e) } else { self.fixed(e) };
        if self.pk {
            self.aligned(e);
        }
        let v = self.addr_of(e);
        if self.cmode {
            self.brief(e, v, adj == MUTREF);
        }
        if self.incl {
            self.note_ref(v, adj, e.ty());
        }
        let v = if self.cmode && adj == REF {
            self.not_written(v, e.ty())
        } else {
            v
        };
        E::new(self.ptr_to(c, adj), v)
    }
    /// The fn of an impl that a call of trait fn `f` on known type `x` means, if neither has other parameters: an
    /// ordinary call then.
    #[inline(never)]
    fn direct(&self, f: FnId, x: Ty) -> Option<FnId> {
        let g = self.g;
        let fun = &g.fns[f];
        let x = self.sh(x);
        if fun.np != 1
            || fun.nb != 0
            || fun.home.as_trait().is_none_or(|tr| tr < NBT)
            || !self.conc(x)
            || g.ready.peek() < 2
            || !self.targs.is_empty()
            || !self.tq.is_empty()
        {
            return None;
        }
        let s = g.select(fun.home.expect_trait(), x, 0)?;
        let m = g.iitems[(g.timpls[s.im].items + f.behind(g.traits[fun.home.expect_trait()].f0)) as usize].def();
        (m.is_some() && g.fns[FnId::of(m)].np == 0).then(|| FnId::of(m))
    }
    /// What inherent impls of core on type `ty`, which is not nominal, are entered under, if one has `name`.
    pub(super) fn own_prim(&self, ty: Ty, name: u32) -> Ty {
        if self.g.marks_of(name) & 2 == 0 {
            Ty::NONE
        } else {
            match self.own_prim1(ty, name) {
                o if o != Ty::NONE && self.g.unseen.name && self.unseen(o, name) => Ty::NONE,
                o => o,
            }
        }
    }
    /// Is what `o` has as `name` of a crate that this one, with `#![no_std]`, does not see?
    #[cold]
    fn unseen(&self, o: Ty, name: u32) -> bool {
        let (g, u) = (self.g, *self.g.unseen);
        let far = |x: Def| {
            let r = g.crate_of(match dk(x) {
                d::FN => g.fns[FnId::of(x)].module,
                d::CONST => g.consts[ConstId::of(x)].module,
                _ => return false,
            });
            r == u.alloc && !g.allocs.load(std::sync::atomic::Ordering::Relaxed)
                || r == u.std && !g.std.load(std::sync::atomic::Ordering::Relaxed)
        };
        let x = self.assoc(o, name);
        if !g.own(self.p) {
            return false;
        }
        if dk(x) != d::CANDS {
            return far(x);
        }
        let mut c = di(x);
        loop {
            let y = g.cands[c];
            if !far(y.def) {
                return false;
            }
            if y.next == 0 {
                return true;
            }
            c = y.next as usize - 1;
        }
    }
    #[cold]
    #[inline(never)]
    fn own_prim1(&self, ty: Ty, name: u32) -> Ty {
        let o = if mods(ty) != 0 {
            match self.der(ty).0 {
                CPTR => t::PARAM0,
                MPTR => Ty::param(1),
                _ => return Ty::NONE,
            }
        } else if ty.is_prim() {
            ty
        } else {
            match self.lk(ty) {
                Lt::Slice(_) => t::NEVER,
                Lt::Array(..) => t::UNIT,
                Lt::Dyn(d, _, _) => self.g.dyn_owner(d),
                _ => return Ty::NONE,
            }
        };
        if !(is_int(ty) && matches!(name, s::WADD | s::WSUB | s::WMUL | s::WNEG)) && self.assoc(o, name).is_some() {
            o
        } else {
            Ty::NONE
        }
    }
    /// Is `name` a safe builtin method of `x`?
    fn has_builtin(&mut self, x: Ty, name: u32) -> bool {
        if !matches!(name, s::WADD | s::WSUB | s::WMUL | s::WNEG) {
            return false;
        }
        let x = self.sh(x);
        self.adt_of(x).is_none()
            && !self.is_var(x)
            && (self.has_inherent(x, name, 0) || self.has_inherent(x, name, REF))
    }
    #[inline]
    pub(super) fn passed_over(&self, f: FnId, name: u32, x: Ty) -> bool {
        f < self.g.base.fns && self.unstable(f) && self.outdone(name, x)
    }
    /// Has a trait in scope a fn `name` that may be used, so that an unstable one of another trait is passed over?
    #[cold]
    fn outdone(&self, name: u32, x: Ty) -> bool {
        let mut l = self.named(name, x);
        while let Some((_, m)) = l.next(self.g) {
            if dk(m) == d::FN && !self.unstable(FnId::of(m)) {
                return true;
            }
        }
        false
    }
    #[inline]
    fn unstable(&self, f: FnId) -> bool {
        if f >= self.g.base.fns || !self.newfn(f) {
            return false;
        }
        let ask = || crate::collect::is_unstable(self.g, f, self.p);
        // For the program's own code only the fn matters.
        if !self.g.own(self.p) {
            return ask();
        }
        !self.g.in_lib(self.module) && self.asked_once(f.bits(), UNSTABLE, ask)
    }
    /// An unstable fn or constant `x` of the library, where a trait may have an item of that name: that one goes first.
    #[inline]
    fn yields_to(&self, x: Def, name: u32) -> bool {
        if dk(x) == d::CONST {
            return self.new_const(x, name);
        }
        dk(x) == d::FN && di(x) < self.g.base.fns.row() && self.in_traits(name) && self.unstable(FnId::of(x))
    }
    #[cold]
    fn new_const(&self, x: Def, name: u32) -> bool {
        di(x) < self.g.base.consts.row()
            && self.in_traits(name)
            && !self.g.in_lib(self.module)
            && self.asked_once(x.bits(), NEWITEM, || crate::collect::unstable_item(self.g, x, self.p))
    }
    /// Does type `x` itself have method `name`, taking `self` as `rm` says (0 by value, else kind of reference)?
    fn has_inherent(&mut self, x: Ty, name: u32, rm: u32) -> bool {
        if let (0, Some(a)) = (mods(x), self.adt_of(x)) {
            let mut f = self.assoc(self.g.adts[a].ty, name);
            if dk(f) == d::CANDS {
                f = self.pick(f, x, self.p);
            }
            if dk(f) != d::FN {
                return false;
            }
            // Alone, but for other arguments of the type.
            let of = self.g.fns[FnId::of(f)].self_ty;
            if of != x && !self.g.canon(of) && !self.may_be(of, x) {
                return false;
            }
            if !self.g.sigs.peek() {
                crate::ceval::early_sig(self.g, FnId::of(f));
            }
            let i = FnId::of(f);
            let f = &self.g.fns[i];
            if !self.g.canon(f.self_ty) && !self.may_be(f.self_ty, x) {
                return false;
            }
            return f.has_self
                && self.g.by(f) == rm
                && !self.g.odd_self(f)
                && self.g.sees(f.vis & !LEAK, self.module)
                && !self.unstable(i)
                && self.reaches(f, x);
        }
        if self.on() {
            let o = self.own_prim(x, name);
            if o != Ty::NONE {
                let mut f = self.assoc(o, name);
                if dk(f) == d::CANDS {
                    f = self.pick(f, x, self.p);
                }
                if dk(f) == d::FN {
                    if !self.g.sigs.peek() {
                        crate::ceval::early_sig(self.g, FnId::of(f));
                    }
                    let i = FnId::of(f);
                    let f = &self.g.fns[i];
                    let asks = f.np != 0 && self.g.hasj(f.ret) && self.asks(f.ret);
                    return f.has_self
                        && self.g.by(f) == rm
                        && !self.g.odd_self(f)
                        && !self.unstable(i)
                        && (!asks || self.returns(f, x));
                }
            }
        }
        mods(x) == 0 && is_int(x) && rm == 0 && matches!(name, s::WADD | s::WSUB | s::WMUL | s::WNEG)
    }
    /// Both traits are here through `use m::*`, under the same name: is it `a` that has it?
    #[cold]
    #[inline(never)]
    fn shadows(&self, a: TraitId, b: TraitId) -> bool {
        if a.min(b) < NBT {
            return false;
        }
        let n = self.g.traits[a].name;
        if a == b || n != self.g.traits[b].name {
            return false;
        }
        // To name it would be ambiguous, but here the first import counts.
        let mut m = self.module;
        loop {
            let r = self.g.lookup(m, n, 0);
            if r.is_some() {
                return r == mkdef(d::TRAIT, a.bits());
            }
            if !self.g.modules[m as usize].block {
                return false;
            }
            m = self.g.modules[m as usize].parent;
        }
    }
    /// May `x` implement trait `tr`, by a bound on it (`env`) or else by an impl of a trait in scope?
    /// Is trait `tr` in scope here, so that its methods can be called?
    pub(super) fn is_in_scope(&mut self, tr: TraitId) -> bool {
        !((tr > CLONE || self.g.prel.peek() != 0 && self.g.prel_in(self.module) == NONE)
            && Some(tr) != self.own
            && (self.scoped(self.module, SCOPE | tr.bits(), 0).is_none()
                || self.g.modules[self.module as usize].globs != 0 && self.hidden(tr))
            && !self.by_alias(tr)
            && !self.implemented_around(tr))
    }
    fn applies(&mut self, tr: TraitId, x: Ty, env: bool) -> bool {
        if env
            && !self
                .env
                .iter()
                .any(|b| b.tr == tr && self.same(self.trself(tr, b.args), x) == Answer::Yes)
        {
            return false;
        }
        // Bounds on a parameter bring its methods with them; those on other types do not.
        if (!env || !x.is_param() && !self.dynamic(x)) && !self.is_in_scope(tr) {
            return false;
        }
        if env {
            return !self.dynamic(x) || self.of_its_trait(tr, x);
        }
        if self.g.traits[tr].np == 1 && self.g.ready.peek() >= 2 && !self.coh {
            let x = self.sh(x);
            if self.conc(x) {
                return self.g.holds(tr.into(), x, 0);
            }
        }
        let (l, m, known) = (self.ltl.len(), self.lt.len(), (self.env.len(), self.seenp.len()));
        let a = self.fresh_on(x, self.g.traits[tr].np);
        let a = self.trref(tr, a);
        self.fuel = FUEL;
        // Only asked: nothing of it may stay in `pending`.
        let old = std::mem::replace(&mut self.spec, true);
        let r = match self.select(tr, a, 0) {
            Pick::No => false,
            Pick::Impl(i, gv) => self.told_by_bounds(i, gv, 0),
            _ => true,
        };
        self.spec = old;
        self.ltl.truncate(l);
        self.cut_lt(m);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        r
    }
    /// Impl `i` may be the one, with `gv`. Is that so still when `P: Deref<Target = A>` has told what `A` is, of which
    /// another bound asks something? The same then for the impls that those need.
    fn told_by_bounds(&mut self, i: TImplId, gv: u32, depth: u32) -> bool {
        let g = self.g;
        let im = g.timpls[i];
        let l = g.bounds.slice(im.b0 as usize, im.nb as usize);
        let mut told = false;
        for b in l.iter().filter(|b| b.tr.as_item().is_some()) {
            let a = self.inst(b.args, gv);
            let (of, is) = self.pair(a);
            let is = self.sh(is);
            if !self.is_var(is) || self.norm(of, false).is_local() {
                continue;
            }
            let t = self.proj(b.tr.expect_item(), of, self.p);
            told |= self.unify(is, t);
        }
        l.iter().all(|b| {
            let a = self.inst(b.args, gv);
            if b.tr.as_operator().is_some() {
                return true;
            }
            if !b.tr.is_trait() || depth == 3 {
                return !told || self.may(b.tr, a, 1);
            }
            match self.select(b.tr.expect_trait(), a, 1) {
                Pick::No => false,
                Pick::Impl(i, gv) => self.told_by_bounds(i, gv, depth + 1),
                _ => true,
            }
        })
    }
    /// Is the item in the body of a fn of an impl of trait `tr`? Then the trait is in scope as in that fn itself,
    /// unless another impl is in between.
    #[cold]
    fn implemented_around(&self, tr: TraitId) -> bool {
        let g = self.g;
        // Whether this item is in an impl or a trait itself.
        let mut within = self.own.or(self.trown).is_some() || self.self_ty != Ty::NONE;
        let mut m = self.module;
        while !within && m != 0 && m != NONE {
            if !g.modules[m as usize].block {
                m = g.modules[m as usize].parent;
                continue;
            }
            let Some(f) = g.fn_around_block(m) else { return false };
            let around = &g.fns[f];
            if around.home.is_impl() {
                return g.timpls[around.home.expect_impl()].tr == tr;
            }
            within = !around.home.is_own() || around.self_ty != Ty::NONE;
            m = around.module;
        }
        false
    }
    /// Trait `tr` is in scope. Does it only come from globs, to a module that has something else of this name, itself
    /// or by an earlier glob?
    #[inline(never)]
    fn hidden(&self, tr: TraitId) -> bool {
        let (g, n, mut m) = (self.g, self.g.traits[tr].name, self.module);
        let mut hid = false;
        loop {
            if g.names.get(m, SCOPE | tr.bits()).ty.is_some() {
                return false;
            }
            if g.modules[m as usize].globs != 0
                && g.lookup_globs::<false, false>(m, SCOPE | tr.bits(), 0, m).0 != Def::NONE
            {
                let own = g.names.get(m, n).ty;
                // It may come under another name, or as `_`.
                if own.is_none() {
                    if !g.outrun(m, tr) {
                        return false;
                    }
                } else if own == mkdef(d::TRAIT, tr.bits())
                    || dk(own) == d::IMPORT
                    || g.lookup_globs::<false, false>(m, n, 0, m).0 != mkdef(d::TRAIT, tr.bits())
                {
                    return false;
                }
                hid = true;
            }
            if !g.modules[m as usize].block {
                return hid;
            }
            m = g.modules[m as usize].parent;
        }
    }
    /// Is an alias in scope that stands for trait `tr`, among others?
    #[inline]
    fn by_alias(&self, tr: TraitId) -> bool {
        !self.g.stands.is_empty()
            && self
                .g
                .stands
                .iter()
                .any(|x| x.0 == tr && self.scoped(self.module, SCOPE | x.1.bits(), 0).is_some())
    }
    #[inline]
    fn no_targs(&self, tk: u32) {
        if !self.targs.is_empty() {
            crate::wording::wrong_count(tk, "item", "", "generic", (0, 0), self.targs.len() as u32).raise();
        }
    }
    fn bind_targs(&mut self, tk: u32, f: &Func, gv: u32) {
        if self.targs.is_empty() {
            return;
        }
        let (nig, np) = (f.nig as u32, f.np as u32);
        let mut l = std::mem::take(&mut self.targs);
        let np = if f.anon {
            let mut n = nig;
            if f.gt != 0 {
                self.g.generics(f.gt, |_, _| n += 1);
            }
            n
        } else {
            np
        };
        if l.len() as u32 != np - nig {
            let takes = (np - nig, np - nig);
            crate::wording::wrong_count(tk, crate::wording::kind_of_fn(f), "", "generic", takes, l.len() as u32)
                .raise();
        }
        self.fit(f.gt, f.module, &mut l, tk);
        for (i, t) in l.into_iter().enumerate() {
            let v = self.ltl[(gv + nig) as usize + i];
            self.unify(v, t);
        }
    }
    /// A call with constants of the fn among its arguments, those of numbers `l`.
    #[cold]
    #[inline(never)]
    fn legacy(&mut self, f: FnId, gv: u32, l: &[usize], dst: Dst, want: Ty) -> E {
        let (g, tk, base) = (self.g, self.p, self.args.len());
        let fun = &g.fns[f];
        let end = tk + self.t().payload();
        // First the constants: types of parameters depend on them.
        let (mut at, mut q) = (vec![], tk + 1);
        while q < end {
            at.push(q);
            q = g.skip_expr(q);
            if q < end {
                if g.tok(q) != k::COMMA {
                    fail(q, "expected `,` or `)`");
                }
                q += 1;
            }
        }
        if at.len() != fun.params.len() as usize + l.len() {
            self.arity(fun.params.len() + l.len() as u32);
        }
        let mut targs = vec![];
        for (i, &n) in l.iter().enumerate() {
            self.p = at[n];
            let t = self.carg_expr(f.def(), i);
            if !matches!(self.t(), k::COMMA) && self.p != end {
                self.err("expected `,` or `)`");
            }
            targs.push(t);
        }
        self.targs = targs;
        self.bind_targs(tk, fun, gv);
        let mut k = 0;
        for (i, &q) in at.iter().enumerate() {
            if l.contains(&i) {
                continue;
            }
            self.p = q;
            let pt = self.inst(g.list(fun.params)[k as usize], gv);
            let h = self.hints.len();
            self.arg(pt, h);
            k += 1;
        }
        self.p = end - 1;
        self.call(f, base, k, dst, gv, want)
    }
    fn arg1(&mut self, ty: Ty) -> E {
        let ns = std::mem::replace(&mut self.nostruct, false);
        self.p += 1;
        let e = self.expr(ty, ND);
        self.eat(k::COMMA);
        self.nostruct = ns;
        let e = self.coerce(e, ty);
        self.rv(e)
    }
    fn close(&mut self, end: u32, e: E) -> E {
        if self.tl_on {
            self.tl.flush();
        }
        if self.p != end {
            self.err("expected `)`");
        }
        self.p += 1;
        e
    }

    // ---- paths
    fn path(&mut self) -> P {
        if self.p >= self.sited {
            return self.at_site(|s| s.path1());
        }
        self.path1()
    }
    /// Reads the path at the cursor, which is in an expansion, with `f`: names in it may be those that a `macro` sees.
    #[cold]
    fn at_site<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = (self.module, self.home);
        let m = if self.home == NONE { self.module } else { self.home };
        let s = self.g.near(self.p, m, self.t().payload());
        (self.module, self.home) = (s, if s == m { NONE } else { m });
        let r = f(self);
        (self.module, self.home) = old;
        r
    }
    /// Can what is visible in `vis` be seen from the token at `tk`?
    #[cold]
    fn sees_at(&self, vis: u32, tk: u32) -> bool {
        let m = if self.home == NONE { self.module } else { self.home };
        self.g.sees(vis, if tk >= self.sited { self.g.site(tk, m) } else { m })
    }
    fn path1(&mut self) -> P {
        let t = self.t();
        let sym = t.payload();
        let start = self.p;
        self.p += 1;
        self.pty = Ty::NONE;
        self.targs.clear();
        if self.t() != k::PATH || t == k::LT || t == k::SHL {
            if t.kind() == k::IDENT {
                let v = self.var_at(start, sym);
                if v != 0 && !(self.t().kind() == k::LC && !self.nostruct) {
                    if self.tl_on {
                        self.tl_var(start, v - 1);
                    }
                    return P::Var(v - 1);
                }
                if let Some((t, c)) = self.cpar(sym) {
                    return P::Par(t, c);
                }
                let v = self.scoped(self.module, sym, 1);
                if self.g.modules[self.module as usize].globs != 0 {
                    self.using(v, start);
                }
                if v.is_none() && self.t().kind() == k::LC && self.psc.iter().any(|x| x.0 == sym) {
                    fail(
                        start,
                        format!("expected struct, variant or union type, found type parameter `{}`", self.g.name(sym)),
                    );
                }
                return P::Def(
                    if v.is_none() || self.t().kind() == k::LC {
                        self.scoped(self.module, sym, 0)
                    } else {
                        Def::NONE
                    },
                    v,
                );
            }
            if sym == s::SELF {
                let v = self.var_at(start, sym);
                if v != 0 {
                    if self.tl_on {
                        self.tl_var(start, v - 1);
                    }
                    return P::Var(v - 1);
                }
                CompileError::new(start, "cannot find value `self` in this scope")
                    .with_code(424)
                    .raise();
            }
            if sym == s::SELFTY && self.self_ty != Ty::NONE {
                let ty = self.self_ty;
                if mods(ty) != 0 {
                    fail(start, "expected value");
                }
                let ty = self.tdef(ty).ty();
                let c = if let Some(Tk::Struct(a)) = self.g.itself(ty) {
                    if self.g.adts[a].kind != Form::Named {
                        if self.g.adts[a].module != self.module {
                            self.self_ctor(a, start);
                        }
                        a.def()
                    } else {
                        Def::NONE
                    }
                } else {
                    Def::NONE
                };
                return P::Def(ty.def(), c);
            }
            if sym == s::SELFTY && t.kind() == k::KW && self.t().kind() == k::LP {
                let ty = self.outer_self(start);
                if ty != Ty::NONE {
                    self.self_ty = ty;
                    self.p = start;
                    let r = self.path1();
                    self.self_ty = Ty::NONE;
                    return r;
                }
            }
            if t == k::LT || t == k::SHL {
                self.p -= 1;
                self.open_lt();
                return self.qpath();
            }
            if t == k::PATH {
                return self.crate_path(start);
            }
            return self.path_in(start);
        }
        if !self.psc.is_empty() {
            if let Some(x) = self.psc.iter().rev().find(|x| x.0 == sym) {
                let ty = x.1;
                return self.tyrel(ty, sym == s::SELFTY);
            }
        }
        if sym == s::SELFTY
            && self.self_ty != Ty::NONE
            && (self.own.is_some() && self.peek(2) == k::PATH && !self.at_lt(3)
                || matches!(self.peek(2).kind(), k::LC | k::PATH) && self.lit_of_assoc()
                || self.hides && self.t() == k::PATH && self.peek(2).kind() != k::LC
                || mods(self.self_ty) != 0
                || !matches!(self.g.itself(self.self_ty), Some(Tk::Struct(_) | Tk::Enum(_) | Tk::App(..))))
        {
            return self.tyrel(self.self_ty, true);
        }
        let cur = if sym == s::SELFTY {
            let t = self.self_ty;
            self.tdef(t)
        } else {
            self.first(self.module, sym, 0)
        };
        self.segments(start, sym, cur)
    }
    /// Is `Self::X {`, with the cursor behind `Self`, about an associated type?
    #[cold]
    fn lit_of_assoc(&mut self) -> bool {
        let behind = if self.peek(2) == k::PATH {
            self.at_lt(3) && self.g.tok(self.g.skip_angles(self.p + 3)).kind() == k::LC
        } else {
            true
        };
        behind && self.own.is_some() && !self.nostruct && {
            let t = self.tdef(self.self_ty).ty();
            self.assoc(t, self.peek(1).payload()).is_none()
        }
    }
    /// `::x..`: the name of a crate.
    #[cold]
    fn crate_path(&mut self, start: u32) -> P {
        let sym = self.ident();
        let q = self.p - 1;
        let cur = self.g.colons(self.module, q, sym, 0);
        if self.t() != k::PATH {
            return P::Def(cur, self.g.colons(self.module, q, sym, 1));
        }
        self.segments(start, sym, cur)
    }
    /// `Self(..)` at `p` in an item in a body: rustc still takes the type of the impl around it, if that has no
    /// parameters.
    #[cold]
    #[inline(never)]
    fn outer_self(&mut self, p: u32) -> Ty {
        let g = self.g;
        let mut q = crate::attrform::around(g, p);
        while q != 0 {
            let mut h = q;
            while !matches!(g.tok(h - 1).kind(), k::LC | k::RC | k::SEMI | k::EOF) {
                h -= 1;
            }
            if let Some(i) = (h..q).find(|i| g.tok(*i) == kw(s::IMPL)) {
                if g.tok(i + 1) == k::LT {
                    return Ty::NONE;
                }
                let old = std::mem::replace(&mut self.p, (i..q).find(|i| g.tok(*i) == kw(s::FOR)).unwrap_or(i) + 1);
                let ty = self.ty();
                self.p = old;
                return ty;
            }
            q = crate::attrform::around(g, q);
        }
        Ty::NONE
    }
    /// `Self` as the constructor of tuple struct `a`, which is not of this module.
    #[cold]
    fn self_ctor(&self, a: AdtId, tk: u32) {
        let a = &self.g.adts[a];
        if self.t().kind() != k::LC && !self.g.sees(self.g.names.get(a.module, a.name).vvis, self.module) {
            self.private(self.g.names.get(a.module, a.name).val, a.name, tk);
        }
    }
    /// The rest of a path whose first segment `sym` is `cur`; the cursor is at `::`.
    #[inline(always)]
    fn segments(&mut self, start: u32, sym: u32, mut cur: Def) -> P {
        if self.at_lt(1) {
            // `f::<T>` or `Type::<T>::..`
            self.p += 1;
            self.argof = cur;
            if dk(cur) != d::TYPE {
                let v = self.scoped(self.module, sym, 1);
                if dk(v) == d::FN {
                    self.argof = v;
                }
            }
            let l = self.targ_list();
            if self.t() != k::PATH {
                self.targs = l;
                return P::Def(cur, self.scoped(self.module, sym, 1));
            }
            if dk(cur) == d::TRAIT {
                self.used = true;
                self.tq = l;
            } else if dk(cur) == d::ALIAS {
                let t = self.applied_alias(AliasId::of(cur), l, start, true);
                match self.nominal(t) {
                    Some(x) => cur = x,
                    _ => return self.tyrel(t, false),
                }
            } else if dk(cur) != d::TYPE {
                self.no_type_for_arguments(start, cur);
            } else {
                self.pty = self.apply(start, cur.ty(), &l);
            }
        }
        if cur.is_none()
            && sym == s::CORE
            && self.peek(1) == tok(k::IDENT, s::MEM)
            && self.peek(3) == tok(k::IDENT, s::SIZE_OF)
        {
            self.p += 4;
            self.want(k::PATH, "`::<`");
            if !self.at_lt(0) {
                self.err("expected `<`");
            }
            self.open_lt();
            let ty = self.ty();
            self.close_gt();
            return P::SizeOf(ty);
        }
        let mut sup = sym == s::SUPER || sym == s::SELF;
        while self.eat(k::PATH) {
            if cur.is_none() && self.t().kind() != k::MACID {
                self.not_found(start, "value");
            }
            if dk(cur) == d::ALIAS {
                let t = self.applied_alias(AliasId::of(cur), vec![], start, true);
                match self.nominal(t) {
                    Some(x) => cur = x,
                    _ => {
                        self.p -= 1;
                        return self.tyrel(t, false);
                    }
                }
            }
            let t = self.t();
            if dk(cur) == d::TRAIT {
                if let Some(ty) = self.bare_owner(TraitId::at(di(cur) as u32), t, start) {
                    self.p -= 1;
                    return self.tyrel(ty, false);
                }
            }
            if !matches!(t.kind(), k::IDENT | k::KW) {
                if t.kind() == k::MACID {
                    self.p = start;
                    return P::Mac;
                }
                self.err(if t.kind() == k::LP {
                    "parenthesized type parameters may only be used with a `Fn` trait"
                } else {
                    "expected path segment"
                });
            }
            self.p += 1;
            if sup && t == kw(s::SUPER) {
                cur = self.up(cur);
                continue;
            }
            if t.kind() == k::KW {
                let n = self.g.name(t.payload());
                fail(
                    self.p - 1,
                    if matches!(t.payload(), s::CRATE | s::SELF | s::SUPER) {
                        format!("`{n}` in paths can only be used in start position")
                    } else {
                        format!("expected identifier, found keyword `{n}`")
                    },
                );
            }
            sup = false;
            if self.t() == k::PATH && self.at_lt(1) {
                if dk(cur) == d::MOD && self.p == start + 3 && self.of_prim(di(cur) as u32, sym, t.payload()) {
                    self.p = start + 1;
                    return self.segments(start, sym, prim(sym));
                }
                self.p += 1;
                self.argof = self.arg_owner(cur, t.payload());
                let l = self.targ_list();
                if self.t() == k::PATH {
                    cur = self.member(cur, t.payload(), 0);
                    if dk(cur) == d::TRAIT {
                        self.used = true;
                        self.tq = l;
                        continue;
                    }
                    if dk(cur) == d::ALIAS {
                        let t = self.applied_alias(AliasId::of(cur), l, start, true);
                        match self.nominal(t) {
                            Some(x) => cur = x,
                            _ => return self.tyrel(t, false),
                        }
                        continue;
                    }
                    if dk(cur) != d::TYPE {
                        self.no_type_for_arguments(start, cur);
                    }
                    self.pty = self.apply(start, cur.ty(), &l);
                    continue;
                }
                self.targs = l;
            }
            if self.t() != k::PATH {
                if dk(cur) == d::TYPE {
                    let ty = cur.ty();
                    if ty.is_prim() {
                        if is_int(ty) && (t.payload() == s::MIN || t.payload() == s::MAX) {
                            return P::MinMax(ty, t.payload() == s::MAX);
                        }
                        if self.has_builtin(ty, t.payload()) {
                            return P::Method(ty, t.payload());
                        }
                    }
                    let mut r = self.g.names.get(Owner::of_type(ty), t.payload()).val;
                    if self.g.unseen.name && r.is_some() && ty.is_prim() && self.unseen(ty, t.payload()) {
                        r = Def::NONE;
                    }
                    if dk(r) == d::CANDS {
                        r = self.pick(r, self.pty, self.p - 1);
                    } else if self.pty != Ty::NONE && r.is_some() && !self.of_pty(r) {
                        r = Def::NONE;
                    }
                    let hid = r.is_some() && !self.usable(r);
                    let found = r;
                    let mut old = if r.is_some() && !hid && self.yields_to(r, t.payload()) {
                        r
                    } else {
                        Def::NONE
                    };
                    if r.is_some() && !hid && old.is_none() && self.in_traits(t.payload()) && self.asks_more(r) {
                        if self.pty == Ty::NONE {
                            self.pty = match self.adt_of(ty) {
                                Some(a) if self.g.adts[a].np != 0 => {
                                    let n = self.g.adts[a].np;
                                    let s = self.fresh(n);
                                    self.newlt(Lt::App(a, Elems::own(s, n)))
                                }
                                _ => ty,
                            };
                        }
                        if !self.item_reaches(r, self.pty) {
                            old = r;
                        }
                    }
                    if hid || old.is_some() {
                        r = Def::NONE;
                    }
                    if r.is_none() && self.in_traits(t.payload()) {
                        if self.pty == Ty::NONE {
                            self.pty = match self.adt_of(ty) {
                                Some(a) if self.g.adts[a].np != 0 => {
                                    let n = self.g.adts[a].np;
                                    let s = self.fresh(n);
                                    self.newlt(Lt::App(a, Elems::own(s, n)))
                                }
                                _ => ty,
                            };
                        }
                        r = self.trait_item(self.pty, t.payload(), self.p - 1);
                    }
                    if hid && r.is_none() {
                        self.private(found, t.payload(), self.p - 1);
                    }
                    if r.is_none() {
                        r = old;
                    }
                    if self.of_older(cur) || dk(r) == d::FN {
                        self.using(r, self.p - 1);
                    }
                    return P::Def(Def::NONE, r);
                }
                if dk(cur) == d::MOD && self.p == start + 3 && self.of_prim(di(cur) as u32, sym, t.payload()) {
                    self.p = start + 1;
                    return self.segments(start, sym, prim(sym));
                }
                if dk(cur) == d::TRAIT {
                    self.fn_member(TraitId::at(di(cur) as u32));
                    let r = self.g.names.get(Owner::of_trait(TraitId::of(cur)), t.payload()).val;
                    self.using(r, self.p - 1);
                    return P::Def(Def::NONE, r);
                }
                return self.both(cur, t.payload());
            }
            cur = self.member(cur, t.payload(), 0);
        }
        unreachable!()
    }
    /// `use std::f64;`: what the module `m` of the name `sym` of a primitive type does not have the type may have.
    #[cold]
    fn of_prim(&self, m: u32, sym: u32, name: u32) -> bool {
        prim(sym).is_some() && (0..2).all(|ns| self.g.lookup(m, name, ns).is_none())
    }
    /// Was `Self` all of the type at `q`, perhaps as a macro fragment?
    fn just_self(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        self.g.tok(q) == kw(s::SELFTY) && matches!(self.g.tok(q + 1).kind(), k::NTC | k::GT | k::GE | k::SHR | k::SHREQ)
    }
    /// `<T>::item` or `<T as Trait>::item`, after the `<`.
    #[inline(never)]
    fn qpath(&mut self) -> P {
        let q = self.p;
        let ty = self.ty_unsized();
        if !self.eat(kw(s::AS)) {
            let own = self.just_self(q);
            self.close_gt();
            return self.tyrel(ty, own);
        }
        let b = self.trait_ref0(ty, true);
        if self.constrained() {
            self.err("associated item constraints are not allowed here");
        }
        self.close_gt();
        self.want(k::PATH, "`::`");
        let sym = self.ident();
        self.targs.clear();
        // Of a type in the middle of the path they are its own, see `own_args`.
        let inner = self.t() == k::PATH && (!self.at_lt(1) || self.g.tok(self.g.skip_angles(self.p + 1)) == k::PATH);
        if !inner && self.t() == k::PATH {
            self.p += 1;
            self.targs = self.targ_list();
        }
        if inner {
            let t = self.item_ty(b, sym, self.p - 1);
            return self.tyrel(t, false);
        }
        self.pty = ty;
        if let Lt::Tuple(s) = self.lk_any(b.args) {
            if self.g.traits[b.tr.expect_trait()].np != 1 {
                self.used = true;
                self.tq = (1..s.len()).map(|i| self.telem(s, i)).collect();
            }
        }
        self.fn_member(b.tr.expect_trait());
        let r = self.g.names.get(Owner::of_trait(b.tr.expect_trait()), sym).val;
        self.using(r, self.p - 1);
        P::Def(Def::NONE, r)
    }
    /// Rest of a path after a type that is not (just) a definition; the cursor is at `::`.
    #[inline(never)]
    fn tyrel(&mut self, ty: Ty, kwself: bool) -> P {
        self.want(k::PATH, "`::`");
        let tk = self.p;
        let sym = self.ident();
        self.targs.clear();
        // Of a type in the middle of the path they are its own, see `own_args`.
        let inner = self.t() == k::PATH && (!self.at_lt(1) || self.g.tok(self.g.skip_angles(self.p + 1)) == k::PATH);
        if !inner && self.t() == k::PATH {
            self.p += 1;
            self.targs = self.targ_list();
        }
        if inner {
            let t = self.assoc_ty(ty, sym, kwself, tk);
            return self.tyrel(t, false);
        }
        // An impl may be of an opaque type that this fn defines.
        let ty = if kwself && self.hides { self.with_vars(ty) } else { ty };
        let ty = self.sh(ty);
        self.pty = ty;
        if mods(ty) == 0 && is_int(ty) && (sym == s::MIN || sym == s::MAX) {
            return P::MinMax(ty, sym == s::MAX);
        }
        if self.has_builtin(ty, sym) {
            return P::Method(ty, sym);
        }
        let mut r = match self.adt_of(ty) {
            Some(a) if mods(ty) == 0 => self.assoc(self.g.adts[a].ty, sym),
            _ if self.on() => match self.own_prim(ty, sym) {
                Ty::NONE => Def::NONE,
                o => self.assoc(o, sym),
            },
            _ => Def::NONE,
        };
        if dk(r) == d::CANDS {
            r = self.pick(r, ty, tk);
        }
        let hid = r.is_some() && !self.usable(r);
        let old = if r.is_some()
            && !hid
            && (self.yields_to(r, sym) || self.in_traits(sym) && self.asks_more(r) && !self.item_reaches(r, ty))
        {
            r
        } else {
            Def::NONE
        };
        let found = r;
        if r.is_none() || hid || old.is_some() {
            r = self.trait_item(ty, sym, tk);
        }
        if hid && r.is_none() {
            self.private(found, sym, tk);
        }
        if r.is_none() {
            r = old;
        }
        self.using(r, tk);
        // The impl that has it says what the opaque type is.
        if kwself
            && ty.is_local()
            && dk(r) == d::FN
            && self.g.fns[FnId::of(r)].self_ty != Ty::NONE
            && !self.g.hasp(self.g.fns[FnId::of(r)].self_ty)
        {
            self.unify(ty, self.g.fns[FnId::of(r)].self_ty);
        }
        // `T::A { x: 1 }`; `<T>::A {..}` is not stable.
        if r.is_none() && self.t().kind() == k::LC && self.g.tok(tk - 2) != k::GT {
            // Its arguments, as in `Self::A::<'a> {`, are read as those of a type.
            self.targs.clear();
            self.p = tk + 1;
            let t = self.assoc_ty(ty, sym, kwself, tk);
            if let Some(d) = self.nominal(t) {
                return P::Def(d, Def::NONE);
            }
        }
        P::Def(Def::NONE, r)
    }
    /// Is the cursor at a `=`? It may be the end of a `>=`.
    #[inline]
    pub fn at_eq(&self) -> bool {
        self.t() == k::EQ || self.eqp == self.p
    }
    fn close_gt(&mut self) {
        if self.eat(k::GT) {
            return;
        }
        if self.t() == k::SHR {
            self.half = !self.half;
            self.p += !self.half as u32;
            return;
        }
        self.close_eq();
    }
    /// Uses up a `>` of a `>=` or `>>=`; what comes after them is up to `at_eq`.
    #[cold]
    fn close_eq(&mut self) {
        let t = self.t();
        if t == k::SHREQ && !self.half {
            self.half = true;
            return;
        }
        if self.eqp != self.p && (t == k::GE || t == k::SHREQ) {
            self.half = false;
            self.eqp = self.p;
            return;
        }
        self.err(if t == k::PLUS {
            "expected a path on the left-hand side of `+`"
        } else {
            "expected `>`"
        })
    }
    /// `<.. as b>::sym`, a type.
    fn item_ty(&mut self, b: Bound, sym: u32, tk: u32) -> Ty {
        let e = self.g.names.get(Owner::of_trait(b.tr.expect_trait()), sym).ty;
        if e.is_none() {
            fail(
                tk,
                format!(
                    "cannot find associated type `{}` in trait `{}`",
                    self.g.name(sym),
                    self.g.name(self.g.traits[b.tr.expect_trait()].name)
                ),
            );
        }
        let a = self.own_args(ATyId::of(e), b.args, tk);
        let saying = self.trees.hush();
        let r = self.proj(ATyId::of(e), a, tk);
        self.trees.go_on(saying);
        if saying.on {
            self.trees.is(said::Of::Item { it: ATyId::of(e), args: a });
        }
        self.slo.projected = Some((ATyId::of(e), a));
        // A bound may have been read on the way.
        self.nominal_ty = false;
        r
    }
    /// A const named through type `own` (or `NONE`).
    fn const_ref(&mut self, c: ConstId, own: Ty, tk: u32) -> E {
        if self.g.consts[c].np == 0 {
            return self.const_place(c);
        }
        self.const_gen(c, own, tk)
    }
    /// One that depends on type parameters: known now if its arguments are, else an instruction for the instance.
    #[inline(never)]
    fn const_gen(&mut self, c: ConstId, own: Ty, tk: u32) -> E {
        let g = self.g;
        let (a, ty) = self.const_args(c, own, tk);
        if self.conc(a) {
            let v = crate::ceval::inst(g, c, a);
            let x = &g.kinsts[v as usize]; // `obj` may still change if it is a scalar
            if x.scalar {
                return E::new(ty, S(self.imm(x.val)));
            }
            return self.const_use(E::new(ty, L(mk(OBJ, x.obj.get()), 0)), x.holds);
        }
        self.const_late(c, a, ty)
    }
    fn const_late(&mut self, c: ConstId, a: Ty, ty: Ty) -> E {
        // Pointers, also those to fns, are relocated: not known as a number.
        if self.cls(ty) == Cls::Scalar && mods(self.sh(ty)) == 0 && !matches!(self.lk(self.sh(ty)), Lt::FnPtr(_, _)) {
            return E::new(ty, S(self.raw(op::ACONST, 0, ty, c.bits(), a.bits())));
        }
        let r = self.raw(op::ACADDR, 0, t::USIZE, c.bits(), a.bits());
        self.roots.push((r, ty));
        self.const_use(E::new(ty, L(r, 0)), 3)
    }
    /// The const at the place `e`, in which there may be what `holds` says. One that `&` can change is copied at once,
    /// others when they are (`own`). One that is not known yet is copied by its type; if it turns out to hold neither,
    /// `PICK` takes the shared one. What needs drop waits for `addr_of`, since nobody may borrow it.
    fn const_use(&mut self, e: E, holds: u8) -> E {
        let t = self.sh(e.ty());
        if self.cmode || self.is_var(t) || self.cls(t) != Cls::Agg {
            return self.pre(e);
        }
        let (nd, cells) = (self.nd(t), t.is_local() || self.g.cells(t));
        if !nd && !cells {
            return self.pre(e);
        }
        if holds == 0 {
            return e;
        }
        let L(p, _) = e.v() else { return self.pre(e) };
        let late = rk(p) != OBJ;
        if late && nd || !cells || holds & 1 == 0 {
            return self.pre(e);
        }
        let L(q, _) = self.temp(e).v() else { unreachable!() };
        if late {
            E::new(e.ty(), L(self.e2(op::PICK, t::USIZE, p, q), 0))
        } else {
            E::new(e.ty(), M(q, 0))
        }
    }
    /// The arguments (a tuple type) and the type of const `c`, which has type parameters around it, named through
    /// `own`.
    fn const_args(&mut self, c: ConstId, own: Ty, tk: u32) -> (Ty, Ty) {
        let g = self.g;
        crate::ceval::need(g, c);
        let k = g.consts[c].clone();
        let gv = self.fresh(k.np);
        if k.home.as_trait().is_some() {
            if own != Ty::NONE {
                self.ltl[gv as usize] = own;
            }
            let mut l = std::mem::take(&mut self.tq);
            if !l.is_empty() {
                self.path_defaults(k.home.expect_trait(), gv, &mut l);
            }
            if !l.is_empty() && l.len() as u32 + 1 != k.np {
                fail(tk, "wrong number of generic arguments for the trait");
            }
            for (i, t) in l.into_iter().enumerate() {
                let v = self.ltl[gv as usize + 1 + i];
                self.unify(v, t);
            }
            let tr = k.home.expect_trait();
            let a = self.trref(tr, gv);
            self.oblige(tr.into(), a, Written::at(tk));
        } else if own != Ty::NONE {
            let st = self.inst(k.self_ty, gv);
            self.unify(st, own);
        }
        if k.home.is_own() && k.nb != 0 {
            self.oblige_const(c, gv);
        }
        let l: Vec<Ty> = (gv..gv + k.np).map(|i| self.norm(self.ltl[i as usize], false)).collect();
        let a = self.tuple(&l);
        if self.tl_on {
            self.tl.of_const = a;
        }
        (a, self.inst(k.ty, gv))
    }
    /// Const or static `c`, named by a closure in its own value: it is there before the closure is called.
    #[cold]
    fn const_own(&mut self, c: ConstId) -> E {
        let k = self.g.consts[c].clone();
        if k.kind.is_static() {
            return E::new(k.ty, L(mk(OBJ, k.obj), 0));
        }
        let none = self.g.intern_tuple(&[]);
        if self.cls(k.ty) == Cls::Scalar && mods(k.ty) == 0 && !matches!(self.lk(k.ty), Lt::FnPtr(_, _)) {
            return E::new(k.ty, S(self.raw(op::ACONST, 0, k.ty, c.bits(), none.bits())));
        }
        let r = self.raw(op::ACADDR, 0, t::USIZE, c.bits(), none.bits());
        self.roots.push((r, k.ty));
        self.const_use(E::new(k.ty, L(r, 0)), 3)
    }
    fn const_place(&mut self, c: ConstId) -> E {
        let k = &self.g.consts[c];
        if k.unsaf {
            if !self.uns && !self.raw_static() {
                self.risky(
                    if k.kind == ConstKind::StaticMut {
                        "use of mutable static"
                    } else {
                        "use of extern static"
                    },
                    self.p - 1,
                );
            }
            if k.kind == ConstKind::StaticMut {
                self.of_static_mut();
            }
        }
        if self.g.consts[c].import.is_some() {
            return self.outer_static(c);
        }
        if self.g.consts[c].tls {
            return self.thread_place(c);
        }
        if self.incl && !self.cmode && crate::ceval::within(self.g, c) {
            return self.const_own(c);
        }
        // Of a static another constant needs no more than the address; the evaluator asks for the value when it reads
        // it. Nothing is read of a value without size, but it may be a cycle.
        if self.kclo && !self.g.consts[c].kind.is_static() {
            let t = crate::ceval::type_of(self.g, c);
            return self.const_late(c, self.g.intern(Tk::Tuple(List::EMPTY)), t);
        }
        if (self.cmode || self.kclo) && self.g.consts[c].kind.is_static() {
            crate::ceval::declare(self.g, c);
            if self.cls(self.g.consts[c].ty) == Cls::Unit {
                crate::ceval::need(self.g, c);
            }
        } else {
            crate::ceval::need(self.g, c);
        }
        let c = &self.g.consts[c];
        if c.scalar && !c.kind.is_static() {
            return E::new(c.ty, S(self.imm(c.val)));
        }
        let p = mk(OBJ, c.obj);
        E::new(
            c.ty,
            if !c.kind.is_static() {
                let e = E::new(c.ty, L(p, 0));
                self.const_use(e, c.holds).v()
            } else {
                L(p, 0)
            },
        )
    }
    /// The copy that this thread has of static `c`. On wasm there is one thread.
    #[cold]
    fn thread_place(&mut self, c: ConstId) -> E {
        if self.cmode || self.kctx {
            self.err("thread-local statics cannot be accessed at compile-time");
        }
        crate::ceval::need(self.g, c);
        let k = &self.g.consts[c];
        let p = mk(OBJ, k.obj);
        let y = self.g.layout(k.ty);
        // One without size is the same for all.
        if self.g.target.arch == crate::target::Arch::Wasm32 || y.size == 0 {
            return E::new(k.ty, L(p, 0));
        }
        let p = self.raw(op::THREAD, 0, t::USIZE, p, NOREF);
        E::new(k.ty, L(p, 0))
    }
    /// A static from an `extern` block: one of this program, or behind an address that the loader finds out.
    #[cold]
    fn outer_static(&mut self, c: ConstId) -> E {
        crate::ceval::need(self.g, c);
        let k = &self.g.consts[c];
        if let Some(own) = self.g.meant_static(c) {
            // What counts is how it is declared here.

            let u = std::mem::replace(&mut self.uns, true);
            let v = self.const_place(own).v();
            self.uns = u;
            if !self.cmode {
                return E::new(k.ty, v);
            }
        }
        // No constant can read it. `ceval::publish` or the writers of files make an address in a constant that of the
        // static, not of its slot.
        if self.cmode {
            return E::new(k.ty, L(mk(OBJ, k.obj), 0));
        }
        if k.tls {
            self.err("unsupported: a `thread_local` static of another program");
        }
        // The slot itself is what has the address as its value.
        if k.val != 0 {
            return E::new(k.ty, L(mk(OBJ, k.obj), 0));
        }
        let p = self.load(t::USIZE, mk(OBJ, k.obj), 0);
        E::new(k.ty, L(p, 0))
    }
    fn aggdst(&mut self, ty: Ty, dst: Dst) -> (Dst, V) {
        if dst.p != NOREF {
            (dst, Done)
        } else {
            let d = self.memlocal(ty);
            (d, M(d.p, 0))
        }
    }
    /// Notes the literal after a `-` at `q - 1`, if it is one: it may be one larger.
    fn under_minus(&mut self, tk: u32) -> bool {
        let mut q = tk;
        while matches!(self.g.tok(q).kind(), k::LP | k::NTO) {
            q += 1;
        }
        if matches!(self.g.tok(q).kind(), k::INT | k::INTBIG)
            && if q == tk {
                self.g.tok(q + 1) != k::DOT
            } else {
                matches!(self.g.tok(q + 1).kind(), k::RP | k::NTC)
            }
        {
            self.neg = q;
        }
        self.neg == q
    }
    /// The integer literal `v`.
    #[inline]
    fn int(&mut self, ty: Ty, v: u128, tk: u32) -> E {
        if v > 127 || is_wide(ty) {
            return self.big(ty, v, tk);
        }
        E::new(ty, S(self.imm(v as i64)))
    }
    /// Large ones: they must fit their type.
    #[inline(never)]
    fn big(&mut self, ty: Ty, v: u128, tk: u32) -> E {
        if v > i32::MAX as u128 && ty.is_local() {
            if let Some(to) = self.cast_around(tk) {
                if is_int(to) || is_wide(to) {
                    self.unify(ty, to);
                } else if mods(to) != 0 {
                    self.unify(ty, t::USIZE);
                }
            }
        }
        let (t, neg) = (self.sh(ty), self.neg == tk);
        if is_wide(t) {
            self.fits(t, v - (v != 0 && neg && is_signed(t)) as u128, tk);
            return self.wlit(t, v);
        }
        let r = self.imm(v as i64);
        E::new(
            ty,
            S(if !is_int(t) {
                self.lits.push((ty, v - neg as u128, tk));
                if neg || !self.lax(tk) {
                    r
                } else {
                    self.e1(op::CAST, ty, r, t::I64.bits())
                }
            } else if self.fits(t, v - (neg && is_signed(t)) as u128, tk) {
                r
            } else {
                self.imm(wrap(v as i64, self.g.layout(t).kind))
            }),
        )
    }
    /// What the literal at `tk` is cast to, with nothing around it but `-`, `!`, parentheses and blocks: that tells its
    /// type.
    #[cold]
    fn cast_around(&mut self, tk: u32) -> Option<Ty> {
        let g = self.g;
        let (mut l, mut r) = (tk - 1, tk + 1);
        while g.tok(r) != kw(s::AS) {
            while matches!(g.tok(l), k::MINUS | k::BANG) {
                l -= 1;
            }
            let block = g.tok(r).kind() == k::RC;
            if !matches!((g.tok(l).kind(), g.tok(r).kind()), (k::LP, k::RP) | (k::LC, k::RC) | (k::NTO, k::NTC)) {
                return None;
            }
            let paren = g.tok(l).kind() == k::LP;
            (l, r) = (l - 1, r + 1);
            if block && matches!(g.tok(l), x if x == kw(s::UNSAFE) || x == kw(s::CONST)) {
                l -= 1;
            }
            // A call, or the block of an `if`.
            if paren && matches!(g.tok(l).kind(), k::IDENT | k::MACID | k::RP | k::RB | k::GT | k::SHR | k::NTC)
                || block && !matches!(g.tok(l).kind(), k::LP | k::NTO | k::COMMA | k::EQ | k::MINUS | k::BANG)
            {
                return None;
            }
        }
        let p = std::mem::replace(&mut self.p, r + 1);
        let to = self.ty();
        self.p = p;
        let to = self.sh(to);
        (!to.is_local()).then_some(to)
    }
    /// The value of a literal, also of one that `big` leaves to be cut to its type.
    pub(super) fn lit(&self, r: Ref) -> Option<i64> {
        if rk(r) == TMP {
            let i = self.b.insts[ri(r)];
            if i.op == op::CAST && i.b == t::I64.bits() {
                return self.b.cval(i.a);
            }
        }
        self.b.cval(r)
    }
    /// The lint can be allowed; where it is so in the crate is not looked at. For the library only what it says itself
    /// counts, and for code of an image being made what a program will find later.
    fn lax(&self, tk: u32) -> bool {
        let g = self.g;
        g.syms.find("overflowing_literals").is_some_and(|n| {
            if g.in_core(self.module) {
                g.old.making || g.old.nsym == 0 || n < g.old.nsym
            } else {
                g.old.making || self.module < g.root.peek() || !g.own(tk) || *g.lax.get_or_init(|| g.allows(n))
            }
        })
    }
    /// Is the lint to be told at `tk`? In the program its level there decides, see lint.rs.
    fn judged(&self, tk: u32) -> bool {
        !self.g.old.making && self.module >= self.g.root.peek() && self.g.mine(tk) || !self.lax(tk)
    }
    fn fits(&self, t: Ty, v: u128, tk: u32) -> bool {
        let l = self.g.layout(t);
        let ok = v <= u128::MAX >> (128 - 8 * l.size as u32 + is_signed(t) as u32);
        if !ok && self.judged(tk) {
            denied::found(self.g, tk, crate::lint::l::overflowing_literals, self.range_text(t, v, tk));
        }
        ok
    }
    /// What is said of literal `v` at `tk`, which is too large for a `ty`.
    #[cold]
    fn range_text(&self, ty: Ty, v: u128, tk: u32) -> String {
        let g = self.g;
        let max = u128::MAX >> (128 - 8 * g.layout(ty).size as u32 + is_signed(ty) as u32);
        if g.tok(tk + 1) == kw(s::AS) && g.tok(tk + 2) == tok(k::IDENT, s::TCHAR) {
            "only `u8` can be cast into `char`".into()
        } else if g.tok(tk - 1) == k::DOT2 && v - 1 == max {
            format!("range endpoint is out of range for `{}`", g.tyname(ty))
        } else {
            format!("literal out of range for `{}`", g.tyname(ty))
        }
    }
    fn primary(&mut self, want: Ty, mut dst: Dst) -> E {
        // The value may be of another type, and then has to be converted before it goes there.
        if dst.p != NOREF && !want.is_prim() && self.convertible(want) {
            dst = ND;
        }
        let t = self.t();
        let tk = self.p;
        match t.kind() {
            k::INT => {
                self.p += 1;
                let ty = self.intty(want);
                self.int(ty, t.payload() as u128, tk)
            }
            k::INTBIG => {
                self.p += 1;
                let Some((v, suf)) = int_lit(self.g.lit(t.payload()), 0) else {
                    fail(tk, "integer literal is too large")
                };
                let ty = if suf != 0 {
                    t::I128.nth(suf - s::I128)
                } else {
                    self.intty(want)
                };
                self.int(ty, v, tk)
            }
            k::FLOAT => {
                self.p += 1;
                self.float(want, tk, t.payload())
            }
            k::CHAR => {
                self.p += 1;
                E::new(t::CHAR, S(self.imm(t.payload() as i64)))
            }
            k::BYTE => {
                self.p += 1;
                E::new(t::U8, S(self.imm(t.payload() as i64)))
            }
            k::STR => {
                self.p += 1;
                if self.tl_on {
                    // Else `"abc".len()` in `a + "abc".len()` would be taken for one of `a`.
                    self.tl.flush();
                    self.tl.val = NONE;
                }
                let (o, n) = self.g.str_obj(t.payload());
                E::new(t::STR.with_pointer(REF), F(mk(OBJ, o), self.imm(n as i64)))
            }
            k::BSTR if is_cstr(self.g.lit(t.payload())) => {
                self.p += 1;
                let a = self.g.lang_adt(La::CSTR);
                if a.row() == 0 {
                    self.p -= 1;
                    self.err("there is no `CStr` in this core");
                }
                let (o, n) = self.g.str_obj(t.payload());
                E::new(self.g.adts[a].ty.with_pointer(REF), F(mk(OBJ, o), self.imm(n as i64)))
            }
            k::BSTR => {
                self.p += 1;
                let (o, n) = self.g.str_obj(t.payload());
                E::new(self.intern(Tk::Array(t::U8, Len::of(n))).with_pointer(REF), S(mk(OBJ, o)))
            }
            k::IDENT if t == GENI && self.g.gen_at(tk) => {
                self.p += 1;
                self.async_block(CloKind::Gen, dst)
            }
            k::IDENT | k::LT | k::SHL => self.path_expr(want, dst),
            k::PATH if !self.at_mac_path() => self.path_expr(want, dst),
            k::LP | k::LB | k::LC => {
                if let Some(e) = self.borrowed(tk) {
                    return e;
                }
                match t.kind() {
                    k::LP => self.paren(want, dst),
                    k::LB => self.array(want, dst),
                    _ => self.block(want, dst),
                }
            }
            k::OR | k::OROR => self.closure(want, dst),
            k::LIFE => {
                if t.payload() < NKW && !self.raw_life() {
                    self.err("labels cannot use keyword names");
                }
                self.p += 1;
                self.want(k::COLON, "`:`");
                let l = self.bsym(tk, t.payload());
                if self.t().kind() == k::LC {
                    self.labelled(l, want, dst)
                } else {
                    self.looplike(l, want, dst)
                }
            }
            k::KW => match t.payload() {
                s::TRUE | s::FALSE => {
                    self.p += 1;
                    E::new(t::BOOL, S(self.imm((t == kw(s::TRUE)) as i64)))
                }
                s::SELF | s::SELFTY | s::CRATE | s::SUPER | s::NPRE.. => self.path_expr(want, dst),
                s::IF => self.if_(want, dst),
                s::MATCH => self.match_(want, dst),
                s::MOVE => self.closure(want, dst),
                s::ASYNC if self.async_clo(self.p) => self.closure(want, dst),
                s::CONST if matches!(self.peek(1), x if x == k::OR || x == k::OROR || x == kw(s::MOVE)) => {
                    self.closure(want, dst)
                }
                s::ASYNC if matches!(self.g.tok(self.p + 1), t if t.kind() == k::LC || t == kw(s::MOVE)) => {
                    self.p += 1;
                    self.async_block(CloKind::Async, dst)
                }
                s::ASYNC if self.peek(1) == GENI && self.g.gen_at(self.p + 1) => {
                    self.p += 2;
                    self.async_block(CloKind::AsyncGen, dst)
                }
                s::STATIC if matches!(self.peek(1), x if x == k::OR || x == k::OROR || x == kw(s::MOVE)) => {
                    self.closure(want, dst)
                }
                s::YIELD => self.yield_(None),
                s::CONST if self.peek(1).kind() == k::LC => self.inline_const(want),
                s::UNSAFE => {
                    if let Some(e) = self.borrowed(tk + 1) {
                        return e;
                    }
                    self.p += 1;
                    if self.lnt.is_some() {
                        return self.noted_unsafe(want, dst);
                    }
                    let old = std::mem::replace(&mut self.uns, true);
                    let e = self.block(want, dst);
                    self.uns = old;
                    e
                }
                s::LOOP | s::WHILE | s::FOR => self.looplike(0, want, dst),
                s::TRY if self.peek(1).kind() == k::LC || self.bikeshed(self.p + 1) => self.try_(want, dst),
                s::RETURN => {
                    if self.cmode {
                        self.err("return statement outside of function body");
                    }
                    if let Some(l) = &mut self.lnt {
                        l.leaves(self.g, tk);
                    }
                    self.p += 1;
                    let (rt, was) = (self.ret, self.div);
                    let d = if self.coro.out == Ty::NONE || !self.may_wait(self.p) {
                        self.return_dst()
                    } else {
                        ND
                    };
                    let ns = std::mem::replace(&mut self.nostruct, false);
                    let e = if self.at_end() || self.t() == k::DOT {
                        Self::unit()
                    } else {
                        self.expr(rt, d)
                    };
                    if self.div && !was {
                        if let Some(l) = &mut self.lnt {
                            l.outer(tk);
                        }
                    }
                    self.nostruct = ns;
                    self.tl.rest = NONE;
                    self.ret_(e);
                    self.div = true;
                    Self::never()
                }
                s::BREAK | s::CONTINUE => {
                    self.p += 1;
                    let i = if self.t().kind() == k::LIFE {
                        self.p += 1;
                        self.label_at(self.p - 1)
                    } else {
                        let i = self.cx.iter().rposition(|c| c.label < TRYBIKE);
                        if i.is_some_and(|i| self.cx[i].cond) {
                            fail(tk, "`break` or `continue` with no label in the condition of a `while` loop");
                        }
                        i
                    };
                    let Some(i) = i else {
                        if self.g.tok(self.p - 1).kind() == k::LIFE {
                            self.no_label(self.p - 1);
                        }
                        fail(
                            tk,
                            if self.coro.out != Ty::NONE {
                                let word = self.g.name(t.payload());
                                match self.coro.kind {
                                    CloKind::Async => format!("`{word}` inside `async` block"),
                                    CloKind::Gen | CloKind::AsyncGen => format!("`{word}` inside `gen` block"),
                                    _ => format!("`{word}` inside `coroutine` closure"),
                                }
                            } else {
                                self.outside_loop(t)
                            },
                        )
                    };
                    if self.cx[i].cont == NONE && (t == kw(s::CONTINUE) || self.g.tok(self.p - 1).kind() != k::LIFE) {
                        fail(
                            tk,
                            if t == kw(s::CONTINUE) && self.g.tok(self.p - 1).kind() == k::LIFE {
                                "`continue` pointing to a labeled block".into()
                            } else {
                                format!("unlabeled `{}` inside of a labeled block", self.g.name(t.payload()))
                            },
                        );
                    }
                    if t == kw(s::CONTINUE) {
                        let m = self.cx[i].due;
                        self.exit_to(m);
                        let c = self.cx[i].cont;
                        self.jmp(c);
                        self.div = true;
                        if self.tl_on {
                            self.tl.put(trail::K::Continue, 0, tk, i as u32, 0);
                        }
                        return Self::never();
                    }
                    self.break_(i, false);
                    Self::never()
                }
                s::UNDERSCORE if self.peek(1) == k::EQ => self.destructure(tk, tk + 1),
                _ => self.no_expr(),
            },
            k::DOT2 | k::DOT2EQ if self.on() => self.range_val(None, want),
            k::ODD if t == crate::lex::odd::ANYTHING => {
                self.p += 1;
                if let Some(&(_, ty)) = self.given_types.iter().find(|x| x.0 == tk) {
                    return E::new(ty, self.poison(ty));
                }
                self.div = true;
                Self::never()
            }
            k::HASH => {
                let (q, r) = crate::collect::attrs(self.g, self.p);
                if self.g.tok(q).kind() != k::LC
                    && self.gone != self.p
                    && !self.starts_stmt()
                    && self.listed != self.unwrapped()
                {
                    self.g.needs(self.p, crate::mac::EXPRA);
                }
                if r & crate::attr::TRACK != 0 {
                    self.tracked(q);
                }
                if r & crate::collect::OFF != 0 {
                    if self.elem1 == self.p {
                        self.none = true;
                        self.p = self.g.stmt_end(q);
                        return Self::never();
                    }
                    if self.gone != self.p {
                        self.err("`cfg` is not supported in this position");
                    }
                    self.p = self.g.stmt_end(q);
                    return Self::unit();
                }
                if self.elem1 != self.p && self.gone != self.p && !self.starts_stmt() && self.listed != self.unwrapped()
                {
                    self.no_cfg(self.p, q);
                }
                self.p = q;
                if self.dr {
                    self.unary::<true>(want, dst)
                } else {
                    self.unary::<false>(want, dst)
                }
            }
            _ => self.mac_expr(want, dst),
        }
    }
    fn fneg(&self, ty: Ty, v: i64) -> i64 {
        v ^ 1 << ((8 << (self.kind(ty) & 3)) - 1)
    }
    fn at_end(&self) -> bool {
        matches!(self.t().kind(), k::EOF | k::NTC | k::SEMI | k::RC | k::RP | k::RB | k::COMMA | k::FATARROW)
            || self.nostruct && self.t().kind() == k::LC
    }
    fn intty(&mut self, want: Ty) -> Ty {
        if want != Ty::NONE {
            let w = self.sh(want);
            if is_int(w) {
                return w;
            }
            if w.is_local() && mods(w) == 0 && matches!(self.lt[w.local_number() as usize], Lt::IntVar) {
                return w;
            }
        }
        self.newvar(true)
    }
    fn ret_(&mut self, mut e: E) {
        if self.tl_on {
            // A fn becomes a pointer before that is given back.
            let (to, code) = (self.sh(self.ret), self.sh(e.ty()));
            if self.is_code(code) && matches!(self.lk_any(to), Lt::FnPtr(..)) {
                e = self.coerce(e, to);
            } else if self.is_code(code) && self.tl.val == NONE && self.tl.pend.is_none() {
                // Its type has no lifetimes, but `impl Fn(&u8)` asks which it takes.
                let n = self.tl.root(trail::El::Temp, code);
                self.tl.made(n, self.p - 1);
            }
            let at = self.last_token();
            self.tl_coerce(self.ret);
            self.tl.give(NONE);
            let mut n = std::mem::replace(&mut self.tl.rest, NONE);
            self.tl.passed(&mut n, at);
            self.tl.put(trail::K::Stop, 1, at, 0, 0);
        }
        if self.coro.out != Ty::NONE {
            return self.ready(coro::DONE, Some(e));
        }
        let rt = self.ret;
        let e = self.coerce(e, rt);
        if self.dr && self.clash(self.rdst, 0) {
            return self.ret_first(e);
        }
        self.ret1(e);
    }
    fn ret1(&mut self, e: E) {
        let rt = self.ret;
        if self.incl {
            return self.clo_ret(e);
        }
        if self.gret != NOREF {
            let (d, p) = (self.rdst, self.gret);
            self.put(d, e);
            if self.far() && self.to_far(Inst { op: op::RETG, uses: 0, x: 0, ty: rt, a: d.p, b: p }) {
                self.ghost = false;
                return;
            }
            self.exit_to(0);
            self.u(d.p);
            self.u(p);
            self.raw(op::RETG, 0, rt, d.p, p);
        } else if self.rdst.p != NOREF {
            let d = self.rdst;
            self.put(d, e);
            if self.far() && self.to_far(Inst { op: op::RET, uses: 0, x: 0, ty: t::UNIT, a: NOREF, b: NOREF }) {
                self.ghost = false;
                return;
            }
            self.exit_to(0);
            self.raw(op::RET, 0, t::UNIT, NOREF, NOREF);
        } else {
            let e = self.rv(e);
            let (mut a, mut b) = match e.v() {
                S(a) => (a, NOREF),
                F(a, b) => (a, b),
                _ => (NOREF, NOREF),
            };
            if self.far() {
                (a, b) = self.far_gives(rt, matches!(e.v(), F(..)), a, b);
                if self.to_far(Inst { op: op::RET, uses: 0, x: 0, ty: t::UNIT, a, b }) {
                    self.ghost = false;
                    return;
                }
            }
            if rk(a) == TMP && self.b.insts[ri(a)].uses == 0 && self.b.insts[ri(a)].x == 0 {
                self.b.insts[ri(a)].x = HARG;
            }
            self.exit_to(0);
            if a != NOREF {
                self.u(a);
            }
            if b != NOREF {
                self.u(b);
            }
            self.raw(op::RET, 0, t::UNIT, a, b);
        }
        (self.dead, self.ghost) = (true, false);
    }
    #[inline(never)]
    fn path_expr(&mut self, want: Ty, dst: Dst) -> E {
        let tk = self.p;
        let ext = self.d.ext;
        if ext {
            (self.d.ext, self.d.rel) = (false, false);
        }
        let path = self.path();
        if ext && self.d.wraps != 0 {
            self.p = std::mem::take(&mut self.d.wraps);
        }
        let mut def = match path {
            P::Var(i) => {
                if self.fast == 0 {
                    return self.slow_var(i);
                }
                return self.vars[i as usize];
            }
            P::Mac => {
                self.d.ext = ext;
                return self.mac_path(want, dst);
            }
            P::SizeOf(ty) => {
                if self.t().kind() != k::LP || self.peek(1) != k::RP {
                    self.err("expected `()`");
                }
                self.p += 2;
                let v = if self.conc(ty) {
                    let n = self.g.about(0, ty);
                    self.imm(n)
                } else {
                    self.raw(op::SIZEOF, 0, ty, 0, 0)
                };
                return E::new(t::USIZE, S(v));
            }
            P::MinMax(ty, max) if is_wide(ty) => {
                return self.wlit(
                    ty,
                    match (ty == t::I128, max) {
                        (true, true) => i128::MAX as u128,
                        (true, _) => i128::MIN as u128,
                        (_, true) => u128::MAX,
                        _ => 0,
                    },
                )
            }
            P::MinMax(ty, max) => {
                let kd = self.g.layout(ty).kind;
                let bits = 8 << (kd & 3);
                let v = if kd & 4 != 0 {
                    let m = i64::MIN >> (64 - bits);
                    if max {
                        !m
                    } else {
                        m
                    }
                } else if max {
                    (u64::MAX >> (64 - bits)) as i64
                } else {
                    0
                };
                return E::new(ty, S(self.imm(v)));
            }
            P::Def(a, b) => (a, b),
            P::Par(x, ty) if is_wide(ty) => {
                let (a, b) = (
                    self.raw(op::ACONST, 0, t::U64, crate::ceval::CPAR_LO.bits(), x.bits()),
                    self.raw(op::ACONST, 0, t::U64, crate::ceval::CPAR_HI.bits(), x.bits()),
                );
                return self.wjoin(ty, a, b);
            }
            P::Par(x, ty) if !self.plain(ty) => return self.const_late(crate::ceval::CPAR, x, ty),
            P::Par(x, ty) => return E::new(ty, S(self.raw(op::ACONST, 0, ty, crate::ceval::CPAR.bits(), x.bits()))),
            P::Method(ty, name) => return self.method_value(ty, name, tk),
        };
        if self.tl_on && dk(def.1) == d::CONST && !self.g.consts[ConstId::of(def.1)].kind.is_static() {
            self.tl.consts.push((tk, self.p));
        }
        if let Some(e) = self.held_path(tk, &mut def) {
            return e;
        }
        let (td, vd) = def;
        let own = self.pty;
        let nx = self.t().kind();
        if nx == k::LC && !self.nostruct {
            let end = self.p + self.t().payload() + 1;
            if self.g.tok(end) == k::EQ && self.g.tok(tk - 1) != k::STAR {
                return self.destructure(tk, end);
            }
            self.d.ext = ext;
            let vd = braced(td, vd);
            if dk(vd) == d::VARIANT {
                return self.struct_lit(vd, dst, own, want);
            }
            let td = self.unalias(td);
            let own = self.pty;
            if dk(td) == d::TYPE {
                return self.struct_lit(td, dst, own, want);
            }
        }
        match dk(vd) {
            d::FN => {
                if !self.g.sigs.peek() {
                    crate::ceval::early_sig(self.g, FnId::of(vd));
                }
                let b = self.args.len();
                let f = &self.g.fns[FnId::of(vd)];
                if !self.g.open(f.vis) && f.vis != self.module {
                    self.see_sig(FnId::of(vd), tk);
                }
                if self.ltat != 0 {
                    self.lifes_given(f, false);
                }
                if nx == k::LP && own != Ty::NONE && f.np == 1 && !f.home.is_own() {
                    if let Some(f) = self.direct(FnId::of(vd), own) {
                        return self.call(f, b, 0, dst, 0, want);
                    }
                }
                let gv = if f.np != 0 {
                    let (gv, ok) = if own != Ty::NONE {
                        self.callee_args(f, own)
                    } else {
                        (self.fresh(f.np as u32), true)
                    };
                    if !ok {
                        fail(tk, "associated function is not implemented for this type");
                    }
                    if nx == k::LP && f.gt & GC != 0 && self.targs.is_empty() {
                        if let Some(l) = self.g.legacy(f.sig) {
                            return self.legacy(FnId::of(vd), gv, &l, dst, want);
                        }
                    }
                    self.bind_targs(tk, f, gv);
                    if !self.tq.is_empty() {
                        let mut l = std::mem::take(&mut self.tq);
                        if let Some(tr) = f.of_trait() {
                            self.path_defaults(tr, gv, &mut l);
                            if l.len() as u32 + 1 != self.g.traits[tr].np {
                                fail(tk, "wrong number of generic arguments for the trait");
                            }
                            for (i, t) in l.into_iter().enumerate() {
                                let v = self.ltl[gv as usize + 1 + i];
                                self.unify(v, t);
                            }
                        }
                    }
                    gv
                } else {
                    self.no_targs(tk);
                    if own != Ty::NONE && own.is_local() {
                        self.unify(f.self_ty, own);
                    }
                    0
                };
                if nx != k::LP {
                    return self.fn_value(FnId::of(vd), gv, tk);
                }
                self.call(FnId::of(vd), b, 0, dst, gv, want)
            }
            d::CTOR | d::VARIANT => {
                let asked = self.pending.len();
                let (ty, fields, n, kind) = self.ctor(vd, own);
                self.open_ctor(vd);
                if self.ltat != 0 {
                    self.variant_lifes(vd, ty);
                }
                if kind == Form::Unit && nx == k::EQ {
                    self.pending.truncate(asked);
                    return self.destructure(tk, self.p);
                }
                if self.g.adts[self.adt_of(ty).unwrap()].np != 0 && want != Ty::NONE && nx != k::DOT {
                    let w = self.sh(want);
                    if self.adt_of(w) == self.adt_of(ty) && !self.unsized_(w) {
                        self.unify(ty, w);
                    }
                }
                if kind == Form::Tuple && nx == k::LP {
                    let end = self.p + self.t().payload() + 1;
                    // `*Wrapper(1) = 2` writes to what `deref_mut` gives.
                    if self.g.tok(end) == k::EQ && self.g.tok(tk - 1) != k::STAR {
                        // No value is made, and nobody would tell what its type is.
                        self.pending.truncate(asked);
                        return self.destructure(tk, end);
                    }
                    if n == 0 && self.t().payload() == 1 && self.is_cenum(ty) {
                        self.p += 2;
                        return E::new(ty, S(self.imm(self.g.disc(di(vd)))));
                    }
                    let ns = std::mem::replace(&mut self.nostruct, false);
                    let (ds, v) = self.aggdst(ty, dst);
                    self.tag(vd, ds, ty);
                    self.counted = (self.p, n as u32);
                    if self.telling {
                        self.note_taken_fields(vd, ty, fields, n as usize);
                    }
                    self.p += 1;
                    let s0 = self.due();
                    let whole = self.tl_whole(tk, ty);
                    self.tl_ctor(whole, self.p - 1);
                    // For rustc `<E>::A(&x)`, `Alias::A(&x)` and `Self::A(&x)` are calls like any other.
                    let ext = ext
                        && !self.d.rel
                        && !matches!(self.g.tok(tk).kind(), k::LT | k::SHL)
                        && !(self.g.tok(tk) == kw(s::SELFTY) && self.g.tok(tk + 1) == k::PATH);
                    for i in 0..n {
                        self.d.ext = ext;
                        if self.t() == k::HASH {
                            self.elem();
                        }
                        if self.t() == k::RP {
                            self.arity(n as u32);
                        }
                        self.finit(ty, ds, fields + i);
                        self.tl_part(whole, trail::El::Field(fields + i));
                        if !self.eat(k::COMMA) && self.t() != k::RP {
                            self.err("expected `,` or `)`");
                        }
                    }
                    if self.t() == k::HASH {
                        self.elem();
                    }
                    if !self.eat(k::RP) {
                        self.arity(n as u32);
                    }
                    self.nostruct = ns;
                    self.land(s0);
                    if self.tl_on {
                        self.tl.flush();
                    }
                    self.tl_done(whole, tk, ty);
                    return E::new(ty, v);
                }
                if kind != Form::Unit {
                    if kind != Form::Tuple {
                        self.bare_value(vd, tk);
                    }
                    return self.ctor_value(vd, ty, fields, n, tk);
                }
                if dk(vd) == d::VARIANT && self.is_cenum(ty) {
                    return E::new(ty, S(self.imm(self.g.disc(di(vd)))));
                }
                if self.cmode {
                    self.d.unit = self.p;
                }
                // `E::A.method()`: `dst` is for the method's result.
                let (ds, v) = self.aggdst(ty, if nx == k::DOT { ND } else { dst });
                self.tag(vd, ds, ty);
                E::new(ty, v)
            }
            d::CONST => {
                if !self.g.consts[ConstId::of(vd)].kind.is_static() {
                    self.kpath = (tk, self.p);
                }
                self.no_targs(tk);
                let e = self.const_ref(ConstId::of(vd), own, tk);
                let e = E::new(self.plain_ty(e.ty()), e.v());
                if self.tl_on {
                    self.tl_static(ConstId::of(vd), tk, e.ty());
                    let args = self.tl.of_const;
                    self.tl_constant(ConstId::of(vd), tk, args, e.ty(), NONE);
                }
                self.see_ty(e.ty(), tk);
                let mut q = tk - 1;
                while matches!(self.g.tok(q).kind(), k::LP | k::NTO) {
                    q -= 1;
                }
                if matches!(e.v(), M(..))
                    && !(self.dr && self.nd(e.ty()))
                    && self.g.tok(q) == kw(s::MUT)
                    && matches!(self.g.tok(q - 1), k::AND | k::ANDAND)
                {
                    self.temp(e)
                } else {
                    e
                }
            }
            _ if self.t() == k::HASH && self.p == tk + 1 && self.g.tok(tk) == tok(k::IDENT, s::BUILTIN) => {
                self.offset_of()
            }
            _ if self.t() == k::COLON
                && self.g.tok(self.p - 1).kind() == k::IDENT
                && self.g.tok(self.p - 2).kind() == k::LC
                && self.g.tok(self.pat_end(self.p, k::COMMA) - 1) == k::COMMA
                && self.pat_end(self.p, k::COMMA) <= self.pat_end(self.p, k::SEMI) =>
            {
                fail(self.p - 2, "struct literal body without path")
            }
            _ if self.t().kind() == k::STR && self.g.tok(self.p - 1).kind() == k::IDENT => {
                self.err("expected one of `!`, `.`, `::`, `;` or an operator, found a string")
            }
            _ => self.not_found(
                tk,
                if self.t().kind() == k::LC && !self.nostruct {
                    "struct, variant or union type"
                } else if self.t().kind() != k::LP {
                    "value"
                } else if self.g.name(self.last_name(tk)).starts_with(char::is_uppercase) {
                    "function, tuple struct or tuple variant"
                } else {
                    "function"
                },
            ),
        }
    }
    /// The last name of the path from `tk` to the cursor.
    #[cold]
    fn last_name(&self, tk: u32) -> u32 {
        let last = self.g.tok(self.p - 1);
        let last = if matches!(last.kind(), k::IDENT | k::KW) {
            last
        } else {
            self.g.tok(tk)
        };
        last.payload()
    }
    /// Evaluates an expression straight into a field or element.
    fn init(&mut self, ty: Ty, d: Dst) {
        let e = self.expr(ty, d);
        let e = self.coerce(e, ty);
        self.put(d, e);
    }
    /// The name of the field whose value or pattern is at the cursor, or if it has none, what is before that: who wrote
    /// it may use the field.
    pub(super) fn field_tok(&self) -> u32 {
        if self.g.tok(self.p - 1) == k::COLON {
            self.p - 2
        } else if self.p >= self.sited {
            self.p - 1
        } else {
            self.p
        }
    }
    /// Same for field `fi` of a value of type `ty` being built at `ds`.
    fn finit(&mut self, ty: Ty, ds: Dst, fi: u32) {
        if self.adt_of(ty).is_some_and(|a| self.g.adts[a].np == 0) {
            let f = self.g.fields[fi as usize];
            self.see_named(&f, self.field_tok());
            let t = self.plain_ty(f.ty);
            if !self.g.plain(ty) {
                let (_, p, off) = self.unlaid(ty, ds.p, ds.off, fi);
                self.init(t, Dst { p, off });
                if self.dr {
                    self.part(f.ty, p, off);
                }
                return;
            }
            self.init(t, Dst { p: ds.p, off: ds.off + f.off });
            if self.dr {
                self.part(f.ty, ds.p, ds.off + f.off);
            }
            return;
        }
        // The offset may depend on what this very expression infers, so evaluate first.
        let f = self.g.fields[fi as usize];
        self.see_named(&f, self.field_tok());
        let fty = if !ty.is_local() && self.g.canon(ty) {
            self.nz(f.ty)
        } else {
            let gv = self.app_args(ty);
            self.inst(f.ty, gv)
        };
        let e = self.expr(fty, ND);
        self.field_told(ty, fty, e.ty());
        let e = self.coerce(e, fty);
        let e = self.rv(e);
        let (_, p, off) = self.fplace(ty, ds.p, ds.off, fi);
        self.put(Dst { p, off }, e);
        if self.dr {
            self.part(fty, p, off);
        }
    }
    /// A value of type `from` is given for a field of type `fty` in a struct or variant of type `ty`: see
    /// `told_before_coercion`.
    #[inline]
    fn field_told(&mut self, ty: Ty, fty: Ty, from: Ty) {
        if !self.is_var(fty) {
            return;
        }
        let adt = &self.g.adts[self.adt_of(ty).unwrap()];
        if adt.nb == 0 {
            return;
        }
        let gv = self.app_args(ty);
        self.told_before_coercion((adt.b0, adt.nb), gv, fty, from);
    }
    /// A value of type `ty`, which is an `a<..>`, is made: `&'a U` in `struct S<'a, U>(&'a U)` does not say that `U`
    /// needs a size. What is not behind a pointer needs one anyway.
    fn sized_behind(&mut self, a: AdtId, ty: Ty) {
        let behind = match self.pointed_at.get(&a) {
            Some(x) => *x,
            None => self.find_behind(a),
        };
        if behind == 0 {
            return;
        }
        let (gv, sized) = (self.app_args(self.sh(ty)), self.lang_tr(La::TSIZED));
        for i in (0..64).filter(|i| behind >> i & 1 != 0) {
            let arg = self.sh(self.ltl[gv as usize + i]);
            if arg.is_local() || arg >= t::STR && mods(arg) == 0 {
                self.oblige(sized.into(), arg, Written::before(self.p));
                self.sized_later(arg);
            }
        }
    }
    /// To `oblige` a type parameter of the fn always has a size. If this has some with `?Sized`, it is asked at the end
    /// whether `arg` is one of these.
    fn sized_later(&mut self, arg: Ty) {
        if self.cur.is_none_or(|f| self.g.fns[f].np == 0) {
            return;
        }
        if self.own_rlx.0 != self.cur {
            self.own_rlx = (self.cur, self.relaxed_of(self.cur.unwrap()));
        }
        if self.own_rlx.1 != 0 {
            self.need_size.push((arg, self.p - 1));
        }
    }
    #[cold]
    fn check_need_size(&mut self) {
        for (arg, tk) in std::mem::take(&mut self.need_size) {
            let arg = self.sh(arg);
            let i = arg.param_number();
            if i < 64 && self.own_rlx.1 >> i & 1 != 0 && !self.env_asks_size(arg) {
                self.no_size(arg, tk);
            }
        }
    }
    /// Which parameters of the type `a` need a size, but no field is just of that type.
    #[cold]
    #[inline(never)]
    fn find_behind(&mut self, a: AdtId) -> u64 {
        let x = self.g.adts[a];
        crate::ceval::fields(self.g, a);
        let fields = self.g.fields.slice(x.f0 as usize, x.nf as usize);
        let direct = |i: u32| fields.iter().any(|f| f.ty == Ty::param(i));
        let mut r = 0;
        let (mut consts, mut n) = (0u64, 0);
        if x.gt != 0 {
            let g = self.g;
            g.generics(x.gt, |_, q| {
                consts |= u64::from(n < 64 && g.tok(q - 1) == kw(s::CONST)) << n.min(63);
                n += 1;
            });
        }
        for i in (0..x.np.min(64)).filter(|i| !direct(*i) && consts >> i & 1 == 0) {
            r |= u64::from(!self.relaxed(a, i)) << i;
        }
        self.pointed_at.insert(a, r);
        r
    }
    /// (type, first field, field count, kind) of a constructor. Generic types get fresh arguments
    /// unless `own` already applies them.
    fn ctor(&mut self, x: Def, own: Ty) -> (Ty, u32, u32, Form) {
        let ai = if dk(x) == d::VARIANT {
            self.g.variants[di(x)].adt
        } else {
            AdtId::of(x)
        };
        if self.g.ready.peek() < 3 {
            self.g.early(ai);
        }
        let a = self.g.adts[ai];
        let own = if self.targs.is_empty() {
            own
        } else {
            self.ctor_targs(a.ty, own)
        };
        let ty = if a.np == 0 {
            if a.nb != 0 {
                self.wf_plain(ai, self.p - 1);
            }
            a.ty
        } else if own != Ty::NONE && self.adt_of(self.sh(own)) == Some(ai) {
            own
        } else {
            let s = self.fresh(a.np);
            let t = self.newlt(Lt::App(ai, Elems::own(s, a.np)));
            if self.telling {
                self.note_origins_of_type(ai, s, a.np);
            }
            if a.nb != 0 {
                self.wf_app(ai, t, self.p - 1);
            }
            t
        };
        if a.np != 0 && self.inbody {
            self.sized_behind(ai, ty);
        }
        if dk(x) == d::VARIANT {
            let v = &self.g.variants[di(x)];
            (ty, v.fields, v.nfields, v.kind)
        } else {
            (ty, a.fields, a.nfields, a.kind)
        }
    }
    /// Is `x` a struct or variant of another crate that says `#[non_exhaustive]`? Then only that crate makes one, and
    /// patterns need a `..`.
    #[inline]
    pub(super) fn closed(&self, x: Def) -> bool {
        let g = self.g;
        let (a, open) = if dk(x) == d::VARIANT {
            let v = &g.variants[di(x)];
            (v.adt, v.open)
        } else {
            (AdtId::of(x), !g.adts[AdtId::of(x)].is_enum() && g.adts[AdtId::of(x)].der & crate::attr::OPEN != 0)
        };
        open && a < g.base.adts && g.own(self.p)
    }
    /// The same for a constructor without braces, which is private then.
    pub(super) fn open_ctor(&self, x: Def) {
        if self.closed(x) {
            let n = if dk(x) == d::VARIANT {
                self.g.variants[di(x)].name
            } else {
                self.g.adts[AdtId::of(x)].name
            };
            self.private(x, n, self.p - 1);
        }
    }
    /// The same for the pattern whose `}` is at `end`.
    pub(super) fn open_rest(&self, x: Def, end: u32) {
        if self.closed(x) && self.g.tok(end - 1).kind() != k::DOT2 {
            fail(self.p - 1, "`..` required with a struct or variant marked as non-exhaustive");
        }
    }
    /// `None::<T>` and `S::<T>(..)` give the arguments of the type after the constructor.
    #[cold]
    fn ctor_targs(&mut self, ty: Ty, own: Ty) -> Ty {
        let l = std::mem::take(&mut self.targs);
        if own != Ty::NONE {
            self.err("type arguments are not allowed on this constructor");
        }
        self.apply(self.p - 1, ty, &l)
    }
    /// The integer type of a kind.
    fn kty(k: u8) -> Ty {
        if k & 4 != 0 { t::I8 } else { t::U8 }.nth((k & 3) as u32)
    }
    /// The scalar of kind `k` that tells the variant.
    fn tag_at(&mut self, k: u8, p: Ref, o: u32) -> Ref {
        let u = Self::kty(k);
        let r = self.load(u, p, o);
        if k & (BOTHW | MIXW) == 0 {
            return r;
        }
        let x = self.load(u, p, o + 8);
        if k & BOTHW != 0 {
            return self.bin(op::OR, u, r, x);
        }
        // See `mixed`.
        let (r, n) = (self.bin(op::XOR, u, r, x), self.imm(7));
        let x = self.bin(op::ROR, u, x, n);
        let (r, n) = (self.bin(op::XOR, u, r, x), self.imm(12));
        let x = self.bin(op::SHR, u, x, n);
        self.bin(op::XOR, u, r, x)
    }
    /// The type of the discriminant of an enum, if that has 128 bits: it is at the beginning.
    pub(super) fn wide_disc(&self, ty: Ty) -> Option<Ty> {
        self.g.adts[self.adt_of(ty)?].int_type().filter(|t| wide::is_wide(*t))
    }
    /// Is the enum of type `ty` at `p` + `o` of variant `x`?
    pub(super) fn has(&mut self, ty: Ty, p: Ref, o: u32, x: u32) -> Ref {
        let t = self.norm(ty, false);
        let c = self.tagc;
        let c = if (c.0, c.1, c.4) == (p, o, t) {
            Some((c.2, c.3))
        } else {
            None
        };
        if let Some((r, true)) = c {
            let v = self.imm(self.g.disc(x as usize));
            return self.bin(op::EQ, self.discty(x), r, v);
        }
        // For the captures of closures it is a use of the whole.
        if self.incl || !self.conc(t) {
            let q = self.addr(p, o);
            return self.e1(op::ISVAR, t, q, x);
        }
        let is = self.g.is_variant(t, x);
        let (Is::In(at, k, v, n) | Is::Out(at, k, v, n)) = is else {
            return self.imm((is == Is::Always) as i64);
        };
        let tt = Self::kty(k);
        let r = c.map_or_else(|| self.tag_at(k, p, o + at), |c| c.0);
        let (yes, v) = (matches!(is, Is::In(..)), self.imm(v));
        if n == 1 {
            return self.bin(if yes { op::EQ } else { op::NE }, tt, r, v);
        }
        let r = self.bin(op::WSUB, tt, r, v);
        let n = self.imm(n as i64);
        self.bin(if yes { op::LT } else { op::GE }, tt, r, n)
    }
    /// As what discriminants are compared once they have 64 bits, for the enum of variant `x`.
    fn discty(&self, x: u32) -> Ty {
        let r = self.g.adts[self.g.variants[x as usize].adt].int_type();
        if r.is_some_and(|r| r == t::U64 || r == t::USIZE || wide::is_wide(r)) {
            t::U64
        } else {
            t::I64
        }
    }
    /// The discriminant of the enum of type `ty` at `p` + `o`, and the type it has here.
    pub(super) fn disc_at(&mut self, ty: Ty, p: Ref, o: u32) -> (Ref, Ty) {
        let t = self.norm(ty, false);
        let Adt { variants: v0, nvariants, .. } = self.g.adts[self.adt_of(t).unwrap()];
        if nvariants == 0 {
            return (mk(IMM, 0), t::I64);
        }
        if !self.incl && self.conc(t) {
            let e = self.g.enc(t);
            if e.one != NONE {
                return (self.imm(self.g.disc((v0 + e.one) as usize)), self.discty(v0));
            }
            if e.big == NONE {
                let tt = Self::kty(e.kind);
                return (self.tag_at(e.kind, p, o + e.off), tt);
            }
        }
        let q = self.addr(p, o);
        (self.e1(op::DISC, t, q, 0), self.discty(v0))
    }
    /// Makes what is at `ds`, of type `ty`, the variant `x`, if it is one. The fields may be written before or after
    /// that.
    fn tag(&mut self, x: Def, ds: Dst, ty: Ty) {
        if dk(x) != d::VARIANT {
            return;
        }
        let (t, v) = (self.norm(ty, false), di(x) as u32);
        if !self.conc(t) {
            let (p, o) = if ds.off > 65535 {
                (self.addr(ds.p, ds.off), 0)
            } else {
                (ds.p, ds.off)
            };
            self.u(p);
            self.raw(op::SETVAR, o as u16, t, p, v);
            self.last_side = self.pos();
            return;
        }
        let Some((o, k, v, wide)) = self.g.says(t, v) else {
            return;
        };
        let c = self.imm(v);
        self.store(Self::kty(k), ds.p, ds.off + o, c);
        if let Some(v) = wide {
            let c = self.imm(v);
            self.store(t::I64, ds.p, ds.off + o + 8, c);
        }
    }
    /// `builtin # type_ascribe(e, T)`, what `type_ascribe!` stands for: `e`, also as a place, whose type has to be `T`.
    #[cold]
    #[inline(never)]
    fn ascribe(&mut self) -> E {
        if self.g.own(self.p) && !self.g.feature("type_ascription") && !self.g.feature("internal_syntax") {
            self.err("use of unstable library feature `type_ascription`");
        }
        self.p += 2;
        let start = self.p + (self.t().kind() == k::NTO) as u32;
        let e = self.expr(Ty::NONE, ND);
        self.want(k::COMMA, "`,`");
        let ty = self.ty();
        self.eat(k::COMMA);
        self.want(k::RP, "`)`");
        if !self.unify(ty, e.ty()) {
            self.uncover_for(ty, e.ty());
            self.unlike(start, ty, e.ty()).raise();
        }
        e.typed(ty)
    }
    /// Is there a `#[track_caller]` before the closure at `q`?
    #[cold]
    fn tracked(&self, q: u32) {
        if let Some(x) = (self.p..q)
            .find(|x| self.g.tok(*x).kind() == k::IDENT && self.g.name(self.g.tok(*x).payload()) == "track_caller")
        {
            self.g.gate(x, "closure_track_caller");
        }
    }
    /// `builtin # offset_of(T, a.b)`, what `offset_of!` stands for. The cursor is at the `#`.
    #[cold]
    #[inline(never)]
    fn offset_of(&mut self) -> E {
        self.g.gate(self.p - 1, "internal_syntax");
        self.p += 1;
        if self.t().kind() == k::IDENT && self.peek(1).kind() == k::LP {
            match self.g.name(self.t().payload()) {
                "asm" => return self.asm(false),
                "naked_asm" | "global_asm" => return self.asm(true),
                "type_ascribe" => return self.ascribe(),
                _ => {}
            }
        }
        if self.t().kind() != k::IDENT || self.g.name(self.t().payload()) != "offset_of" || self.peek(1).kind() != k::LP
        {
            self.err("unknown `builtin #` construct");
        }
        self.p += 1;
        let end = self.p + self.t().payload();
        self.p += 1;
        let mut ty = self.ty_unsized();
        self.want(k::COMMA, "`,`");
        let zero = self.imm(0);
        let (mut p, mut off) = (zero, 0);
        let mut within = NONE;
        loop {
            // The macro of core takes an expression.
            while self.t().kind() == k::NTO {
                self.p += 1;
            }
            let t = self.t();
            self.p += 1;
            let l: Vec<(u32, bool)> = match t.kind() {
                k::IDENT | k::KW => vec![(t.payload(), false)],
                k::INT => vec![(t.payload(), true)],
                // `0.1` is one token.
                k::FLOAT => {
                    let mut x = self.g.tok_text(t);
                    while x.ends_with('.') {
                        while matches!(self.t().kind(), k::NTO | k::NTC) {
                            self.p += 1;
                        }
                        let t = self.t();
                        x += &match t.kind() {
                            k::INT => t.payload().to_string(),
                            k::FLOAT => self.g.tok_text(t),
                            _ => self.err("offset_of expects dot-separated field and variant names"),
                        };
                        self.p += 1;
                    }
                    x.split('.')
                        .map(|i| match i.parse::<u32>() {
                            Ok(n) if i == n.to_string() => (n, true),
                            _ => {
                                self.p -= 1;
                                self.err("offset_of expects dot-separated field and variant names")
                            }
                        })
                        .collect()
                }
                _ => {
                    self.p -= 1;
                    self.err("offset_of expects dot-separated field and variant names")
                }
            };
            for (name, idx) in l {
                ty = self.sh(ty);
                if self.is_var(ty) {
                    self.err("type annotations needed");
                }
                let found = if mods(ty) != 0 {
                    false
                } else if let Some(a) = self.adt_of(ty) {
                    if self.g.ready.peek() < 3 {
                        self.g.early(a);
                    }
                    let a = self.g.adts[a];
                    // A variant: of an enum the place is that of a field of one.
                    let mut found = false;
                    if a.is_enum() {
                        if within != NONE {
                            let v = self.g.variants[std::mem::replace(&mut within, NONE) as usize];
                            let i = if idx != (v.kind == Form::Tuple) {
                                None
                            } else if idx {
                                Some(name).filter(|n| *n < v.nfields)
                            } else {
                                self.g
                                    .fields
                                    .slice(v.fields as usize, v.nfields as usize)
                                    .iter()
                                    .position(|f| f.name == name)
                                    .map(|x| x as u32)
                            };
                            if let Some(i) = i {
                                (ty, p, off) = self.fplace1(ty, p, off, v.fields + i);
                                found = true;
                            }
                        } else {
                            self.g.needs(self.p - 1, crate::mac::OFFENUM);
                            if let Some(v) = (a.variants..a.variants + a.nvariants)
                                .find(|v| !idx && self.g.variants[*v as usize].name == name)
                            {
                                within = v;
                                continue;
                            }
                            self.p -= 1;
                            self.err(format!(
                                "no variant `{}` in enum `{}`",
                                if idx {
                                    name.to_string()
                                } else {
                                    self.g.name(name).to_string()
                                },
                                self.tn(ty)
                            ));
                        }
                    }
                    let i = if a.is_enum() {
                        None
                    } else if idx != (a.kind == Form::Tuple) {
                        None
                    } else if idx {
                        Some(name).filter(|n| *n < a.nfields)
                    } else {
                        self.g
                            .fields
                            .slice(a.fields as usize, a.nfields as usize)
                            .iter()
                            .position(|f| f.name == name)
                            .map(|x| x as u32)
                    };
                    if let Some(i) = i {
                        self.see_field(&self.g.fields[(a.fields + i) as usize], self.p - 1);
                        if self.lnt.is_some() {
                            self.saw_field(a.tok);
                        }
                        (ty, p, off) = self.fplace1(ty, p, off, a.fields + i);
                    }
                    found || i.is_some()
                } else if let Lt::Tuple(s) = self.lk(ty) {
                    let ok = idx && name < s.len();
                    if ok {
                        let et = self.telem(s, name);
                        let e = self.sub1(p, off, ty, name, et);
                        let L(q, o) = e.v() else { unreachable!() };
                        (ty, p, off) = (et, q, o);
                    }
                    ok
                } else {
                    false
                };
                if found && self.unsized_(ty) {
                    self.no_size(ty, self.p - 1);
                }
                if !found {
                    self.p -= 1;
                    self.untold(ty, self.p);
                    self.no_such_part(E::new(ty, Unit), ty, name, idx);
                }
            }
            while self.t().kind() == k::NTC {
                self.p += 1;
            }
            if !self.eat(k::DOT) {
                break;
            }
        }
        if within != NONE {
            self.p -= 1;
            self.err("`offset_of!` needs a field of this variant");
        }
        self.eat(k::COMMA);
        if self.p != end {
            self.err("expected `.` or `)`");
        }
        self.p += 1;
        E::new(
            t::USIZE,
            S(if p == zero {
                self.imm(off as i64)
            } else {
                self.addr(p, off)
            }),
        )
    }
    fn struct_lit(&mut self, x: Def, dst: Dst, own: Ty, want: Ty) -> E {
        let tk = self.p - 1;
        let x = if dk(x) == d::TYPE {
            match (di(x) >= t::NPRIM as usize).then(|| self.g.tys[x.ty()]) {
                Some(Tk::Struct(a)) => a.def(),
                _ => fail(tk, "expected struct"),
            }
        } else {
            x
        };
        let (ty, fields, n, kind) = self.ctor(x, own);
        if self.closed(x) {
            fail(tk, "cannot create a non-exhaustive struct or variant of another crate with a struct expression");
        }
        if ty.is_local() && want != Ty::NONE {
            let w = self.sh(want);
            if self.adt_of(w) == self.adt_of(ty) && !self.unsized_(w) {
                self.unify(ty, w);
            }
        }
        let end = self.p + self.t().payload();
        if self.telling {
            self.results.push((end, ty));
        }
        self.p += 1;
        let ns = std::mem::replace(&mut self.nostruct, false);
        if self.cmode && dk(x) == d::VARIANT {
            let a = self.g.adts[self.g.variants[di(x)].adt];
            if self
                .g
                .variants
                .slice(a.variants as usize, a.nvariants as usize)
                .iter()
                .any(|v| v.state == DiscIs::Evaluating)
            {
                fail(
                    tk,
                    format!(
                        "cycle detected when evaluating the discriminants of `{}`: a value of it needs its layout",
                        self.g.name(a.name)
                    ),
                );
            }
        }
        if self.is_cenum(ty) {
            while self.p < end && self.t() == k::HASH {
                self.elem();
            }
            if self.p != end {
                let m = format!("no such field on `{}`", self.g.tyname(ty));
                self.err(m);
            }
            self.p = end + 1;
            self.nostruct = ns;
            return E::new(ty, S(self.imm(self.g.disc(di(x)))));
        }
        let (ds, v) = self.aggdst(ty, dst);
        self.tag(x, ds, ty);
        let whole = self.tl_whole(tk, ty);
        self.tl_ctor(whole, self.p - 1);
        let (s0, ext) = (self.due(), std::mem::take(&mut self.d.ext));
        let mut seen = 0u128;
        let mut cnt = 0;
        let mut guess = 0;
        let mut left_out = false;
        while self.p < end {
            if self.t() == k::HASH {
                self.elem();
                continue;
            }
            if self.eat(k::DOT2) {
                if dk(x) == d::VARIANT {
                    self.err("functional record update syntax requires a struct");
                }
                // What it borrows ends with the statement.
                self.d.ext = false;
                let b = self.expr(ty, ND);
                if self.tl_on {
                    let left = (0..n).filter(|i| *i >= 128 || seen >> i & 1 == 0).map(|i| fields + i);
                    self.tl_base(whole, ty, left);
                }
                let b = if self.sh(b.ty()) == t::NEVER {
                    self.coerce(b, ty)
                } else {
                    self.must(ty, b.ty());
                    b
                };
                let b = if self.dr && self.nd(ty) {
                    if let M(..) = b.v() {
                        self.own_temp(b, true)
                    } else {
                        b
                    }
                } else if let L(..) = b.v() {
                    b
                } else {
                    self.rv(b)
                }; // only the fields that are taken move
                if let M(p, o) | L(p, o) = b.v() {
                    for i in 0..n {
                        if i >= 128 || seen >> i & 1 == 0 {
                            self.see_named(&self.g.fields[(fields + i) as usize], self.p - 1);
                            let (fty, sp, so) = self.fplace(ty, p, o, fields + i);
                            let (_, dp, doff) = self.fplace(ty, ds.p, ds.off, fields + i);
                            let e = E::new(fty, L(sp, so));
                            let e = if self.incl { self.leaf(e) } else { e };
                            self.put(Dst { p: dp, off: doff }, e);
                        }
                    }
                }
                cnt = n;
                break;
            }
            let t = self.t();
            let fs = self.g.fields.slice(fields as usize, n as usize);
            let i = if t.kind() == k::INT && kind == Form::Tuple {
                t.payload().min(n)
            } else if t.kind() == k::IDENT && kind == Form::Named {
                if guess < n && fs[guess as usize].name == t.payload() {
                    guess
                } else {
                    fs.iter().position(|f| f.name == t.payload()).map_or(n, |x| x as u32)
                }
            } else if t == crate::lex::odd::ANYTHING {
                // A wrong field without a value of its own is left out: nobody knows which one.
                left_out = true;
                self.p += 1;
                self.eat(k::COMMA);
                continue;
            } else {
                self.no_field(ty, fields, n)
            };
            if i >= n {
                self.no_field(ty, fields, n);
            }
            if i < 128 {
                if seen >> i & 1 != 0 {
                    let msg = format!("field `{}` specified more than once", self.g.name(t.payload()));
                    CompileError::new(self.p, msg).with_code(62).raise();
                }
                seen |= 1 << i;
            }
            guess = i + 1;
            cnt += 1;
            self.d.ext = ext;
            if self.peek(1) == k::COLON {
                self.p += 2;
                self.finit(ty, ds, fields + i);
            } else {
                self.see_named(&self.g.fields[(fields + i) as usize], self.p);
                let at = self.p;
                let P::Var(x) = self.path() else {
                    self.p = at;
                    self.finit(ty, ds, fields + i);
                    if !self.eat(k::COMMA) && self.p != end {
                        self.err("expected `,` or `}`");
                    }
                    continue;
                };
                let x = if self.fast == 0 {
                    self.slow_var(x)
                } else {
                    let x = self.vars[x as usize];
                    x
                };
                let gv = self.app_args(ty);
                let fty = self.g.fields[(fields + i) as usize].ty;
                let fty = self.inst(fty, gv);
                self.field_told(ty, fty, x.ty());
                let e = self.coerce(x, fty);
                let (_, p, off) = self.fplace(ty, ds.p, ds.off, fields + i);
                self.put(Dst { p, off }, e);
                if self.dr {
                    self.part(fty, p, off);
                }
            }
            self.tl_part(whole, trail::El::Field(fields + i));
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,` or `}`");
            }
        }
        if self.p != end {
            self.err("expected `}`");
        }
        self.d.ext = false;
        self.land(s0);
        if self.tl_on {
            self.tl.flush();
        }
        let uni = kind == Form::Named
            && n != 0
            && self.g.adts[self.adt_of(self.sh(ty)).unwrap()].repr & crate::attr::UNION != 0
            && dk(x) != d::VARIANT;
        if uni && (seen.count_ones() != 1 || self.g.tok(end - 1).kind() == k::DOT2 || cnt != 1) {
            self.err("union expressions should have exactly one field");
        }
        if uni && self.lnt.is_some() {
            self.note_filled(ty, n, seen.trailing_zeros());
        }
        if cnt < n && !uni && !left_out {
            let start = crate::attr::start_of(self.g, end + 1);
            self.not_filled(start, ty, fields, n, &|i| i < 128 && seen >> i & 1 != 0);
        }
        self.p += 1;
        self.nostruct = ns;
        self.tl_done(whole, tk, ty);
        E::new(ty, v)
    }
    fn paren(&mut self, want: Ty, dst: Dst) -> E {
        let end = self.p + self.t().payload();
        let args = std::mem::take(&mut self.astuple);
        if !args && self.g.tok(end + 1) == k::EQ && self.takes_apart(self.p) && self.g.tok(self.p - 1) != k::STAR {
            return self.destructure(self.p, end + 1);
        }
        self.p += 1;
        // `(match n { x => x }) << i`: the operator may give another type than it takes.
        if want != Ty::NONE && !args && self.is_blocklike(self.p) && is_operator(self.g.tok(end + 1)) {
            return self.paren_to(end, args, Ty::NONE, ND);
        }
        self.paren_to(end, args, want, dst)
    }
    /// What stands from here to the `)` or `,` at `end`; `args`: always a tuple.
    fn paren_to(&mut self, end: u32, mut args: bool, want: Ty, dst: Dst) -> E {
        if self.p == end {
            self.p += 1;
            return Self::unit();
        }
        if self.t() == k::HASH && self.has_comma(self.p, end) {
            args |= crate::collect::attrs(self.g, self.p).1 & crate::collect::OFF != 0;
            self.elem();
            if self.p == end {
                self.p += 1;
                return Self::unit();
            }
        }
        let ns = std::mem::replace(&mut self.nostruct, false);
        // Tuple or parenthesised? The comma after the first element tells. Only if a tuple is expected,
        // which either could be, must that be known before parsing it.
        // Behind `Box::new` the expected type may be one without a size, which a tuple only coerces to later.
        let want = if want != Ty::NONE && self.unsized_(want) && self.has_comma(self.p, end) {
            Ty::NONE
        } else {
            want
        };
        let w = if want == Ty::NONE { want } else { self.norm(want, false) };
        let (s0, ext) = (self.due(), self.d.ext);
        if self.d.under && self.has_comma(self.p, end) {
            self.d.under = false;
        }
        let mut first = None;
        let tup = if w == Ty::NONE || self.is_var(w) {
            let c = if self.has_clo() && !self.has_comma(self.p, end) {
                want
            } else {
                Ty::NONE
            }; // it is not known yet where in a tuple it goes

            let d = if dst.p != NOREF && self.has_comma(self.p, end) {
                ND
            } else {
                dst
            };
            let e = self.expr(c, d);
            let more = args || self.p != end;
            first = Some(e);
            more
        } else {
            args || matches!(self.lk_any(w), Lt::Tuple(..)) && self.has_comma(self.p, end)
        };
        let r = if !tup {
            match first {
                Some(e) => e,
                None => self.expr(want, dst),
            }
        } else {
            let known = w != Ty::NONE
                && !w.is_local()
                && self.conc(w)
                && mods(w) == 0
                && matches!(self.g.itself(w), Some(Tk::Tuple(..)));
            // Without a layout yet (parameters, inference variables) elements still coerce.
            let part = if known || w == Ty::NONE || mods(w) != 0 {
                None
            } else if let Lt::Tuple(a) = self.lk(w) {
                Some((a, a.len()))
            } else {
                None
            };
            let (ds, v) = self.aggdst(w, dst);
            let mut tys = vec![];
            let mut fix = vec![];
            let (whole, first_val, start) = if self.tl_on {
                (self.tl.root(trail::El::Temp, Ty::NONE), self.tl.here(), self.p)
            } else {
                (NONE, NONE, 0)
            };
            if first.is_some() && self.tl_on {
                self.tl.flush();
                self.tl.val = first_val;
            }
            while self.p < end || first.is_some() {
                if self.t() == k::HASH {
                    self.elem();
                    continue;
                }
                let i = tys.len() as u32;
                let mut et = Ty::NONE;
                if known {
                    let Some(Tk::Tuple(a)) = self.g.itself(w) else {
                        unreachable!()
                    };
                    if i >= a.len() {
                        self.err("tuple has too many elements");
                    }
                    et = self.g.list(a)[i as usize];
                }
                self.d.ext = ext && first.is_none();
                if known {
                    let off = ds.off + self.g.field_off(w, i) as u32;
                    self.init(et, Dst { p: ds.p, off });
                    if self.dr {
                        self.part(et, ds.p, off);
                    }
                    tys.push(et);
                } else {
                    if let Some((a, n)) = part {
                        if i < n {
                            et = self.telem(a, i);
                            if self.is_var(et) && !self.has_clo() {
                                et = Ty::NONE;
                            }
                        }
                    }
                    let e = match first.take() {
                        Some(e) => e,
                        None => self.expr(et, ND),
                    };
                    self.gives(e, et);
                    let e = self.coerce(e, et);
                    let e = self.given(e);
                    let e = self.rv(e);
                    let n = self.norm(e.ty(), false);
                    // Where it goes depends on the types of all others.
                    let q = self.addr(ds.p, ds.off);
                    let f = self.e1(op::FIELD, Ty::NONE, q, i);
                    fix.push(f);
                    self.put(Dst { p: f, off: 0 }, e);
                    if self.dr {
                        self.part(n, f, 0);
                    }
                    tys.push(n);
                }
                self.tl_part(whole, trail::El::Field(trail::PART | i));
                if self.p != end && !self.eat(k::COMMA) {
                    self.err("expected `,` or `)`");
                }
            }
            let ty = if known {
                let Some(Tk::Tuple(l)) = self.g.itself(w) else {
                    unreachable!()
                };
                if tys.len() as u32 != l.len() {
                    self.err("tuple has too few elements");
                }
                w
            } else if tys.iter().all(|x| !x.is_local()) {
                self.intern_tuple(&tys)
            } else {
                let a = self.ltl.len() as u32;
                self.ltl.extend(&tys);
                self.lt.push(Lt::Tuple(Elems::own(a, tys.len() as u32)));
                Ty::local(self.lt.len() as u32 - 1)
            };
            self.land(s0);
            for f in fix {
                self.b.insts[f as usize].ty = ty;
            }
            self.tl_done(whole, start, ty);
            if rk(ds.p) == ADDR && dst.p == NOREF {
                self.b.locals[ri(ds.p)].ty = ty;
            }
            E::new(ty, v)
        };
        self.nostruct = ns;
        if self.p != end {
            self.err("expected `)`");
        }
        self.p += 1;
        r
    }
    /// Is `q..end` the inside of `[x; n]`?
    #[cold]
    fn repeats(&self, mut q: u32, end: u32) -> bool {
        while q < end {
            let t = self.g.tok(q);
            match t.kind() {
                k::SEMI => return true,
                k::COMMA => return false,
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                _ => {}
            }
            q += 1;
        }
        false
    }
    /// Is there a comma in `q..end` outside brackets and generic argument lists? Those follow `::`, or
    /// a type name after `as`; any other `<` compares.
    fn has_comma(&self, q: u32, end: u32) -> bool {
        self.comma(q, end) != end
    }
    /// Where the first one is, or `end`.
    pub(super) fn comma(&self, mut q: u32, end: u32) -> u32 {
        while q < end {
            let t = self.g.tok(q);
            match t.kind() {
                k::COMMA => return q,
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::PATH if matches!(self.g.tok(q + 1), k::LT | k::SHL) => {
                    q = self.g.skip_angles(q + 1);
                    continue;
                }
                // `<T as Trait<A, B>>::f`, where an operand is due.
                k::LT
                    if {
                        let u = self.g.tok(q - 1);
                        !matches!(u.kind(), k::IDENT..=k::BSTR | k::RP | k::RB | k::RC | k::NTC)
                            || u.kind() == k::KW
                                && !matches!(u.payload(), s::SELF | s::SELFTY | s::AWAIT | s::TRUE | s::FALSE)
                    } =>
                {
                    q = self.g.skip_angles(q);
                    continue;
                }
                k::KW if t == kw(s::AS) => {
                    q += 1;
                    while matches!(self.g.tok(q).kind(), k::STAR | k::AND | k::ANDAND | k::LIFE)
                        || matches!(self.g.tok(q), x if x == kw(s::CONST) || x == kw(s::MUT))
                    {
                        q += 1;
                    }
                    while self.g.tok(q + 1) == k::PATH && self.g.tok(q + 2) != k::LT {
                        q += 2;
                    }
                    if self.g.tok(q + 1) == k::LT {
                        q = self.g.skip_angles(q + 1);
                        continue;
                    }
                    continue;
                }
                _ => {}
            }
            q += 1;
        }
        end
    }
    /// Is the expression from `p` to `end` a constant or `const {}`, of which each use is a new value?
    fn made_anew(&self, mut p: u32, mut end: u32) -> bool {
        loop {
            let t = self.g.tok(p);
            match t.kind() {
                k::NTO => p += 1,
                k::LP if p + t.payload() + 1 == end => {
                    p += 1;
                    end -= 1;
                }
                _ => return self.kpath == (p, end) || t == kw(s::CONST),
            }
        }
    }
    /// Is it a constant with an `as`? In `[K as Box<dyn T>; 0]` it is not even made (`check_constness` of rustc).
    #[cold]
    fn cast_const(&self, p: u32, end: u32) -> bool {
        let ((a, mut b), mut p) = (self.kpath, p);
        while self.g.tok(p).kind() == k::LP {
            p += 1;
            b += 1;
        }
        a == p && b < end && self.g.tok(b) == kw(s::AS) && self.g.skip_ty(b + 1) == end
    }
    fn array(&mut self, want: Ty, dst: Dst) -> E {
        self.array_(want, dst, 0)
    }
    /// `free`: that many elements are not told what they will become.
    fn array_(&mut self, want: Ty, dst: Dst, free: u32) -> E {
        let end = self.p + self.t().payload();
        if self.g.tok(end + 1) == k::EQ {
            return self.destructure(self.p, end + 1);
        }
        let mark = self.mark();
        let (s0, ext) = (self.due(), std::mem::take(&mut self.d.ext));
        self.p += 1;
        let ext = ext && !self.repeats(self.p, end);
        let ns = std::mem::replace(&mut self.nostruct, false);
        let (mut el, mut code) = (Ty::NONE, false);
        if want != Ty::NONE {
            let w = self.sh(want);
            if mods(w) == 0 {
                match self.lk(w) {
                    Lt::Array(e, _) | Lt::Slice(e) => el = e,
                    _ => {}
                }
            }
        }
        let open = el == Ty::NONE || self.is_var(el);
        // One of its own, also where it is known what variable it will be: the elements may have to be made again, as
        // another type than the first one had.
        if open {
            code = el == Ty::NONE;
            el = self.newvar(false);
        }
        let l0 = self.b.locals.len() as u32;
        let (ds, v) = self.aggdst(Ty::NONE, dst);
        let again = |s: &mut Self, ptr: Ty| {
            s.rewind(&mark);
            s.d.ext = ext;
            s.nostruct = ns;
            s.lt.push(Lt::Array(ptr, Len::ZERO));
            s.array_(Ty::local(s.lt.len() as u32 - 1), dst, 0)
        };
        let (mut n, mut repeated) = (0u32, None);
        let whole = self.tl_whole(end, Ty::NONE);
        while self.p < end {
            if self.t() == k::HASH {
                self.elem();
                continue;
            }
            // A closure after a fn item: both are pointers, which says what the closure takes.
            if n != 0 && open && self.at_clo() && self.is_code(el) {
                let ptr = self.reify(E::new(el, V::Unit)).ty();
                return again(self, ptr);
            }
            let ne = self.norm(el, false);
            let d = if n == 0 {
                Dst { p: ds.p, off: ds.off }
            } else if self.conc(ne) {
                Dst { p: ds.p, off: ds.off + n * self.g.layout(ne).size }
            } else {
                let q = self.addr(ds.p, ds.off);
                let i = self.imm(n as i64);
                Dst { p: self.e2(op::ELEM, ne, q, i), off: 0 }
            };
            let fwd = rk(d.p) != TMP && !(self.dr && n == 0 && !self.is_tail(end));
            self.d.ext = ext;
            let (e0, t0, c0) = (self.p, self.pos(), self.iconsts.len());
            self.elem1 = e0;
            let e = self.expr(if n < free { Ty::NONE } else { el }, if fwd { d } else { ND });
            self.elem1 = 0;
            self.gives(e, el);
            if std::mem::take(&mut self.none) {
                if !self.eat(k::COMMA) && self.p != end {
                    self.err("expected `,` or `]`");
                }
                continue;
            }
            if code {
                if n == 0 {
                    code = self.is_code(e.ty());
                } else {
                    if let Some(t) = self.raised(el, e.ty()) {
                        el = t;
                    }
                    code = false;
                }
            }
            let e = if n == 0
                && self.is_var(el)
                && self.p != end
                && !matches!(self.t().kind(), k::SEMI)
                && self.at_clo_in(e0)
            {
                self.decay(e)
            } else {
                e
            };
            let (w, f) = (self.sh(el), self.sh(e.ty()));
            // Fn items that are not all the same one: pointers, from the first on.
            if n != 0
                && open
                && w != f
                && self.is_code(w)
                && (self.is_code(f) && self.same(w, f) == Answer::No
                    || mods(f) == 0 && matches!(self.lk_any(f), Lt::FnPtr(_, _)))
            {
                let ptr = self.reify(E::new(w, V::Unit)).ty();
                // One that is safe becomes unsafe for the second.
                let ptr = if n == 1 {
                    self.raised(ptr, f).unwrap_or(ptr)
                } else {
                    ptr
                };
                return again(self, ptr);
            }
            // A `Box<dyn Debug>` after a `Box<u8>`: all are such.
            if n != 0 && open && !w.is_prim() && mods(w) == 0 && self.widens(w, f) {
                return again(self, f);
            }
            let e = if n != 0 && open && w != f && mods(w) != 0 && mods(f) != 0 {
                if self.tl_on {
                    self.tl_coerce(w);
                    self.tl.flush();
                }
                let e = self.rv(e);
                let r = self.coerce_refs(e, w, f);
                if self.tl_on {
                    self.tl.pend = None;
                }
                match r {
                    Some(e) => e,
                    // The elements before must become what this one is. Then all are made again, to be converted as
                    // they are made.
                    None => {
                        let e = E::new(
                            w,
                            if self.cls(w) == Cls::Fat {
                                F(self.imm(0), self.imm(0))
                            } else {
                                S(self.imm(0))
                            },
                        );
                        if self.coerce_refs(e, f, w).is_none() {
                            self.must(w, f);
                        }
                        self.rewind(&mark);
                        self.d.ext = ext;
                        self.nostruct = ns;
                        self.lt.push(Lt::Array(f, Len::ZERO));
                        return self.array_(Ty::local(self.lt.len() as u32 - 1), dst, n);
                    }
                }
            } else {
                self.coerce(e, el)
            };
            if n == 0 && self.eat(k::SEMI) {
                let anew = self.made_anew(e0, self.p - 1);
                let shut = self.p - 1;
                let e = self.rv(e);
                self.tl_part(whole, trail::El::Index);
                let holes = std::mem::replace(&mut self.holes, true);
                // rustc has always allowed a generic `Self` here, and tells whoever asks that it is no good.
                self.repeats = true;
                let cnt = self.const_usize();
                self.repeats = false;
                self.holes = holes;
                if self.p != end {
                    self.err("expected `]`");
                }
                if !anew && cnt.or_many() > 1 && !self.sh(el).is_prim() {
                    if Self::ln_open(cnt) || self.norm(el, false).is_local() {
                        self.reps.push((cnt, el, e0));
                    } else {
                        self.oblige(COPY.into(), el, Written::at(e0));
                    }
                }
                let val = match e.v() {
                    S(r) => r,
                    Done => self.addr(d.p, d.off),
                    M(p, o) => self.addr(p, o),
                    F(..) => {
                        let t = self.memlocal(el);
                        self.put(t, e);
                        t.p
                    }
                    _ => self.imm(0),
                };
                if e.v() != Unit && !self.uninit(t0) {
                    self.u(d.p);
                    self.u(val);
                    let x = self.b.extra.len() as u32;
                    self.b.extra.extend([d.p, d.off, val, cnt.bits()]);
                    let byref = !matches!(e.v(), S(_)) as u16;
                    self.raw(op::FILL, byref, el, x, 0);
                }
                if self.dr && cnt.is_zero() && !anew && !self.cast_const(e0, shut) {
                    self.drop_unused(e.typed(el));
                }
                if cnt.is_zero() && self.g.tok(e0) == kw(s::CONST) {
                    self.unmade(t0, c0);
                }
                repeated = Some(cnt);
                break;
            }
            self.put(d, e);
            self.tl_part(whole, trail::El::Index);
            if self.dr {
                self.part(el, d.p, d.off);
            }
            n += 1;
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,` or `]`");
            }
        }
        self.land(s0);
        self.p = end + 1;
        self.nostruct = ns;
        let ne = self.norm(el, false);
        let n = repeated.unwrap_or(Len::of(n));
        self.huge |= n.ty().is_some();
        let ty = if n.ty().is_some() {
            self.mkarr(ne, n)
        } else if !ne.is_local() {
            self.intern(Tk::Array(ne, n))
        } else {
            self.lt.push(Lt::Array(ne, n));
            Ty::local(self.lt.len() as u32 - 1)
        };
        if dst.p == NOREF {
            self.b.locals[ri(ds.p)].ty = ty;
        }
        self.tl_done(whole, mark.p, ty);
        let now = self.pos();
        if now - mark.n >= crate::arrays::FEW
            && !self.cmode
            && !self.dead
            && {
                let i = &self.b.insts[now as usize - 1];
                i.op == op::STORE && matches!(rk(i.b), IMM | BIG | OBJ | TMP) || i.op == op::COPY
            }
            && self.g.opt.has(crate::opt::ARRAYS)
        {
            self.b
                .arrs
                .push(crate::arrays::Arr { a: mark.n, b: now, l0, to: ds.p, off: ds.off, ty });
        }
        E::new(ty, v)
    }
    /// `[const { .. }; 0]` does not ask for the value, which need not exist. Its code is from `t0` on, its constants
    /// from number `c0` on.
    #[cold]
    fn unmade(&mut self, t0: u32, c0: usize) {
        for i in &mut self.b.insts[t0 as usize..] {
            i.op = op::NOP;
        }
        self.roots.retain(|r| ri(r.0) < t0 as usize);
        for c in &mut self.iconsts[c0..] {
            c.off = true;
        }
    }
    /// Has all code from `t0` on only called `MaybeUninit::uninit`? Then it goes: there is nothing to write in
    /// `[MaybeUninit::uninit(); N]`, of which formatting has many.
    fn uninit(&mut self, t0: u32) -> bool {
        if self.cmode || self.incl || self.pos() != t0 + 1 {
            return false;
        }
        let i = self.b.insts[t0 as usize];
        if !matches!(i.op, op::CALL | op::CALLG) || i.a & GENF == 0 {
            return false;
        }
        let f = self.b.gcalls[(i.a & !GENF) as usize].0;
        let Some(f) = f.as_fn() else { return false };
        let f = &self.g.fns[f];
        let is = f.params.len() == 0
            && self.adt_of(f.self_ty).is_some_and(|a| self.g.adts[a].is(La::MAYBE_UNINIT))
            && self.g.name(f.name) == "uninit";
        if is {
            self.b.insts[t0 as usize].op = op::NOP;
        }
        is
    }
    // ---- control flow
    /// After fn items: is the next arm no closure? It may be `unsafe`, see `raise`.
    #[cold]
    fn other_code(&self) -> bool {
        !self.at_clo_in(self.p + (self.t().kind() == k::LC) as u32)
    }
    /// Destination and expected type for the next arm of a merge.
    fn mw(&self, m: &Merge) -> (Ty, Dst) {
        // Values that go to locals get no place: an arm whose own type is still open would write there, and nobody
        // would read it.
        let t = if m.want != Ty::NONE { m.want } else { m.ty };
        let dst = if m.mem || !m.any && m.want == Ty::NONE || self.cls(t) == Cls::Agg {
            m.dst
        } else {
            ND
        };
        if !m.any || m.want != Ty::NONE {
            return (m.hint, dst);
        }
        if m.code && self.other_code() {
            return (Ty::NONE, dst);
        }
        // Only if there is nothing in the type of the one before that would be converted: rustc does not tell it.
        let t = self.sh(m.ty);
        if mods(t) == 0 && (t.is_prim() || self.is_var(t)) {
            return (m.ty, dst);
        }
        // What still has to be converted is not made in the place of the result.
        (m.hint, if mods(t) == 0 && self.of_unsized(t) { ND } else { dst })
    }
    /// Is there a type without a size among the arguments of the struct `t`, as in `Pin<Box<dyn Tr>>`?
    fn of_unsized(&self, t: Ty) -> bool {
        let t = self.sh(t);
        if mods(t) != 0 {
            return false;
        }
        self.unsized_(t)
            || if let Lt::App(_, s) = self.lk(t) {
                (0..s.len()).any(|i| self.of_unsized(self.telem(s, i)))
            } else {
                false
            }
    }
    /// `G::lacking`, also of types that are not global.
    pub(crate) fn lacking(&self, t: Ty) -> bool {
        t != Ty::NONE && {
            let t = self.sh(t);
            mods(t) == 0
                && if !t.is_local() {
                    self.g.lacking(t)
                } else {
                    self.unsized_(t) || {
                        let e = self.end_var(t);
                        mods(e) == 0 && !e.is_local() && self.g.lacking(e)
                    }
                }
        }
    }
    /// The operand of `&` is told `[T]` where `&[T]` is expected, but is itself an array.
    pub(crate) fn unsized_(&self, t: Ty) -> bool {
        t != Ty::NONE && {
            let t = self.sh(t);
            mods(t) == 0
                && if !t.is_local() {
                    self.g.no_size(t)
                } else {
                    match self.lt[t.local_number() as usize] {
                        Lt::Slice(_) | Lt::Dyn(..) => true,
                        Lt::App(d, ..) if self.g.adts[d].tail != t::UNIT => {
                            let e = self.end_var(t);
                            e == t::STR
                                || e != t::UNIT
                                    && mods(e) == 0
                                    && if !e.is_local() {
                                        self.g.no_size(e)
                                    } else {
                                        matches!(self.lk(e), Lt::Dyn(..))
                                    }
                        }
                        _ => false,
                    }
                }
        }
    }
    fn merge(&mut self, want: Ty, dst: Dst) -> Merge {
        // Two fresh locals: a scalar uses the first, a fat pointer both, an aggregate the first as memory.
        let hint = want;
        let want = if self.unsized_(want) || want.is_local() && self.is_var(want) {
            Ty::NONE
        } else {
            want
        };
        let at = self.p | ARMS;
        let (want, hint) = if want == Ty::NONE && !self.castv.is_empty() {
            self.castv.iter().find(|x| x.0 == at).map_or((want, hint), |x| (x.1, x.1))
        } else {
            (want, hint)
        };
        if dst.p != NOREF || want == t::UNIT {
            return Merge {
                taken: vec![],
                out: 0,
                node: NONE,
                back: true,
                code: true,
                ty: t::NEVER,
                want,
                hint,
                dst,
                slot: NOREF,
                any: false,
                mem: false,
                never: false,
                at,
            };
        }
        let l = self.newlocal(Ty::NONE, 0);
        self.newlocal(Ty::NONE, 0);
        Merge {
            taken: vec![],
            out: 0,
            node: NONE,
            back: true,
            code: true,
            ty: t::NEVER,
            want,
            hint,
            dst: Dst { p: mk(ADDR, l), off: 0 },
            slot: l,
            any: false,
            mem: false,
            never: false,
            at,
        }
    }
    /// The arms so far are a `Box<u8>` and `e` is a `Box<dyn Debug>`: they are to become one, too. The body is read
    /// once more with that as what is wanted, see `late_cast`.
    #[inline]
    fn widen(&mut self, m: &mut Merge, e: &mut E) {
        let (w, f) = (self.sh(m.ty), self.sh(e.ty()));
        if self.widens(w, f) {
            self.widen_to(m, w, f);
        } else if w != f && self.t() == kw(s::ELSE) {
            self.widens_later(m, e, w, f);
        }
    }
    /// `if a { Box::new(1u8) } else if b { Box::new('a') } else { x as Box<dyn Debug> }`: the inner `if` alone is an
    /// object, and then the first branch becomes one, too. So nothing is said of the second one until the last was
    /// seen.
    #[cold]
    #[inline(never)]
    fn widens_later(&mut self, m: &Merge, e: &mut E, w: Ty, f: Ty) {
        let (x, y) = self.pointees(w, f);
        if y == f || m.at == 0 || self.unsized_(x) || self.unsized_(y) {
            return;
        }
        let odd = match (self.adt_of(x), self.adt_of(y)) {
            (Some(a), Some(b)) => a != b,
            _ => x != y && self.is_closure(x) && self.is_closure(y),
        };
        if !odd {
            return;
        }
        self.unlike.push((m.at, w, f, self.p));
        *e = E::new(w, self.poison(w));
    }
    /// The branches of the `if` at `at` are all read: was there one for `widens_later`, and none that is an object?
    #[cold]
    #[inline(never)]
    fn stay_unlike(&mut self, at: u32) {
        if let Some(x) = self.unlike.iter().find(|x| x.0 == at).copied() {
            let p = std::mem::replace(&mut self.p, x.3);
            self.must(x.1, x.2);
            self.p = p;
        }
    }
    /// Is `w` a `Box<u8>` and `f` a `Box<dyn Debug>`, or another pointer of the library?
    fn widens(&self, w: Ty, f: Ty) -> bool {
        if w == f || mods(f) != 0 {
            return false;
        }
        let (x, y) = self.pointees(w, f);
        y != f && self.unsized_(y) && !self.unsized_(x) && !self.is_var(x)
    }
    /// What two pointers of a kind point to, also within a `Pin`.
    fn pointees(&self, w: Ty, f: Ty) -> (Ty, Ty) {
        let (mut x, mut y) = (w, f);
        while let (0, 0, Some(a), Some(b)) = (mods(x), mods(y), self.adt_of(x), self.adt_of(y)) {
            let (Lt::App(_, s), Lt::App(_, r)) = (self.lk(x), self.lk(y)) else {
                break;
            };
            if a != b {
                break;
            }
            (x, y) = (self.telem(s, 0), self.telem(r, 0));
            (x, y) = (self.sh(x), self.sh(y));
        }
        (x, y)
    }
    #[cold]
    #[inline(never)]
    fn widen_to(&mut self, m: &mut Merge, w: Ty, f: Ty) {
        if m.at == 0 || self.castv.iter().any(|x| x.0 == m.at) {
            return;
        }
        let v = self.poison(w);
        self.coerce(E::new(w, v), f);
        // The first may tell what the object leaves open: `Box<dyn Iterator<Item = _>>`.
        let f = self.norm(f, false);
        if f.is_local() {
            return;
        }
        self.unlike.retain(|x| x.0 != m.at);
        self.casts.push((f, m.at, Ty::NONE));
        m.ty = f;
    }
    fn join(&mut self, m: &mut Merge, e: E) {
        if self.sh(e.ty()) == t::NEVER {
            if self.tl_on {
                self.tl_ends(t::NEVER);
            }
            m.never = true;
            return;
        }
        if m.want == Ty::NONE && m.code {
            self.raise(m, &e);
        }
        let mut e = e;
        if m.want == Ty::NONE && m.any && mods(m.ty) == 0 && !m.ty.is_prim() {
            self.widen(m, &mut e);
        }
        self.gives(e, m.want);
        let w = if m.want != Ty::NONE {
            m.want
        } else if m.any {
            m.ty
        } else {
            Ty::NONE
        };
        let e = if w == Ty::NONE {
            self.decay(e)
        } else if m.want == Ty::NONE && mods(self.sh(w)) != 0 && mods(self.sh(e.ty())) != 0 {
            self.lub(m, e)
        } else {
            self.coerce(e, w)
        };
        if !m.any {
            m.any = true;
            m.ty = if w != Ty::NONE { w } else { e.ty() };
        }
        let e = E::new(m.ty, self.rv(e).v());
        if self.tl_on {
            self.tl.flush();
            let pointer = mods(m.ty) != 0;
            if pointer && self.der(m.ty).0 == MUTREF {
                self.taken_last(m);
            }
            if m.node == NONE {
                m.node = self.tl.root(trail::El::Temp, m.ty);
            }
            self.tl.give_branch(m.node, pointer);
        }
        // It went to the place of the result while its type was open, though that is known by now.
        m.mem |= matches!(e.v(), Done);
        match self.cls(m.ty) {
            Cls::Unit => {}
            c if c == Cls::Agg || m.mem => {
                m.mem |= self.is_open(m.ty);
                let d = m.dst;
                if m.slot != NOREF {
                    self.b.locals[m.slot as usize].ty = m.ty;
                    self.b.locals[m.slot as usize].flags |= MEM;
                }
                self.put(d, e);
            }
            c => {
                if m.slot == NOREF {
                    let l = self.newlocal(Ty::NONE, 0);
                    self.newlocal(Ty::NONE, 0);
                    m.slot = l;
                }
                let l = m.slot;
                self.b.locals[l as usize].ty = if c == Cls::Fat { t::USIZE } else { m.ty };
                self.b.locals[l as usize + 1].ty = t::USIZE;
                match e.v() {
                    S(r) => self.set(l, r),
                    F(a, b) => {
                        self.set(l, a);
                        self.set(l + 1, b);
                    }
                    _ => {}
                }
            }
        }
    }
    /// The value of an arm is a `&mut`. If it was read from a place it is not moved, should a later arm make it a `&`
    /// (`lub`); the end of a block is.
    #[cold]
    fn taken_last(&self, m: &mut Merge) {
        let l = &self.tl.l;
        if l.last().is_some_and(|x| x.k == trail::K::Use && x.node == self.tl.val) && self.g.tok(self.p - 1) != k::RC {
            m.taken.push(l.len() as u32 - 1);
        }
    }
    /// `try { .. }`, `try bikeshed TYPE { .. }`: a labelled block that `?` leaves.
    #[cold]
    #[inline(never)]
    fn try_(&mut self, want: Ty, dst: Dst) -> E {
        let tk = self.p;
        self.p += 1;
        // Its value goes to a fn that wraps it, so no `let` extends what it borrows.
        (self.d.ext, self.d.under) = (false, false);
        let mut want = if want == Ty::NONE { self.newvar(false) } else { want };
        let mut label = TRY;
        if self.t().kind() == k::LC && self.g.crates.last().unwrap().edition == "2015" && self.g.own(tk) {
            fail(tk, "cannot find struct, variant or union type `try` in this scope: in edition 2015 it is a name");
        }
        self.g.needs(
            self.p - 1,
            if self.t().kind() == k::LC {
                crate::mac::TRYB
            } else {
                crate::mac::TRYH
            },
        );
        if self.t().kind() != k::LC {
            self.p += 1;
            label = TRYBIKE;
            want = self.ty();
        }
        if self.kind_of_try(want).is_none() && !self.is_var(want) && self.try_out(want, tk).is_none() {
            fail(tk, "a `try` block must return `Result` or `Option`");
        }
        self.labelled(label, want, dst)
    }
    fn bikeshed(&self, q: u32) -> bool {
        let t = self.g.tok(q);
        t.kind() == k::IDENT && self.g.name(t.payload()) == "bikeshed"
    }
    /// The number of `Option` or `Result` if `t` is one of them.
    fn kind_of_try(&self, t: Ty) -> Option<AdtId> {
        self.adt_of(self.sh(t))
            .filter(|a| self.g.is_lang(*a, La::OPTION) || self.g.is_lang(*a, La::RESULT))
    }
    /// The block of the `try` that is entry `i` of `cx`; its value as that of the whole.
    fn try_tail(&mut self, i: usize) -> E {
        let (tk, ty, s0) = (self.p, self.cx[i].hint, self.due());
        let good = |s: &Self| {
            s.kind_of_try(ty).map(|a| {
                let v = s.g.adts[a].variants + s.g.is_lang(a, La::OPTION) as u32;
                (v, s.g.variants[v as usize].fields)
            })
        };
        let payload = |s: &mut Self, f: u32| {
            let gv = s.app_args(ty);
            let t = s.g.fields[f as usize].ty;
            s.inst(t, gv)
        };
        let w = match good(self) {
            Some((_, f)) => Some(payload(self, f)),
            None => self.try_out(ty, tk),
        };
        let e = self.block(w.unwrap_or(Ty::NONE), ND);
        if self.sh(e.ty()) == t::NEVER {
            // `try { x? }`, where `x` has no value: its own is one that is never there.
            self.divs.extend(w.filter(|w| self.is_var(*w)));
            return e;
        }
        if good(self).is_none() {
            if let Some(o) = self.try_out(ty, tk) {
                let e = self.coerce(e, o);
                let e = self.try_wrap(ty, e);
                self.land(s0);
                return e;
            }
        }
        if self.is_var(ty) && self.lang(La::TRY) != 0 {
            let e = self.try_late(ty, e, tk);
            self.land(s0);
            return e;
        }
        let Some((v, f)) = good(self) else {
            fail(
                tk,
                if self.is_var(ty) {
                    "type annotations needed"
                } else {
                    "a `try` block must return `Result` or `Option`"
                },
            )
        };
        let fty = payload(self, f);
        let e = self.coerce(e, fty);
        let e = self.rv(e);
        let (ds, r) = self.aggdst(ty, ND);
        let (_, p, off) = self.fplace(ty, ds.p, ds.off, f);
        self.put(Dst { p, off }, e);
        if self.dr {
            self.part(fty, p, off);
        }
        self.tag(mkdef(d::VARIANT, v), ds, ty);
        self.land(s0);
        E::new(ty, r)
    }
    fn merged(&mut self, m: Merge, outer: Dst) -> E {
        if !m.any {
            return Self::never();
        }
        if self.tl_on {
            self.tl.flush();
            let tk = self.tl.val_tk;
            self.tl.made(m.node, tk);
        }
        if m.never && self.is_var(m.ty) {
            self.divs.push(m.ty);
        }
        if m.mem {
            return if outer.p != NOREF {
                E::new(m.ty, Done)
            } else {
                self.pre(E::new(m.ty, L(m.dst.p, m.dst.off)))
            };
        }
        E::new(
            m.ty,
            match self.cls(m.ty) {
                Cls::Unit => Unit,
                Cls::Scalar => S(mk(LOC, m.slot)),
                Cls::Fat => F(mk(LOC, m.slot), mk(LOC, m.slot + 1)),
                Cls::Agg => {
                    if outer.p != NOREF {
                        Done
                    } else {
                        M(m.dst.p, m.dst.off)
                    }
                }
            },
        )
    }
    /// Parses a condition; returns the label to bind on failure. Bindings of `if let` stay in scope.
    /// The condition at `q` is an `if` itself: there must be a body behind it.
    #[cold]
    fn after_if(&self, mut q: u32) {
        let g = self.g;
        let mut body = false;
        loop {
            q += 1;
            match g.tok(q) {
                t if t == kw(s::IF) || t == kw(s::ELSE) => body = false,
                t if t.kind() == k::LC && !body => {
                    q += t.payload();
                    body = true;
                }
                t if body => {
                    if matches!(t.kind(), k::RC | k::SEMI | k::IDENT | k::EOF) {
                        fail(q, "expected `{`");
                    }
                    if t != k::EQ {
                        return;
                    }
                    body = false;
                }
                t if matches!(t.kind(), k::LP | k::LB) => q += t.payload(),
                k::EOF => return,
                _ => {}
            }
        }
    }
    /// Is the block at the cursor, where an expression should be, the body that belongs behind it?
    fn bare_body(&self) -> bool {
        let t = self.g.tok(self.p + self.t().payload() + 1);
        t != kw(s::AS) && matches!(t.kind(), k::RC | k::SEMI | k::KW | k::IDENT | k::MACID | k::EOF)
    }
    fn cond(&mut self) -> u32 {
        self.tl.fork = NONE;
        let from = if self.tl_on { self.tl.at() } else { 0 };
        let ns = std::mem::replace(&mut self.nostruct, true);
        let start = self.p;
        if self.t().kind() == k::LC && self.bare_body() {
            let word = if self.g.tok(start - 1) == kw(s::WHILE) {
                "while"
            } else {
                "if"
            };
            fail(start, format!("missing condition for `{word}` expression"));
        }
        if self.t() == kw(s::IF) {
            self.after_if(start);
        }
        let f = if self.eat(kw(s::LET)) {
            if self.dr && self.y24(start - 1) {
                self.let_chain(start, false)
            } else {
                let m = self.due();
                let f = self.let_cond();
                if self.t() == k::ANDAND {
                    self.let_chain_on(start, false, m, vec![(f, self.d.scr)])
                } else {
                    f
                }
            }
        } else {
            let m = self.due();
            self.d.tail = m as u32;
            let (old, b) = (self.term(NONE), self.tl.brief.len() as u32);
            let mut e = self.expr(t::BOOL, ND);
            if self.tl_on {
                self.tl_past(b, true);
            }
            self.d.term = old;
            if self.due() > m {
                e = self.rv(e);
                self.leave(m);
            }
            self.d.scr = m;
            let f = self.unless(e);
            if self.tl_on && self.t() == k::ANDAND {
                self.tl.fails(self.p);
            }
            if self.t() == k::ANDAND {
                self.let_chain_on(start, false, m, vec![(f, m)])
            } else {
                f
            }
        };
        self.nostruct = ns;
        self.tl.from = from;
        f
    }
    /// `PATTERN = EXPR` of an `if let`: returns the label for when it does not match.
    fn let_cond(&mut self) -> u32 {
        let pat = self.p;
        self.skip_to(k::EQ);
        let eq = self.p;
        self.p += 1;
        if self.tl_on {
            self.tl.flush();
        }
        // Not `&&` and what binds less.
        let e = match if self.refs(pat, self.p) {
            self.held_all(k::LC)
        } else {
            None
        } {
            Some(e) => e,
            _ => self.binary(3, Ty::NONE, ND),
        };
        if self.tl_on {
            self.tl_val(e);
            self.tl_scrut(e.ty(), eq + 1, false);
            self.tl_scrut_ends(e.ty());
            self.tl.fails(self.p);
        }
        self.d.temps = self.due();
        if self.lnt.is_some() {
            self.d.scrutinee = if matches!(e.v(), M(..)) { e.ty() } else { Ty::NONE };
        }
        let e = self.scrut(e);
        self.d.scr = self.due();
        self.d.tail = u32::MAX;
        let end = std::mem::replace(&mut self.p, pat);
        let f = self.label();
        self.bind_base = self.undo.len();
        let b0 = self.pends();
        self.d.top = true;
        let k0 = self.pn.len();
        self.pattern(e, 0, f);
        if self.p != eq {
            self.err("expected `=`");
        }
        if self.lnt.is_some() && self.pn.len() > k0 {
            self.note_arm(pat, pat, k0, false);
            self.note_arms(pat, e.ty(), true);
        }
        let all = self.pn.len() == k0;
        self.pn.truncate(k0);
        self.matched(b0);
        self.p = end;
        if self.lnt.is_some()
            && self.t() != k::ANDAND
            && matches!(self.g.tok(pat - 2), x if x == kw(s::IF) || x == kw(s::WHILE))
        {
            self.lone_let(pat, all);
        }
        f
    }
    /// A condition whose first `let` is behind the cursor, of which nothing is left where it fails.
    #[cold]
    #[inline(never)]
    fn let_chain(&mut self, start: u32, guard: bool) -> u32 {
        let m = self.due();
        let f = self.let_cond();
        self.let_chain_on(start, guard, m, vec![(f, self.d.scr)])
    }
    /// The rest of a condition with a `let`: `l` has the label for when a part fails, and how high the stack of what is
    /// due then is. It was `m` high before.
    #[cold]
    #[inline(never)]
    fn let_chain_on(&mut self, start: u32, guard: bool, m: usize, mut l: Vec<(u32, usize)>) -> u32 {
        if self.t() == k::ANDAND {
            if !guard {
                // The `if` and each `let` must be written in 2024: macros of other crates may give some of them.
                let old = |q: u32| self.g.edition_of(q) < "2024";
                let first = (start..).find(|q| self.g.tok(*q) == kw(s::LET)).unwrap();
                if old(start - 1) || old(first) {
                    fail(first, "let chains are only allowed in Rust 2024 or later");
                }
            }
            let mut q = start;
            while q < self.p {
                let t = self.g.tok(q);
                if t == k::OROR {
                    fail(q, "`||` operators are not supported in let chain conditions");
                }
                q += if matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO) {
                    t.payload()
                } else {
                    0
                } + 1;
            }
        }
        let div = self.div;
        while self.eat(k::ANDAND) {
            if self.eat(kw(s::LET)) {
                if !guard && self.g.edition_of(self.p - 1) < "2024" {
                    fail(self.p - 1, "let chains are only allowed in Rust 2024 or later");
                }
                if self.tl_on && !guard {
                    self.tl.chained.push((self.undo.len(), self.tl.brief.len() as u32));
                }
                let f = self.let_cond();
                l.push((f, self.d.scr));
            } else {
                let n = self.due();
                self.d.tail = n as u32;
                let (old, b) = (self.term(NONE), self.tl.brief.len() as u32);
                let mut e = self.binary(3, t::BOOL, ND);
                if self.tl_on {
                    self.tl_past(b, true);
                }
                self.d.term = old;
                if self.due() > n {
                    e = self.rv(e);
                    self.leave(n);
                }
                l.push((self.unless(e), n));
                if self.tl_on {
                    self.tl.fails(self.p);
                }
            }
            self.div = div;
        }
        self.d.scr = m;
        let end = self.label();
        if l.iter().all(|x| x.1 == m) {
            for x in l {
                self.alias(x.0, end);
            }
            return end;
        }
        // Each way out drops what is there by then, from the last to the first.
        let ok = self.label();
        if !self.dead {
            self.jmp(ok);
        }
        while let Some((f, h)) = l.pop() {
            self.bind(f);
            self.not_variant(f);
            self.drop_run(l.last().map_or(m, |x| x.1), h);
        }
        if !self.dead {
            self.jmp(end);
        }
        (self.dead, self.ghost) = (true, false);
        self.bind(ok);
        end
    }
    /// Goes over the generic arguments at the cursor, in the pattern at `from`: with `None::<u8>=x` to the `>=`, of
    /// which only the `=` is left then. Says whether there were some.
    fn past_arguments(&mut self, from: u32) -> bool {
        let q = self.p;
        // Behind a name there is a `::` in front of them, and else it is no pattern: that is told by who reads it.
        if !matches!(self.t(), k::LT | k::SHL) || q != from && self.g.tok(q - 1).kind() == k::IDENT {
            return false;
        }
        self.p = self.g.skip_angles(q);
        if matches!(self.t(), k::GE | k::SHREQ) {
            self.eqp = self.p;
        }
        true
    }
    fn skip_to(&mut self, t: u32) {
        let (from, mut path) = (self.p, false);
        loop {
            if self.past_arguments(from) && t == k::EQ && self.at_eq() {
                return;
            }
            let x = self.t();
            if x == t {
                return;
            }
            match x.kind() {
                k::LP | k::LB | k::LC => {
                    self.p += x.payload();
                }
                k::LT => path = true,
                k::COMMA if path => {}
                k::EOF | k::RC | k::SEMI | k::RP | k::RB | k::COMMA => self.no_pat(t, from),
                _ => {}
            }
            self.p += 1;
        }
    }
    /// The pattern at `from` is not followed by `t`.
    #[cold]
    fn no_pat(&self, t: u32, from: u32) -> ! {
        if t == k::COLON {
            let mut q = from;
            while matches!(self.g.tok(q), k::AND | k::ANDAND) || self.g.tok(q) == kw(s::MUT) {
                q += 1;
            }
            if self.g.tok(q).kind() != k::IDENT {
                fail(q, format!("expected parameter name, found {}", crate::wording::token(self.g, q)));
            }
            while self.g.tok(q + 1) == k::PATH {
                q += 2;
            }
            let found = crate::wording::token(self.g, q + 1);
            fail(q + 1, format!("expected one of `:`, `@`, or `|`, found {found}"));
        }
        fail(
            from,
            if t == kw(s::IN) {
                "missing `in` in `for` loop"
            } else {
                "expected `=` after the pattern"
            },
        )
    }
    fn body(&mut self, want: Ty, dst: Dst) -> E {
        if self.t().kind() != k::LC {
            self.err("expected `{`");
        }
        self.block(want, dst)
    }
    /// Where fn `f` was being read when something was wrong that has no place of its own, such as the size of a type.
    #[cold]
    pub fn lost(&self, f: FnId) -> u32 {
        let x = &self.g.fns[f];
        if self.p >= crate::X0 {
            return self.p;
        }
        // What was read last is before the cursor.
        if x.has_body() && self.p > x.body() + 1 && self.p < x.body() + self.g.tok(x.body()).payload() {
            self.p - 1
        } else {
            x.sig
        }
    }
    /// The `if` at `at` has no `else`, but gives a value of type `ty`. As a statement it is that value which is wrong.
    #[cold]
    fn no_else(&mut self, at: u32, ty: Ty) -> ! {
        let ends = matches!(self.t().kind(), k::RC | k::RP | k::RB | k::SEMI | k::COMMA | k::DOT);
        if !ends && self.sh(ty) != t::UNIT {
            let m = format!("expected `()`, found `{}`", self.tn(ty));
            mismatched(crate::attr::expr_start(self.g, self.p, false), m);
        }
        let label = format!("expected `{}`, found `()`", self.tn(ty));
        CompileError::new(at, "`if` may be missing an `else` clause")
            .with_code(317)
            .label(label)
            .raise()
    }
    #[inline(never)]
    fn if_(&mut self, want: Ty, dst: Dst) -> E {
        let mut m = self.merge(want, dst);
        // The block of the first branch would make an open type its own, and the others may be more general.
        if m.want == Ty::NONE && want != Ty::NONE && self.is_var(want) && self.hint(want, 0) == Ty::NONE {
            m.hint = Ty::NONE;
        }
        m.out = self.label();
        let (ext, tail, old) = (std::mem::take(&mut self.d.ext), self.d.tail, std::mem::take(&mut self.div));
        // What the first condition leaves stays for the statement; later ones belong to the `else`.
        let mut base = usize::MAX;
        // Whether it diverges, once that is settled: if a condition does before any branch does not, or else all
        // branches.
        let mut div = None;
        let (mut ifs, mut cond_ends, mut rescoped) = (0, false, false);
        loop {
            let at = self.p;
            self.p += 1;
            let mark = self.undo.len();
            let (live, b, chained) = (!self.dead, self.tl.brief.len() as u32, self.tl.chained.len());
            let due = self.due();
            let f = self.cond();
            let y24 = self.y24(self.p);
            let b1 = if y24 { b } else { self.tl.brief.len() as u32 };
            if self.tl_on {
                self.tl.forks(trail::K::If, self.p);
            }
            if std::mem::take(&mut self.div) {
                cond_ends |= div.is_none();
                div = div.or(Some(true));
            }
            let scr = self.d.scr;
            let first = base == usize::MAX;
            base = base.min(scr);
            self.d.ext = ext;
            let has_else = {
                let q = self.p + self.t().payload() + 1;
                self.t().kind() == k::LC && self.g.tok(q) == kw(s::ELSE)
            };
            if self.lnt.is_some() && !rescoped && (has_else || !first) && self.g.tok(at + 1) == kw(s::LET) {
                rescoped = self.rescopes(at + 1, due);
            }
            let (w, d) = if has_else { self.mw(&m) } else { (t::UNIT, ND) };
            self.next_branch(&m, at);
            let e = self.body(w, d);
            m.back = true;
            self.join(&mut m, e);
            self.leave(scr);
            self.exit_to(base);
            if self.tl_on && y24 {
                self.tl_condition_ends(chained, mark, b1);
            } else {
                if self.tl_on {
                    self.tl_past(b1, true);
                }
                self.pop_scope(mark);
            }
            if self.tl_on {
                ifs += 1;
                self.tl.put(trail::K::Arm, 0, self.p, 0, 0);
            }
            if !std::mem::take(&mut self.div) || !has_else {
                div = div.or(Some(false));
            }
            if !has_else {
                if m.any && self.is_var(m.ty) {
                    self.unify(m.ty, t::UNIT);
                }
                if m.any && self.sh(m.ty) != t::UNIT
                    || !m.any && want != Ty::NONE && {
                        let w = self.sh(want);
                        w != t::UNIT && !w.is_local()
                    }
                {
                    self.no_else(at, m.ty);
                }
                m.any = true;
                m.ty = t::UNIT;
                if self.due() > base {
                    if !self.dead {
                        self.jmp(m.out);
                    }
                    self.bind(f);
                    self.not_variant(f);
                    self.exit_to(base);
                } else {
                    self.bind(f);
                }
                break;
            }
            if !self.dead {
                self.jmp(m.out);
            }
            self.bind(f);
            if f != 0 && self.b.labels[f as usize].refs == 0 {
                self.dead = true;
                if live {
                    self.dead_branch();
                }
            }
            self.not_variant(f);
            if self.tl_on && y24 {
                self.tl_past(b, true);
            }
            self.p += 1;
            if self.t() == kw(s::IF) {
                continue;
            }
            let (w, d) = self.mw(&m);
            self.d.ext = ext;
            self.next_branch(&m, 0);
            let b = self.tl.brief.len() as u32;
            let e = self.body(w, d);
            m.back = true;
            self.join(&mut m, e);
            if self.tl_on {
                self.tl_past(b, true);
            }
            self.leave(scr);
            self.exit_to(base);
            break;
        }
        if !self.unlike.is_empty() {
            self.stay_unlike(m.at);
        }
        self.forget(base);
        self.d.tail = tail;
        if self.tl_on {
            for _ in 0..ifs {
                self.tl.put(trail::K::Join, 0, self.p, 0, 0);
            }
        }
        self.div = old | div.unwrap_or(self.div);
        // Of the blocks behind a condition that never ends rustc tells, and of nothing behind them.
        if let Some(l) = self.lnt.as_mut().filter(|_| cond_ends) {
            l.told = true;
        }
        self.bind(m.out);
        self.merged(m, dst)
    }
    /// Makes a scrutinee safe to test repeatedly.
    fn scrut(&mut self, e: E) -> E {
        let e = self.given(e);
        let e = match e.v() {
            J(..) => self.rv(e),
            M(..) if self.dr && self.nd(e.ty()) => self.own_temp(e, true),
            _ => e,
        };
        let v = match e.v() {
            S(r) if rk(r) == TMP => {
                let l = self.newlocal(e.ty(), 0);
                self.set(l, r);
                S(mk(LOC, l))
            }
            F(a, b) if rk(a) == TMP || rk(b) == TMP => {
                let l = self.newlocal(t::USIZE, 0);
                let l2 = self.newlocal(t::USIZE, 0);
                if self.on() && rk(a) == TMP {
                    self.kept.push((l, a));
                }
                self.set(l, a);
                self.set(l2, b);
                F(mk(LOC, l), mk(LOC, l2))
            }
            v => v,
        };
        // Load the tag of a payload enum once.
        self.tagc = NOTAG;
        let mut e = E::new(self.sh(e.ty()), v);
        while mods(e.ty()) == REF || mods(e.ty()) == MUTREF {
            let S(p) = self.pre(e).v() else { break };
            let p = if rk(p) == TMP {
                let l = self.newlocal(e.ty(), 0);
                self.set(l, p);
                mk(LOC, l)
            } else {
                p
            };
            if let Var(l) = e.v() {
                if self.b.locals[l as usize].flags & MEM != 0 {
                    break;
                }
            }
            return self.scrut_tag(E::new(e.ty(), S(p)));
        }
        e = self.scrut_tag(e);
        e
    }
    fn scrut_tag(&mut self, e: E) -> E {
        if self.incl {
            return e;
        } // a load would count as the first use of what `match e { _ => {} }` does not use
        let (ty, pl) = if mods(e.ty()) == 0 {
            (e.ty(), e.v())
        } else {
            let S(p) = e.v() else { return e };
            (self.der(e.ty()).1, L(p, 0))
        };
        let (L(p, o) | M(p, o), Some(a)) = (pl, self.adt_of(ty)) else {
            return e;
        };
        let a = self.g.adts[a];
        if !a.is_enum() || a.nvariants < 2 {
            return e;
        }
        let t = self.norm(ty, false);
        // For two variants one look is mostly enough.
        let (r, tt, disc) = if self.conc(t) {
            if a.nvariants == 2 && a.np != 0 || self.is_cenum(t) {
                return e;
            }
            let x = self.g.enc(t);
            if x.one != NONE {
                return e;
            }
            (self.tag_at(x.kind, p, o + x.off), Self::kty(x.kind), false)
        } else if a.nvariants > 2 {
            let (r, tt) = self.disc_at(t, p, o);
            (r, tt, true)
        } else {
            return e;
        };
        let l = self.newlocal(tt, 0);
        self.set(l, r);
        self.tagc = (p, o, mk(LOC, l), disc, t);
        e
    }
    /// Are `true => .., false => ..` all arms of the `match` at whose `{` the cursor is? 1, or 2 if `false` is first;
    /// else 0.
    fn two_arms(&self) -> u8 {
        let (g, a) = (self.g, self.p + 1);
        let of = |q: u32| {
            if g.tok(q + 1) != k::FATARROW {
                0
            } else if g.tok(q) == kw(s::TRUE) {
                1
            } else if g.tok(q) == kw(s::FALSE) {
                2
            } else {
                0
            }
        };
        let first = of(a);
        if first == 0 {
            return 0;
        }
        let end = self.p + self.t().payload();
        let b = g.skip_arm(a, end);
        if b < end && of(b) == 3 - first && g.skip_arm(b, end) == end {
            first
        } else {
            0
        }
    }
    /// A condition that is used once. Where there is something to drop after it, jumps out of it would come too early.
    fn rv_cond(&mut self, e: E) -> E {
        let e = self.given(e);
        if self.due() > 0 {
            self.rv(e)
        } else {
            e
        }
    }
    // This and others that are `inline(never)`: within `primary` they make every expression take more stack.
    #[inline(never)]
    fn match_(&mut self, want: Ty, dst: Dst) -> E {
        self.p += 1;
        let (on, k0) = (self.p, self.pn.len());
        let ext = std::mem::take(&mut self.d.ext);
        let ns = std::mem::replace(&mut self.nostruct, true);
        if self.tl_on {
            self.tl.flush();
        }
        let e = match self.held_all(k::LC) {
            Some(e) => e,
            _ => self.expr(Ty::NONE, ND),
        };
        let sc = if self.tl_on {
            self.tl_val(e);
            self.tl_scrut(e.ty(), on, false);
            self.tl_scrut_ends(e.ty());
            self.tl.put(trail::K::Match, 0, self.p, 0, 0);
            self.tl.sc
        } else {
            trail::Sc::default()
        };
        let of = self.tl.at().max(1) - 1;
        self.nostruct = ns;
        // Is it a place that surely holds a value of its type? What is behind a pointer, or a static, may not.
        let valid =
            self.p == on + 1 && !matches!(e.v(), L(p, _) if rk(p) == OBJ) || !matches!(e.v(), L(p, _) if rk(p) != ADDR);
        // A `bool` with an arm for `true` and one for `false` branches like an `if`.
        let mut two = if (e.ty() == t::BOOL || self.sh(e.ty()) == t::BOOL) && self.t().kind() == k::LC {
            self.two_arms()
        } else {
            0
        };
        let e = if two != 0 { self.rv_cond(e) } else { self.scrut(e) };
        let base = self.due();
        let tail = std::mem::replace(&mut self.d.tail, u32::MAX);
        let tagc = self.tagc;
        let (div, mut all) = (self.div, true);
        if self.t().kind() != k::LC {
            self.err("expected `{`");
        }
        let end = self.p + self.t().payload();
        self.p += 1;
        let mut m = self.merge(want, dst);
        // As in `if_`.
        if m.want == Ty::NONE && want != Ty::NONE && self.is_var(want) && self.hint(want, 0) == Ty::NONE {
            m.hint = Ty::NONE;
        }
        m.out = self.label();
        let ns = std::mem::replace(&mut self.nostruct, false);
        if e.ty().is_local() && self.partly(e.ty()) {
            self.told_by_arms(e, end);
        }
        let mut last = 0;
        let (mut odd, mut lone) = (Ty::NONE, NONE);
        // The alternatives behind each of which guard and body are read once more: see `Again`.
        let mut again: Option<Box<Again>> = None;
        while self.p < end || again.is_some() {
            if again.is_none() && self.t() == k::HASH {
                if self.peek(1) == k::BANG && self.g.tok(self.p - 1).kind() == k::LC {
                    self.p = crate::collect::inner(self.g, self.p).0;
                    continue;
                }
                self.p = self.g.present(self.p, end, |q| self.g.cut_arm(q, end));
                continue;
            }
            let f = self.label();
            last = f;
            self.tl_back(sc);
            let mark = self.undo.len();
            self.bind_base = mark;
            self.tagc = tagc;
            (self.div, self.arm) = (false, true);
            let (b0, k1, first) = (self.pends(), self.pn.len(), self.p);
            let alts = if again.is_some() { None } else { self.guarded_alts() };
            if let Some((guard, nested)) = alts.filter(|a| self.let_ahead(a.0 + 1)) {
                self.eat(k::OR);
                again = Some(Box::new(Again { guard, nested, at: self.p, choice: vec![], names: None }));
            }
            if let Some(mut a) = again.take() {
                let from = self.tl.at();
                let more = self.next_alt(&mut a, e, f, mark);
                if self.tl_on {
                    self.tl.head(of, from);
                }
                if more {
                    again = Some(a);
                }
                self.pn.truncate(k1);
                let (g0, b1) = (self.due(), self.pends());
                self.tl.guard_of = of;
                let g = self.guard();
                self.alias(g, f);
                if self.due() > g0 && b1 > b0 {
                    let g1 = self.due();
                    self.matched(b0);
                    self.under(g0, g1);
                }
                self.matched(b0);
            } else if let Some((guard, nested)) = alts {
                // A failed guard resumes with the next alternative, so the guard is compiled once per
                // alternative; they all bind the same storage and share one body.
                let ok = self.label();
                self.eat(k::OR);
                let mut n = usize::MAX;
                let (mut at, mut choice) = (self.p, vec![]);
                if self.tl_on {
                    self.tl.put(trail::K::Alts, 1, self.p, 0, 0);
                }
                loop {
                    let next = self.label();
                    (self.tagc, self.arm) = (tagc, true);
                    if n != usize::MAX {
                        self.alt_lo = mark;
                        self.bind_base = mark;
                    }
                    (self.choosing, self.choice, self.chosen) = (nested, choice, 0);
                    let from = self.tl.at();
                    self.pat1(e, 0, next);
                    if self.tl_on {
                        self.tl.head(of, from);
                    }
                    self.choosing = false;
                    choice = std::mem::take(&mut self.choice);
                    self.alt_lo = usize::MAX;
                    let (new, old) = (self.undo.len() - mark, std::mem::take(&mut self.again).len());
                    if n == usize::MAX {
                        n = new;
                    } else if old != n || new != n {
                        self.not_in_all();
                    }
                    self.tagc = NOTAG;
                    while choice.last().is_some_and(|c| c.0 + 1 == c.1) {
                        choice.pop();
                    }
                    let more = if let Some(c) = choice.last_mut() {
                        c.0 += 1;
                        self.p = at;
                        true
                    } else {
                        let r = self.eat(k::OR);
                        at = self.p;
                        r
                    };
                    let q = std::mem::replace(&mut self.p, guard + 1);
                    self.tl.guard_of = of;
                    let g = self.guard();
                    self.alias(g, next);
                    if self.pends() > b0 {
                        self.commit(b0);
                    }
                    if !more {
                        self.alias(next, f);
                        break;
                    }
                    self.p = q;
                    if self.tl_on {
                        self.tl.put(trail::K::Alt, 1, self.p, 0, 0);
                        self.tl_back(sc);
                    }
                    self.jmp(ok);
                    self.bind(next);
                    if self.b.labels[next as usize].refs == 0 {
                        self.dead = true;
                    }
                    self.not_variant(next);
                }
                if self.tl_on {
                    self.tl.put(trail::K::AltEnd, 1, self.p, 0, 0);
                }
                self.bind(ok);
                if self.lnt.is_some() && self.pn.len() > k1 {
                    self.note_arm(on, first, k1, true);
                }
                self.pn.truncate(k1);
                if self.pends() > b0 {
                    self.enter(b0);
                }
            } else if two != 0 {
                if two != 3 {
                    let g = if two == 1 { self.unless(e) } else { self.when(e) };
                    self.alias(g, f);
                } else {
                    self.pnote(pat::pn::WILD, Ty::NONE, 0, 0);
                }
                two = 3;
                self.p += 1;
            } else {
                self.d.top = true;
                let from = self.tl.at();
                self.pattern(e, 0, f);
                if self.tl_on {
                    self.tl.head(of, from);
                }
                self.tagc = NOTAG;
                if self.pn.len() == k1 {
                    self.pnote(pat::pn::WILD, Ty::NONE, 0, 0);
                }
                if self.lnt.is_some() {
                    let guard = self.t() == kw(s::IF);
                    self.note_arm(on, first, k1, guard);
                }
                if self.eat(kw(s::IF)) {
                    self.pn.truncate(k1);
                    let (g0, b1) = (self.due(), self.pends());
                    self.tl.guard_of = of;
                    let g = self.guard();
                    self.alias(g, f);
                    // What a `let` in it binds goes before what the arm binds.
                    if self.due() > g0 && b1 > b0 {
                        let g1 = self.due();
                        self.matched(b0);
                        self.under(g0, g1);
                    }
                }
                self.matched(b0);
            }
            self.arm = false;
            self.want(k::FATARROW, "`=>`");
            let (w, d) = self.mw(&m);
            // As a statement, such a body ends with its block, whatever comes next.
            let start = self.p;
            let blk = self.is_blocklike(start)
                && !matches!(
                    self.g.tok(if self.t().kind() == k::LC {
                        start + self.t().payload() + 1
                    } else {
                        self.stmt_end(start)
                    }),
                    k::DOT | odd::QUEST
                );
            self.d.ext = ext;
            self.d.tail = self.due() as u32;
            self.next_branch(&m, 0);
            let b = self.tl.brief.len() as u32;
            let v = if !blk {
                self.expr(w, d)
            } else if self.t().kind() == k::LC {
                self.block(w, d)
            } else {
                self.primary(w, d)
            };
            all &= self.div;
            // Where `()` is wanted, `rustc` lets the arms have any type, if it is only one, and tells of the whole
            // match then.
            if want == t::UNIT && (odd != Ty::NONE || !m.any && self.valued(v.ty())) {
                self.odd_arm(&mut odd, &mut lone, start, v);
                self.dead = true;
            } else {
                self.join(&mut m, v);
            }
            self.leave(base);
            if self.tl_on {
                self.tl_past(b, true);
            }
            self.pop_scope(mark);
            if self.tl_on {
                self.tl.put(trail::K::Arm, 0, self.p, 0, 0);
            }
            if !self.eat(k::COMMA)
                && !blk
                && self.p != end
                && !(self.is_blocklike(start) && self.g.tok(self.p - 1) == k::RC)
            {
                self.err("expected `,` or `}`");
            }
            if !self.dead {
                self.jmp(m.out);
            }
            self.bind(f);
            if self.b.labels[f as usize].refs == 0 {
                self.dead = true;
            }
            self.not_variant(f);
        }
        self.nostruct = ns;
        self.p = end + 1;
        if odd != Ty::NONE {
            mismatched(if lone == NONE { on - 1 } else { lone }, format!("expected `()`, found `{}`", self.tn(odd)));
        }
        self.covered(e, k0, on, valid);
        if self.tl_on {
            if self.tl.l.last().is_some_and(|e| e.k == trail::K::Arm) {
                self.tl.l.pop();
            }
            self.tl.put(trail::K::Join, 0, self.p, 0, 0);
        }
        if !self.dead {
            if valid {
                self.b.labels[last as usize].refs |= NOWAY;
            }
            self.raw(op::TRAP, 0, t::UNIT, 0, 0);
            self.dead = true;
        }
        self.d.tail = tail;
        self.div = div | all;
        if let Some(l) = self.lnt.as_mut().filter(|_| div) {
            l.told = true;
        }
        self.bind(m.out);
        self.merged(m, dst)
    }
    /// Is something in type `t` not known yet, other than which number it is?
    fn partly(&self, t: Ty) -> bool {
        let t = self.sh(t);
        mods(t) == 0 && !matches!(self.lk_any(t), Lt::IntVar | Lt::FloatVar) && self.norm(t, false).is_local()
    }
    /// Nothing says yet of what type `e` is, or what is in that, which a `match` with its arms up to `end` looks at: a
    /// pattern of any arm tells it, also to the guards and bodies of the arms before. So they are read once ahead, up
    /// to the one that does.
    #[cold]
    #[inline(never)]
    fn told_by_arms(&mut self, e: E, end: u32) {
        let g = self.g;
        let (m, scope, notes, pends) = (self.mark(), self.undo.len(), self.pn.len(), self.pends());
        let (lent, old) = (self.lent.len(), (self.bind_base, self.tagc, self.div, self.arm, self.lnt.take()));
        let (mut q, mut first, mut named) = (self.p, true, false);
        // Nothing of it happens: it is read once more.
        let trail = std::mem::replace(&mut self.tl_on, false);
        while self.partly(e.ty()) {
            if g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG {
                q = crate::collect::inner(g, q).0;
            }
            q = g.present(q, end, |q| g.skip_arm(q, end));
            if q >= end {
                break;
            }
            // The first is read next anyway, and most others only name what is there, as in `Err(e)`: that tells
            // nothing, and to read them twice costs time.
            let (z, begins) = (g.skip_alts(q), std::mem::take(&mut first));
            if begins {
                named = z == q + 1;
            }
            if begins || !named && !self.arm_tells(q, z) {
                q = g.skip_arm(q, end);
                continue;
            }
            (self.p, self.bind_base, self.arm, self.d.top) = (q, scope, true, true);
            let fail = self.label();
            self.pattern(e, 0, fail);
            self.unpend(pends);
            self.pn.truncate(notes);
            self.pop_scope(scope);
            self.again.clear();
            self.lent.truncate(lent);
            if !self.raws.is_empty() || !self.unal.is_empty() {
                self.cut_notes(m.n);
            }
            self.rewind(&m);
            q = g.skip_arm(q, end);
        }
        self.tl_on = trail;
        (self.bind_base, self.tagc, self.div, self.arm, self.lnt) = old;
    }
    /// May the pattern at `q..end`, not of the first arm, say more than which variant it is and what the parts of that
    /// are called?
    fn arm_tells(&mut self, mut q: u32, end: u32) -> bool {
        let g = self.g;
        let mut inside = false;
        while q < end {
            let t = g.tok(q);
            let plain = match t.kind() {
                k::IDENT => {
                    !inside
                        || self.binds(t.payload()) && !matches!(g.tok(q + 1).kind(), k::PATH | k::LP | k::LC | k::BANG)
                }
                k::PATH => !inside,
                k::LP | k::LC => {
                    !inside && g.tok(q - 1).kind() == k::IDENT && {
                        inside = true;
                        true
                    }
                }
                k::RP | k::RC => {
                    inside = false;
                    true
                }
                k::KW => {
                    matches!(t.payload(), s::REF | s::MUT | s::UNDERSCORE)
                        || !inside && matches!(t.payload(), s::SELFTY | s::SELF | s::CRATE | s::SUPER)
                }
                _ => matches!(t, k::OR | k::COMMA | k::DOT2 | k::COLON),
            };
            if !plain {
                return true;
            }
            q += 1;
        }
        false
    }
    /// Is it known that `t` is neither `()` nor `!`?
    #[inline]
    fn valued(&self, t: Ty) -> bool {
        t != t::UNIT && {
            let t = self.sh(t);
            t != t::UNIT && t != t::NEVER && !self.is_var(t)
        }
    }
    /// The first arm of a match has a value, of type `odd`, where `()` is wanted; the next ones must have the same
    /// type.
    #[cold]
    fn odd_arm(&mut self, odd: &mut Ty, lone: &mut u32, start: u32, v: E) {
        let v = self.decay(v);
        if *odd == Ty::NONE {
            *odd = v.ty();
            let t = self.g.tok(start);
            *lone = if t.kind() == k::LC && t.payload() > 1 {
                crate::attr::start_of(self.g, start + t.payload())
            } else {
                start
            };
        } else if self.sh(v.ty()) != t::NEVER {
            self.must(*odd, v.ty());
            *lone = NONE;
        }
    }
    /// Compiles the condition of a guard; returns the label to go to if it fails.
    #[inline]
    fn guard(&mut self) -> u32 {
        self.arm = false;
        if !self.lent.is_empty() {
            return self.guard_lent();
        }
        self.guard1()
    }
    /// In a guard, a variable that is bound by value is still where the matched value is: what the guard changes in it,
    /// the next arms see. Only where there may be a `Cell` in it can one tell; elsewhere the guard has the copy. Notes
    /// this for variable `name`, bound to `e`.
    #[inline(never)]
    fn lend(&mut self, name: u32, e: E) {
        if !self.may_change(e.ty()) {
            return;
        }
        if self.pk {
            self.aligned(e);
        }
        let mut q = self.p;
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::FATARROW | k::EOF => return,
                k::KW if t == kw(s::IF) => break,
                _ => {}
            }
            q += 1;
        }
        let S(a) = self.addr_of(e) else { return };
        let i = self.scope[name as usize] - 1;
        let l = match self.lent.iter().find(|x| x.0 == i) {
            Some(x) => x.1,
            None => {
                let l = self.newlocal(t::USIZE, 0);
                self.lent.push((i, l, self.vars[i as usize]));
                l
            }
        };
        self.set(l, a);
    }
    fn may_change(&mut self, t: Ty) -> bool {
        if mods(t) != 0 || t.is_prim() {
            return false;
        }
        let t = self.norm(t, false);
        mods(t) == 0
            && !t.is_prim()
            && if t.is_local() {
                !matches!(self.lk(t), Lt::IntVar | Lt::FloatVar)
            } else {
                self.g.cells(t)
            }
    }
    #[cold]
    #[inline(never)]
    fn guard_lent(&mut self) -> u32 {
        let lent = std::mem::take(&mut self.lent);
        for &(i, l, own) in &lent {
            self.vars[i as usize] = E::new(own.ty(), L(mk(LOC, l), 0));
        }
        let f = self.guard1();
        self.tl.quiet += 1;
        for &(i, l, own) in &lent {
            self.vars[i as usize] = own;
            if !self.dead {
                let e = self.pre0::<false>(E::new(own.ty(), L(mk(LOC, l), 0)));
                self.assign(own, e);
            }
        }
        self.tl.quiet -= 1;
        f
    }
    fn guard1(&mut self) -> u32 {
        if self.tl_on {
            let from = self.tl.at();
            let hold = self.tl.holds.len() as u32;
            self.tl.holds.push(vec![]);
            self.tl.put(trail::K::Guard, 0, self.p, hold, self.tl.guard_of);
            self.tl.fork = NONE;
            let f = self.guard0();
            let x = std::mem::replace(&mut self.tl.fork, NONE) != NONE;
            self.tl.put(trail::K::GuardEnd, x as u8, self.p, hold, from);
            return f;
        }
        self.guard0()
    }
    fn guard0(&mut self) -> u32 {
        let start = self.p;
        if self.eat(kw(s::LET)) {
            return self.let_chain(start, true);
        }
        let m = self.due();
        self.d.tail = m as u32;
        let (old, b) = (self.term(NONE), self.tl.brief.len() as u32);
        let mut c = self.expr(t::BOOL, ND);
        if self.tl_on {
            self.tl_past(b, true);
        }
        self.d.term = old;
        if self.due() > m {
            c = self.rv(c);
            self.leave(m);
        }
        let f = self.unless(c);
        if self.t() == k::ANDAND {
            self.let_chain_on(start, true, m, vec![(f, m)])
        } else {
            f
        }
    }
    /// Is there a `let` in the guard at `q`?
    #[cold]
    fn let_ahead(&self, mut q: u32) -> bool {
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                _ if t == kw(s::LET) => return true,
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::FATARROW | k::EOF | k::RC => return false,
                _ => {}
            }
            q += 1;
        }
    }
    /// The variables of such a guard at `q` have one place, so it is read once if a value matches at most one of the
    /// alternatives; else see `Again`.
    #[cold]
    fn one_of(&mut self, q: u32, inner: bool) -> Option<(u32, bool)> {
        let mut l = self.alts(self.p, q);
        l.pop();
        (inner || !self.disjoint(&l)).then_some((q, inner))
    }
    /// Compiles the next alternative of `a` and goes to its guard; are there more?
    #[cold]
    #[inline(never)]
    fn next_alt(&mut self, a: &mut Again, e: E, f: u32, mark: usize) -> bool {
        self.p = a.at;
        (self.choosing, self.choice, self.chosen) = (a.nested, std::mem::take(&mut a.choice), 0);
        self.pat1(e, 0, f);
        self.choosing = false;
        a.choice = std::mem::take(&mut self.choice);
        self.again.clear();
        self.tagc = NOTAG;
        let mut l: Vec<(u32, Ty)> = self.undo[mark..]
            .iter()
            .map(|u| (u.0, self.vars[self.scope[u.0 as usize] as usize - 1].ty()))
            .collect();
        l.sort_unstable();
        if let Some(names) = &a.names {
            if !l.iter().map(|x| x.0).eq(names.iter().map(|x| x.0)) {
                self.not_in_all();
            }
            for (x, y) in l.iter().zip(names) {
                self.must(y.1, x.1);
            }
        } else {
            a.names = Some(l);
        }
        while a.choice.last().is_some_and(|c| c.0 + 1 == c.1) {
            a.choice.pop();
        }
        let more = if let Some(c) = a.choice.last_mut() {
            c.0 += 1;
            true
        } else {
            let r = self.eat(k::OR);
            a.at = self.p;
            r
        };
        self.p = a.guard + 1;
        more
    }
    /// Position of the guard if the arm at the cursor has a guard and alternatives, of which a value may match several;
    /// those not at the top?
    fn guarded_alts(&mut self) -> Option<(u32, bool)> {
        let (mut q, mut alts) = (self.p, false);
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::OR => alts |= q != self.p,
                k::FATARROW | k::EOF | k::RC => return None,
                k::KW if t == kw(s::IF) => {
                    let inner = self.ambiguous(self.p, q, false);
                    if (alts || inner) && self.let_ahead(q + 1) {
                        return self.one_of(q, inner);
                    }
                    return (alts || inner).then_some((q, inner));
                }
                _ => {}
            }
            q += 1;
        }
    }
    fn is_blocklike(&self, p: u32) -> bool {
        let t = self.g.tok(p);
        t.kind() == k::LC
            || t.kind() == k::LIFE
            || t.kind() == k::KW
                && matches!(t.payload(), s::UNSAFE | s::IF | s::MATCH | s::LOOP | s::WHILE | s::FOR | s::TRY)
            || t == kw(s::CONST) && self.g.tok(p + 1).kind() == k::LC
    }
    /// Leaves loop or block `i` with the value at the cursor, if any; `whole`: a labelled block, with its own value.
    fn break_(&mut self, i: usize, whole: bool) {
        let m = self.cx[i].sofar();
        // The first value may have breaks to the same label within, which tell the type and leave theirs in locals.
        let open = !m.any && m.want == Ty::NONE;
        self.div = false;
        let e = if whole && self.cx[i].label >= TRYBIKE {
            self.try_tail(i)
        } else if whole {
            let (w, mut d) = self.mw(&m);
            if open || self.dr && self.clash(d, self.cx[i].due) {
                d = ND;
            }
            self.block(w, d)
        } else if self.at_end() || self.t() == k::DOT {
            Self::unit()
        } else {
            let ns = std::mem::replace(&mut self.nostruct, false);
            if !self.cx[i].is_loop {
                self.err("break with value outside `loop`");
            }
            let (w, mut d) = self.mw(&m);
            if open || self.dr && self.clash(d, self.cx[i].due) {
                d = ND;
            }
            let e = self.expr(w, d);
            self.nostruct = ns;
            e
        };
        self.break_with(i, e, whole);
    }
    fn break_with(&mut self, i: usize, e: E, whole: bool) {
        let mut m = self.cx[i].sofar();
        let due = self.cx[i].due;
        if self.dr && self.clash(m.dst, due) && self.cls(e.ty()) == Cls::Agg {
            let e = self.temp(e);
            self.exit_cx(due, i);
            let e = self.pre0::<false>(e);
            self.join(&mut m, e);
        } else {
            self.join(&mut m, e);
            self.exit_cx(due, i);
        }
        self.cx[i].brk = m.out;
        self.cx[i].res = E::new(m.ty, if m.any { Done } else { Unit });
        self.cx[i].node = m.node;
        self.cx[i].slot = m.slot;
        self.cx[i].mem = m.mem;
        self.cx[i].never = m.never;
        let b = self.cx[i].brk;
        self.jmp(b);
        if self.tl_on {
            self.tl.put(trail::K::Break, whole as u8, self.p, i as u32, 0);
        }
        self.cx[i].broken |= !self.div;
        self.div = true;
    }
    /// `'a: { .. }`
    #[cold]
    #[inline(never)]
    fn labelled(&mut self, label: u32, want: Ty, dst: Dst) -> E {
        let (due, tail, div) = (self.due(), self.d.tail, self.div);
        // Before edition 2024 the temporaries of its last expression live as long as those of the statement around it.
        let old = self.d.out;
        if !self.dr || self.y24(self.p) {
            self.d.tail = due as u32;
        } else if tail != drops::LABT {
            (self.d.out, self.d.tail) = ((self.cx.len() as u32 + 1, tail.min(due as u32)), drops::LABT);
        }
        let lab = self.d.tail == drops::LABT;
        let brk = self.label();
        let m = self.merge(want, dst);
        if self.tl_on {
            self.tl.put(trail::K::Block, 0, self.p, 0, 0);
        }
        self.cx.push(LoopCx {
            node: NONE,
            cond: false,
            due,
            broken: false,
            label,
            brk,
            cont: NONE,
            res: E::new(t::NEVER, Unit),
            dst: m.dst,
            slot: m.slot,
            want: m.want,
            hint: m.hint,
            is_loop: true,
            mem: false,
            never: false,
        });
        self.break_(self.cx.len() - 1, true);
        if self.tl_on {
            self.tl.put(trail::K::Exit, 0, self.p, 0, 0);
        }
        let c = self.cx.pop().unwrap();
        (self.dead, self.ghost) = (true, false);
        self.div = div | !c.broken;
        self.bind(c.brk);
        let e = self.merged(
            Merge {
                taken: vec![],
                out: c.brk,
                node: c.node,
                back: false,
                code: false,
                ty: c.res.ty(),
                want: c.want,
                hint: c.hint,
                dst: c.dst,
                slot: c.slot,
                any: c.res.v() != Unit,
                mem: c.mem,
                never: c.never,
                at: 0,
            },
            dst,
        );
        if !lab {
            self.leave(due);
        } else if tail != drops::LABT {
            self.outlive(self.cx.len());
        }
        (self.d.tail, self.d.out) = (tail, old);
        e
    }
    fn enter_loop(&mut self, label: u32, want: Ty, dst: Dst, is_loop: bool) -> u32 {
        self.d.tail = u32::MAX;
        let id = self.b.loops.len() as u32;
        let p = self.pos();
        self.b.loops.push(LoopRange { start: p, end: 0, calls: 0 });
        self.loopstack.push(id);
        let head = self.label();
        if !self.dead {
            self.b.labels[head as usize].refs += 1;
            self.bind(head);
        }
        let (brk, cont) = (self.label(), if is_loop { head } else { self.label() });
        let m = if is_loop {
            self.merge(want, dst)
        } else {
            Merge {
                taken: vec![],
                out: 0,
                node: NONE,
                back: true,
                code: true,
                ty: t::NEVER,
                want: t::UNIT,
                hint: t::UNIT,
                dst: ND,
                slot: NOREF,
                any: false,
                mem: false,
                never: false,
                at: 0,
            }
        };
        if self.tl_on {
            let n = self.tl.nodes.len() as u32;
            self.tl.put(trail::K::Loop, 0, self.p, n, 0);
        }
        self.cx.push(LoopCx {
            node: NONE,
            cond: false,
            due: self.due(),
            broken: false,
            label,
            brk,
            cont,
            res: E::new(t::NEVER, Unit),
            dst: m.dst,
            slot: m.slot,
            want: m.want,
            hint: m.hint,
            is_loop,
            mem: false,
            never: false,
        });
        head
    }
    fn exit_loop(&mut self) -> LoopCx {
        let id = self.loopstack.pop().unwrap() as usize;
        self.b.loops[id].end = self.pos();
        self.b.loops[id].calls = self.b.ncalls;
        if self.tl_on {
            let l = !self.cx.last().unwrap().is_loop;
            self.tl.put(trail::K::Back, l as u8, self.p, 0, 0);
        }
        self.cx.pop().unwrap()
    }
    fn looplike(&mut self, label: u32, want: Ty, dst: Dst) -> E {
        let (m, tail) = (self.due(), self.d.tail);
        self.d.tail = m as u32;
        let b = self.tl.brief.len() as u32;
        let e = self.looplike1(label, want, dst);
        if self.tl_on {
            self.tl_past(b, true);
        }
        self.leave(m);
        self.d.tail = tail;
        e
    }
    fn looplike1(&mut self, label: u32, want: Ty, dst: Dst) -> E {
        let (t, div) = (self.t(), self.div);
        if t == kw(s::FOR) {
            self.gated("cannot use `for` loop");
        }
        self.p += 1;
        if t == kw(s::LOOP) {
            let head = self.enter_loop(label, want, dst, true);
            let m = self.due();
            let e = self.body(t::UNIT, ND);
            self.coerce(e, t::UNIT);
            self.leave(m);
            if !self.dead {
                self.jmp(head);
            }
            let c = self.exit_loop();
            (self.dead, self.ghost) = (true, false);
            self.div = div | !c.broken;
            self.bind(c.brk);
            return self.merged(
                Merge {
                    taken: vec![],
                    out: c.brk,
                    node: c.node,
                    back: false,
                    code: false,
                    ty: c.res.ty(),
                    want: c.want,
                    hint: c.hint,
                    dst: c.dst,
                    slot: c.slot,
                    any: c.res.v() != Unit,
                    mem: c.mem,
                    never: c.never,
                    at: 0,
                },
                dst,
            );
        }
        if t == kw(s::WHILE) {
            let head = self.enter_loop(label, t::UNIT, ND, false);
            let mark = self.undo.len();
            let cont = self.cx.last().unwrap().cont;
            self.alias(cont, head);
            let m = self.due();
            self.cx.last_mut().unwrap().cond = true;
            let (b, chained) = (self.tl.brief.len() as u32, self.tl.chained.len());
            let f = self.cond();
            if self.tl_on {
                self.tl.forks(trail::K::While, self.p);
            }
            self.cx.last_mut().unwrap().cond = false;
            let brk = self.cx.last().unwrap().brk;
            let scr = self.d.scr;
            if scr == m {
                self.alias(f, brk);
            }
            let e = self.body(t::UNIT, ND);
            self.coerce(e, t::UNIT);
            self.leave(scr);
            self.exit_to(m);
            if self.tl_on {
                self.tl_condition_ends(chained, mark, b);
            } else {
                self.pop_scope(mark);
            }
            if !self.dead {
                self.jmp(head);
            }
            self.exit_loop();
            (self.dead, self.ghost) = (true, false);
            if scr != m {
                self.bind(f);
                self.not_variant(f);
                self.leave(m);
                if !self.dead {
                    self.jmp(brk);
                }
            }
            self.bind(brk);
            self.div = div;
            return Self::unit();
        }
        if t != kw(s::FOR) {
            self.p -= 1;
            self.err("expected loop");
        }
        let pat = self.p;
        self.skip_to(kw(s::IN));
        self.p += 1;
        if self.t().kind() == k::LC && self.bare_body() {
            fail(self.p - 1, "missing expression to iterate on in `for` loop");
        }
        let ns = std::mem::replace(&mut self.nostruct, true);
        let mut close = 0;
        while self.t().kind() == k::LP && {
            let q = self.p + self.t().payload() + 1;
            self.g.tok(q).kind() == k::LC || close > 0 && self.g.tok(q) == k::RP
        } {
            self.p += 1;
            close += 1;
        }
        if close != 0 {
            self.nostruct = false;
        }
        let from = if self.macs { self.range_in() } else { vec![] };
        let at = self.p;
        if self.tl_on {
            self.tl.flush();
        }
        let a = self.binary(1, Ty::NONE, ND);
        let a = self.given(a);
        let mut a = self.rv(a);
        // `1.. {`: no end.
        if self.on()
            && self.t() == k::DOT2
            && (matches!(self.peek(1).kind(), k::LC | k::NTC) || close > 0 && self.peek(1) == k::RP)
        {
            self.range_from(&mut a, Ty::NONE);
        }
        if self.on() && self.t() != k::DOT2 && self.t() != k::DOT2EQ {
            self.range_out(from);
            if close == 1 && self.t() == k::COMMA {
                // Not `(a)`, but a tuple, which is an error: read it as that.
                (self.p, close, self.nostruct) = (at - 1, 0, true);
                a = self.binary(1, Ty::NONE, ND);
            }
            for _ in 0..close {
                self.want(k::RP, "`)`");
            }
            self.nostruct = ns;
            if self.lnt.is_some() {
                self.advise_for(pat - 1, at, a.ty());
            }
            return self.for_iter(label, pat, a, pat);
        }
        let i = self.newlocal(a.ty(), 0);
        if self.is_open(a.ty()) || self.wide(a.ty()) {
            self.b.locals[i as usize].flags |= MEM;
            self.put(Dst { p: mk(ADDR, i), off: 0 }, a);
        } else {
            if matches!(self.cls(a.ty()), Cls::Agg | Cls::Fat) {
                let e = CompileError::new(pat, "expected range");
                self.no_steps(a.ty(), pat, e);
            }
            let av = self.s(a);
            self.set(i, av);
        }
        let incl = self.t() == k::DOT2EQ;
        if !incl && self.t() != k::DOT2 {
            self.err("expected range");
        }
        self.p += 1;
        let wide = self.wide(a.ty());
        let b = self.binary(1, a.ty(), ND);
        let b = if self.sh(b.ty()) == t::NEVER {
            self.coerce(b, a.ty())
        } else {
            b
        };
        self.must(a.ty(), b.ty());
        if let Err(e) = guard(|| self.need_int_or_char(a.ty())) {
            self.no_steps(a.ty(), pat, e);
        }
        let mut bv = if wide {
            let l = self.memlocal(a.ty());
            self.put(l, b);
            l.p
        } else {
            self.s(b)
        };
        if !wide && self.b.cval(bv).is_none() {
            let l = self.newlocal(a.ty(), 0);
            self.set(l, bv);
            bv = mk(LOC, l);
        }
        self.range_out(from);
        for _ in 0..close {
            self.want(k::RP, "`)`");
        }
        self.nostruct = ns;
        let div = self.div;
        let iv = mk(LOC, i);
        let brk0 = self.label();
        let c = if wide {
            self.wide_end(if incl { op::LE } else { op::LT }, a.ty(), i, bv)
        } else {
            self.bin(if incl { op::LE } else { op::LT }, a.ty(), iv, bv)
        };
        self.br(false, c, brk0);
        let head = self.enter_loop(label, t::UNIT, ND, false);
        let brk = self.cx.last().unwrap().brk;
        self.alias(brk0, brk);
        let mark = self.undo.len();
        let end = std::mem::replace(&mut self.p, pat);
        self.bind_base = mark;
        // An immutable loop variable can be the counter itself.
        let pt = self.t();
        if pt.kind() == k::IDENT && self.peek(1) == kw(s::IN) && self.binds(pt.payload()) {
            self.bound_alone(self.p, pt.payload(), a.ty());
            let n = self.bsym(self.p, pt.payload());
            self.bound_at = self.p;
            self.push_var(n, a.ty(), Var(i));
            if self.tl_on {
                let q = self.bound_at;
                self.tl_let(q, a.ty(), trail::K::Let);
            }
        } else {
            if self.tl_on {
                self.tl_scrut(a.ty(), pat, false);
            }
            let k0 = self.pn.len();
            self.pattern(E::new(a.ty(), if wide { L(mk(ADDR, i), 0) } else { S(iv) }), 0, 0);
            if self.t() != kw(s::IN) {
                self.err("missing `in` in `for` loop");
            }
            self.irrefutable(a.ty(), k0, pat, exh::FOR);
        }
        self.p = end;
        let m = self.due();
        let e = self.body(t::UNIT, ND);
        self.coerce(e, t::UNIT);
        self.leave(m);
        self.pop_scope(mark);
        let cont = self.cx.last().unwrap().cont;
        self.bind(cont);
        if !self.dead && wide {
            if incl {
                let c = self.wide_end(op::EQ, a.ty(), i, bv);
                self.br(true, c, brk);
            }
            self.wide_step(a.ty(), i);
            if incl {
                self.jmp(head);
            } else {
                let c = self.wide_end(op::LT, a.ty(), i, bv);
                self.br(true, c, head);
            }
        } else if !self.dead {
            if incl {
                let c = self.e2(op::EQ, a.ty(), iv, bv);
                self.br(true, c, brk);
            }
            let one = self.imm(1);
            let mut n = self.e2(op::WADD, a.ty(), iv, one);
            if self.sh(a.ty()) == t::CHAR && self.b.cval(bv).is_none_or(|v| v > 0xd800) {
                n = self.next_char(n);
            }
            self.set(i, n);
            if incl {
                self.jmp(head);
            } else {
                let c = self.e2(op::LT, a.ty(), iv, bv);
                self.br(true, c, head);
            }
        }
        self.exit_loop();
        self.bind(brk);
        self.div = div;
        Self::unit()
    }
    /// `n`, or the first character behind the surrogates if that is the first of them.
    #[cold]
    fn next_char(&mut self, n: Ref) -> Ref {
        let first = self.imm(0xd800);
        let c = self.e2(op::EQ, t::CHAR, n, first);
        let c = self.cast(E::new(t::BOOL, S(c)), t::U32);
        let c = self.s(c);
        let gap = self.k1(op::SHL, t::U32, c, 11);
        self.e2(op::WADD, t::CHAR, n, gap)
    }
    fn need_int_or_char(&mut self, t: Ty) {
        if self.sh(t) != t::CHAR {
            self.need_num(t, false);
        }
    }
    pub fn pop_scope(&mut self, mark: usize) {
        if self.coro.out != Ty::NONE {
            self.scope_ends(mark);
        }
        if self.tl_on && self.undo.len() > mark {
            self.tl_dead(mark);
        }
        while self.undo.len() > mark {
            let (s, o) = self.undo.pop().unwrap();
            self.scope[s as usize] = o;
        }
    }
    #[cold]
    fn name_local(&mut self, v: V) {
        let l = match v {
            Var(l) => l as usize,
            L(r, _) | M(r, _) if rk(r) == ADDR => ri(r),
            // A parameter that is given by its address.
            L(r, _) if rk(r) == LOC && self.b.params.iter().any(|p| (p & 0x3fff_ffff) as usize == ri(r)) => {
                return self.named.push((ri(r) as u32, self.bound_at));
            }
            _ => return,
        };
        self.named.push((l as u32, self.bound_at));
        if self.cmode {
            self.b.locals[l].flags |= NAMED;
        }
    }
    /// The place `p` is a temporary for the value of the expression that ends before the cursor.
    #[cold]
    pub(super) fn name_temp(&mut self, p: Ref) {
        if matches!(rk(p), LOC | ADDR) && self.p < crate::X0 {
            let start = crate::attr::start_of(self.g, self.p);
            let is_base = self.g.tok(start) == k::DOT2;
            self.temps.push((ri(p) as u32, start + is_base as u32));
        }
    }
    /// The address `v` that a `&` to a value of type `t` gives in a constant: nobody may write through that, unless
    /// there is a cell in it.
    fn not_written(&mut self, v: V, t: Ty) -> V {
        let (g, t) = (self.g, self.sh(t));
        let has_none = if t.is_local() {
            mods(t) != 0 || matches!(self.lk(t), Lt::IntVar | Lt::FloatVar)
        } else {
            !g.hasp(t) && !g.hasj(t) && !g.cells(t)
        };
        match v {
            S(p) if rk(p) != OBJ && has_none => {
                // A value of its own, as others may write through what `p` was made of.
                let zero = self.imm(0);
                let own = self.e2(op::WADD, t::USIZE, p, zero);
                self.u(own);
                self.raw(op::NOP, UNWRITABLE, t::USIZE, own, 0);
                S(own)
            }
            _ => v,
        }
    }
    /// A temporary that nothing extends is borrowed at `at` in a constant, by `&mut` if `m`: it is gone in the end,
    /// unless it is promoted, as all are that can be.
    #[cold]
    fn brief(&mut self, e: E, at: V, m: bool) {
        if matches!(e.v(), L(..) | Var(_) | F(..)) {
            return;
        }
        if let S(p) = at {
            if rk(p) == ADDR {
                self.b.locals[ri(p)].flags |= if m { BRIEF | NAMED } else { BRIEF };
            }
        }
    }
    /// Where the local that is at `r` got its name, or else `or`.
    #[cold]
    fn named_at(&self, r: Ref, or: u32) -> u32 {
        if matches!(rk(r), LOC | ADDR) {
            self.named.iter().rev().find(|n| n.0 as usize == ri(r)).map_or(or, |n| n.1)
        } else {
            or
        }
    }
    /// Where the name of local `i` is.
    pub(crate) fn name_of_local(&self, i: usize) -> Option<u32> {
        self.named.iter().rev().find(|n| n.0 as usize == i).map(|n| n.1)
    }
    fn push_var(&mut self, sym: u32, ty: Ty, v: V) {
        if self.cmode | self.kctx || self.g.growing.peek() {
            self.name_local(v);
        }
        if let Some(l) = &mut self.lnt {
            l.var(self.vars.len(), sym);
        }
        if self.telling {
            self.let_types.push((self.bound_at, ty));
        }
        self.vars.push(E::new(ty, v));
        self.undo.push((sym, self.scope[sym as usize]));
        self.scope[sym as usize] = self.vars.len() as u32;
    }

    // ---- blocks and statements
    #[inline]
    pub(crate) fn block(&mut self, want: Ty, dst: Dst) -> E {
        let want =
            if !want.is_prim() && want != Ty::NONE && self.unsized_(want) && !matches!(self.lk_any(want), Lt::Slice(_))
            {
                Ty::NONE
            } else {
                want
            };
        if self.inner {
            self.block_items(want, dst)
        } else {
            self.block_(want, dst)
        }
    }
    /// A block that may have items in it: their names hide variables around it.
    #[cold]
    fn block_items(&mut self, want: Ty, dst: Dst) -> E {
        let m = self.g.names.get(0, BLOCK | self.p).ty;
        if m.is_none() {
            return self.block_(want, dst);
        }
        let (old, mark) = (std::mem::replace(&mut self.module, di(m) as u32), self.undo.len());
        for i in 0..mark {
            let sym = self.undo[i].0;
            if self.scope[sym as usize] != 0 && !matches!(dk(self.g.names.get(self.module, sym).val), 0 | d::IMPORT) {
                self.undo.push((sym, self.scope[sym as usize]));
                self.scope[sym as usize] = 0;
            }
        }
        // So do parameters of the fn behind items of the same name.
        let mut hid = vec![];
        for i in 0..self.psc.len() {
            let (sym, _, c) = self.psc[i];
            if sym != s::SELFTY
                && sym != opaque::NONAME
                && self.lookup(self.module, sym, (c != cgen::NO_CONST) as usize).is_some()
            {
                self.psc[i].0 = opaque::NONAME;
                hid.push((i, sym));
            }
        }
        let (from, outer) = (self.p, std::mem::replace(&mut self.tl.block, self.module));
        let r = self.block_(want, dst);
        self.tl.block = outer;
        if self.tl_on {
            self.tl.mods.push((from, self.p, self.module));
        }
        for (i, sym) in hid {
            self.psc[i].0 = sym;
        }
        self.pop_scope(mark);
        self.module = old;
        r
    }
    #[inline(never)]
    fn block_(&mut self, want: Ty, dst: Dst) -> E {
        if self.dr {
            self.block1::<true>(want, dst)
        } else {
            self.block1::<false>(want, dst)
        }
    }
    fn block1<const DR: bool>(&mut self, want: Ty, dst: Dst) -> E {
        // `end`, `want` and `dst` change while the expansions of macros that are statements are read in place: `up` is
        // their number.
        let mut end = self.p + self.t().payload();
        let open = self.p;
        let close = end; // `end` stops before statements at the end that a `cfg` cuts out
        let (mut want, mut dst, mut up) = (want, dst, 0);
        if self.t().kind() != k::LC {
            self.err("expected `{`");
        }
        self.p += 1;
        let mark = self.undo.len();
        let ns = std::mem::replace(&mut self.nostruct, false);
        let mut r = Self::unit();
        let (mut tail, mut tk) = (false, close);
        let div = std::mem::take(&mut self.div);
        let (m, ext, under, term) = if DR {
            (self.due(), std::mem::take(&mut self.d.ext), self.d.tail, self.d.term)
        } else {
            (0, false, 0, Default::default())
        };
        let mut s0 = m;
        let y24 = DR && self.y24(open);
        let mut passing = self.tl.brief.len() as u32;
        if self.g.lines {
            self.ends.push((m as u32, m as u32, close));
        }
        // In a coroutine: the first local of the statement, and where that begins.
        let mut own = (usize::MAX, 0);
        loop {
            if self.coro.out != Ty::NONE {
                if own.0 != usize::MAX && !matches!(self.g.tok(own.1), x if x == kw(s::LET) || x == kw(s::SUPER)) {
                    self.temps_end(own.0);
                }
                own = (self.b.locals.len(), self.p);
            }
            if self.p >= end {
                if up == 0 {
                    break;
                }
                if self.p != end {
                    self.err("unexpected token");
                }
                let f = self.leave_mac(1);
                (self.p, end, want, dst) = (f.after, f.end, f.want, f.dst);
                up -= 1;
                continue;
            }
            if self.cmode {
                let m = (self.pos(), self.p);
                self.marks.push(m);
            }
            if self.tl_on {
                self.tl.flush();
                self.tl_unused();
                self.tl.passed(&mut passing, self.p);
                if self.div {
                    self.tl.put(trail::K::Stop, 0, self.p, 0, 0);
                }
            }
            if DR {
                self.end_stmt(s0);
                s0 = self.due();
                let last = self.is_last(end) && (up == 0 || self.up.last().unwrap().last);
                self.d.ext = ext && last;
                if last && y24 {
                    self.term(end);
                } else {
                    self.d.term.st = 0;
                }
                self.d.tail = if !last || y24 {
                    s0 as u32
                } else if under == drops::LABT {
                    under
                } else {
                    under.min(m as u32)
                };
            }
            if self.g.lines {
                let i = self.pos();
                self.line(self.p, i);
                if let Some(x) = self.ends.last_mut() {
                    x.1 = s0 as u32;
                }
            }
            let (t, at) = (self.t(), self.p);
            if let Some(l) = &mut self.lnt {
                if !matches!(t, k::SEMI | k::HASH) {
                    l.statement(self.g, at, self.div);
                }
            }
            if matches!(t, k::SEMI | k::HASH) {
                if t == k::SEMI {
                    self.p += 1;
                } else {
                    end = self.attr_stmt(end);
                }
                continue;
            }
            if t == kw(s::LET) {
                let at = self.p;
                self.let_::<DR>();
                if self.huge {
                    self.too_big(at);
                }
                if DR {
                    s0 = self.due();
                }
                continue;
            }
            if t == kw(s::SUPER) && self.peek(1) == kw(s::LET) {
                self.super_let(m, ext, under);
                passing = self.tl.brief.len() as u32;
                if DR {
                    s0 = self.due();
                }
                continue;
            }
            if ((t.kind() == k::KW || t == UNI) && is_among(t, ITEMS | 1 << s::PUB | 1 << s::UNSAFE | 1 << s::ASYNC)
                || t == tok(k::IDENT, s::AUTO)
                || t == GENI)
                && self.g.item_at(at)
            {
                if up != 0 && at >= self.g.mac.xitems.load(std::sync::atomic::Ordering::Relaxed) || !self.inner {
                    self.no_item_here(at);
                }
                if t == kw(s::USE) {
                    self.local_use(at + 1);
                }
                self.p = self.g.skip_item(at);
                continue;
            }
            if self.is_blocklike(self.p) {
                let last = (want != Ty::NONE || dst.p != NOREF) && {
                    let q = self.stmt_end(self.p);
                    if self.g.tok(q) == k::HASH && self.off_from(q, end) {
                        end = q;
                    }
                    q == end
                };
                let (w, d) = if !last {
                    (Ty::NONE, ND)
                } else if want == t::UNIT {
                    (want, ND)
                } else {
                    (want, dst)
                };
                let m0 = self.mark();
                let (longer, brief) = (self.tl.longer.len(), self.tl.brief.len());
                let mut e = self.primary(w, d);
                if self.t() == k::HASH && self.off_from(self.p, end) {
                    end = self.p;
                }
                if self.t() == k::DOT || self.t() == odd::QUEST {
                    e = self.postfix::<DR>(e, Ty::NONE, at);
                    e = self.binary_since::<DR>(e, 1, w, (s0, longer, brief), at);
                    if self.t().wrapping_sub(k::EQ) <= k::OREQ - k::EQ {
                        self.rewind(&m0);
                        e = self.expr1::<DR>(w, d);
                    }
                } else {
                    if self.p == end {
                        if up != 0 && self.stmt_value::<DR>(e, up) {
                            continue;
                        }
                        r = e;
                        tail = true;
                        tk = at;
                        break;
                    }
                    if self.t() != k::SEMI {
                        let ty = self.sh(e.ty());
                        if ty != t::UNIT && ty != t::NEVER && !self.unify(ty, t::UNIT) {
                            let m = format!("expected `()`, found `{}`", self.tn(ty));
                            mismatched(self.value_at(at).unwrap_or(self.p), m);
                        }
                        continue;
                    }
                    self.p += 1;
                    self.discard::<DR>(e);
                    continue;
                }
                if self.p == end {
                    if up != 0 && self.stmt_value::<DR>(e, up) {
                        continue;
                    }
                    r = e;
                    tail = true;
                    tk = at;
                    break;
                }
                self.want(k::SEMI, "`;`");
                self.discard::<DR>(e);
                continue;
            }
            // A block that is a fragment of a macro ends the statement as one that is written there.
            if t.kind() == k::NTO {
                let close = at + t.payload();
                if close + 1 != end
                    && !matches!(self.g.tok(close + 1), k::SEMI | k::DOT | odd::QUEST)
                    && self.g.is_block(at + 1, close)
                {
                    let e = self.primary(Ty::NONE, ND);
                    let ty = self.sh(e.ty());
                    if ty != t::UNIT && ty != t::NEVER && !self.unify(ty, t::UNIT) {
                        let m = format!("expected `()`, found `{}`", self.tn(ty));
                        mismatched(at + 1, m);
                    }
                    continue;
                }
            }
            // A call, or a path to one: core has macros, so there always are some.
            if self.macs && (t.kind() == k::MACID || t == k::PATH || self.peek(1) == k::PATH) {
                match self.mac_stmt(end, up, want, dst) {
                    0 => {}
                    1 => continue,
                    e => {
                        end = e;
                        up += 1;
                        if !self.up.last().unwrap().last {
                            (want, dst) = (Ty::NONE, ND);
                        }
                        continue;
                    }
                }
            }
            // Only the tail expression sees the expected type; for others it could cause wrong coercions.
            let is_tail = want != Ty::NONE && want != t::UNIT || dst.p != NOREF;
            let is_tail = is_tail && self.is_tail(end);
            let e = if is_tail {
                self.expr1::<DR>(want, dst)
            } else {
                self.expr1::<DR>(Ty::NONE, ND)
            };
            if self.p == end {
                if up != 0 && self.stmt_value::<DR>(e, up) {
                    continue;
                }
                r = e;
                tail = true;
                tk = at;
                break;
            }
            if t.kind() == k::NTO && self.t() != k::SEMI && self.is_whole_block(at) {
                let ty = self.sh(e.ty());
                if ty != t::UNIT && ty != t::NEVER && !self.unify(ty, t::UNIT) {
                    let m = format!("expected `()`, found `{}`", self.tn(ty));
                    mismatched(at, m);
                }
            } else {
                self.want(k::SEMI, "`;` or `}`");
                if self.telling && self.p == end {
                    self.given_up.push((self.p - 1, e.ty()));
                }
            }
            self.discard::<DR>(e);
        }
        if up != 0 {
            let f = self.leave_mac(up);
            (want, dst) = (f.want, f.dst);
        }
        if self.tl_on {
            if tail {
                self.tl_coerce(want);
                self.tl_value(r.ty());
                self.tl_ends(r.ty());
                if y24 {
                    self.tl.passed(&mut passing, self.p);
                } else {
                    self.tl.rest = passing;
                }
            } else {
                self.tl.flush();
                self.tl_unused();
                self.tl.passed(&mut passing, self.p);
                if self.div {
                    self.tl.put(trail::K::Stop, 0, self.p, 0, 0);
                }
            }
        }
        if DR && !tail {
            self.end_stmt(s0);
            s0 = self.due();
        }
        if tail {
            self.gives(r, want);
            // The value of a block is not the place its tail names: copy unless the consumer is about to.
            let place = matches!(r.v(), L(..))
                || matches!(r.v(), M(p, _) if rk(p) == OBJ || DR && self.due() > m && self.through(p));
            r = self.pre(r);
            if place && (dst.p == NOREF || DR && self.due() > m) {
                if let M(..) = r.v() {
                    if dst.p == NOREF {
                        r = self.temp(r);
                        let v = self.pre(r).v();
                        r.set_v(v);
                    } else {
                        if want != Ty::NONE && self.convertible(want) {
                            r = self.coerce(r, want);
                        }
                        self.put(dst, r);
                        r.set_v(Done);
                    }
                }
            }
            if let J(..) = r.v() {
                r = self.rv(r);
            }
            if want != Ty::NONE && mods(self.sh(r.ty())) != 0 && !self.unsized_(want) {
                self.p = tk;
                r = self.coerce(r, want);
            }
        } else if self.div {
            r = Self::never();
        }
        if DR {
            if y24 {
                self.leave(m);
            } else if s0 > m {
                self.leave_to(m, s0);
            }
            (self.d.tail, self.d.term) = (under, term);
            if !ext && self.due() > m {
                self.end_super(m);
            }
        }
        if self.g.lines {
            self.ends.pop();
        }
        self.pop_scope(mark);
        self.nostruct = ns;
        self.div |= div;
        // What the statements in it said of `told` was only for them.
        if let Some(l) = self.lnt.as_mut().filter(|_| div) {
            l.told = true;
        }
        (self.p, self.tail) = (close + 1, tk);
        r
    }
    /// Reads attributes in front of a statement and skips it if they cut it out; else skips only them. Returns the end
    /// of the block, or where the statement ends if all after it is cut out: then its value is that of the block.
    #[cold]
    #[inline(never)]
    fn attr_stmt(&mut self, end: u32) -> u32 {
        let (g, off) = (self.g, |r: u32| r & crate::collect::OFF != 0);
        if g.tok(self.p + 1) == k::BANG && g.tok(self.p - 1).kind() == k::LC {
            let (q, r) = crate::collect::inner(g, self.p);
            if off(r) {
                fail(self.p, "unsupported: `#![cfg]` here");
            }
            self.p = q;
            return end;
        }
        // Before an empty statement they mean nothing, if that is all of a `$s:stmt`.
        if self.p >= crate::load::X0 {
            let mut q = self.p;
            while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
                q += 2 + g.tok(q + 1).payload();
            }
            // A single token has no group around it: that one was not written where the attributes were.
            let is_given = g.ctx(q) == 0 || g.ctx(q) != g.ctx(self.p);
            if g.tok(q) == k::SEMI && is_given || g.tok(q).kind() == k::NTO && g.tok(q + 1) == k::SEMI {
                self.p = q;
                return end;
            }
        }
        let (q, r) = crate::collect::stmt_attrs(g, self.p);
        if q >= end || g.tok(q) == k::SEMI {
            fail(q - 1, "expected statement after outer attribute");
        }
        if off(r) {
            self.p = g.cut_stmt(q, end);
            return end;
        }
        if r & crate::collect::PROC != 0 {
            self.derived_macs(self.p, q);
        }
        self.p = q;
        let e = g.skip_stmt(q, end);
        if e >= end || self.off_from(e, end) {
            e
        } else {
            end
        }
    }
    /// Does a `cfg` cut out all statements from `z` to `end`? The one before them is the last one then.
    #[cold]
    fn off_from(&self, mut z: u32, end: u32) -> bool {
        let g = self.g;
        if z >= end {
            return false;
        }
        while z < end {
            if g.tok(z) != k::HASH {
                return false;
            }
            let (q, r) = crate::collect::stmt_attrs(g, z);
            if r & crate::collect::OFF == 0 {
                return false;
            }
            z = g.skip_stmt(q, end);
        }
        true
    }
    /// Was the statement at `q`, which ended at the cursor, a fragment of a macro that is a block, `if` or the like?
    /// That needs no `;`.
    #[cold]
    fn is_whole_block(&self, mut q: u32) -> bool {
        if q + self.g.tok(q).payload() + 1 != self.p {
            return false;
        }
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        self.is_blocklike(q) && self.g.tok(self.stmt_end(q)).kind() == k::NTC
    }
    /// Is the cursor in a fragment of a macro that begins a statement?
    #[cold]
    /// Before the brackets of a macro's arguments that begin at the cursor.
    pub(super) fn unwrapped(&self) -> u32 {
        let mut q = self.p;
        while self.g.tok(q - 1).kind() == k::NTO {
            q -= 1;
        }
        q
    }
    fn starts_stmt(&self) -> bool {
        let mut q = self.p - 1;
        while self.g.tok(q).kind() == k::NTO {
            q -= 1;
        }
        q + 1 != self.p && matches!(self.g.tok(q).kind(), k::LC | k::SEMI)
    }
    /// Force side effects of a pending bool.
    fn discard<const DR: bool>(&mut self, e: E) {
        if self.lnt.is_some() {
            self.unused_value(e);
        }
        if let L(p, o) = e.v() {
            if !self.dead && mods(e.ty()) == 0 {
                self.unowned(p, o, e.ty());
            }
        }
        if self.incl {
            self.note_value(e);
        }
        if DR {
            return self.drop_unused(e);
        }
        if let J(..) = e.v() {
            self.rv(e);
        }
    }
    /// Is the static just read all that `&raw` takes the address of, also as a fragment? Then it is not used.
    #[cold]
    fn raw_static(&self) -> bool {
        let mut q = self.p;
        while self.g.tok(q).kind() == k::NTC {
            q += 1;
        }
        self.rawp < self.p
            && !matches!(self.g.tok(q).kind(), k::DOT | k::LB)
            && !(self.rawp..self.p)
                .any(|q| !matches!(self.g.tok(q).kind(), k::IDENT | k::PATH | k::KW | k::NTO | k::NTC))
    }
    fn is_tail(&self, end: u32) -> bool {
        let mut q = self.p;
        while q < end {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC => q += t.payload(),
                k::SEMI => return false,
                _ => {}
            }
            q += 1;
        }
        true
    }
    /// The same, when a block-like expression at the cursor may be a statement without `;`.
    fn is_last(&self, end: u32) -> bool {
        if self.is_blocklike(self.p) {
            let q = self.stmt_end(self.p);
            return q == end
                || matches!(self.g.tok(q), k::DOT | odd::QUEST) && self.is_tail(end)
                || self.g.tok(q) == k::HASH && self.off_from(q, end);
        }
        self.is_tail(end)
    }
    /// End of the block-like expression starting at `q`. In a head, a `{` where an operand is due opens a
    /// nested block; any other one is the body.
    fn stmt_end(&self, mut q: u32) -> u32 {
        if self.g.tok(q).kind() == k::LIFE {
            q += 2;
        }
        loop {
            let t = self.g.tok(q);
            if t.kind() != k::LC {
                q += 1;
            }
            let mut due = t.kind() == k::KW && matches!(t.payload(), s::IF | s::MATCH | s::WHILE | s::FOR);
            if t == kw(s::FOR) {
                q = self.pat_end(q, kw(s::IN));
            }
            loop {
                let t = self.g.tok(q);
                match t.kind() {
                    k::LC => {
                        q += t.payload() + 1;
                        if !due {
                            break;
                        }
                        due = false;
                    }
                    k::LP | k::LB | k::NTO => {
                        q += t.payload() + 1;
                        due = false;
                    }
                    k::EOF | k::RC => return q,
                    k::KW => match t.payload() {
                        // Not in `as *const T`, `&raw const` and `as unsafe fn()`.
                        x if matches!(x, s::IF | s::MATCH | s::WHILE | s::FOR | s::LOOP | s::TRY)
                            || matches!(x, s::UNSAFE | s::CONST) && self.g.tok(q + 1).kind() == k::LC =>
                        {
                            q = self.stmt_end(q);
                            due = false;
                        }
                        s::LET => q = self.pat_end(q, k::EQ),
                        // A type, whose `<` is none of an operator.
                        s::AS => {
                            q += 1;
                            while matches!(self.g.tok(q).kind(), k::STAR | k::AND | k::LIFE)
                                || self.g.tok(q) == kw(s::CONST)
                                || self.g.tok(q) == kw(s::MUT)
                            {
                                q += 1;
                            }
                            if self.g.tok(q).kind() == k::IDENT {
                                q += 1;
                                while self.g.tok(q) == k::PATH && self.g.tok(q + 1).kind() == k::IDENT {
                                    q += 2;
                                }
                                if self.at_lt(q - self.p) {
                                    q = self.g.skip_angles(q);
                                }
                            }
                            due = false;
                        }
                        x => {
                            q += 1;
                            due = !matches!(x, s::AWAIT | s::TRUE | s::FALSE | s::SELF | s::SELFTY | s::UNDERSCORE);
                        }
                    },
                    k::ODD => q += 1,
                    // Arguments of generics.
                    k::PATH if self.at_lt(q + 1 - self.p) => {
                        q = self.g.skip_angles(q + 1);
                        due = false;
                    }
                    x => {
                        q += 1;
                        due = !(k::IDENT..=k::BSTR).contains(&x);
                    }
                }
            }
            if self.g.tok(q) != kw(s::ELSE) {
                return q;
            }
            q += 1;
        }
    }
    /// Position after the next `t` outside brackets.
    fn pat_end(&self, mut q: u32, t: u32) -> u32 {
        loop {
            let x = self.g.tok(q);
            match x.kind() {
                k::LP | k::LB | k::LC => q += x.payload(),
                k::EOF | k::RC => return q,
                _ => {}
            }
            q += 1;
            if x == t {
                return q;
            }
        }
    }
    fn let_<const DR: bool>(&mut self) {
        let passing = self.tl.brief.len() as u32;
        self.p += 1;
        let pat = self.p;
        // Fast path: `let [mut] name`.
        let mut q = self.p;
        if self.g.tok(q) == kw(s::MUT) {
            q += 1;
        }
        let nt = self.g.tok(q);
        let simple = nt.kind() == k::IDENT
            && matches!(self.g.tok(q + 1), k::EQ | k::COLON | k::SEMI)
            && self.binds(nt.payload());
        if simple {
            self.p = q + 1;
        } else {
            while !(self.at_eq() || matches!(self.t(), k::COLON | k::SEMI)) {
                if self.past_arguments(pat) {
                    continue;
                }
                if matches!(self.t().kind(), k::LP | k::LC | k::LB) {
                    self.p += self.t().payload();
                } else if matches!(self.t().kind(), k::EOF | k::RC) {
                    if self.g.tok(pat + 1) == k::LT {
                        fail(pat + 1, "generic args in patterns require the turbofish syntax");
                    }
                    self.err("expected `=`, `:` or `;`");
                }
                self.p += 1;
            }
        }
        let pe = self.p;
        let mut ty = Ty::NONE;
        // `let _: str` asks for no room: that type, if a place is named and not read.
        let mut place = Ty::NONE;
        if self.eat(k::COLON) {
            if !simple {
                let at = self.p;
                ty = self.ty_unsized();
                if ty >= t::STR && mods(ty) == 0 && self.lacking(ty) {
                    // Nor for `let _: str = *s;` and `let ref x: str = *s;`, which only name one, nor for `let (a, _):
                    // (u8, str);`, where only `a` gets room.
                    if self.at_eq() && self.reads_as_place(self.p + 1, k::SEMI) {
                        place = std::mem::replace(&mut ty, Ty::NONE);
                    } else if self.t() != k::SEMI {
                        ty = self.with_size(ty, at);
                    }
                } else {
                    ty = self.with_size(ty, at);
                }
            } else {
                ty = self.ty();
            }
        }
        let told = if self.tl_on && ty != Ty::NONE {
            self.tl_named(pe + 1)
        } else {
            0
        };
        if self.eat(k::SEMI) {
            if !simple {
                let end = std::mem::replace(&mut self.p, pat);
                let n = self.vars.len();
                let t = self.let_names(DR);
                self.p = end;
                if ty != Ty::NONE {
                    self.must(ty, t);
                    for i in n..self.vars.len() {
                        self.with_size(self.vars[i].ty(), pat);
                    }
                }
                return;
            }
            if ty == Ty::NONE || ty.is_local() {
                if ty == Ty::NONE {
                    ty = self.newvar(false);
                }
                let l = self.newlocal(ty, 0);
                self.newlocal(t::USIZE, 0);
                let n = self.bsym(q, nt.payload());
                self.bound_at = q;
                self.push_var(n, ty, Var(l));
                if self.tl_on {
                    let q = self.bound_at;
                    self.tl_let(q, ty, trail::K::Unset);
                }
                self.fast = 0;
                self.late.push((self.vars.len() as u32 - 1, l));
                if DR {
                    self.declare(ty, Var(l), false);
                }
                return;
            }
            let v = self.storage(ty);
            let n = self.bsym(q, nt.payload());
            self.bound_at = q;
            self.push_var(n, ty, v);
            if self.tl_on {
                let q = self.bound_at;
                self.tl_let(q, ty, trail::K::Unset);
                self.tl.told(self.tl.nodes.len() as u32 - 1, told);
            }
            if DR {
                self.declare(ty, v, false);
            }
            return;
        }
        if !self.at_eq() {
            self.err("expected `=`");
        }
        self.p += 1;
        let m = if DR { self.due() } else { 0 };
        let old = if DR { self.begin_let() } else { (0, 0) };
        if DR && !simple {
            self.d.under = self.binds_by_ref(pat, pe);
        }
        let l = self.newlocal(ty, 0);
        self.newlocal(t::USIZE, 0);
        let d = Dst { p: mk(ADDR, l), off: 0 };
        let init = std::mem::replace(&mut self.tl.init, (self.p, self.undo.len() as u32));
        // Without values that need drop only the trail asks which temporaries live on, and few initialisers have some.
        let asks = !DR && self.tl_on && self.may_borrow(self.p);
        if asks {
            (self.dr, self.d.ext) = (true, true);
            self.d.under = !simple && self.binds_by_ref(pat, pe);
        }
        let from = self.p;
        let e = match if !simple && self.refs(pat, pe) {
            self.held_all(k::SEMI)
        } else {
            None
        } {
            Some(e) => e,
            _ if asks => self.expr1::<true>(ty, d),
            _ => self.expr1::<DR>(ty, d),
        };
        if asks {
            self.dr = false;
            (self.d.ext, self.d.under, self.d.extm) = (false, false, false);
        }
        let e = self.coerce(e, ty);
        if self.lnt.is_some() && ty == Ty::NONE {
            self.unit_let(pat, pe, e.ty());
        }
        self.tl.init = init;
        if place != Ty::NONE {
            self.must(place, e.ty());
        }
        if !simple && nt == kw(s::UNDERSCORE) && pe == pat + 1 {
            self.dropped_at_once(pat, e.ty());
        }
        if self.tl_on {
            if simple {
                self.tl_ends(e.ty());
            } else {
                self.tl_val(e);
                self.tl_scrut(e.ty(), from, false);
                if self.binds_by_ref(pat, pe) {
                    self.tl.lasts(self.tl.sc.node);
                } else {
                    self.tl_scrut_ends(e.ty());
                }
                // No variable has the type then, so it is told also if it names no lifetime: `let _: fn(&u8) = f;`.
                let tells = self.g.tok(pe) == k::COLON && self.life_slots(ty) != 0;
                self.tl.told_scrut(if tells { pe + 1 } else { told });
            }
        }
        if e.v() == Done || matches!(e.v(), M(p, 0) | L(p, 0) if p == d.p) {
            let x = &mut self.b.locals[l as usize];
            x.ty = e.ty();
            x.flags |= MEM;
        }
        let end = self.p;
        if simple && self.sh(e.ty()) == t::NEVER {
            // Never there, so it needs no room.
            let (ty, p) = (self.given(e).ty(), self.imm(8));
            self.b.locals[l as usize].ty = t::NEVER;
            let n = self.bsym(q, nt.payload());
            self.bound_at = q;
            self.push_var(n, ty, L(p, 0));
            if self.tl_on {
                self.tl_let(q, ty, trail::K::Let);
            }
            if DR {
                self.end_let(m, old);
            }
        } else if simple {
            let e = if self.incl {
                let e = self.lent_on(e, ty);
                self.note_value(e);
                e
            } else {
                e
            };
            let (ty, v) = self.settle(e, l);
            if q == pat {
                self.bound_alone(q, nt.payload(), ty);
            }
            let n = self.bsym(q, nt.payload());
            self.bound_at = q;
            if self.telling {
                self.named_values.push(NamedValue { tok: q, ty });
            }
            self.push_var(n, ty, v);
            if self.tl_on {
                self.tl_let(q, ty, trail::K::Let);
                self.tl.told(self.tl.nodes.len() as u32 - 1, told);
            }
            if DR {
                self.end_let_of(m, old, ty, v);
                self.declare(ty, v, true);
            }
        } else {
            let e = if DR && self.nd(e.ty()) {
                let by_ref = self.binds_by_ref(pat, pe);
                match e.v() {
                    Done => self.let_scrut(E::new(e.ty(), M(d.p, 0)), by_ref),
                    M(..) => self.let_scrut(e, by_ref),
                    _ => e,
                }
            } else {
                e
            };
            let (ty, v) = if e.v() == Done {
                (e.ty(), L(d.p, 0))
            } else {
                let e = self.scrut(e);
                (e.ty(), e.v())
            };
            if self.alts(pat, pe).len() > 2 {
                fail(pat, "`let` bindings require top-level or-patterns in parentheses");
            }
            self.tagc = NOTAG;
            self.p = pat;
            self.bind_base = self.undo.len();

            let b0 = if DR {
                self.d.top = true;
                self.pends()
            } else {
                0
            };
            let other = if self.g.tok(end) == kw(s::ELSE) {
                self.label()
            } else {
                0
            };
            let k0 = self.pn.len();
            self.pattern(E::new(ty, v), 0, other);
            if self.p != pe {
                self.err("expected `=`");
            }
            if other != 0 {
                if self.lnt.is_some() {
                    self.lone_let(pat, self.pn.len() == k0);
                }
                if self.lnt.is_some() && self.pn.len() > k0 {
                    self.note_arm(pat, pat, k0, false);
                    self.note_arms(pat, ty, true);
                }
                self.pn.truncate(k0);
            } else {
                self.irrefutable(ty, k0, pat, exh::LET);
            }
            if other != 0 {
                self.tl.let_from = Some(passing);
                let mark = self.bind_base;
                self.commit(b0);
                let sch = if DR {
                    let s = self.due_now();
                    self.end_let(m, old);
                    s
                } else {
                    vec![]
                };
                self.enter(b0);
                self.p = end;
                self.let_else(pat, other, mark, m, sch);
                return;
            }
            if DR {
                self.commit(b0);
                self.end_let(m, old);
                self.enter(b0);
            }
            self.p = end;
        }
        if self.t() != k::SEMI && simple {
            if self.lnt.is_some() {
                self.lone_let(pat, true);
            }
            let sch = if DR { self.due_now()[..m].to_vec() } else { vec![] };
            self.let_else(pat, 0, self.undo.len() - 1, m, sch);
            return;
        }
        self.want(k::SEMI, "`;`");
    }
    /// Is what is written from `q` to the token `end` a place: `*x`, `x[..]`, `x.y`, in parentheses or not?
    #[cold]
    fn reads_as_place(&self, mut q: u32, end: u32) -> bool {
        let (g, star) = (self.g, self.g.tok(q) == k::STAR);
        if g.tok(q).kind() == k::LP {
            let behind = g.tok(q + g.tok(q).payload() + 1);
            if behind == end || behind == kw(s::ELSE) {
                return self.reads_as_place(q + 1, k::RP);
            }
        }
        while g.tok(q) == k::STAR {
            q += 1;
        }
        let (mut last, mut is_field) = (0, false);
        while g.tok(q) != end && (g.tok(q) != kw(s::ELSE) || last == 0) {
            if last == 0 && star && g.tok(q).kind() == k::LC {
                last = k::LC;
                q += g.tok(q).payload() + 1;
                continue;
            }
            if last == k::PATH && g.tok(q) == k::LT {
                q = g.skip_angles(q);
                continue;
            }
            is_field = last == k::DOT && matches!(g.tok(q).kind(), k::IDENT | k::INT);
            last = g.tok(q).kind();
            if !matches!(last, k::IDENT | k::KW | k::STR | k::BSTR | k::DOT | k::PATH | k::LP | k::LB) && !is_field {
                return false;
            }
            q += if matches!(last, k::LP | k::LB) {
                g.tok(q).payload() + 1
            } else {
                1
            };
        }
        star || last == k::LB || is_field
    }
    /// Declares what the pattern at the cursor binds, without values, and returns its type.
    #[cold]
    fn let_names(&mut self, dr: bool) -> Ty {
        let n = self.vars.len();
        self.let_alts(dr, false, n)
    }
    /// `alt`: is it part of an alternative? The variables from `old` on are those of the alternatives before it.
    #[cold]
    fn let_alts(&mut self, dr: bool, alt: bool, old: usize) -> Ty {
        self.eat(k::OR);
        // Is there another one?
        let mut q = self.p;
        while !matches!(
            self.g.tok(q).kind(),
            k::OR | k::COMMA | k::RP | k::RC | k::RB | k::COLON | k::SEMI | k::NTC | k::EOF
        ) {
            if matches!(self.g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO) {
                q += self.g.tok(q).payload();
            }
            q += 1;
        }
        if self.g.tok(q) != k::OR {
            return self.let_name(dr, alt, old);
        }
        let from = if alt { old } else { self.vars.len() };
        let ty = self.let_name(dr, true, old);
        while self.eat(k::OR) {
            let t = self.let_name(dr, true, from);
            self.must(ty, t);
        }
        if crate::mistakes::unbound(self.g, self.p).is_some() {
            self.not_in_all();
        }
        ty
    }
    fn let_name(&mut self, dr: bool, alt: bool, old: usize) -> Ty {
        let t = self.t();
        self.p += 1;
        if t == kw(s::UNDERSCORE) {
            return self.newvar(false);
        }
        if t.kind() == k::LP {
            let end = self.p + t.payload() - 1;
            let (mut l, mut comma) = (vec![], false);
            while self.p < end {
                l.push(self.let_alts(dr, alt, old));
                comma = self.eat(k::COMMA);
                if !comma && self.p != end {
                    self.err("expected `,` or `)`");
                }
            }
            self.p += 1;
            return if l.len() == 1 && !comma {
                l[0]
            } else if l.is_empty() {
                t::UNIT
            } else {
                self.tuple(&l)
            };
        }
        if t == k::AND || t == k::ANDAND {
            let to = if self.eat(kw(s::MUT)) { MUTREF } else { REF };
            let ty = self.let_name(dr, alt, old);
            let ty = self.ptr_to(ty, to);
            return if t == k::AND { ty } else { self.ptr_to(ty, REF) };
        }
        if t.kind() == k::LB {
            let end = self.p + t.payload() - 1;
            let (of, mut n) = (self.newvar(false), 0);
            while self.p < end && self.t() != k::DOT2 {
                let t = self.let_alts(dr, alt, old);
                self.must(of, t);
                n += 1;
                if !self.eat(k::COMMA) && self.p != end {
                    self.err("expected `,` or `]`");
                }
            }
            if self.p == end {
                self.p += 1;
                return self.array_of(of, n);
            }
        }
        if alt && matches!(t, x if x == kw(s::TRUE) || x == kw(s::FALSE)) {
            return t::BOOL;
        }
        if t.kind() == k::NTO && {
            self.p -= 1;
            let x = self.nt_kind();
            self.p += 1;
            x
        } == fr::PATH
            || t.kind() != k::LP && matches!(self.t().kind(), k::PATH | k::LC | k::LP)
        {
            self.p -= 1;
            return self.let_fields(dr, alt, old);
        }
        let by = if t == kw(s::REF) {
            if self.eat(kw(s::MUT)) {
                MUTREF
            } else {
                REF
            }
        } else {
            0
        };
        let n = if t == kw(s::MUT) || by != 0 {
            self.p += 1;
            self.g.tok(self.p - 1)
        } else {
            t
        };
        if t == k::DOT2
            && !matches!(
                self.t().kind(),
                k::INT | k::INTBIG | k::FLOAT | k::CHAR | k::MINUS | k::IDENT | k::PATH | k::KW
            )
        {
            fail(self.p - 1, "`..` patterns are not allowed here");
        }
        if n.kind() != k::IDENT
            || self.g.marks_of(n.payload()) & 1 != 0
                && matches!(dk(self.scoped(self.module, n.payload(), 1)), d::CONST | d::CTOR | d::VARIANT)
            || !matches!(self.t().kind(), k::COMMA | k::RP | k::RC | k::RB | k::COLON | k::SEMI | k::AT | k::OR)
        {
            self.err("a pattern of this kind needs an initialiser");
        }
        let of = self.newvar(false);
        let ty = if by != 0 { self.ptr_to(of, by) } else { of };
        let n = self.bsym(self.p - 1, n.payload());
        let known = self.scope[n as usize] as usize;
        if alt && known > old {
            let t = self.vars[known - 1].ty();
            self.must(t, ty);
        } else {
            let l = self.newlocal(ty, 0);
            self.newlocal(t::USIZE, 0);
            self.bound_at = self.p - 1;
            self.push_var(n, ty, Var(l));
            if self.tl_on {
                let q = self.bound_at;
                self.tl_let(q, ty, trail::K::Unset);
            }
            self.fast = 0;
            self.late.push((self.vars.len() as u32 - 1, l));
            if dr {
                self.declare(ty, Var(l), false);
            }
        }
        if self.eat(k::AT) {
            let t = self.let_name(dr, alt, old);
            self.must(of, t);
        }
        of
    }
    /// The same for the pattern of a struct.
    #[cold]
    fn let_fields(&mut self, dr: bool, alt: bool, old: usize) -> Ty {
        let start = self.p;
        let P::Def(td, vd) = self.path() else {
            fail(start, "a pattern of this kind needs an initialiser")
        };
        let (nx, td) = (self.t().kind(), self.unalias(td));
        let x = match (nx == k::LC && dk(td) == d::TYPE && di(td) >= t::NPRIM as usize).then(|| self.g.tys[td.ty()]) {
            Some(Tk::Struct(a)) => a.def(),
            _ => vd,
        };
        if dk(x) != d::CTOR && !(alt && dk(x) == d::VARIANT) || !matches!(nx, k::LP | k::LC) {
            fail(start, "a pattern of this kind needs an initialiser");
        }
        let (ty, fields, n, kind) = self.ctor(x, Ty::NONE);
        let gv = self.app_args(ty);
        let end = self.p + self.t().payload();
        if nx == k::LP {
            self.open_ctor(x);
        } else {
            self.open_rest(x, end);
        }
        self.p += 1;
        let (mut cnt, mut seen) = (0, vec![]);
        while self.p < end {
            let r = self.rest_at(self.p, false);
            if r != 0 {
                self.p += r;
                if self.p != end {
                    self.err("a pattern of this kind needs an initialiser");
                }
                cnt = n;
                break;
            }
            let i = if nx == k::LP {
                cnt
            } else {
                let q = self.p + (self.t() == kw(s::MUT)) as u32;
                let nt = self.g.tok(q);
                if self.g.tok(q + 1) == k::COLON {
                    self.p = q + 2;
                }
                if nt.kind() == k::INT && kind == Form::Tuple {
                    nt.payload()
                } else {
                    self.g
                        .fields
                        .slice(fields as usize, n as usize)
                        .iter()
                        .position(|f| f.name == nt.payload() && nt.kind() == k::IDENT)
                        .map_or(n, |x| x as u32)
                }
            };
            if i >= n {
                self.no_such_field(fields, n);
            }
            if seen.contains(&i) {
                self.err("field bound multiple times in the pattern");
            }
            seen.push(i);
            let f = self.g.fields[(fields + i) as usize];
            self.see_field(&f, self.p);
            let t = self.let_alts(dr, alt, old);
            let want = self.inst(f.ty, gv);
            self.must(want, t);
            cnt += 1;
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,`");
            }
        }
        if cnt != n {
            self.unnamed_fields(start, fields, n, &|i| seen.contains(&i));
        }
        self.p += 1;
        ty
    }
    /// The `else` of a `let` at the cursor and the `;` after it; `pat`: where its pattern is, `other`: where the
    /// pattern goes if it does not match, `sch`: what was due then, since `m`. The names bound since `mark` are not
    /// known in it.
    #[cold]
    fn let_else(&mut self, pat: u32, other: u32, mark: usize, m: usize, sch: Vec<drops::Sch>) {
        if self.t() != kw(s::ELSE) {
            fail(self.p, "expected `;`");
        }
        let (mut q, end) = (pat, self.p);
        // To the `:` before a type, behind which the `=` may be a part of `>=`.
        while !matches!(self.g.tok(q), k::EQ | k::COLON) {
            let t = self.g.tok(q);
            if t == k::LT {
                // Behind generic arguments it may be, too.
                q = self.g.skip_angles(q);
                if matches!(self.g.tok(q), k::GE | k::SHREQ) {
                    break;
                }
                continue;
            }
            if t == k::OR {
                self.err("`let` bindings require top-level or-patterns in parentheses");
            }
            q += if matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO) {
                t.payload()
            } else {
                0
            } + 1;
        }
        if self.g.tok(end - 1).kind() == k::RC {
            self.err("right curly brace `}` before `else` in a `let...else` statement not allowed");
        }
        while q < end {
            let t = self.g.tok(q);
            if matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO) {
                q += t.payload();
            }
            if matches!(t, k::ANDAND | k::OROR) && {
                let u = self.g.tok(q - 1);
                matches!(u.kind(), k::IDENT..=k::BSTR | k::RP | k::RB | k::RC | k::NTC)
                    && (u.kind() != k::KW || matches!(u.payload(), s::SELF | s::AWAIT | s::TRUE | s::FALSE))
            } {
                self.err("a `&&` or `||` expression cannot be directly assigned in `let...else`");
            }
            q += 1;
        }
        let on = self.label();
        if self.tl_on {
            self.tl.put(trail::K::Else, 0, self.p, 0, 0);
            // The values without a name in what did not match end before the block; `over` says it of the other way at
            // the end of the statement.
            if let Some(from) = self.tl.let_from.take() {
                self.tl_past(from, false);
            }
        }
        if !self.dead {
            self.jmp(on);
        }
        (self.dead, self.ghost) = (true, false);
        self.bind(other);
        self.not_variant(other);
        let sch = if self.dr { self.due_was(m, sch) } else { sch };
        let names: Vec<(u32, u32)> = self.undo[mark..].iter().map(|u| (u.0, self.scope[u.0 as usize])).collect();
        for i in (mark..self.undo.len()).rev() {
            let (n, v) = self.undo[i];
            self.scope[n as usize] = v;
        }
        self.p += 1;
        self.tagc = NOTAG;
        let (div, open) = (self.div, self.p);
        let e = self.body(Ty::NONE, ND);
        if self.is_var(e.ty()) {
            self.unify(e.ty(), t::NEVER);
        }
        if self.sh(e.ty()) != t::NEVER {
            fail(open, "`else` clause of `let...else` does not diverge");
        }
        self.div = div;
        // The type of `Err(..)?` is only `!` because nothing else would do.
        if !self.dead {
            self.raw(op::TRAP, 0, t::UNIT, 0, 0);
        }
        for (n, v) in names {
            self.scope[n as usize] = v;
        }
        if self.dr {
            self.due_again(sch);
        }
        (self.dead, self.ghost) = (true, false);
        if self.tl_on {
            self.tl.put(trail::K::Join, 0, self.p, 0, 0);
        }
        self.bind(on);
        self.want(k::SEMI, "`;`");
    }
    /// Moves a value into fresh local `l` (and l+1), returning its variable place.
    fn settle(&mut self, e: E, l: u32) -> (Ty, V) {
        let e = self.rv(e);
        let c = self.cls(e.ty());
        let x = &mut self.b.locals[l as usize];
        // `Done`: all of it is in `l` already, both words of a string too.
        x.ty = if c == Cls::Fat && !matches!(e.v(), Done) {
            t::USIZE
        } else {
            e.ty()
        };
        let v = match e.v() {
            S(r) => {
                self.set(l, r);
                Var(l)
            }
            F(a, b) => {
                if self.unsized_(e.ty()) {
                    self.no_size(e.ty(), self.p - 1);
                }
                self.set(l, a);
                self.set(l + 1, b);
                Var(l)
            }
            Done => L(mk(ADDR, l), 0),
            M(..) | L(..) => {
                x.flags |= MEM;
                self.put(Dst { p: mk(ADDR, l), off: 0 }, e);
                L(mk(ADDR, l), 0)
            }
            _ => Unit,
        };
        (e.ty(), v)
    }
    fn storage(&mut self, ty: Ty) -> V {
        match self.cls(ty) {
            Cls::Unit => Unit,
            Cls::Agg => {
                let d = self.memlocal(ty);
                L(d.p, 0)
            }
            c => {
                let l = self.newlocal(if c == Cls::Fat { t::USIZE } else { ty }, 0);
                self.newlocal(t::USIZE, 0);
                Var(l)
            }
        }
    }

    // ------------------------------------------------------------ types
    pub(super) fn alias_ty(&mut self, a: AliasId) -> Ty {
        let al = self.g.aliases.at(a);
        if al.state == AliasIs::NotWellFormed {
            let at = self.p - 1;
            al.state = AliasIs::Unread;
            let e = guard(|| self.alias_ty(a));
            fail(at, e.err().map_or("a type that is not well-formed".into(), |e| e.msg));
        }
        if al.state == AliasIs::Read {
            if al.bad != t::UNIT {
                self.no_size_in_alias(al.bad);
            }
            if al.module != self.module {
                self.see_ty(al.ty, self.p - 1);
            }
            return al.ty;
        }
        if self.puts_off == PutsOff::ConstantsAndAliases {
            self.deferred = true;
            return t::UNIT;
        }
        if al.state == AliasIs::Reading {
            let g = self.g;
            let name = (0..al.tok).rev().find(|q| g.tok(*q) == kw(s::TYPE)).map_or(0, |q| q + 1);
            let name = g.name(g.tok(name).payload());
            fail(al.tok, format!("cycle detected when expanding type alias `{name}`"));
        }
        al.state = AliasIs::Reading;
        // It may be inside of a `>>`.
        let half = (std::mem::take(&mut self.half), std::mem::take(&mut self.halfo), self.eqp);
        let save = (
            self.p,
            self.module,
            self.self_ty,
            self.holes,
            self.inbody,
            (self.own, self.trown, self.kb, self.pl, self.wh),
            std::mem::take(&mut self.psc),
        );
        (self.module, self.holes, self.inbody) = (al.module, false, false);
        // What is not there for its trait is an error only where the alias is used.
        let (missed, bad) = (std::mem::replace(&mut self.missed, 1), std::mem::take(&mut self.bad));
        let dyns = std::mem::take(&mut self.aldyn);
        let ty = if self.puts_off.constants() {
            guard(|| self.read_alias(a)).unwrap_or_else(|e| {
                (al.state, self.deferred) = (AliasIs::Unread, true);
                e.raise()
            })
        } else {
            self.read_alias(a)
        };
        let dyns = std::mem::replace(&mut self.aldyn, dyns);
        if !dyns.is_empty() {
            al.dy = true;
            self.g.aldyns.lock().unwrap().extend(dyns.iter().map(|d| (a, *d)));
        }
        (self.missed, al.bad) = (missed, std::mem::replace(&mut self.bad, bad));
        (
            self.p,
            self.module,
            self.self_ty,
            self.holes,
            self.inbody,
            (self.own, self.trown, self.kb, self.pl, self.wh),
            self.psc,
        ) = save;
        (self.half, self.halfo, self.eqp) = half;
        if self.puts_off.constants() && self.deferred {
            // As if nobody had asked: whoever needs it reads it again.
            al.state = AliasIs::Unread;
            return t::UNIT;
        }
        al.ty = ty;
        al.state = AliasIs::Read;
        if al.bad != t::UNIT {
            self.no_size_in_alias(al.bad);
        }
        self.see_ty(ty, self.p - 1);
        ty
    }
    fn read_alias(&mut self, a: AliasId) -> Ty {
        let al = self.g.aliases[a];
        (self.p, self.module, self.self_ty) = (al.tok, al.module, Ty::NONE);
        self.unscope();
        let old = (self.impls, self.stands, self.alw);
        (self.impls, self.stands) = (
            if crate::inside() || self.has_feat(crate::mac::TAIT) {
                opaque::RET | opaque::ALI
            } else {
                0
            },
            Stands::Alias,
        );
        self.alw = (al.gt != 0).then_some(a);
        let t = self.read_alias1(al);
        (self.impls, self.stands, self.alw) = old;
        t
    }
    /// The bounds on the parameters of an alias, whose list ends at `q`, name what there is, but do no more.
    #[cold]
    fn alias_params(&mut self, al: &Alias, q: u32) {
        let mut l = vec![];
        // `?Sized` is said of these, not of the parameters of whoever names the alias.
        let around = (self.rlx, self.szd, self.sized, self.relaxes);
        self.param_bounds(al.gt, &mut l, true);
        self.p = q;
        self.where_bounds(&mut l);
        (self.rlx, self.szd, self.sized, self.relaxes) = around;
        (self.p, self.half, self.halfo) = (al.tok, false, false);
    }
    /// The same for one that has only lifetimes.
    #[cold]
    fn alias_where(&mut self, al: &Alias) {
        let g = self.g;
        let mut head = (0..al.tok).rev().take_while(|q| g.tok(*q) != kw(s::TYPE));
        if let Some(q) = head.find(|q| g.tok(*q) == kw(s::WHERE)) {
            self.p = q;
            self.where_bounds(&mut vec![]);
            (self.p, self.half, self.halfo) = (al.tok, false, false);
        }
    }
    fn read_alias1(&mut self, al: Alias) -> Ty {
        if al.gt == 0 {
            // `type A<'a> where &'a u8: Tr = ..`
            if self.g.mine(al.tok) && self.g.tok(al.tok - 3) != kw(s::TYPE) {
                self.alias_where(&al);
            }
            let ty = self.ty_unsized();
            if self.t() != k::SEMI {
                fail(self.p, "expected `;`");
            }
            return ty;
        }
        self.used = true;
        self.pl = al.gt;
        let q = self.g.skip_angles(al.gt & !GC);
        self.wh = if self.g.tok(q) == kw(s::WHERE) { q } else { 0 };
        self.generics(al.gt, 0, false);
        if self.g.mine(al.tok)
            && ((al.gt & !GC)..al.tok).any(|q| self.g.tok(q) == k::COLON || self.g.tok(q) == kw(s::WHERE))
        {
            self.alias_params(&al, q);
        }
        let ty = self.ty_unsized();
        if self.t() != k::SEMI {
            fail(self.p, "expected `;`");
        }
        // Each parameter must occur, unless the type is not known.
        let used = if self.g.lenient.on && ty == self.g.wrong_type() {
            al.np
        } else {
            0
        };
        for i in used..al.np {
            let l: Vec<Ty> = (0..al.np).map(|j| Ty::param(if j == i { al.np } else { j })).collect();
            if self.psc[i as usize].2 == cgen::NO_CONST && self.g.subst(ty, &l) == ty {
                let mut at = al.gt & !GC;
                self.g.generics(al.gt, |sym, q| {
                    if sym == self.psc[i as usize].0 {
                        at = q;
                    }
                });
                let name = self.g.name(self.psc[i as usize].0);
                CompileError::new(at, format!("type parameter `{name}` is never used"))
                    .with_code(91)
                    .help(format!("consider removing `{name}` or referring to it in the body of the type alias"))
                    .help(format!(
                        "if you intended `{name}` to be a const parameter, use `const {name}: /* Type */` instead"
                    ))
                    .raise();
            }
        }
        ty
    }
    /// Alias `a` with arguments `l`. `open`: they may be left out, and are inferred then.
    fn applied_alias(&mut self, a: AliasId, l: Vec<Ty>, tk: u32, open: bool) -> Ty {
        self.d.rel = true;
        let t = self.applied_alias1(a, l, tk, open);
        // The bounds of an alias are not checked, but those of the type it stands for are.
        if self.inbody && self.g.adtb.peek() {
            self.wf(t, tk);
        }
        t
    }
    /// Alias `a`, used at `tk`, names `dyn` types.
    #[cold]
    #[inline(never)]
    fn alias_dyns(&mut self, a: AliasId, tk: u32) {
        let l: Vec<u32> = self.g.aldyns.lock().unwrap().iter().filter(|x| x.0 == a).map(|x| x.1).collect();
        if self.stands == Stands::Alias {
            self.aldyn.extend(l);
        } else {
            for d in l {
                self.g.see_shape(d, tk);
            }
        }
    }
    fn applied_alias1(&mut self, a: AliasId, mut l: Vec<Ty>, tk: u32, open: bool) -> Ty {
        let ty = self.alias_ty(a);
        if self.g.aliases[a].dy {
            self.alias_dyns(a, tk);
        }
        if ty.is_local() || self.g.life_slots(ty) != 0 {
            self.forever = true;
        }
        let np = {
            let x = &self.g.aliases[a];
            if x.lt != 0 {
                self.lf |= 1;
            }
            x.np
        };
        if np == 0 && l.is_empty() {
            let ty = if !ty.is_local() && self.g.hasj(ty) && self.g.ready.peek() >= 2 {
                self.nz(ty)
            } else {
                ty
            };
            if self.inbody && self.g.adtb.peek() {
                self.wf(ty, tk);
            }
            return ty;
        }
        if a < self.g.base.aliases && !self.inbody && self.g.asks(ty) {
            self.g.wfs.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if l.len() < np as usize && !(open && l.is_empty()) {
            let x = self.g.aliases.at(a);
            self.defaults(x.gt, x.module, None, &mut l);
        }
        if l.len() != np as usize && !(open && l.is_empty()) {
            let x = self.g.aliases.at(a);
            let takes = crate::wording::takes(self.g, x.gt);
            let name = self.g.tok_text(self.g.tok(x.tok));
            crate::wording::wrong_count(tk, "type alias", &name, "generic", takes, l.len() as u32).raise();
        }
        if self.deferred {
            return t::UNIT;
        }
        let (gt, m) = {
            let x = &self.g.aliases[a];
            (x.gt, x.module)
        };
        self.fit(gt, m, &mut l, tk);
        let gv = if l.is_empty() {
            self.fresh(np)
        } else if l.iter().all(|x| !x.is_local()) && (self.inbody || self.wh == 0 || !self.g.hasj(ty)) {
            let t = self.g.subst(ty, &l);
            return if self.inbody {
                let t = self.nz(t);
                if self.g.adtb.peek() {
                    self.wf(t, tk);
                }
                t
            } else {
                t
            };
        } else {
            let s = self.ltl.len() as u32;
            self.ltl.extend(l);
            s
        };
        self.inst(ty, gv)
    }
    /// Resolves every alias, also those that nothing uses: they may be wrong.
    /// One that is only not well-formed is an error where it is used, as for rustc: `state` 3.
    pub fn resolve_aliases(&mut self) {
        let g = self.g;
        for a in g.own_aliases() {
            if g.aliases[a].state == AliasIs::Read {
                continue;
            }
            crate::ceval::ran();
            let read = |fx: &mut Self| {
                fx.reset();
                (fx.missed, fx.bad) = (1, t::UNIT);
                (fx.p, fx.module) = (g.aliases[a].tok, g.aliases[a].module);
                fx.alias_ty(a)
            };
            if g.lenient.on {
                if self.reading(read).is_none() {
                    g.lose_alias(a);
                }
                continue;
            }
            let Err(e) = guard(|| read(self)) else { continue };
            if g.old.making
                || g.aliases[a].state != AliasIs::Reading
                || !(crate::ceval::ran()
                    || e.msg.starts_with("constant evaluation overflows")
                    || e.msg.starts_with("attempt to ")
                    || e.msg.starts_with("the size for values of")
                    || e.msg.contains("is not dyn compatible"))
            {
                std::panic::resume_unwind(Box::new(e));
            }
            // That error is not told here, but the alias has to end all the same.
            let end = g.skip_ty(g.aliases[a].tok);
            if g.tok(end) != k::SEMI && g.tok(end) != kw(s::WHERE) {
                fail(end, "expected `;`");
            }
            g.aliases.at(a).state = AliasIs::NotWellFormed;
        }
        (self.missed, self.bad) = (0, t::UNIT);
    }
    /// A type of which there can be values.
    #[inline]
    pub fn ty(&mut self) -> Ty {
        let q = self.p;
        let t = self.ty_unsized();
        self.with_size(t, q)
    }
    /// `t`, which was read at `q`, if it has a size.
    #[inline]
    fn with_size(&mut self, t: Ty, q: u32) -> Ty {
        if t >= t::STR && mods(t) == 0 && self.lacking(t) && !self.granted(self.lang_tr(La::TSIZED), t) {
            self.no_size_here(t, q)
        }
        if t >= t::STR && mods(t) == 0 && !t.is_local() && self.g.tail_unknown(t) && self.g.endless_tail(t) {
            let at = self.g.adt(t).map_or(q, |a| crate::attr::head_of(self.g, a.tok - 1));
            fail(at, format!("cycle detected when computing layout of `{}`", self.tn(t)));
        }
        t
    }
    /// In a signature: does a `where` there or of the impl say `args: tr`, though it is wrong?
    #[cold]
    pub fn granted(&mut self, tr: TraitId, args: Ty) -> bool {
        if self.inbody || args.is_local() || self.granting {
            return self.granting;
        }
        let g = self.g;
        let said = |l: &[Bound]| l.iter().any(|b| b.tr == tr && b.args == args);
        if said(g.bounds.slice(self.kb.0 as usize, self.kb.1 as usize)) {
            return true;
        }
        let w = if self.wh != 0 { g.find_where(self.wh) } else { 0 };
        if w == 0 {
            return false;
        }
        let mut l = vec![];
        let (p, sized, impls) = (std::mem::replace(&mut self.p, w), self.sized, std::mem::take(&mut self.impls));
        self.granting = true;
        self.where_bounds(&mut l);
        (self.granting, self.p, self.sized, self.impls) = (false, p, sized, impls);
        said(&l)
    }
    #[cold]
    pub fn no_size(&self, mut t: Ty, tk: u32) -> ! {
        // Of a struct whose last field has no size that is the culprit.
        let whole_type = t;
        while !t.is_local() && mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::App(..) | Tk::Struct(_))) {
            match self.g.tail_type(t) {
                t::UNIT => break,
                end => t = end,
            }
        }
        let of_value = if self.inbody {
            crate::spans::value_behind_pointer(self.g, tk)
        } else {
            None
        };
        let tk = of_value.unwrap_or(tk);
        let text = format!("the size for values of type `{}` cannot be known at compilation time", self.tn(t));
        let error = CompileError::new(tk, text);
        if whole_type == t {
            error.raise();
        }
        let (whole, part) = crate::typenames::telling(|| (self.tn(whole_type), self.tn(t)));
        let last_field = self
            .adt_of(whole_type)
            .and_then(|a| crate::fail::unless_wrong(|| crate::sizeless::last_field(self.g, &self.g.adts[a])).flatten());
        let why = Remark {
            level: "note",
            text: format!("required because it appears within the type `{whole}`"),
            places: last_field.into_iter().collect(),
            ..Remark::default()
        };
        error
            .help(format!("within `{whole}`, the trait `Sized` is not implemented for `{part}`"))
            .remark(why)
            .raise()
    }
    /// The same for a part of a type that is read: in an alias it is an error only where that is used.
    #[cold]
    pub fn no_size_here(&mut self, t: Ty, tk: u32) {
        if self.missed != 0 && !self.inbody {
            self.bad = t;
        } else {
            self.no_size(t, tk)
        }
    }
    #[cold]
    fn no_size_in_alias(&mut self, t: Ty) {
        self.no_size_here(t, self.p - 1)
    }
    fn slice(&mut self, e: Ty) -> Ty {
        if !e.is_local() {
            self.intern(Tk::Slice(e))
        } else {
            self.mkslice(e)
        }
    }
    /// Any type, also a slice or `str`.
    #[inline]
    pub fn ty_unsized(&mut self) -> Ty {
        if self.trees.on {
            self.ty_said()
        } else if self.marking {
            self.ty_marked()
        } else {
            self.ty_unsized1()
        }
    }
    /// Within a type that binds lifetimes: which slots the type at the cursor has.
    #[cold]
    #[inline(never)]
    fn ty_marked(&mut self) -> Ty {
        let (at, t) = (self.slot_here(), self.t());
        let own = !matches!(t.kind(), k::LT | k::SHL | k::IDENT | k::PATH)
            && !(t.kind() == k::KW && matches!(t.payload(), s::SELFTY | s::CRATE | s::SELF | s::SUPER | s::IMPL))
            && !crate::mac::dollar(t);
        self.nominal_ty = false;
        let r = self.ty_unsized1();
        // Texts elsewhere, such as that of a default, are read without it.
        self.marking = true;
        let plain = own || std::mem::take(&mut self.nominal_ty);
        self.slot_type(at, r, plain);
        r
    }
    /// The object that a pointer leads to.
    fn dyn_behind(&mut self) -> Ty {
        if self.trees.on {
            return self.a_node(Self::dyn_behind1);
        }
        self.dyn_behind1()
    }
    fn dyn_behind1(&mut self) -> Ty {
        if !self.marking {
            return self.dyn_ty(true);
        }
        let at = self.slot_here();
        let r = self.dyn_ty(true);
        self.marking = true;
        self.slot_type(at, r, true);
        r
    }
    fn ty_unsized1(&mut self) -> Ty {
        if crate::par::here() < self.low {
            self.deep();
        }
        let t = self.t();
        let start = self.p;
        match t.kind() {
            k::AND | k::ANDAND => {
                self.p += 1;
                if self.marking && t == k::ANDAND {
                    self.slot_ref(false);
                }
                let named = self.t().kind() == k::LIFE;
                if self.trees.on {
                    if t == k::ANDAND {
                        self.trees.life(said::Life::LeftOut);
                    }
                    if !named {
                        self.trees.life(said::Life::LeftOut);
                    }
                }
                if named {
                    self.life();
                } else {
                    self.lf |= 2;
                }
                if self.marking {
                    self.slot_ref(named);
                }
                let m = if self.eat(kw(s::MUT)) { MUTREF } else { REF };
                let inner = if self.t() == kw(s::DYN) {
                    self.dyn_behind()
                } else {
                    self.ty_unsized()
                };
                let r = self.ptr_to(inner, m);
                if t == k::ANDAND {
                    self.ptr_to(r, REF)
                } else {
                    r
                }
            }
            k::KW if t == kw(s::UNDERSCORE) => {
                if !self.holes {
                    self.err(format!(
                        "the placeholder `_` is not allowed within types on item signatures for {}",
                        crate::mistakes::item_with(self.g, self.p)
                    ));
                }
                self.p += 1;
                if self.trees.on {
                    self.trees.is(said::Of::Hole);
                }
                self.newvar(false)
            }
            k::STAR => {
                self.p += 1;
                let m = if self.eat(kw(s::MUT)) {
                    MPTR
                } else {
                    self.want(kw(s::CONST), "`const` or `mut`");
                    CPTR
                };
                let i = if self.t() == kw(s::DYN) {
                    self.dyn_behind()
                } else {
                    self.ty_unsized()
                };
                self.ptr_to(i, m)
            }
            k::LB => {
                self.p += 1;
                let e = self.ty();
                if self.eat(k::RB) {
                    return self.slice(e);
                }
                self.want(k::SEMI, "`;`");
                self.marking = false;
                // Types in the length say nothing of the array: `[u8; size_of::<&u8>()]`.
                let saying = self.trees.hush();
                let n = self.const_usize();
                self.trees.go_on(saying);
                self.want(k::RB, "`]`");
                if !e.is_local() && !Self::ln_open(n) {
                    self.intern(Tk::Array(e, n))
                } else {
                    self.mkarr(e, n)
                }
            }
            k::LP => {
                let end = self.p + t.payload();
                self.p += 1;
                if self.p == end {
                    self.p += 1;
                    return t::UNIT;
                }
                let mut l = vec![];
                let mut comma = false;
                let q = self.p;
                while self.p < end {
                    l.push(self.ty_unsized());
                    comma = self.eat(k::COMMA); // only the last may have no size

                    if l.len() > 1 {
                        if let Some(t) = l[..l.len() - 1].iter().find(|t| self.unsized_(**t)) {
                            self.no_size(*t, q);
                        }
                    }
                    if !comma && self.p != end {
                        self.err("expected `,` or `)`");
                    }
                }
                self.p += 1;
                if l.len() == 1 && !comma {
                    if self.trees.on {
                        self.trees.same();
                    }
                    l[0]
                } else {
                    self.tuple(&l)
                }
            }
            k::BANG => {
                self.p += 1;
                t::NEVER
            }
            k::LT | k::SHL => {
                self.open_lt();
                let at = std::mem::take(&mut self.impls);
                let q = self.p;
                // The reader needs those in `<&'a M as Tr>::Item`, too.
                let marking = self.marking;
                self.marking &= self.slo.rec.is_some();
                let me = self.ty_unsized();
                let own = self.just_self(q);
                let r = if self.eat(kw(s::AS)) {
                    let n = self.binds.len();
                    let b = self.trait_ref(me);
                    if self.binds.len() != n {
                        self.err("associated item constraints are not allowed here");
                    }
                    self.impls = at;
                    self.close_gt();
                    self.want(k::PATH, "`::`");
                    let n = self.ident();
                    self.slo.own_args = marking;
                    self.item_ty(b, n, self.p - 1)
                } else {
                    self.impls = at;
                    self.close_gt();
                    self.want(k::PATH, "`::`");
                    let n = self.ident();
                    self.slo.own_args = marking;
                    self.assoc_ty(me, n, own, self.p - 1)
                };
                if self.t() == k::PATH {
                    self.err("ambiguous associated type");
                }
                r
            }
            k::KW if t == kw(s::DYN) => self.dyn_ty(false),
            k::KW if matches!(t.payload(), s::FN | s::FOR | s::UNSAFE | s::EXTERN) => {
                let was = std::mem::take(&mut self.marking);
                self.for_lifetimes();
                self.marking = was;
                if t == kw(s::FOR)
                    && !matches!(self.t(), x if x == kw(s::FN) || x == kw(s::UNSAFE) || x == kw(s::EXTERN))
                {
                    return self.bare_dyn(start);
                }
                if self.trees.on {
                    self.trees.is(said::Of::Pointer);
                }
                let u = self.eat(kw(s::UNSAFE));
                let mut c = self.eat(kw(s::EXTERN));
                let mut no = 0;
                if c {
                    no = self.g.abi_no(self.p);
                    (self.p, c) = self.g.abi(self.p);
                }
                self.want(kw(s::FN), "`fn`");
                if self.t().kind() != k::LP {
                    self.err("expected `(`");
                }
                if c && G::custom(no) {
                    if !u {
                        self.err("functions with the \"custom\" ABI must be unsafe");
                    }
                    crate::cabi::custom_sig(self.g, self.p);
                }
                if self.inbody {
                    self.g.lifes.lock().unwrap().push(self.p);
                }
                let im = std::mem::replace(&mut self.impls, 0);
                let end = self.p + self.t().payload();
                self.binder(false);
                if t == kw(s::FOR) {
                    self.bind_names(start + 1);
                }
                self.slot_args();
                let mut l = self.ty_list(true);
                self.slot_out();
                let v = {
                    let e = end - (self.g.tok(end - 1) == k::COMMA) as u32;
                    self.g.tok(e - 1) == k::DOT && self.g.tok(e - 2) == k::DOT2
                };
                if v && !c {
                    fail(end - 1, "C-variadic functions must have a compatible calling convention, like `C`");
                }
                let ret = self.p + 1;
                // `str` there is one of the marks behind the result.
                l.push(if self.eat(k::ARROW) {
                    self.lf |= 1;
                    let r = self.ty_unsized();
                    if r == t::CABI {
                        self.no_size(r, ret);
                    }
                    r
                } else {
                    t::UNIT
                });
                let n = l.len() + c as usize + 2 * u as usize + 4 * v as usize + if c { no } else { 0 };
                l.resize(n, t::CABI);
                self.impls = im;
                let m = self.binder_end();
                let l = self.tuple(&l);
                self.mkfnptr(l, m)
            }
            k::IDENT | k::KW | k::PATH if t != k::PATH || !self.at_mac_path() => {
                self.p += 1;
                let sym = t.payload();
                if t == k::PATH {
                } else if self.t() != k::PATH {
                    if !self.psc.is_empty() {
                        if let Some(x) = self.psc.iter().rev().find(|x| x.0 == sym).filter(|x| {
                            x.2 == cgen::NO_CONST || !matches!(dk(self.first(self.module, sym, 0)), d::TYPE | d::ALIAS)
                        }) {
                            if x.2 != cgen::NO_CONST {
                                if self.argat != start || !matches!(self.t(), k::COMMA | k::GT | k::SHR) {
                                    fail(
                                        start,
                                        format!(
                                            "cannot find type `{}` in this scope: it is a const parameter",
                                            self.g.name(sym)
                                        ),
                                    );
                                }
                                self.cargs = true;
                            }
                            let r = x.1;
                            if self.trees.on && self.trees.params {
                                self.trees.is(said::Of::Param(r.param_number()));
                            } else if self.trees.on && sym == s::SELFTY {
                                self.trees.is(said::Of::This);
                            }
                            return r;
                        }
                    }
                    if sym == s::SELFTY && self.self_ty != Ty::NONE {
                        if self.trees.on {
                            self.trees.is(said::Of::This);
                        }
                        return self.self_ty;
                    }
                    if sym != s::SELFTY && !self.at_lt(0) {
                        let m = if start >= self.sited {
                            self.g.near(start, if self.home == NONE { self.module } else { self.home }, sym)
                        } else {
                            self.module
                        };
                        let cur = self.first(m, sym, 0);
                        if dk(cur) == d::TYPE && !self.marking && !self.trees.on {
                            return if di(cur) < t::NPRIM as usize {
                                cur.ty()
                            } else {
                                self.apply(start, cur.ty(), &[])
                            };
                        }
                    }
                } else {
                    let me = if sym == s::SELFTY && self.self_ty != Ty::NONE {
                        Some(self.self_ty)
                    } else {
                        self.psc.iter().rev().find(|x| x.0 == sym && x.2 == cgen::NO_CONST).map(|x| x.1)
                    };
                    if let Some(me) = me {
                        self.slo.own_args = std::mem::take(&mut self.marking);
                        self.p += 1;
                        let n = self.ident();
                        let r = self.assoc_ty(me, n, sym == s::SELFTY, self.p - 1);
                        if self.t() == k::PATH {
                            self.err("ambiguous associated type");
                        }
                        return r;
                    }
                }
                if sym == s::DYN && self.ident_dyn(start) {
                    self.p = start;
                    let near = matches!(self.g.tok(start - 1).kind(), k::AND | k::ANDAND | k::LIFE)
                        || self.g.tok(start - 1) == kw(s::MUT);
                    let r = self.dyn_ty(near);
                    self.nominal_ty = true;
                    return r;
                }
                let cur = self.tpath(t);
                if self.t() == k::BANG && self.g.tok(self.p - 1).kind() == k::MACID {
                    self.p = start;
                    let r = self.mac_ty_said(); // what it stands for was read as a type of its own

                    self.nominal_ty = true;
                    return r;
                }
                if dk(cur) == d::TRAIT {
                    return self.bare_dyn(start);
                }
                if self.trees.on && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
                    match dk(cur) {
                        d::TYPE => {
                            if let Some(a) = self.adt_of(cur.ty()) {
                                self.said_left_out(self.g.adts[a].lt);
                            }
                        }
                        d::ALIAS => self.said_left_out(self.g.aliases[AliasId::of(cur)].lt),
                        _ => {}
                    }
                }
                if self.marking && dk(cur) == d::TYPE && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
                    if let Some(a) = self.adt_of(cur.ty()) {
                        let lt = self.g.adts[a].lt;
                        self.slots_left_out(lt);
                    }
                }
                if self.marking && dk(cur) == d::ALIAS && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
                    let lt = self.g.aliases[AliasId::of(cur)].lt;
                    self.slots_left_out(lt);
                }
                let l = if self.at_lt(0) {
                    let n = self.binds.len();
                    self.argof = cur;
                    let l = self.targ_list();
                    if self.binds.len() != n {
                        self.no_constraints(start);
                    }
                    if l.is_empty()
                        && dk(cur) == d::TYPE
                        && di(cur) < t::NPRIM as usize
                        && self.g.tok(self.p - 2) != k::LT
                    {
                        fail(
                            start + 2,
                            format!("type arguments are not allowed on builtin type `{}`", self.g.tyname(cur.ty())),
                        );
                    }
                    l
                } else {
                    vec![]
                };
                let marking = std::mem::take(&mut self.marking);
                self.nominal_ty = dk(cur) == d::TYPE;
                match dk(cur) {
                    d::TYPE => {
                        if di(cur) < t::NPRIM as usize && l.is_empty() {
                            cur.ty()
                        } else {
                            // The defaults that it reads say nothing here.
                            let saying = self.trees.hush();
                            let r = self.apply(start, cur.ty(), &l);
                            self.trees.go_on(saying);
                            // The type of a const parameter may have been read on the way.
                            self.nominal_ty = true;
                            r
                        }
                    }
                    d::ALIAS => {
                        let types = if marking { l.clone() } else { vec![] };
                        let saying = self.trees.hush();
                        let args = if saying.on { self.tuple(&l) } else { t::UNIT };
                        let r = self.applied_alias(AliasId::of(cur), l, start, false);
                        self.trees.go_on(saying);
                        if saying.on {
                            self.trees.is(said::Of::Alias { it: AliasId::of(cur), args });
                        }
                        self.nominal_ty = false;
                        if marking {
                            (self.slo.alias, self.slo.alias_types) = (Some(AliasId::of(cur)), types);
                        }
                        r
                    }
                    d::MOD if self.p == start + 1 && dk(prim(self.g.tok(start).payload())) == d::TYPE => {
                        prim(self.g.tok(start).payload()).ty()
                    }
                    _ if self.argat == start && matches!(self.t(), k::COMMA | k::GT | k::SHR) => {
                        self.p = start;
                        let (of, i) = self.argin;
                        self.carg(of, i)
                    }
                    _ if t == kw(s::IMPL) => self.impl_ty(start),
                    _ => self.not_found(start, "type"),
                }
            }
            k::ODD if odd::wrongs(t) != 0 => {
                self.p += odd::wrongs(t);
                self.g.wrong_type()
            }
            _ => self.mac_ty_said(),
        }
    }

    /// The path at `q` is not one of a trait and says what an associated type is.
    #[cold]
    pub(super) fn no_constraints(&self, q: u32) -> ! {
        let end = (q..self.p)
            .find(|i| self.g.tok(*i).kind() == k::IDENT && self.g.tok(*i + 1) == k::EQ)
            .unwrap_or(q);
        fail(end, "associated item constraints are not allowed here")
    }
    /// Rest of a path to a type or trait whose first token `t` was consumed.
    fn tpath(&mut self, t: u32) -> Def {
        if self.p > self.sited {
            self.p -= 1;
            return self.at_site(|s| {
                s.p += 1;
                s.tpath1(t)
            });
        }
        self.tpath1(t)
    }
    #[inline(never)]
    fn tpath1(&mut self, t: u32) -> Def {
        let sym = t.payload();
        let mut cur = if t == k::PATH {
            let n = self.ident();
            self.g.colons(self.module, self.p - 1, n, 0)
        } else if sym == s::SELFTY {
            if self.self_ty == Ty::NONE || mods(self.self_ty) != 0 {
                if crate::spans::in_head_of_impl(self.g, self.p - 1) {
                    fail(self.p - 1, "`Self` is not valid in the self type of an impl block");
                }
                CompileError::new(self.p - 1, "cannot find type `Self` in this scope")
                    .with_code(411)
                    .raise();
            }
            self.self_ty.def()
        } else {
            self.first(self.module, sym, 0)
        };
        if self.g.modules[self.module as usize].globs != 0 && t.kind() == k::IDENT {
            self.using(cur, self.p - 1);
        }
        let mut sup = t == kw(s::SUPER) || t == kw(s::SELF);
        while self.t() == k::PATH {
            if self.at_lt(1) || self.peek(1).kind() == k::LP {
                self.p += 1;
                break;
            }
            let t = self.peek(1);
            self.p += 2;
            if sup && t == kw(s::SUPER) {
                cur = self.up(cur);
                continue;
            }
            sup = false;
            if cur.is_none() {
                break;
            }
            cur = self.member(cur, t.payload(), 0);
        }
        cur
    }

    // ------------------------------------------------------------ functions
    /// Parses a signature. Parameter types are appended to `out`; `params` is relative to it until
    /// the caller publishes the list, so that workers touch the shared table once per batch.
    /// Is the parameter at the cursor but a type?
    #[cold]
    #[inline(never)]
    fn unnamed(&self) -> bool {
        if self.g.crate_at(self.p).edition != "2015" && !(self.p > crate::X0 && self.g.edition_of(self.p - 1) == "2015")
        {
            return false;
        }
        let behind = match self.t().kind() {
            k::LP | k::LB => crate::lint::close(self.g, self.p) + 1,
            _ => self.p + 1,
        };
        // `(a, b): T` or `S { .. }: T`.
        if self.g.tok(behind) == k::COLON && behind > self.p + 1
            || self.t().kind() == k::IDENT && self.g.tok(behind).kind() == k::LC
        {
            self.err("patterns aren't allowed in methods without bodies");
        }
        // `&x: T`, `&&x: T` and `mut x: T` have a name. Any other pattern is read as a type.
        let q = self.p + (matches!(self.t().kind(), k::AND | k::ANDAND) || self.t() == kw(s::MUT)) as u32;
        let name = self.g.tok(q).kind() == k::IDENT
            || matches!(self.g.tok(q), t if t == kw(s::UNDERSCORE) || t == kw(s::SELF));
        !(name && self.g.tok(q + 1) == k::COLON)
    }
    pub fn signature(&mut self, f: FnId, out: &mut Vec<Ty>) {
        let g = self.g;
        let fun = g.fns.at(f);
        if matches!(fun.code.get(), FnCode::Start(_) | FnCode::Lost) {
            fun.params = List::EMPTY;
            return;
        }
        (self.p, self.module, self.self_ty) = (fun.sig, fun.module, fun.self_ty);
        let tr = fun.of_trait().is_some();
        if fun.igt | fun.gt != 0 || tr {
            let (a, b) = self.generics(fun.igt, fun.gt, tr);
            (fun.nig, fun.np) = (a as u16, b as u16);
        }
        if fun.igt | fun.gt != 0 || !fun.home.is_own() || fun.nb != 0 {
            self.scope_item(fun.home);
            (self.kb, self.pl, self.wh) = ((fun.b0, fun.nb as u32), fun.gt, fun.sig);
        } else {
            self.wh = fun.sig;
        }
        let end = self.p + self.t().payload();
        self.p += 1;
        let base = out.len();
        (self.rlx, self.szd, self.lf, self.forever) = (0, 0, 0, false);
        let mut n = 0;
        self.impls = if !fun.has_body() && fun.home.is_own() {
            0
        } else {
            opaque::ARG
        };
        while self.p < end {
            if self.t() == k::HASH {
                self.param_attrs(end);
                continue;
            }
            if n == 255 {
                self.err("too many parameters");
            }
            if n == 0 && fun.self_ty != Ty::NONE {
                let q = self.p;
                let mut m = 0;
                if self.eat(k::AND) {
                    m = REF;
                    if self.t().kind() == k::LIFE {
                        self.life();
                    }
                    if self.eat(kw(s::MUT)) {
                        m = MUTREF;
                    }
                } else if self.eat(kw(s::MUT)) && !fun.has_body() && self.t() == kw(s::SELF) {
                    fail(self.p - 1, "patterns aren't allowed in functions without bodies");
                }
                if self.eat(kw(s::SELF)) {
                    if m == 0
                        && fun.has_body()
                        && self.t() != k::COLON
                        && self.unsized_(fun.self_ty)
                        && !self.has_feat(crate::mac::UNSZ)
                        && !self.granted(self.lang_tr(La::TSIZED), fun.self_ty)
                    {
                        self.no_size(fun.self_ty, q);
                    }
                    fun.has_self = true;
                    let t = if m == 0 && self.eat(k::COLON) {
                        self.self_type(fun)
                    } else if m == 0 {
                        fun.self_ty
                    } else {
                        g.ptr_to(fun.self_ty, m)
                    };
                    out.push(t);
                    n = 1;
                    if !self.eat(k::COMMA) && self.p != end && self.t() != k::PATH {
                        self.err("expected `,` or `)`");
                    }
                    continue;
                }
                self.p = q;
            }
            let dots = |s: &Self| s.t() == k::DOT2 && s.peek(1) == k::DOT;
            if dots(self) {
                self.variadic(fun, end);
                continue;
            }
            // `fn f(u8);` in a trait, before 2018.
            let anon = (!fun.has_body() || tr) && self.peek(1) != k::COLON && self.t().kind() != k::NTO && {
                let a = tr && self.unnamed();
                if !a && !fun.has_body() {
                    self.err("patterns aren't allowed in methods without bodies");
                }
                a
            };
            if !anon {
                self.skip_to(k::COLON);
                self.p += 1;
                if dots(self) {
                    self.variadic(fun, end);
                    continue;
                }
            }
            // Without a body nothing is passed.
            let t = if !fun.has_body() || self.has_feat(crate::mac::UNSZ) && !fun.asyn {
                self.ty_unsized()
            } else {
                self.ty()
            };
            out.push(t);
            n += 1;
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,` or `)`");
            }
        }
        self.impls = 0;
        if g.feat(crate::mac::UNBOXED)
            && g.rust_call(fun)
            && !(n == 1 + fun.has_self as u32 && {
                let t = out[out.len() - 1];
                t == t::UNIT
                    || t.is_local()
                    || mods(t) == 0 && matches!(g.itself(t), Some(Tk::Tuple(..) | Tk::Param(_) | Tk::Proj(..)))
            })
        {
            fail(fun.sig, "functions with the \"rust-call\" ABI must take a single non-self tuple argument");
        }
        if !self.apb.is_empty() || self.psc.len() > fun.np as usize {
            (fun.np, fun.anon) = (self.psc.len() as u16, true);
        }
        if g.feat(crate::mac::SPLAT) {
            let i = g.splat(fun, true);
            if i != NONE
                && !{
                    let t = out[base + i as usize];
                    t == t::UNIT
                        || t.is_local()
                        || mods(t) == 0 && matches!(g.itself(t), Some(Tk::Tuple(..) | Tk::Param(_) | Tk::Proj(..)))
                }
            {
                fail(fun.sig, "cannot use `rustc_splat` attribute; the splatted argument type must be a tuple or unit");
            }
        }
        self.p += 1;
        (self.impls, self.chain) = (if !fun.has_body() { 0 } else { opaque::RET }, (f, Maybe::NONE));
        // What is left out in the result needs a look at the parameters, but mostly `&self` says what it is.
        self.lf &= 1;
        let mut own = t::UNIT;
        fun.ret = if self.eat(k::ARROW) {
            let at = self.p;
            if tr {
                self.impls = opaque::TRET;
            }
            let t = if !fun.has_body() { self.ty_unsized() } else { self.ty() };
            // The body defines an opaque type as that of any fn does.
            if tr && fun.has_body() && self.impls & opaque::MET != 0 {
                (self.p, self.impls) = (at, opaque::RET);
                own = self.ty();
            } else {
                own = t;
            }
            t
        } else {
            t::UNIT
        };
        if fun.asyn {
            fun.ret =
                self.future_of(fun.ret, fun.sig, g.flow_of(fun), tr, if !fun.has_body() { Ty::NONE } else { own });
        }
        (self.impls, fun.opaques) = (0, self.chain.1);
        if fun.opaques.is_some() && fun.cabi {
            fail(fun.sig, "unsupported: `impl Trait` in the signature of an extern fn");
        }
        let hid = |t: &Ty| !t.is_local() && g.nature(t.base()).has_any(Nature::HIDDEN);
        if hid(&fun.ret) || out[base..].iter().any(hid) {
            self.leak(fun, &out[base..]);
        }
        if fun.has_body() && self.t().kind() != k::LC && self.t() != kw(s::WHERE) {
            if self.t() == k::LT {
                self.no_constraint_of_self();
            }
            if self.t().kind() == k::IDENT && g.name(self.t().payload()).starts_with("contract_") {
                self.gate("contracts_internals", "contract internal machinery");
            }
            if self.t() == k::COLON {
                self.err("return types are denoted using `->`");
            }
            let found = crate::wording::token(g, self.p);
            let arrow = if g.tok(self.p - 1).kind() == k::RP {
                "`->`, `where`, or `{`"
            } else {
                "`where` or `{`"
            };
            self.err(format!("expected one of {arrow}, found {found}"));
        }
        if fun.code == FnCodeBits::NONE && self.t() != k::SEMI && self.t() != kw(s::WHERE) {
            self.err("expected one of `;`, `where`, or `{`");
        }
        if self.lf == 2 && fun.has_self && g.tok(fun.sig + 1) == k::AND {
            self.lf = 0;
        }
        let own = self.rlx;
        self.rlx |= self.rlx_around(fun);
        if fun.gt != 0 || fun.anon || self.rlx != 0 || self.t() == kw(s::WHERE) {
            self.fn_bounds(f, &out[base..]);
        }
        self.rlx = own;
        fun.forever = self.forever;
        fun.still = self.lf == 0
            && fun.np == 0
            && fun.opaques.is_none()
            && !self.forever
            && out[base..]
                .iter()
                .chain([&fun.ret])
                .all(|t| t.is_prim() || g.life_slots(*t) == 0);
        if self.lf != 0
            || fun.anon
            || matches!(g.tok(fun.sig - 1), k::GT | k::SHR)
                && (fun.gt == 0 || g.tok((fun.gt & !GC) + 1).kind() == k::LIFE)
        {
            g.note_life(LifeIn::Fn, f.row());
        }
    }
    /// `Self<N = u8>`, at the `<`.
    #[cold]
    fn no_constraint_of_self(&self) {
        if self.g.tok(self.p + 1).kind() == k::IDENT && self.g.tok(self.p + 2) == k::EQ {
            fail(self.p + 1, "associated item constraints are not allowed here");
        }
    }
    /// `...` at the cursor, which must be the last parameter.
    #[cold]
    fn variadic(&mut self, fun: &mut Func, end: u32) {
        if fun.has_body() && fun.cabi {
            self.varargs(fun);
        } else if !fun.cabi {
            self.err(
                "only foreign, `unsafe extern \"C\"`, or `unsafe extern \"C-unwind\"` functions may have a \
                C-variadic arg",
            );
        }
        let q = self.p;
        self.p += 2;
        self.eat(k::COMMA);
        if self.p != end {
            fail(q, "`...` must be the last argument of a C-variadic function");
        }
        fun.vari = true;
    }
    /// A definition with `...`, at the cursor: may it be one?
    #[cold]
    fn varargs(&mut self, fun: &Func) {
        if self.g.tok(self.p - 1) != k::COLON {
            self.err("missing pattern for `...` argument");
        }
        if fun.asyn {
            self.err("functions cannot be both `async` and C-variadic");
        }
        if !fun.unsaf {
            self.err("functions with a C variable argument list must be unsafe");
        }
        if fun.konst && !self.g.writes("const_c_variadic") {
            self.err("c-variadic const function definitions are unstable");
        }
        let abi = ABIS[self.g.fn_marks(fun) >> 3];
        if !matches!(abi, "C" | "C-unwind") && !self.g.nakeds.lock().unwrap().contains(&fun.body()) {
            self.err(format!("`...` is not supported for `extern \"{abi}\"` functions"));
        }
        if self.g.lang[La::VALIST as usize] == 0 {
            self.err("unsupported: C-variadic functions without the core of Rust");
        }
    }
    /// Gives what `...` stands for in a body its name: the parameter is at the cursor.
    #[cold]
    #[inline(never)]
    fn rest_param(&mut self) {
        let g = self.g;
        while self.t() == k::HASH {
            self.param_attrs(u32::MAX);
        }
        let ty = g.adts[self.lang_adt(La::VALIST)].ty;
        let ty = self.apply(self.p, ty, &[]);
        let d = self.memlocal(ty);
        // What the prologue leaves there, see `cabi::c_params`.
        if g.target.arch == crate::target::Arch::X64 {
            let a = self.mkarr(t::I64, Len::of(24));
            let a = self.memlocal(a);
            self.b.params.push(ri(a.p) as u32 | REST);
            for (to, from) in [(8, 0), (0, 8)] {
                let v = self.load(t::I64, a.p, from);
                self.store(t::I64, d.p, to, v);
            }
            let v = self.addr(a.p, 16);
            self.store(t::USIZE, d.p, 16, v);
        } else {
            let l = self.newlocal(t::USIZE, 0);
            self.b.params.push(l | REST);
            self.store(t::USIZE, d.p, 0, mk(LOC, l));
        }
        let v = L(d.p, 0);
        self.declare(ty, v, true);
        let q = if self.t() == kw(s::MUT) { self.p + 1 } else { self.p };
        let nt = g.tok(q);
        if nt.kind() == k::IDENT && g.tok(q + 1) == k::COLON && self.binds(nt.payload()) {
            if q == self.p {
                self.bound_alone(q, nt.payload(), ty);
            }
            let n = self.bsym(q, nt.payload());
            self.bound_at = q;
            self.push_var(n, ty, v);
        } else {
            self.bind_base = self.undo.len();
            let q = self.p;
            let (b0, k0) = (self.pends(), self.pn.len());
            self.pat1(E::new(ty, v), 0, 0);
            self.irrefutable(ty, k0, q, exh::PARAM);
            self.matched(b0);
        }
    }
    /// The type after `self:`.
    #[cold]
    fn self_type(&mut self, fun: &Func) -> Ty {
        let q = self.p;
        let t = if !fun.has_body() { self.ty_unsized() } else { self.ty() };
        if t == fun.self_ty || mods(t) != 0 && self.der(t).1 == fun.self_ty && self.der(t).0 <= MUTREF {
            return t;
        }
        // That each step has a `Deref` is checked once impls are known.
        self.g.mark(fun.name, ODD);
        self.g.odds.lock().unwrap().push((q, t, fun.self_ty));
        t
    }
    /// Notes that a fn is visible in more places than a type in its signature.
    #[cold]
    fn leak(&self, fun: &mut Func, l: &[Ty]) {
        let g = self.g;
        let v = match fun.of_trait() {
            Some(t) => {
                let t = &g.traits[t];
                g.names.get(t.module, t.name).tvis
            }
            _ if !fun.home.is_own() => return,
            _ if fun.self_ty != Ty::NONE => fun.vis,
            _ => g.names.get(fun.module, fun.name).vvis,
        };
        // As a module this would be one far behind the table.
        assert!(v & LEAK == 0);
        if l.iter().chain([&fun.ret]).any(|t| g.hidden(*t, v).is_some()) {
            fun.vis |= LEAK;
        }
    }
    /// Appends the fn's own bounds to those of its impl.
    #[inline(never)]
    fn fn_bounds(&mut self, f: FnId, sig: &[Ty]) {
        let g = self.g;
        let fun = g.fns.at(f);
        let mut l = g.bounds.slice(fun.b0 as usize, fun.nb as usize).to_vec();
        self.sized = false;
        self.where_bounds(&mut l);
        // `where Self: Copy` asks for a size too.
        fun.sized = self.sized || fun.of_trait().is_some() && g.asks_size(t::PARAM0, &l[fun.nb as usize..]);
        // `<I: Iterator<Item = impl A>>`: one more parameter, as for an argument.
        if fun.gt != 0 && (fun.has_body() || !fun.home.is_own()) {
            self.impls = opaque::ARG;
        }
        self.param_bounds(fun.gt, &mut l, false);
        self.impls = 0;
        if self.psc.len() > fun.np as usize {
            (fun.np, fun.anon) = (self.psc.len() as u16, true);
        }
        l.append(&mut self.apb);
        self.rlx &= !self.szd;
        let (value, unsz) = (fun.has_body(), self.has_feat(crate::mac::UNSZ));
        let mut at = 0;
        let looked = crate::glob::guard(|| {
            for t in sig {
                self.sized_args(*t, &l, fun.sig, value && !unsz);
                at += 1;
            }
            self.sized_args(fun.ret, &l, fun.sig, value);
        });
        if let Err(mut e) = looked {
            e.tok = crate::spans::sig_type(g, fun.sig, at);
            e.raise();
        }
        if l.len() == fun.nb as usize {
            return;
        }
        self.sigf.push((f, self.sigb.len() as u32, l.len() as u32));
        self.sigb.extend(l);
    }
    /// Compiles a body to IR in `self.b`.
    pub fn func(&mut self, f: FnId) {
        self.read_body(f);
        if self.tl_on {
            // It makes no code: what it asks in vain does not matter.
            let _asked = opaque::Asked::none();
            self.check_trail(self.g.fns[f].name);
        }
        if self.g.fns[f].np != 0 {
            crate::glob::GENERIC.set(false);
        }
    }
    /// The same without the borrow checker.
    pub fn read_body(&mut self, f: FnId) {
        let _reading = if f < self.g.base.fns {
            Some(crate::pre::Reading::body(
                f.bits(),
                if self.thunk {
                    4
                } else {
                    self.wide as u32 | (self.cread as u32) << 1
                },
            ))
        } else {
            None
        };
        crate::glob::GENERIC.set(self.g.fns[f].np != 0);
        let _asked = opaque::Asked::none();
        let noted = crate::lint::OfBody::begin();
        self.retry(|s| {
            if s.g.fns[f].opaques.is_none() {
                s.func_(f.into());
                s.asked_in_vain(f.into());
            } else {
                s.uncover(f);
                while s.asked_in_vain(f.into()) {
                    s.fresh_start();
                    s.uncover(f);
                }
            }
        });
        noted.keep(self.g);
    }
    pub(super) fn func_(&mut self, f: FnId) {
        self.strict = false;
        self.safe = false;
        self.unfat();
        self.func1(f);
        if self.guess {
            let safe = self.need_safe;
            self.strict = true;
            self.func1(f);
            self.strict = false;
            if !safe {
                self.func1(f);
            }
            self.need_safe |= safe;
        }
        if self.need_safe {
            self.safe = true;
            self.func1(f);
        }
        self.settle_fat((), |s| s.func1(f));
        self.safe = false;
    }
    /// Where the result and the parameters of the body will be.
    #[inline(always)]
    pub(super) fn params(&mut self, ptys: &[Ty], fret: Ty, cabi: bool) -> Vec<V> {
        if self.cls(fret) == Cls::Agg || cabi && self.is_fat(fret) {
            let l = self.newlocal(t::USIZE, 0);
            self.b.sret = mk(LOC, l);
            self.rdst = Dst { p: self.b.sret, off: 0 };
            if cabi || self.regs(fret) {
                self.gret = self.b.sret;
                self.rdst = self.memlocal(fret);
            }
        }
        // First give every parameter its registers, then bind patterns.
        let mut pls = std::mem::take(&mut self.pls);
        pls.clear();
        for &ty in ptys {
            if self.unsz && self.unsized_(ty) {
                let v = self.unsized_param(ty);
                pls.push(v);
                continue;
            }
            let v = match self.cls(ty) {
                Cls::Unit => {
                    if self.b.win {
                        let l = self.newlocal(ty, 0);
                        self.b.params.push(l);
                    } // it takes a place

                    Unit
                }
                Cls::Agg | Cls::Fat if cabi => {
                    let d = self.memlocal(ty);
                    self.b.params.push(ri(d.p) as u32);
                    L(d.p, 0)
                }
                Cls::Scalar => {
                    let l = self.newlocal(ty, 0);
                    self.b.params.push(l);
                    Var(l)
                }
                Cls::Fat => {
                    let l = self.newlocal(t::USIZE, 0);
                    self.newlocal(t::USIZE, 0);
                    self.b.params.extend([l, l + 1]);
                    Var(l)
                }
                Cls::Agg if self.regs(ty) => {
                    let d = self.memlocal(ty);
                    self.reg_param(ty, ri(d.p) as u32);
                    L(d.p, 0)
                }
                Cls::Agg => {
                    let l = self.newlocal(t::USIZE, OWNED);
                    self.b.params.push(l);
                    L(mk(LOC, l), 0)
                }
            };
            pls.push(v);
        }
        pls
    }
    /// A parameter without a size: two locals lead to where it is.
    #[cold]
    fn unsized_param(&mut self, ty: Ty) -> V {
        let l = self.newlocal(t::USIZE, 0);
        self.newlocal(t::USIZE, 0);
        self.b.params.extend([l, l + 1]);
        if self.nd(ty) && self.p != 0 {
            fail(self.p, "unsupported: a parameter without a size that needs drop");
        }
        F(mk(LOC, l), mk(LOC, l + 1))
    }
    /// The parameter in memory local `l` arrives in registers, as far as is known.
    pub(super) fn reg_param(&mut self, ty: Ty, l: u32) {
        let t = self.moves(ty);
        if t == Ty::NONE {
            self.b.params.push(l | PARAMT);
        } else if self.g.is_fat(t) {
            self.b.params.extend([l | PM_LO << 30, l | PM_HI << 30]);
        } else if !self.g.is_unit(t) {
            self.b.params.push(l | PM_LO << 30);
        }
    }
    /// Reads the parameters of the fn at the cursor, and gives them their names.
    #[inline(always)]
    fn bind_params(&mut self, fun: &Func, ptys: &[Ty], pls: &[V]) {
        let g = self.g;
        for i in 0..fun.params.len() {
            while self.t() == k::HASH {
                self.param_attrs(u32::MAX);
            }
            let ty = ptys[i as usize];
            let v = pls[i as usize];
            if i == 0 && fun.has_self {
                while self.t() != kw(s::SELF) {
                    self.p += 1;
                }
                let n = self.bsym(self.p, s::SELF);
                self.bound_at = self.p;
                while self.t() != k::COMMA && self.t() != k::RP {
                    self.p = match self.t().kind() {
                        k::LT | k::SHL => g.skip_angles(self.p),
                        k::LP | k::LB | k::NTO => self.p + self.t().payload() + 1,
                        _ => self.p + 1,
                    };
                }
                self.push_var(n, ty, v);
                if self.tl_on {
                    let q = self.bound_at;
                    self.tl_let(q, ty, trail::K::Param);
                    self.tl.params.push((0, self.tl.nodes.len() as u32 - 1));
                }
                if self.dr {
                    self.declare(ty, v, true);
                }
                self.eat(k::COMMA);
                continue;
            }
            let q = if self.t() == kw(s::MUT) { self.p + 1 } else { self.p };
            if self.dr {
                self.declare(ty, v, true);
            }
            let nt = g.tok(q);
            let anon = g.tok(q + 1) != k::COLON && fun.of_trait().is_some() && self.unnamed();
            if anon {
            } else if nt.kind() == k::IDENT && g.tok(q + 1) == k::COLON && self.binds(nt.payload()) {
                if q == self.p {
                    self.bound_alone(q, nt.payload(), ty);
                }
                let n = self.bsym(q, nt.payload());
                self.bound_at = q;
                self.push_var(n, ty, v);
                self.p = q;
                if self.tl_on {
                    self.tl_let(q, ty, trail::K::Param);
                    self.tl.params.push((i, self.tl.nodes.len() as u32 - 1));
                }
            } else {
                self.bind_base = self.undo.len();
                let q = self.p;
                if self.tl_on {
                    self.tl_scrut(ty, q, true);
                    self.tl.params.push((i, self.tl.sc.node));
                }
                let (b0, k0) = (self.pends(), self.pn.len());
                self.pat1(E::new(ty, v), 0, 0);
                self.irrefutable(ty, k0, q, exh::PARAM);
                self.matched(b0);
                if self.t() != k::COLON {
                    self.err("expected `:`");
                }
                self.p = q;
            }
            if !anon {
                self.skip_to(k::COLON);
            }
            while self.p < fun.sig + g.tok(fun.sig).payload() && self.t() != k::COMMA {
                if matches!(self.t().kind(), k::LP | k::LB) {
                    self.p += self.t().payload();
                }
                if self.at_lt(0) {
                    self.p = self.g.skip_angles(self.p);
                } else {
                    self.p += 1;
                }
            }
            self.p += 1;
        }
    }
    /// The library is made without checks for overflow, as that which comes with rustc, whatever the program is made
    /// with. Those of its fns and closures that have `#[rustc_inherit_overflow_checks]`, such as `pow` and `+` as a
    /// method, do as the program does. Is it missing before the item whose name is before `q`?
    #[cold]
    pub(super) fn unmarked(&self, q: u32) -> bool {
        let Some(n) = self.g.syms.find("rustc_inherit_overflow_checks") else {
            return true;
        };
        let mut q = q - 1;
        loop {
            q -= 1;
            match self.g.tok(q).kind() {
                k::SEMI | k::LC | k::RC => return true,
                k::IDENT if self.g.tok(q).payload() == n => return false,
                _ => {}
            }
        }
    }
    fn func1(&mut self, f: FnId) {
        self.reset();
        crate::lint::OfBody::again();
        if self.g.lines {
            self.first_line(f);
        }
        if self.g.bck != 0 {
            self.tl_on = self.to_check(f);
            self.tl.clear();
        }
        self.fast = crate::load::X0;
        let g = self.g;
        if g.lint.on || self.watching || g.fns[f].unsaf && g.lint.wants(crate::lint::l::unsafe_op_in_unsafe_fn) {
            self.begin_facts(f.into());
        }
        let fun = &g.fns[f];
        let (mut fret, mut me) = (fun.ret, fun.self_ty);
        (self.inbody, self.holes, self.uns) = (true, true, fun.unsaf && !fun.feat);
        if let Some(l) = &mut self.lnt {
            l.open = self.uns && self.g.lint.wants(crate::lint::l::unsafe_op_in_unsafe_fn);
            self.uns &= !l.open;
        }
        (self.gener, self.ghost) = (fun.np != 0, false);
        self.cur = Some(f);
        if f < g.base.fns || fun.konst && fun.np != 0 {
            self.drops_on();
        }
        self.openp = if self.wide { self.relaxed_of(f) } else { 0 };
        self.unsz = self.has_feat(crate::mac::UNSZ) && !fun.asyn;
        if fun.np != 0 && !fun.derived() {
            self.module = fun.module;
            self.generics(fun.igt, fun.gt, fun.of_trait().is_some());
            if fun.anon {
                for i in self.psc.len() as u32..fun.np as u32 {
                    self.psc.push((opaque::NONAME, Ty::param(i), cgen::NO_CONST));
                }
            }
        }
        if !fun.home.is_own() || fun.nb != 0 {
            if fun.home.is_impl() {
                self.check_impl_fn(fun);
            }
            self.assume_fn(fun);
            if fun.home.is_impl() && self.tl_on {
                let tf = g.names.get(Owner::of_trait(g.timpls[fun.home.expect_impl()].tr), fun.name).val;
                self.check_fits(f, FnId::of(tf));
            }
        }
        let mut ptys = g.list(fun.params);
        let mut nptys: Vec<Ty>;
        if fun.np != 0 {
            fret = self.nz(fret);
            if ptys.iter().any(|t| g.hasj(*t)) {
                nptys = ptys.iter().map(|t| self.nz(*t)).collect();
                ptys = &nptys;
            }
            if fun.self_ty != Ty::NONE && (!self.defs.is_empty() || g.hasj(fun.self_ty)) {
                me = self.nz(fun.self_ty);
                self.self_ty = me;
            }
        } else if fun.opaques.is_some() {
            fret = self.nz(fret);
        }
        (self.inner, self.kctx) = (
            fun.inner,
            fun.konst
                && !(self.g.feat(crate::mac::RUSTC)
                    && crate::collect::fn_attr(self.g, f, "rustc_do_not_const_check").is_some()),
        );
        (self.p, self.module, self.self_ty, self.ret) = (fun.sig + 1, fun.module, me, fret);
        if fun.opaques.is_some() {
            self.ret = self.hide(f);
            if !self.defs.is_empty() && ptys.iter().any(|t| g.hasj(*t)) {
                nptys = ptys.iter().map(|t| self.nz(*t)).collect();
                ptys = &nptys;
            }
        }
        self.b.ret = fret;
        (self.b.cabi, self.b.win) = (fun.cabi, fun.win);
        self.b.track = fun.track;
        let core = g.in_lib(fun.module);
        self.ub = g.ub && !core;
        if core {
            use crate::pre::*;
            self.b.lib = g.libopt as u8 * OPT | if self.unmarked(fun.sig) { NOCHK } else { DEPENDS };
        } else if fun.module < g.root.peek() {
            self.b.lib = self.checks(fun);
        }
        if fun.track && self.g.loud && !self.g.rt {
            self.b.def = self.g.srcpos(self.g.fn_start(fun));
        }
        self.unw = self.bdr && (g.unwind || g.unwinds && g.in_lib(fun.module));
        if g.unwinds && fun.cabi && !fun.derived() {
            self.b.stop = if f.bits() == g.lang[La::UNWDROP as usize] {
                crate::unwind::kind::DROP
            } else if !g.lets_out(fun)
                && (!g.in_core(fun.module) || fun.module == g.fns[FnId::at(g.lang[La::UNWPERS as usize])].module)
            {
                crate::unwind::kind::ABORT
            } else {
                0
            };
        }
        // It is read if it says what an opaque type is.
        if fun.nb != 0 && fun.opaques.is_none() && !fun.derived() && !self.trial && self.vain(fun) {
            if g.own(fun.sig) {
                self.misfit(f);
            }
            self.b.ret = t::UNIT;
            self.p = fun.body();
            self.raw(op::TRAP, 0, t::UNIT, 0, 0);
            self.dead = true;
            return self.finish();
        }
        if fun.cabi && !fun.win && !fun.derived() {
            self.c_vectors(ptys, fret, fun.sig - 1, false);
        }
        let pls = self.params(ptys, fret, fun.cabi);
        if self.thunk {
            return self.pass_on(f, ptys, pls);
        }
        if fun.derived() {
            let l: Vec<Ty> = ptys.to_vec();
            match fun.code.get() {
                FnCode::Constructor(x) => self.ctor_body(x, fret, &l, &pls),
                FnCode::Start(_) => {
                    let l: Vec<E> = l.iter().zip(&pls).map(|(t, v)| E::new(*t, *v)).collect();
                    if g.testing.peek() {
                        self.tests(&l);
                    } else if g.procmac.peek() {
                        self.macros(&l);
                    } else {
                        self.start(&l);
                    }
                }
                FnCode::NoAlloc => self.ret_(Self::unit()),
                FnCode::Alloc(which) => self.galloc_body(which, &l, &pls),
                _ => self.derived(f, &l, &pls),
            }
            self.pls = pls;
            return self.finish();
        }
        if fun.asyn {
            let v0 = self.vars.len();
            for (ty, v) in ptys.iter().zip(&pls) {
                if self.dr {
                    self.declare(*ty, *v, true);
                }
                self.vars.push(E::new(*ty, *v));
            }
            let kind = g.flow_of(fun);
            let (out, d) = (if kind == CloKind::Async { self.aout } else { t::UNIT }, self.rdst);
            let e = self.coroutine(
                Flow { kind, yt: self.aout, rt: Ty::NONE },
                fun.sig,
                true,
                out,
                d,
                None,
                |s| {
                    s.coro.tk = fun.body();
                    (0..ptys.len()).map(|i| s.argument((v0 + i) as u32)).collect::<Vec<V>>()
                },
                |s, pls| {
                    let u = s.undo.len();
                    s.bind_params(fun, ptys, &pls);
                    if (u..s.undo.len()).any(|i| s.undo[u..i].iter().any(|x| x.0 == s.undo[i].0)) {
                        s.err("two parameters have the same name");
                    }
                    s.p = fun.body();
                },
            );
            self.pls = pls;
            self.ret_(e);
            return self.finish();
        }
        self.bind_params(fun, ptys, &pls);
        if fun.vari {
            self.rest_param();
        }
        self.pls = pls;
        if self.undo.iter().any(|x| x.1 != 0) {
            self.err("two parameters have the same name");
        }
        self.p = fun.body();
        let byval = !fun.home.is_own() && fun.of_trait().is_some_and(|t| !fun.sized && !g.self_sized(t));
        let rt = self.ret;
        let d = self.rdst;
        let e = self.block(if rt == t::NEVER { Ty::NONE } else { rt }, d);
        self.p = self.tail;
        if !self.dead {
            if self.sh(e.ty()) == t::UNIT && rt != t::UNIT {
                self.must(rt, e.ty());
            }
            self.ret_(e);
        } else if e.ty() != rt {
            self.coerce(e, rt);
        }
        self.finish();
        if byval && !self.unsz {
            self.check_unsized(fun.body());
        } else if self.gener && !self.wide && fun.np != 0 && !g.in_core(self.module) {
            self.check_values(fun.body());
        }
        if self.kctx {
            self.const_drops(fun.body());
        }
        if self.g.growing.peek() && !self.of_lib() {
            self.endless_drops(fun.body());
        }
    }
    /// May what the `let` at `at` declares, an array of very many elements, be as big as it is?
    #[cold]
    fn too_big(&mut self, at: u32) {
        self.huge = false;
        let Some(ty) = self.vars.last().map(|v| self.norm(v.ty(), true)) else {
            return;
        };
        if self.conc(ty) {
            crate::glob::moved(0, || at + 1, || self.g.layout(ty));
        }
    }
    /// Has `t` nothing to drop but what is bounded by `Destruct`? Whether that is `[const]` is not looked at.
    fn const_drop(&self, t: Ty) -> bool {
        if !self.nd(t) {
            return true;
        }
        let d = self.g.lang[La::DESTRUCT as usize];
        if self.is_param(t) {
            return d != 0 && self.env.iter().any(|b| b.tr == TraitId::at(d) && self.sh(b.args) == t);
        }
        if let (0, false, Tk::Array(of, _)) = (mods(t), t.is_local(), self.g.kind(t)) {
            return self.const_drop(of);
        }
        mods(t) == 0
            && !t.is_local()
            && !matches!(self.g.itself(t), Some(Tk::Proj(..) | Tk::Dyn(..) | Tk::Tuple(..)))
            && self.adt_of(t).is_none_or(|a| {
                let a = &self.g.adts[a];
                a.drop.get().is_none_or(|im| {
                    self.g.timpls[im].konst && (!self.g.in_lib(a.module) || self.g.writes("const_destruct"))
                })
            })
            && self.g.drop_fields(t).iter().all(|x| self.const_drop(x.2))
    }
    /// Has every value of type `t` something to drop that is no `const`? One of an enum may have none.
    #[cold]
    fn sure_drop(&self, t: Ty) -> bool {
        if mods(t) != 0 || t.is_local() || self.const_drop(t) {
            return false;
        }
        if self.is_param(t) {
            return true;
        }
        let g = self.g;
        if let Some(Tk::Array(of, n)) = g.itself(t) {
            return !n.is_zero() && self.sure_drop(of);
        }
        if let Some(a) = self.adt_of(t) {
            let a = &g.adts[a];
            if a.drop
                .get()
                .is_some_and(|im| !g.timpls[im].konst || g.in_lib(a.module) && !g.writes("const_destruct"))
            {
                return true;
            }
            if a.is_enum() {
                return false;
            }
        }
        matches!(g.itself(t), Some(Tk::App(..) | Tk::Struct(_) | Tk::Tuple(..) | Tk::Closure(..)))
            && g.drop_fields(t).iter().any(|x| self.sure_drop(x.2))
    }
    /// Rejects a constant or `const fn` that drops a parameter, or only what is left of it, as rustc knows of no parts,
    /// what surely needs it, or what a `&mut` may have changed. Other values may turn out to need none, which shows
    /// when it runs.
    pub(crate) fn const_drops(&mut self, tk: u32) {
        if self.b.ndrops != 0 && !self.of_lib() {
            self.const_drops1(tk);
        }
    }
    #[cold]
    fn const_drops1(&mut self, tk: u32) {
        let knows_parts = self.g.writes("const_precise_live_drops");
        let lent: Vec<usize> = self
            .lents
            .iter()
            .filter_map(|p| {
                let mut p = *p;
                while rk(p) == TMP {
                    let i = self.b.insts.get(ri(p))?;
                    if !matches!(i.op, op::FIELD | op::PADD | op::ELEM) {
                        return None;
                    }
                    p = i.a;
                }
                matches!(rk(p), LOC | ADDR).then_some(ri(p))
            })
            .collect();
        let mut wrong = vec![];
        for i in &self.b.insts {
            if i.op == op::DROP
                && i.x & DF_ONCE == 0
                && !(knows_parts && i.x & DF_OPEN != 0)
                && (matches!(rk(i.a), LOC | ADDR)
                    && (self.b.params.iter().any(|p| (p & 0x3fff_ffff) as usize == ri(i.a)) || lent.contains(&ri(i.a)))
                    // Moved in parts, so there were some.
                    || i.x & DF_OPEN != 0
                    || self.sure_drop(self.norm(i.ty, true)))
                && !self.const_drop(self.norm(i.ty, true))
            {
                let of_temp = self.temps.iter().rev().find(|temp| ri(i.a) == temp.0 as usize);
                let tk = of_temp.map_or(tk, |temp| temp.1);
                wrong.push((self.named_at(i.a, tk), self.tn(i.ty)));
            }
        }
        wrong.sort();
        wrong.dedup();
        let mut errors = wrong.into_iter().map(|(at, of)| {
            CompileError::new(at, format!("destructor of `{of}` cannot be evaluated at compile-time")).with_code(493)
        });
        if let Some(first) = errors.next() {
            self.others = errors.collect();
            first.raise();
        }
    }
    /// Rejects a provided body that has a value of type `Self`, or passes `Self` as a type argument, though it may not
    /// be `Sized`.
    #[inline(never)]
    fn check_unsized(&self, tk: u32) {
        let g = self.g;
        let holds = |t: Ty| {
            let t = self.norm(t, true);
            g.holds_self(t, true)
        };
        // `Self` itself may go where the callee takes it.
        let calls = self.b.gcalls.iter().any(|&(f, a, n)| {
            let f = f.expect_fn();
            let own = (g.fns[f].of_trait().is_some() && !g.fns[f].sized) as u32;
            (own..n).any(|i| {
                let t = self.b.gargs[(a + i) as usize];
                holds(t) && !(self.norm(t, true) == t::PARAM0 && i < 64 && self.relaxed_of(f) >> i & 1 != 0)
            })
        });
        if calls || self.b.locals.iter().any(|l| holds(l.ty)) {
            fail(tk, "the size for values of type `Self` cannot be known at compilation time");
        }
    }
    /// Rejects a body that has a value whose type is a parameter that may have no size.
    #[inline(never)]
    fn check_values(&mut self, tk: u32) {
        // Each variable is told where it is named.
        let named: Vec<NamedValue> = self.named_values.drain(..).collect();
        for NamedValue { tok, ty } in named {
            let ty = self.norm(ty, true);
            let told = if mods(ty) == 0 {
                guard(|| self.check_value(ty, tok)).err()
            } else {
                None
            };
            self.others.extend(told);
        }
        if !self.others.is_empty() {
            self.others.remove(0).raise();
        }
        for i in 0..self.b.locals.len() {
            if self.unsz && self.b.params.iter().any(|p| (p & 0x3fff_ffff) as usize == i) {
                continue;
            }
            let mut t = self.b.locals[i].ty;
            if t < t::PARAM0 || t == Ty::NONE || mods(t) != 0 {
                continue;
            }
            if t.is_local() {
                t = self.norm(t, true);
            }
            self.check_value(t, tk);
        }
    }
    /// The same for the type `t` of a value.
    fn check_value(&mut self, t: Ty, tk: u32) {
        let e = self.open_end(t);
        let i = e.param_number();
        if (i < 64 && self.relaxed_of(self.cur.unwrap().into()) >> i & 1 != 0 || mods(e) == 0 && self.g.open_proj(e))
            && !self.env_asks_size(e)
        {
            self.no_size(t, tk);
        }
    }
    /// The parameter or associated type that `t` ends in, if it depends on that whether it has a size; else some other
    /// type. An impl may say what the associated type is: `<Owned<N> as Storage>::Buffer`.
    fn open_end(&mut self, mut t: Ty) -> Ty {
        loop {
            while mods(t) == 0 && !t.is_local() && !t.is_prim() && self.g.tail(t) == OPEN_TAIL {
                t = self.g.tail_type(t);
            }
            if !self.g.open_proj(t) {
                return t;
            }
            let told = self.nz(t);
            if told == t {
                return t;
            }
            t = told;
        }
    }
    /// Constant initialiser: returns the value if it folded, else leaves the value for `store_init`.
    pub fn const_init(&mut self, ty: Ty) -> Option<i64> {
        self.const_expr(ty, false, false).1
    }
    /// The same for an operand.
    pub fn const_one(&mut self, ty: Ty) -> Option<i64> {
        let (t, v) = self.const_expr(ty, true, false);
        self.unify(t, ty);
        v
    }
    /// Reads an expression into local 0, or if `one` an operand, for which `ty` is but a hint, or just a `block`.
    /// Returns its type, and the value if that is a known number.
    fn const_expr(&mut self, ty: Ty, one: bool, block: bool) -> (Ty, Option<i64>) {
        (self.d.ext, self.d.lim) = (self.dr, 0);
        self.holes = true;
        self.newlocal(ty, MEM);
        let d = Dst { p: mk(ADDR, 0), off: 0 };
        let e = if block {
            self.primary(ty, d)
        } else if !one || std::mem::take(&mut self.whole) {
            self.expr(ty, d)
        } else if self.dr {
            self.unary::<true>(ty, d)
        } else {
            self.unary::<false>(ty, d)
        };
        let e = if one {
            let e = self.behind(e);
            let e = if !self.prom && ty != Ty::NONE && !ty.is_local() && mods(ty) != 0 {
                self.coerce(e, ty)
            } else {
                e
            };
            self.b.locals[0].ty = e.ty();
            e
        } else {
            self.coerce(e, ty)
        };
        // What is borrowed is the place: its value is no move out of it.
        self.within = match e.v() {
            L(p, o) | M(p, o) if one && rk(p) == OBJ && self.g.ob(ri(p)).cst => Some((p, o)),
            _ => None,
        };
        let e = if self.prom && !self.nd(e.ty()) {
            self.pre0::<false>(e)
        } else {
            e
        };
        let e = self.rv(e);
        self.leave(0);
        self.cinit = e.v();
        (e.ty(), if let S(r) = e.v() { self.b.cval(r) } else { None })
    }
    pub fn store_init(&mut self, ty: Ty) {
        let v = self.cinit;
        self.put(Dst { p: mk(ADDR, 0), off: 0 }, E::new(ty, v));
    }
    /// Resolves inference results for codegen.
    pub fn finish(&mut self) {
        self.far_ends();
        self.b.ltres.clear();
        if !self.pending.is_empty()
            || !self.divs.is_empty()
            || !self.opens.is_empty()
            || self.hides
            || !self.reps.is_empty()
            || !self.anys.is_empty()
            || !self.numeq.is_empty()
            || !self.casts.is_empty()
        {
            self.drain();
        }
        if !self.lt.is_empty() {
            let mut un = false;
            for i in 0..self.lt.len() {
                let r = self.norm(Ty::local(i as u32), true);
                un |= r.is_local();
                self.b.ltres.push(r);
                if !r.is_local() {
                    self.lt[i] = Lt::Link(r);
                }
            }
            // It is read again, see `late_cast`.
            if !self.casts.is_empty() {
                self.pclos.clear();
                self.unlike.clear();
                self.later.clear();
                self.trans.clear();
                self.unsized_values.clear();
                self.simds.clear();
                return;
            }
            if un {
                self.unsolved();
            }
            if !self.asms.is_empty() {
                self.asm_settle();
            }
            for &(v, _) in &self.late {
                if self.norm(self.vars[v as usize].ty(), true).is_local() {
                    fail(self.p - 1, "type annotations needed");
                }
            }
        }
        if !self.b.gcalls.is_empty() {
            self.settle_calls();
        }
        if !self.need_size.is_empty() {
            self.check_need_size();
        }
        for &(ty, tk) in &self.negs {
            let t = self.norm(ty, true);
            if !is_signed(t) && !is_float(t) && t != t::NEVER {
                let of_index = self.results.iter().find(|x| x.0 + 2 == tk && self.g.tok(x.0).kind() == k::LB);
                if let Some(&(_, container)) = of_index {
                    self.negative_index(container, tk);
                }
                self.no_unary(t, tk);
            }
        }
        if !self.ptr_casts.is_empty() {
            self.settle_casts();
        }
        for &(ty, v, tk) in &self.lits {
            let t = self.norm(ty, true);
            if is_int(t) {
                self.fits(t, v, tk);
            }
        }
        if !self.chk.is_empty() {
            self.check_matches();
        }
        if !self.odds.is_empty() {
            self.settle_odds(0);
        }
        if self.dr {
            self.elab();
            self.share_ends();
        }
        if !self.later.is_empty() {
            self.check_later();
        }
        if !self.unsized_values.is_empty() {
            self.check_unsized_values();
        }
        if self.risk.0.get() != NONE {
            fail(self.risk.0.get(), self.risk.1.take());
        }
        if !self.simds.is_empty() {
            self.check_simds();
        }
        if !self.pclos.is_empty() {
            self.finish_closures();
        }
        // What closures take along is known only now.
        if !self.trans.is_empty() {
            self.check_trans();
        }
        if !self.iconsts.is_empty() {
            self.finish_consts();
        }
        if self.hides {
            self.settled_hid();
        }
        self.b.late = self.opqs;
        if !self.sures.is_empty() {
            self.doubts();
        }
        if !self.stars.is_empty() || !self.refcasts.is_empty() {
            self.stars.clear();
            self.refcasts.clear();
            self.nulls.clear();
        }
        if self.lnt.is_some() {
            self.pattern_habits();
            self.endless_calls();
            if self.g.lint.wants(crate::lint::l::unreachable_patterns) {
                self.unreached_patterns();
            }
            self.end_facts();
        }
        if !self.b.arrs.is_empty() {
            crate::arrays::arrays(self.g, &mut self.b);
        }
    }
    #[cold]
    fn unsolved(&self) {
        // Unresolved, but does it matter?
        let bad = |t: Ty| t != Ty::NONE && t.is_local() && self.b.ltres[t.local_number() as usize].is_local();

        if self.b.locals.iter().any(|l| bad(l.ty))
            || self.b.insts.iter().any(|i| {
                bad(i.ty) || matches!(i.op, op::CAST | op::ACONST | op::ACADDR | op::FNADDR) && bad(Ty::of_bits(i.b))
            })
        {
            let known = self.opent.get() != 0;
            self.nothing_tells(if known { self.opent.get() } else { self.p }.saturating_sub(1));
        }
    }
    #[inline(always)]
    fn settle_calls(&mut self) {
        for i in 0..self.b.gargs.len() {
            let r = self.norm(self.b.gargs[i], true);
            if r.is_local() {
                self.nothing_tells(self.p.saturating_sub(1));
            }
            self.b.gargs[i] = r;
        }
        let mut own = None;
        for c in &self.b.gcalls {
            for t in &self.b.gargs[c.1 as usize..(c.1 + c.2) as usize] {
                if self.g.nature(t.base()).has_any(Nature::HIDDEN) {
                    self.see_arg(*t, c);
                }
            }
            // `Self` of a trait may have no size, unless the fn says so; bounds of the trait are looked at elsewhere.
            let callee = c.0.expect_fn();
            let f = &self.g.fns[callee];
            let skip = (f.of_trait().is_some() && !f.sized) as u32;
            if skip != 0
                && callee >= NBF
                && f.has_self
                && self.g.has_dyn()
                && self.g.first_param(f) == t::PARAM0
                && self.g.no_size(self.b.gargs[c.1 as usize])
            {
                fail(
                    self.p.saturating_sub(1),
                    format!("cannot move a value of type `{}`", self.g.tyname(self.b.gargs[c.1 as usize])),
                );
            }
            for i in c.1 + skip..c.1 + c.2 {
                self.sized_arg(callee, i - c.1, self.b.gargs[i as usize], &mut own);
            }
        }
    }
}
/// Does the definition of type `a` say `?Sized` of its parameter `i`?
#[cold]
pub fn relaxed(g: &G, a: AdtId, i: u32) -> bool {
    let x = &g.adts[a];
    relaxed_in(g, x.gt, x.wh, i)
}
/// Is it an operator for two values that a trait stands for, but for the comparisons?
fn is_operator(t: u32) -> bool {
    matches!(t.kind(), k::STAR | k::SLASH | k::PCT | k::PLUS | k::MINUS | k::SHL | k::SHR | k::AND | k::XOR | k::OR)
}
/// The last word of the path behind the `?` at `q`.
fn unasked(g: &G, q: u32) -> u32 {
    let mut q = q + 1 + (g.tok(q + 1) == k::PATH) as u32;
    while g.tok(q + 1) == k::PATH {
        q += 2;
    }
    q
}
/// The same for parameter `i` of the list at `gt` with the `where` at `wh`, or 0.
#[cold]
pub fn relaxed_in(g: &G, gt: u32, wh: u32, i: u32) -> bool {
    let mut l = vec![];
    let (_, end) = g.generics(gt, |n, _| l.push(n));
    let n = l[i as usize];
    let gt = gt & !GC;
    [(gt + 1, end), (wh, u32::MAX)].into_iter().any(|(mut q, end)| {
        let mut on = false;
        while q != 0 && q < end {
            let t = g.tok(q);
            match t.kind() {
                k::LC if q < wh || wh == 0 => q += t.payload(),
                k::LC | k::SEMI | k::EOF => break,
                k::IDENT if g.tok(q + 1) == k::COLON => on = t.payload() == n,
                k::LT | k::SHL if q > gt + 1 => {
                    q = g.skip_angles(q);
                    continue;
                }
                k::LP | k::LB => q += t.payload(),
                k::ODD | k::IDENT if on && g.relaxing(q) => return true,
                _ => {}
            }
            q += 1;
        }
        false
    })
}
