//! What a lab gives for a body: instructions of 16 bytes, and what goes with them.
//!
//! It is what a code generator would read next. It has no text and no type variables. The interpreter runs it and
//! refuses what a code generator would get wrong: a value used twice, a drop of what was moved, a value that is lost.
//!
//! `T` is what its types are: `Settled` in what goes out, `Ty` while the body is checked, see `open`.

use crate::door::Question;
use crate::items::{ConstId, EnvId, FnId, ImplId, Qualities};
use crate::problem::{Missing, Wrong};
use crate::token::Symbol;
use crate::told::Tell;
use crate::types::{ClosureItem, OpaqueId, Ty, Tys, TysAt};
use derust_traits::items::CoroutineKind;
use derust_traits::reads::Read;
use derust_traits::term::Settled;

/// Code of a body that is still checked: its types may be the body's own, with variables.
pub mod open {
    use crate::types::Ty;
    pub type Code = super::Code<Ty>;
    pub type FnCode = super::FnCode<Ty>;
    pub type Inst = super::Inst<Ty>;
    pub type Local = super::Local<Ty>;
    pub type Const = super::Const<Ty>;
    pub type Step = super::Step<Ty>;
    pub type Tell = crate::told::Tell<Ty>;
}

id!(
    /// A closure or `const { .. }` of this body, by its place in `Code::fns`; 0 is the body itself.
    ClosureId,
    LocalId,
    PlaceId,
    ConstIx,
    LabelId,
    DropId,
    CalleeId,
    JoinId,
);

/// A variable or temporary of the body or of one of its closures.
#[derive(Clone, PartialEq, Debug)]
pub struct Local<T = Settled> {
    pub ty: T,
    /// Whose it is: `fns[owner]`. Its parameters come first, in order, and are the first locals of that owner.
    pub owner: ClosureId,
    pub name: Option<Symbol>,
    /// Declared `mut`.
    pub mutable: bool,
    /// Where a variable is declared in the text.
    pub at: u32,
}

/// A local and a way into it. A closure names a variable of the function around it by the same place as that function
/// does; its captures say where the value really is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub local: LocalId,
    /// Range in `Code::projs`.
    pub from: u32,
    pub len: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Proj {
    /// Also through a `Box`.
    Deref,
    /// Of a tuple, a struct or, with its variant, an enum. `variant` is 0 for others.
    Field { variant: u32, field: u32 },
    /// The operand is a `usize`, checked before by `Op::Bounds`.
    Index(Operand),
    /// For patterns on arrays and slices. `from_end`: counted from behind, the last one is 1.
    At { index: u32, from_end: bool },
    /// `[a, rest @ .., b]`: without `from` elements in front and `to` at the end.
    Sub { from: u32, to: u32 },
}

/// What a step of a way into a variable starts from. A borrow checker hangs on this, not on the type itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Within {
    /// A tuple, or a struct or enum without a `Drop` of its own.
    Plain,
    /// `&T`
    Shared,
    /// `&mut T`
    Unique,
    Raw {
        mutable: bool,
    },
    Static {
        mutable: bool,
    },
    Box,
    HasDrop,
    Union,
    Array,
    Slice,
}

/// The way of a place that is written, lent for writing or moved, where it is more than a variable. Only if
/// `Worker::tell` asked for it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Way {
    pub place: PlaceId,
    /// Where it begins in `Code::steps`, which has one entry for each step.
    pub steps: u32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step<T = Settled> {
    pub from: Within,
    /// The type that it starts from. That behind the last step is not told.
    pub of: T,
}

id_or_none!(
    /// An instruction of a function, by its place there.
    InstId,
);

/// What an instruction works on; 32 bits.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Operand(u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// The result of that instruction of the same function. Each result with something to drop is used exactly once.
    Value(InstId),
    Copy(PlaceId),
    /// The place is empty afterwards.
    Move(PlaceId),
    Const(ConstIx),
}

impl Operand {
    /// In code that is never reached, where no instruction was written.
    pub const NOTHING: Operand = Operand((1 << 30) - 1);
    /// What an instruction gave.
    pub fn result(inst: Option<InstId>) -> Operand {
        inst.map_or(Operand::NOTHING, |inst| Operand(inst.index() as u32))
    }
    pub fn copy(place: PlaceId) -> Operand {
        Operand(1 << 30 | place.0)
    }
    pub fn moved(place: PlaceId) -> Operand {
        Operand(2 << 30 | place.0)
    }
    pub fn constant(at: ConstIx) -> Operand {
        Operand(3 << 30 | at.0)
    }
    pub fn view(self) -> View {
        let n = self.0 & ((1 << 30) - 1);
        match self.0 >> 30 {
            0 => View::Value(InstId::new(n as usize)),
            1 => View::Copy(PlaceId(n)),
            2 => View::Move(PlaceId(n)),
            _ => View::Const(ConstIx(n)),
        }
    }
    /// The instruction that gave it. `None` also for what no instruction gave.
    pub fn inst(self) -> Option<InstId> {
        match self.view() {
            View::Value(inst) if self != Operand::NOTHING => Some(inst),
            _ => None,
        }
    }
    /// For the fields `a` and `b` of an instruction.
    pub fn bits(self) -> u32 {
        self.0
    }
    pub fn of_bits(bits: u32) -> Operand {
        Operand(bits)
    }
}

impl std::fmt::Debug for Operand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.view().fmt(f)
    }
}

/// `ty` is the type of the result; where there is none, it is not looked at. `a` and `b` as said at each `Op`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Inst<T = Settled> {
    pub op: Op,
    pub flags: u8,
    pub n: u16,
    pub ty: T,
    pub a: u32,
    pub b: u32,
}

const _: () = assert!(derust_traits::Generation::ARE_CHECKED || size_of::<Inst>() == 16);

impl<T> Inst<T> {
    /// `flags` of `Op::Un`.
    pub const NEGATE: u8 = 0;
    pub const NOT: u8 = 1;
    /// `flags` of `Op::Call`: a pattern compares with a constant so. rustc has other instructions for that, which a
    /// `const fn` may use.
    pub const OF_PATTERN: u8 = 1;
    /// `flags` of `Op::Cast`: a pointer becomes a number, which only a running program can do.
    pub const OF_ADDRESS: u8 = 1;
    /// `n` of `Op::Bin`: pointers are compared, which only a running program can do.
    pub const OF_ADDRESSES: u16 = 1;
    /// The same: a pattern compares so.
    pub const BY_PATTERN: u16 = 2;

    /// May it panic, or does it leave its scope? Arithmetic counts that rustc checks: too large, or divided by zero.
    pub fn can_leave(&self) -> bool {
        match self.op {
            // What there is to drop has to be known where it rests, too.
            Op::Call | Op::Exit | Op::Return | Op::Yield | Op::Bounds => true,
            Op::Bin => matches!(
                BinOp::of_byte(self.flags),
                Some(BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::Shl | BinOp::Shr)
            ),
            Op::Un => self.flags == Self::NEGATE,
            _ => false,
        }
    }
    /// The most variants that `Op::Make` can tell apart.
    pub const VARIANTS: u32 = 1 << 24;
    /// Which variant this `Op::Make` makes: `n`, and above that `flags`.
    pub fn variant(&self) -> u32 {
        debug_assert!(matches!(self.op, Op::Make));
        u32::from(self.flags) << 16 | u32::from(self.n)
    }
    /// `None`: there are more than `VARIANTS`.
    pub fn making(ty: T, variant: u32) -> Option<Self> {
        let [n0, n1, flags, 0] = variant.to_le_bytes() else { return None };
        Some(Inst { flags, n: u16::from_le_bytes([n0, n1]), ..Inst::of(Op::Make, ty) })
    }
    /// With all but the kind and the type left empty.
    pub fn of(op: Op, ty: T) -> Self {
        Inst { op, flags: 0, n: 0, ty, a: 0, b: 0 }
    }
}

/// Where a chain of drops begins, as `Op::Exit` and `Op::Return` have it.
pub fn chain_bits(head: Option<DropId>) -> u32 {
    head.map_or(0, |id| id.0 + 1)
}

/// The other way.
pub fn chain_of(bits: u32) -> Option<DropId> {
    bits.checked_sub(1).map(DropId)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Op {
    /// Nothing.
    Nop,
    /// Result: operand `a`, read at this moment.
    Use,
    /// Result: `a` op `b`, both numbers, `bool`, `char` or, to be compared, pointers. `flags`: a `BinOp`. `n`:
    /// `Inst::OF_ADDRESSES`, `Inst::BY_PATTERN` or 0. Panics as Rust does with checks on.
    Bin,
    /// Result: `-a` (`flags` 0) or `!a` (1).
    Un,
    /// Result: `a as ty`, between numbers, `bool`, `char` and pointers. An enum without fields: `Variant`, then `Cast`.
    /// `flags`: `Inst::OF_ADDRESS` or 0.
    Cast,
    /// Result: operand `a` as `ty`. `flags`: a `Coercion`.
    Coerce,
    /// Result: a reference to place `a`. `flags`: a `Borrow`.
    Borrow,
    /// Result: tuple, array, struct or enum of type `ty`; variant `n`, operands `lists[a..a + b]`, in order of the
    /// fields.
    Make,
    /// Result: `[operand a; b]`, `b` at most 2^32 - 1. The operand is `Copy`, or `b` is 1, or it is a constant.
    Repeat,
    /// Result: the closure `ty`; it takes its captures now, as `fns[closure].captures` says.
    Closure,
    /// Result: what callee `b` returns for the operands `lists[a..a + n]`.
    Call,
    /// Result, a `u32`: the number of the variant that is in place `a`.
    Variant,
    /// Result, a `usize`: how many elements the array or slice in place `a` has.
    Len,
    /// Panics if operand `b`, a `usize`, is no index of the array or slice in place `a`.
    Bounds,
    /// Writes operand `b` to place `a`. What was there is not dropped: it must be moved, dropped or never set.
    Store,
    /// Like `Store`, to the place of join `a`; what `joins` says of this instruction is done to operand `b` before.
    Join,
    /// Drops what is in place `a`. `flags`: a `DropState`; `n` and `b`: length and start of the parts in `parts`.
    ///  If a `Store` to this very `PlaceId` follows directly, this is the drop of an old value, and the new one waits:
    /// if the drop panics, the store is done all the same, before the chain of drops (`FnCode::replacement`). Nothing
    /// may be put between the two, and no other pair looks like this.
    Drop,
    /// Result, a value of type `Arguments`: format string `b` with references to the arguments, `lists[a..a + n]`.
    /// `flags`: a `FormatRoom`.
    Format,
    /// Goes to label `a`.
    Jump,
    /// Goes to label `b` if operand `a` is false.
    Unless,
    /// Goes to `cases[b..b + n]` by operand `a`, an integer, `bool` or `char`; for more than 65,535 cases, use several.
    /// If none fits, goes on.
    Switch,
    /// Drops the first `n` values, at least one, of the chain from `a`, as `chain_bits` has it, and goes to label `b`.
    Exit,
    /// Drops all of the chain from `b` (0: nothing, else `DropId` + 1), then returns operand `a`, which was read
    /// before.
    Return,
    /// Of a coroutine: gives operand `a` to whoever has called it, and rests. `FnCode::rests[b]` says what is next.
    Yield,
    /// Is never reached.
    Unreachable,
}

macro_rules! byte_enum {
    ($($(#[$doc:meta])* $name:ident { $($(#[$d:meta])* $case:ident),* $(,)? })*) => { $(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum $name { $($(#[$d])* $case),* }
        impl $name {
            pub fn of_byte(byte: u8) -> Option<$name> { [$($name::$case),*].get(byte as usize).copied() }
        }
    )* };
}

byte_enum! {
    /// Where a `format_args!` has what its `Arguments` refer to.
    FormatRoom {
        /// In the memory of the call.
        Own,
        /// Behind the last operand, `&mut ([Argument; N], (the types of the other operands))`: the `Arguments` may be
        /// there over an `await`.
        Given,
    }
    BinOp { Add, Sub, Mul, Div, Rem, BitAnd, BitOr, BitXor, Shl, Shr, Eq, Ne, Lt, Le, Gt, Ge }
    Coercion {
        /// `&[T; n]` to `&[T]`, `&T` to `&dyn Trait`; the same for `&mut` and `Box`.
        Unsize,
        /// The name of a function to a function pointer.
        FnPointer,
        /// A closure without captures to a function pointer.
        ClosurePointer,
        /// `*mut T` to `*const T`.
        ConstPointer,
        /// `fn` to `unsafe fn`.
        UnsafePointer,
    }
    Borrow {
        Shared,
        Mut,
        /// By autoref or `op=`: until the call it only reads.
        TwoPhase,
        /// `&raw const`, and what a coercion to a raw pointer does.
        RawConst,
        RawMut,
    }
    /// What is known of a place when it is dropped. The interpreter knows better, and stops if this is wrong.
    DropState {
        /// It is there.
        Full,
        /// It is gone: there is nothing to do.
        Empty,
        /// Only a flag at run time can tell. Always right, but costs the flag.
        Flag,
        /// Partly gone: `parts` says it for places within it. A part that is not named is there. So it is also for a
        /// `Box` of which the content was moved out: `*b` is `Empty`, and the box itself is still freed.
        Parts,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    pub place: PlaceId,
    pub state: DropState,
}

/// One value that is there and that a scope drops. Exits and panics follow `next` outwards, and share what they have in
/// common. If the drop of one panics, the chain goes on at its `next`, to its end, also past where an `Exit` would
/// stop.
///
/// At the outer end of the chains of a closure that can be called only once stands what is left of its captures, so
/// whoever calls it by value drops nothing. Other closures leave their captures alone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DropNode {
    pub next: Option<DropId>,
    pub place: PlaceId,
    pub state: DropState,
    /// Range in `Code::parts`.
    pub parts: (u32, u32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Label {
    /// Number of the instruction.
    pub at: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Const<T = Settled> {
    /// Integers of all types (sign-extended), `bool`, `char`. It must fit the type, so `-128i8` is one constant and no
    /// `Un` of 128.
    Int(u128),
    /// By its text.
    Float(Symbol),
    Str(Symbol),
    /// Of a type without content: `()`, the name of a function, a struct without fields, a closure without captures.
    Empty,
    Item(ConstId, Tys),
    /// `const { .. }`: `Code::fns` has what computes it.
    Block(ClosureId),
    /// A constant parameter.
    Param(T),
    /// `offset_of!`: how far into a value of this type a part of it begins, by variant and field.
    Offset {
        of: T,
        way: Vec<(u32, u32)>,
    },
    /// What `format_args!` makes, without operands.
    Format,
    /// `&[1, 2]` and the like, which live for ever: a reference to another constant.
    Ref(ConstIx),
    /// Tuple, array, struct or variant of constants.
    Tree {
        variant: u32,
        parts: Vec<ConstIx>,
    },
    // Computed, always behind a `Ref`. What can panic was written as an instruction, too, and runs before the
    // reference is made: here a number that does not fit the type is cut off.
    Un {
        not: bool,
        of: ConstIx,
    },
    Bin {
        op: BinOp,
        sides: [ConstIx; 2],
    },
    /// To the type of this constant, which may be the one that it has; an enum gives the number of its variant.
    Cast(ConstIx),
    Coerce {
        coercion: Coercion,
        of: ConstIx,
    },
    /// As often as the type of this constant says.
    Repeat(ConstIx),
    /// Of a function that is `is_promotable`.
    Call {
        of: FnId,
        args: Tys,
        parts: Vec<ConstIx>,
    },
    /// Of a tuple or struct, or an element of an array.
    Field {
        of: ConstIx,
        field: u32,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Callee {
    /// `args`: all type arguments, those of the impl or trait first.
    /// `by`: for a function of a trait, the impl that was found, if one was. The interpreter checks it.
    Fn { id: FnId, args: Tys, by: Option<ImplId> },
    /// The first operand is a function pointer, or a value of the type of a function's name.
    Value,
    /// The first operand is a closure or something that is `Fn`, by the reference that the trait's function wants
    /// (`&`, `&mut` or by value); then the arguments one by one. `args` of the trait: `[Self, (A, B)]`.
    Closure { of: FnId, args: Tys },
}

#[derive(Clone, PartialEq, Debug)]
pub struct Join {
    pub place: PlaceId,
    /// Values that come from an instruction before `.0`, and from none of an earlier entry, get this coercion to the
    /// type of the place. So a type that changes at a later arm costs one entry, not one per arm.
    ///
    /// A change that is no `Coercion` (`if c { &s } else { "a" }` dereferences the earlier arm, by a call for a
    /// `String`) is written with what is there anyway: the earlier arms store to a place of their own type and go to a
    /// label of their own; once the change is known, that label is put before instructions that convert and store.
    /// For the elements of an array, `FnCode::order` puts such instructions where they run.
    pub changes: Vec<(u32, Coercion)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By {
    Ref,
    Mut,
    Move,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Capture {
    pub place: PlaceId,
    pub by: By,
    /// `By::Move` of a type that is `Copy`: the variable is still there afterwards.
    pub copies: bool,
}

/// How a coroutine goes on after a `Yield`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rest {
    /// Here, when it is called again.
    pub to: LabelId,
    /// The argument of that call goes there first.
    pub takes: Option<PlaceId>,
    /// What there is to drop if nobody calls it again.
    pub drops: Option<DropId>,
}

/// What a fn is that can rest.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Coroutine {
    pub kind: CoroutineKind,
    /// It keeps no borrow of itself, so it may be moved while it rests.
    pub is_movable: bool,
    /// What it gives if it is called again after its end. `None`: that panics.
    pub ended: Option<Operand>,
}

/// How often and how a closure may be called, the most freely first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ClosureKind {
    Fn,
    FnMut,
    FnOnce,
}

impl<T> FnCode<T> {
    /// As new, but the lists keep their memory.
    pub(crate) fn clear(&mut self) {
        // All fields by name: a new one cannot be forgotten.
        let FnCode {
            insts,
            at,
            order,
            labels,
            drops,
            parts,
            unwind,
            params,
            kind,
            closure,
            captures,
            begins,
            signature,
            told,
            required,
            is_constant,
            coroutine,
            rests,
            like,
            whole,
            ty,
        } = self;
        insts.clear();
        at.clear();
        order.clear();
        labels.clear();
        drops.clear();
        parts.clear();
        unwind.clear();
        captures.clear();
        signature.clear();
        told.clear();
        required.clear();
        rests.clear();
        (*params, *kind, *closure, *begins, *is_constant, *coroutine) = (0, None, None, 0, false, None);
        (*like, *whole, *ty) = (None, None, None);
    }
    /// How many drops only a flag can tell of.
    pub fn flags(&self) -> usize {
        let is_flag = |inst: &&Inst<T>| inst.op == Op::Drop && inst.flags == DropState::Flag as u8;
        let nodes = self.drops.iter().filter(|node| node.state == DropState::Flag).count();
        nodes + self.insts.iter().filter(is_flag).count()
    }
    /// What waits to be stored where this instruction drops the old value: it is stored also if the drop panics.
    pub fn replacement(&self, drop: InstId) -> Option<Operand> {
        let [Inst { op: Op::Drop, a: old, .. }, Inst { op: Op::Store, a: new, b, .. }, ..] = self.insts[drop.index()..]
        else {
            return None;
        };
        (old == new).then_some(Operand::of_bits(b))
    }
}

/// The code of the body itself, of one closure or of one `const { .. }`.
#[derive(Clone, PartialEq, Debug)]
pub struct FnCode<T = Settled> {
    pub insts: Vec<Inst<T>>,
    /// For each instruction, the token of the body that its expression begins with, or the name of the method that is
    /// called. Messages of a panic and a debugger need it.
    pub at: Vec<u32>,
    /// How the instructions follow each other, as ranges; empty: as they stand. Labels and `unwind` count as they
    /// stand. A label belongs to the range that has its instruction, so a range that ends with a label ends with a
    /// `Nop`.
    pub order: Vec<(u32, u32)>,
    pub labels: Vec<Label>,
    pub drops: Vec<DropNode>,
    pub parts: Vec<Part>,
    /// From this instruction on (as they stand), a panic starts to drop here. Sorted; before the first entry, nothing.
    /// Not for `Exit` and `Return`, which have their own chains.
    pub unwind: Vec<(u32, Option<DropId>)>,
    /// How many of its locals are parameters.
    pub params: u32,
    /// For closures.
    pub kind: Option<ClosureKind>,
    /// Which closure it is, as `Body::closures` names it; none for the body itself.
    pub closure: Option<ClosureItem>,
    pub captures: Vec<Capture>,
    /// The place in the text at which the closure begins.
    pub begins: u32,
    /// The types in the closure's signature: parameters, then the result. For the body itself only the result, with
    /// what is behind an `impl Trait` in it.
    pub signature: Vec<T>,
    /// Scopes and places for a borrow checker, if `Worker::tell` asked for them. See `told.rs`.
    pub told: Vec<(u32, Tell<T>)>,
    /// The constants of impls, traits and blocks that it names where something gets to, whether or not an instruction
    /// needs them. For whatever types it is made, they must have a value. rustc: `required_consts`.
    pub required: Vec<ConstIx>,
    /// It is no closure but the value of `const { .. }`, for which `Const::Block` stands. `signature` has its type.
    pub is_constant: bool,
    /// It is no closure but a coroutine: `Op::Closure` makes one that has not begun, and has what it captures. What
    /// it takes each time it is called is its only parameter, if it has one, and what it gives then is its result.
    pub coroutine: Option<Coroutine>,
    pub rests: Vec<Rest>,
    /// It has the instructions and the locals of this one, but takes something else.
    pub like: Option<ClosureId>,
    /// Of an `async` closure.
    pub whole: Option<WholeOf>,
    /// The type of the closure or coroutine; none for the body itself and for constants.
    pub ty: Option<T>,
}

/// The closure that stands for an `async` one if that is called by value or by the traits `Fn`: its coroutine takes
/// along what the closure holds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct WholeOf {
    pub closure: ClosureId,
    /// The coroutine of the first one refers to what the closure holds, which has to stay where it is as long.
    pub lends: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Code<T = Settled> {
    /// The body, then its closures and `const { .. }`, each behind the one that it stands in.
    pub fns: Vec<FnCode<T>>,
    pub locals: Vec<Local<T>>,
    pub places: Vec<Place>,
    pub projs: Vec<Proj>,
    pub consts: Vec<(T, Const<T>)>,
    pub callees: Vec<Callee>,
    pub joins: Vec<Join>,
    pub lists: Vec<Operand>,
    pub cases: Vec<(u128, LabelId)>,
    /// The type arguments of callees and constants: their `Tys` are ranges of this list.
    pub tys: Vec<T>,
    /// By the number of the place.
    pub ways: Vec<Way>,
    /// By the number of the place: the place in the text at which the expression begins that is used, lent or assigned
    /// to there. Only if `Worker::tell` asked for it.
    pub spots: Vec<(PlaceId, u32)>,
    pub steps: Vec<Step<T>>,
    /// The type behind each `impl Trait` to which this body gives one.
    pub hidden: Vec<(OpaqueId, T)>,
}
impl<T> Code<T> {
    /// Type arguments of a callee or constant.
    pub fn types(&self, list: Tys) -> &[T] {
        match list.at {
            TysAt::List(at) => &self.tys[at as usize..][..list.len as usize],
            // Finished code has them all in its own list.
            TysAt::Term(_) => &[],
        }
    }
    /// All operands of an instruction, in the order in which they are read.
    pub fn each_operand(&self, inst: &Inst<T>, mut f: impl FnMut(Operand)) {
        let &Inst { op, n, a, b, .. } = inst;
        let mut list =
            |from: u32, count: u32| self.lists[from as usize..][..count as usize].iter().for_each(|op| f(*op));
        match op {
            Op::Make => list(a, b),
            Op::Call | Op::Format => list(a, n.into()),
            Op::Use
            | Op::Un
            | Op::Cast
            | Op::Coerce
            | Op::Repeat
            | Op::Return
            | Op::Yield
            | Op::Unless
            | Op::Switch => f(Operand::of_bits(a)),
            Op::Bin => {
                f(Operand::of_bits(a));
                f(Operand::of_bits(b))
            }
            Op::Bounds | Op::Store | Op::Join => f(Operand::of_bits(b)),
            Op::Nop
            | Op::Borrow
            | Op::Closure
            | Op::Variant
            | Op::Len
            | Op::Drop
            | Op::Jump
            | Op::Exit
            | Op::Unreachable => {}
        }
    }
    /// See `spots`.
    pub fn spot(&self, place: PlaceId) -> Option<u32> {
        let at = self.spots.binary_search_by_key(&place, |spot| spot.0).ok()?;
        Some(self.spots[at].1)
    }
    /// See `Way`. Empty for a variable, and for places that have none.
    pub fn way(&self, place: PlaceId) -> &[Step<T>] {
        match self.ways.binary_search_by_key(&place, |way| way.place) {
            Ok(at) => &self.steps[self.ways[at].steps as usize..][..self.places[place.index()].len as usize],
            Err(_) => &[],
        }
    }
}

/// An error, as data.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Error {
    pub wrong: Wrong,
    /// The token that the message points at, by its place in the text.
    pub at: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Verdict<'a> {
    /// It lies in the worker's own lists until the next body: whoever keeps it makes a copy.
    Code(&'a Code),
    /// There is at least one.
    Wrong(Vec<Error>),
    /// The first thing in it that the reader does not know yet, and its place in the text.
    Missing(Missing, u32),
}

/// The whole answer for one body.
#[derive(Clone, PartialEq, Debug)]
pub struct Checked<'a> {
    pub verdict: Verdict<'a>,
    /// Everything that was asked but of the solver, without doubles.
    pub asked: &'a [Question],
    /// What the solver has read for it.
    pub reads: Box<[Read]>,
    /// Methods and items of types that it uses though the crate lacks this feature, as nothing else has the name: the
    /// feature and the place in the text. rustc: E0658, which is not told here. Paths like `core::f` are not among
    /// them.
    pub unstable: &'a [(Symbol, u32)],
    /// What hangs on types that other bodies tell. Whoever reads the bodies asks it when all are read.
    pub later: &'a [AskLater],
    /// What rustc has lints for, with the place in the text.
    pub lints: &'a [(crate::lints::Lint, u32)],
    /// Of a constant: what its value has in it.
    pub has: Qualities,
}
/// A demand on a type with an `impl Trait` in it that hangs on an auto trait of the type behind it. That is known when
/// the function that gives it has been read.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AskLater {
    pub goal: Ty,
    /// The bounds in scope there.
    pub env: EnvId,
    /// Where it was asked, as `FnCode::at`.
    pub at: u32,
}

impl<T> Default for FnCode<T> {
    fn default() -> Self {
        FnCode {
            insts: Default::default(),
            at: Default::default(),
            order: Default::default(),
            labels: Default::default(),
            drops: Default::default(),
            parts: Default::default(),
            unwind: Default::default(),
            params: Default::default(),
            kind: Default::default(),
            closure: Default::default(),
            captures: Default::default(),
            begins: Default::default(),
            signature: Default::default(),
            told: Default::default(),
            required: Default::default(),
            is_constant: Default::default(),
            coroutine: Default::default(),
            rests: Default::default(),
            like: Default::default(),
            whole: Default::default(),
            ty: Default::default(),
        }
    }
}
impl<T> Default for Code<T> {
    fn default() -> Self {
        Code {
            fns: Default::default(),
            locals: Default::default(),
            places: Default::default(),
            projs: Default::default(),
            consts: Default::default(),
            callees: Default::default(),
            joins: Default::default(),
            lists: Default::default(),
            cases: Default::default(),
            tys: Default::default(),
            ways: Default::default(),
            spots: Default::default(),
            steps: Default::default(),
            hidden: Default::default(),
        }
    }
}

// The same with other types. The lists stay where they are in memory.
impl<T> Inst<T> {
    fn with<U>(self, f: &mut impl FnMut(T) -> U) -> Inst<U> {
        let Inst { op, flags, n, ty, a, b } = self;
        Inst { op, flags, n, ty: f(ty), a, b }
    }
}
impl<T> Const<T> {
    fn with<U>(self, f: &mut impl FnMut(T) -> U) -> Const<U> {
        match self {
            Const::Int(a) => Const::Int(a),
            Const::Float(a) => Const::Float(a),
            Const::Str(a) => Const::Str(a),
            Const::Empty => Const::Empty,
            Const::Item(a, b) => Const::Item(a, b),
            Const::Block(a) => Const::Block(a),
            Const::Param(a) => Const::Param(f(a)),
            Const::Offset { of, way } => Const::Offset { of: f(of), way },
            Const::Format => Const::Format,
            Const::Ref(a) => Const::Ref(a),
            Const::Tree { variant, parts } => Const::Tree { variant, parts },
            Const::Un { not, of } => Const::Un { not, of },
            Const::Bin { op, sides } => Const::Bin { op, sides },
            Const::Cast(a) => Const::Cast(a),
            Const::Coerce { coercion, of } => Const::Coerce { coercion, of },
            Const::Repeat(a) => Const::Repeat(a),
            Const::Call { of, args, parts } => Const::Call { of, args, parts },
            Const::Field { of, field } => Const::Field { of, field },
        }
    }
}
impl<T> FnCode<T> {
    /// Takes all out of it.
    #[inline]
    pub fn with<U>(&mut self, f: &mut impl FnMut(T) -> U) -> FnCode<U> {
        use std::mem::take;
        FnCode {
            insts: take(&mut self.insts).into_iter().map(|inst| inst.with(f)).collect(),
            signature: take(&mut self.signature).into_iter().map(&mut *f).collect(),
            told: take(&mut self.told).into_iter().map(|(at, tell)| (at, tell.with(f))).collect(),
            ty: self.ty.take().map(f),
            at: take(&mut self.at),
            order: take(&mut self.order),
            labels: take(&mut self.labels),
            drops: take(&mut self.drops),
            parts: take(&mut self.parts),
            unwind: take(&mut self.unwind),
            params: self.params,
            kind: self.kind,
            closure: self.closure,
            captures: take(&mut self.captures),
            begins: self.begins,
            required: take(&mut self.required),
            is_constant: self.is_constant,
            coroutine: self.coroutine,
            rests: take(&mut self.rests),
            like: self.like,
            whole: self.whole,
        }
    }
}
impl<T> Code<T> {
    pub fn with<U>(self, f: &mut impl FnMut(T) -> U) -> Code<U> {
        let Code {
            fns,
            locals,
            places,
            projs,
            consts,
            callees,
            joins,
            lists,
            cases,
            tys,
            ways,
            spots,
            steps,
            hidden,
        } = self;
        Code {
            fns: fns.into_iter().map(|mut code| code.with(f)).collect(),
            locals: locals
                .into_iter()
                .map(|Local { ty, owner, name, mutable, at }| Local { ty: f(ty), owner, name, mutable, at })
                .collect(),
            consts: consts.into_iter().map(|(ty, value)| (f(ty), value.with(f))).collect(),
            tys: tys.into_iter().map(&mut *f).collect(),
            steps: steps.into_iter().map(|Step { from, of }| Step { from, of: f(of) }).collect(),
            hidden: hidden.into_iter().map(|(id, ty)| (id, f(ty))).collect(),
            places,
            projs,
            callees,
            joins,
            lists,
            cases,
            ways,
            spots,
        }
    }
}
