//! The fused body pass: parse + name lookup + inference + type check + IR generation in one forward
//! walk over the tokens. There is no AST; the few constructs whose evaluation order differs from
//! source order rewind the token cursor instead.
use crate::other_type::OtherType;
use crate::verify::Step;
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
#[path = "block.rs"]
mod block;
#[path = "body.rs"]
mod body;
#[path = "bounds.rs"]
mod bounds;
#[path = "branch.rs"]
mod branch;
#[path = "call.rs"]
mod call;
#[path = "convert.rs"]
mod convert;
#[path = "emit.rs"]
mod emit;
#[path = "lowering.rs"]
pub mod lowering;
use lowering::{NotTaken, ReadBy};
#[path = "reading.rs"]
mod reading;
pub use reading::BodyForm;
#[path = "implcheck.rs"]
mod implcheck;
#[path = "infer.rs"]
mod infer;
#[path = "literals.rs"]
mod literals;
#[path = "methods.rs"]
mod methods;
#[path = "operate.rs"]
mod operate;
#[path = "paths.rs"]
mod paths;
#[path = "postfix.rs"]
mod postfix;
#[path = "prove.rs"]
mod prove;
#[path = "scope.rs"]
mod scope;
#[path = "written.rs"]
mod written;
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
#[path = "cgen.rs"]
mod cgen;
#[path = "cond.rs"]
pub mod cond;
#[path = "denied.rs"]
pub mod denied;
#[path = "exh.rs"]
pub(crate) mod exh;
#[path = "fallen.rs"]
pub mod fallen;
#[path = "forall.rs"]
mod forall;
#[path = "gat.rs"]
pub mod gat;
#[path = "habits.rs"]
mod habits;
#[path = "iconst.rs"]
mod iconst;
#[path = "intrin.rs"]
pub mod intrin;
#[path = "lifetimes.rs"]
pub mod lifetimes;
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
#[path = "promotable.rs"]
mod promotable;
#[path = "skel.rs"]
mod skel;
#[path = "slots.rs"]
pub mod slots;
#[path = "tails.rs"]
mod tails;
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
/// The local types. `sh` may need a new one, `Lt::Ptr`, with nothing but a `&self`: hence the cell.
#[derive(Default)]
struct Lts(std::cell::RefCell<Vec<Lt>>);
impl Lts {
    #[inline(always)]
    fn at(&self, i: usize) -> Lt {
        self.0.borrow()[i]
    }
    fn get(&self, i: usize) -> Option<Lt> {
        self.0.borrow().get(i).copied()
    }
    #[inline]
    fn set(&self, i: usize, to: Lt) {
        self.0.borrow_mut()[i] = to;
    }
    /// Returns it as a type.
    #[inline]
    fn push(&self, x: Lt) -> Ty {
        let mut all = self.0.borrow_mut();
        all.push(x);
        Ty::local(all.len() as u32 - 1)
    }
    fn len(&self) -> usize {
        self.0.borrow().len()
    }
    fn iter(&self) -> impl Iterator<Item = Lt> + '_ {
        (0..self.len()).map(|i| self.at(i))
    }
    /// For what goes over all of them.
    fn all(&mut self) -> &mut Vec<Lt> {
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
            out: self.brk,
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
            at: None,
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
    // where the arms so far go
    out: u32,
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

    /// Its place, see `Fx::widen`; `None`: that is not for this one.
    at: Option<u32>,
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
    pub g: &'g G,
    /// For what is read elsewhere: see `Fx::read`.
    pub readers: Vec<Box<Fx<'g>>>,
    /// The new way of a body, once one has been read so.
    pub core: Option<Box<lowering::Core<'g>>>,
    /// Expander of macros, and the symbols of variables bound by the body of one: (name, context) -> index in `scope`.
    pub x: Box<X<'g>>,
    pub room: Room,
}
/// Is a place behind a pointer in a constant to be left as its address?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Behind {
    No,
    Asked,
    /// It was asked, and there is one.
    Found,
}
/// All of an `Fx` that borrows nothing: a thread keeps it from one crate to the next.
pub struct Room {
    /// See `both_ways`.
    one_way: Option<wide::Checks>,
    /// The new way is asked first for the body that is being read, see `lowering`.
    asks_core: bool,
    read_by: ReadBy,
    /// `G::nsym` when this was made.
    names: usize,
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
    home: Option<ModId>,
    #[allow(clippy::box_collection)] // to keep this struct small
    up: Box<Vec<Frame>>,
    pub module: ModId,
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
    /// Is this within a type that binds lifetimes, and what is known of these. `nominal_ty`: the path that was read
    /// last is that of a type, not of an alias or associated type. `exact`: marks count.
    marking: bool,
    nominal_ty: bool,
    exact: bool,
    slo: Box<slots::Slots>,
    /// What the types that are read say of lifetimes.
    pub trees: said::Writer,
    moving: Vec<(Ty, Ty, Ty)>, // see `marks_later`: the type, then the mark and the content of what it was made of
    /// The fn that is called, if it has bounds, and where its types are: for the argument that is read next.
    callee: Option<(FnId, u32)>,
    /// What has been laid out so far, see lay.rs.
    known_lives: Box<lifetimes::Known>,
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
    /// What else is wrong in the body, beside the error that is raised.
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
    pub(super) sures: Vec<(u32, crate::lint::Doubt, Ty, i64, i64)>,
    /// See known.rs.
    pub(super) odds: Vec<crate::known::Odd>,
    /// The operator that is read has a `&` among its operands: for rustc it is a call, of which it knows nothing.
    pub(super) by_ref: bool,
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
    pub theirs: (Option<ModId>, bool, bool),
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
    early: Vec<(u32, Expansion)>, // macro calls that promotable.rs has expanded: where, and what `expand` says
    roots: Vec<(Ref, Ty)>,        // addresses of constants that are not known yet, and their types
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
    /// Types that only what comes later tells, or may tell: the body is read once more with what they are at its end.
    pub(crate) late_types: Vec<LateType>,
    /// What an earlier reading has found them to be.
    found_types: Vec<(LateAt, Ty)>,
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
    kb: (BoundId, u32),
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
    unlike: Vec<(Option<u32>, Ty, Ty, u32)>,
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
    /// Of an operand that `apart` reads.
    bhd: Behind,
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
    hy: Box<std::collections::HashMap<(u32, crate::side::Context), u32, Bh>>,
}

const NCB: u32 = 11;
/// In place of a name in `cached`, for a fn: 2 if it is unstable, else 1.
const UNSTABLE: u32 = NONE - 1;
/// Of any item.
const NEWITEM: u32 = NONE - 2;
/// Is it `const` only with a feature?
const NEWCONST: u32 = NONE - 3;
const UREAD: &str = "access to union field";
/// In the second word of a queued argument: the first is the address of a value of this (open) type.
const ARGT: u32 = 1 << 31;
/// Impl headers `select` may accept for one question.
const FUEL: u32 = 20000;
/// Which type it is that comes late, by a token.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LateAt {
    /// What is cast to, by this `as`.
    Cast(u32),
    /// What the pointer points to that this `as` casts.
    CastFrom(u32),
    /// The left operand of this operator.
    Left(u32),
    Right(u32),
    /// What the arms of the `match` or the like here give.
    Arms(u32),
    /// What this `for` goes over.
    For(u32),
}
impl LateAt {
    fn token(self) -> u32 {
        match self {
            LateAt::Cast(at)
            | LateAt::CastFrom(at)
            | LateAt::Left(at)
            | LateAt::Right(at)
            | LateAt::Arms(at)
            | LateAt::For(at) => at,
        }
    }
}
/// A type that comes late.
#[derive(Clone, Copy)]
pub(crate) struct LateType {
    ty: Ty,
    at: LateAt,
    /// Of a `LateAt::Cast`: what is cast.
    from: Option<Ty>,
}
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

/// Runs `f` with an `Fx` that this thread keeps for such questions, see keeps.rs. Those that read bodies (`body`) are
/// kept apart. After an error it is not used again.
pub fn with_kept<'g, R>(g: &'g G, body: bool, f: impl FnOnce(&mut Fx<'g>) -> R) -> R {
    use crate::keeps::{put, take, For};
    let what = if body { For::Bodies } else { For::Questions };
    let mut fx = take(what, g);
    if g.body_order == crate::bodies::Order::Alone {
        fx.anew();
    }
    let r = f(&mut fx);
    put(what, fx);
    r
}
/// The parameters of an item of `module`, by the lists at these `<`; `lists` as `Fx::generics` has them. Of each the
/// name and, if it is a constant, its type.
pub fn parameters(g: &G, module: ModId, lists: [u32; 2], of_trait: bool) -> Vec<(u32, Option<Ty>)> {
    with_kept(g, false, |fx| {
        fx.module = module;
        fx.generics(lists[0], lists[1], of_trait);
        fx.psc
            .drain(..)
            .map(|(name, _, of)| (name, (of != cgen::NO_CONST).then_some(of)))
            .collect()
    })
}
/// How many there were: `SUBT=1` shows it, for tests/threads.py.
pub static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// See `Fx::other_body`.
type About = (Vec<(Ref, Ty, u32)>, Vec<(Ref, u32, u32)>, Vec<(Ref, u32, Ty, u32)>, Vec<(u32, Ref)>, Vec<(Ref, Ty)>);
/// A number for each symbol, with room for more. Memory of the system is 0 already, and only the pages with names that
/// occur are touched.
struct Scope {
    l: Vec<u32>,
    /// Does it go to `CLEAN` when it is done? So in a project, where names come all the time.
    lent: bool,
    /// `G::watched`
    watched: bool,
}
/// Lists of zeros that nobody has now.
static CLEAN: std::sync::Mutex<Vec<Vec<u32>>> = std::sync::Mutex::new(vec![]);
impl Scope {
    fn new(n: usize, watched: bool) -> Scope {
        let lent = crate::project::on();
        let old = if lent { CLEAN.lock().unwrap().pop() } else { None };
        // Room for `own_sym`: the first push would copy all of it.
        let more = if lent { 1 << 20 } else { 1 << 13 };
        let mut l = old.unwrap_or_else(|| vec![0; n + more]);
        l.resize(n, 0);
        Scope { l, lent, watched }
    }
}
impl Drop for Room {
    /// Each change of `scope` is noted in `undo`: taken back, all of it is 0.
    fn drop(&mut self) {
        if self.scope.lent {
            for (sym, old) in std::mem::take(&mut self.undo).into_iter().rev() {
                if let Some(x) = self.scope.get_mut(sym as usize) {
                    *x = old;
                }
            }
            if self.scope.watched {
                assert!(self.scope.iter().all(|x| *x == 0), "a name is left in `Fx::scope`");
            }
            CLEAN.lock().unwrap().push(std::mem::take(&mut self.scope.l));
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
impl std::ops::Deref for Fx<'_> {
    type Target = Room;
    #[inline(always)]
    fn deref(&self) -> &Room {
        &self.room
    }
}
impl std::ops::DerefMut for Fx<'_> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Room {
        &mut self.room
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
            readers: vec![],
            core: None,
            x: Box::new(X::of_evaluator(g)),
            room: Room {
                one_way: None,
                asks_core: false,
                read_by: ReadBy::Today,
                names: g.nsym.peek(),
                opat: Written::NOWHERE,
                huge: false,
                own_adt: None,
                marking: false,
                nominal_ty: false,
                exact: false,
                slo: Default::default(),
                trees: Default::default(),
                moving: vec![],
                callee: None,
                known_lives: Default::default(),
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
                macs: !g.side.is_empty(),
                sited: if g.mac.decls.peek() { crate::load::X0 } else { NONE },
                home: None,
                up: Default::default(),
                hy: Default::default(),
                module: ModId::TOP,
                self_ty: Ty::NONE,
                b: Body::default(),
                ret: t::UNIT,
                lt: Default::default(),
                ltps: Default::default(),
                kept: vec![],
                ltl: vec![],
                vars: vec![],
                scope: Scope::new(g.nsym.peek() + 1, g.watched),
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
                late_types: vec![],
                found_types: vec![],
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
                by_ref: false,
                anylf: false,
                stars: vec![],
                refcasts: vec![],
                nulls: vec![],
                smut: 0,
                raws: vec![],
                ub: g.ub,
                theirs: (None, false, false),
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
                kb: (BoundId::default(), 0),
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
                bhd: Behind::No,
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
            },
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
    /// `reset` between signatures, most of which only read types.
    pub fn reset_sig(&mut self) {
        if self.b.insts.is_empty() && self.lt.len() == 0 && self.vars.is_empty() && self.b.labels.len() == 1 {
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
        (self.none, self.unsure, self.bhd) = (false, false, Behind::No);
        (self.pfi, self.chosen, self.smut) = (0, 0, 0);
        self.last_text.0 = NOREF;
        self.others.clear();
    }
    fn unscope(&mut self) {
        (self.own, self.trown, self.kb, self.pl, self.wh, self.supq, self.gat) =
            (None, None, (BoundId::default(), 0), 0, 0, 0, 0);
    }
    pub fn reset(&mut self) {
        // Bodies of core may have used `d` before one of a crate that does not.
        let used = std::mem::replace(&mut self.room.bdr, self.g.mayd.peek());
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
        self.sures.clear();
        self.by_ref = false;
        self.st = 0; // what a fn that the compiler makes says must not depend on the one read before
        self.cur = None;
        self.head_rlx = 0;
        self.asked.get_mut().clear();
        self.late_types.clear();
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
        self.foreign = self.g.feat(Feature::ExternTypes);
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
    /// The `-` of a number, also behind a `<`.
    fn eat_minus(&mut self) -> bool {
        let r = self.t().kind() == k::MINUS;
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
            || !self.late_types.is_empty()
        {
            self.drain();
        }
        if self.lt.len() != 0 {
            let mut un = false;
            for i in 0..self.lt.len() {
                let r = self.norm(Ty::local(i as u32), true);
                un |= r.is_local();
                self.b.ltres.push(r);
                if !r.is_local() {
                    self.lt.set(i, Lt::Link(r));
                }
            }
            // It is read again, see `late_cast`.
            if !self.late_types.is_empty() {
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
        // The new way decides about drops as it writes them.
        if self.read_by != ReadBy::Core {
            self.verify(Step::Read);
        }
        if self.dr {
            self.elab();
            self.share_ends();
        }
        self.verify(Step::Drops);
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
        self.verify(Step::Finished);
    }
    #[cold]
    fn unsolved(&self) {
        // Unresolved, but does it matter?
        let bad = |t: Ty| t != Ty::NONE && t.is_local() && self.b.ltres[t.local_number() as usize].is_local();

        if self.b.locals.iter().any(|l| bad(l.ty))
            || self
                .b
                .insts
                .iter()
                .any(|i| bad(i.ty) || i.op().has_type_in_b() && bad(Ty::of_bits(i.b)))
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
