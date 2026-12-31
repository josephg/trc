//! Types, lifetimes, constants and goals are all terms: a kind and children. Equal terms have equal numbers.
//!  Terms without inference variables are global and shared by all threads (`Global`). A term with a variable belongs
//! to the body that owns the variable: its number has the top bit set and means something only in the `Terms` of that
//! body.
use crate::{ids::*, tables::Held};
use derust_holding::{holds, holds_nothing, Generation, Holds};
use rustc_hash::FxBuildHasher;
use std::hash::BuildHasher;

mod table;
pub use table::{Global, Notes};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(C)]
pub struct Term {
    bits: u32,
    /// Of a term of the project.
    generation: Generation,
}
impl std::hash::Hash for Term {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.bits.hash(state);
    }
}
impl std::fmt::Debug for Term {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Term({})", self.bits)
    }
}
/// A term of the project, whose number means the same wherever it is read. What leaves a body holds these: of one that
/// belongs to the body, another one would make whatever has its number there.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct Settled(Term);
impl Settled {
    #[inline(always)]
    pub fn term(self) -> Term {
        self.0
    }
}
/// `()`
impl Default for Settled {
    fn default() -> Settled {
        Settled(Term::UNIT)
    }
}
impl From<Settled> for Term {
    #[inline(always)]
    fn from(settled: Settled) -> Term {
        settled.0
    }
}
impl<T: From<Held>> Holds<T> for Settled {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        self.0.each_held(found)
    }
}
impl<T: From<Held>> Holds<T> for Term {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        found(Held::Term(*self).into())
    }
}

/// What kind of pointer a type of the project is itself: everybody asks that, so it stands in the number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum PointerKind {
    Ref = 1,
    MutRef = 2,
    Const = 3,
    Mut = 4,
}

impl Term {
    const LOCAL: u32 = 1 << 31;
    /// Behind the number: `PointerKind`, or 0.
    const POINTER: u32 = 28;
    const NUMBER: u32 = (1 << 27) - 1;
    const fn first(number: u32) -> Term {
        Term { bits: number, generation: Generation::FIRST }
    }
    const fn of_kind(number: u32, kind: Kind) -> Term {
        let pointer = match kind {
            Kind::Ref(Mutability::Not) => PointerKind::Ref as u32,
            Kind::Ref(Mutability::Mut) => PointerKind::MutRef as u32,
            Kind::Pointer(Mutability::Not) => PointerKind::Const as u32,
            Kind::Pointer(Mutability::Mut) => PointerKind::Mut as u32,
            _ => 0,
        };
        Term::first(number | pointer << Self::POINTER)
    }
    /// As it lies in the words of an image or of instructions, with all that its number says.
    #[inline(always)]
    pub const fn word(self) -> u32 {
        self.bits
    }
    #[inline(always)]
    pub const fn of_word(word: u32) -> Term {
        Term::first(word)
    }
    // Those that every project has, in this order.
    /// `()`.
    pub const UNIT: Term = Term::first(0);
    pub const ERASED: Term = Term::first(1);
    pub const ERROR: Term = Term::first(2);
    pub const fn primitive(which: Primitive) -> Term {
        Term::first(3 + which as u32)
    }
    /// `&str` with an erased lifetime.
    pub const STR_REF: Term =
        Term::of_kind(3 + Primitive::ALL.len() as u32, Kind::Ref(Mutability::Not));
    /// `param`: a parameter, of which every project has the first so many.
    pub const PARAMS: u32 = 512;
    const FIRST_PARAM: u32 = 4 + Primitive::ALL.len() as u32;
    #[track_caller]
    pub const fn param(n: u32) -> Term {
        assert!(n < Self::PARAMS, "more parameters than an item may have");
        Term::first(Self::FIRST_PARAM + n)
    }
    /// The number of the parameter that it is.
    #[inline]
    pub fn as_param(self) -> Option<u32> {
        let n = self.bits.wrapping_sub(Self::FIRST_PARAM);
        (n < Self::PARAMS).then_some(n)
    }
    /// The primitive type that it is.
    #[inline]
    pub fn as_primitive(self) -> Option<Primitive> {
        Primitive::ALL.get(self.bits.wrapping_sub(3) as usize).copied()
    }
    #[inline(always)]
    pub fn pointer_kind(self) -> Option<PointerKind> {
        match (self.bits & !Self::LOCAL) >> Self::POINTER {
            1 => Some(PointerKind::Ref),
            2 => Some(PointerKind::MutRef),
            3 => Some(PointerKind::Const),
            4 => Some(PointerKind::Mut),
            _ => None,
        }
    }
    /// The lengths of arrays that are used most: from this one on, `MOST_LENGTHS` and 0.
    const LENGTHS: u32 = Self::FIRST_PARAM + Self::PARAMS;
    const MOST_LENGTHS: u32 = 64;
    const PINNED: u32 = Self::LENGTHS + Self::MOST_LENGTHS + 1;

    /// Whether it has inference variables and so belongs to one body.
    #[inline]
    pub fn is_local(self) -> bool {
        self.bits & Self::LOCAL != 0
    }
    /// The same, known to be of the project.
    #[inline]
    #[track_caller]
    pub fn settled(self) -> Settled {
        assert!(!self.is_local(), "a type of a body leaves it");
        Settled(self)
    }
    pub(crate) fn generation(self) -> Generation {
        self.generation
    }
    /// One of the project, by both.
    pub(crate) const fn of_generation(number: u32, generation: Generation) -> Self {
        Term { bits: number, generation }
    }
    pub(crate) fn local(place: usize) -> Self {
        Term { bits: place as u32 | Self::LOCAL, generation: Generation::default() }
    }
    pub(crate) fn place(self) -> usize {
        (self.bits & Self::NUMBER) as usize
    }
    /// Its place among the terms of the project, for tables beside those. Not of one that belongs to a body.
    #[inline]
    pub fn number(self) -> u32 {
        debug_assert!(!self.is_local());
        self.bits & Self::NUMBER
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u32)]
pub enum Kind {
    // ---- lifetimes
    /// "Some lifetime": in an erased term, every free one.
    Erased,
    Static,
    /// A lifetime parameter of the item, numbered with its other parameters, or any other lifetime with a name.
    Named(u32),
    LifetimeVar(u32),
    /// Bound by the binder that is so many outwards, and which one of its lifetimes.
    Bound(u16, u16),
    /// A lifetime that `for<..>` has made a constant.
    Placeholder(u32),

    // ---- types. `Param` and the variables may be constants as well
    Primitive(Primitive),
    Adt(AdtId),
    Foreign(ForeignId),
    /// Of a type and a length.
    Array,
    Slice,
    /// Of a lifetime and a type.
    Ref(Mutability),
    Pointer(Mutability),
    Tuple,
    /// Of what it takes and, last, what it gives back; with the number of lifetimes that it binds.
    FnPointer(FnHeader, u16),
    /// The type of one function, of its arguments.
    Function(FnId),
    /// Of the arguments of what it stands in, then its kind, signature and captures.
    Closure(ClosureId),
    /// Like `Closure`; what its signature gives is the coroutine that refers to what the closure holds. One more at the
    /// end is for the `Fn` traits and a call by value: a tuple of how it may be called by these, written as a kind, and
    /// of the coroutine that they give, which has taken all with it.
    AsyncClosure(AsyncClosureId),
    /// Of the arguments of what it stands in, then its kind, what `resume` takes, what it yields and returns, captures.
    Coroutine(CoroutineId),
    /// What a coroutine keeps while it rests.
    Witness(CoroutineId),
    /// Of a lifetime, then `DynTrait`, `DynAssoc` and `DynAuto`.
    Dyn,
    /// The main trait of a `dyn` type without `Self`, and how many lifetimes its `for` binds.
    DynTrait(TraitId, u16),
    /// The value of an associated type, last, after its arguments without `Self`.
    DynAssoc(AssocId, u16),
    DynAuto(TraitId),
    /// `<A as Trait<..>>::Name`, of the arguments of the trait, then its own.
    Assoc(AssocId),
    Opaque(OpaqueId),
    Alias(AliasId),
    Param(u32),
    /// A type that a pattern restricts, then the least and the greatest number that it lets through: `u128`. If the
    /// least is greater, those between the two are left out.
    Pattern,
    UnsafeBinder(u16),
    /// The type of something that is wrong already. It equals everything.
    Error,

    // ---- inference variables
    TypeVar(u32),
    IntVar(u32),
    FloatVar(u32),
    ConstVar(u32),
    /// Stands for the n-th variable of a goal that is remembered within one body.
    Slot(VarKind, u32),

    // ---- constants
    /// A number, `bool` or `char`, by its bits without a sign, lower half first; the first child is its type. What has
    /// more than 64 bits has the upper ones as a second child. `Global::value` makes them.
    Value(u32, u32),
    Unevaluated(ConstId),

    // ---- goals
    /// Of `Self` and the other arguments.
    Trait(TraitId),
    NotTrait(TraitId),
    /// `Assoc` first, then its value.
    Equal,
    /// Of two lifetimes, of which the first lives at least as long as the second.
    Outlives,
    TypeOutlives,
    ConstHasType,
    WellFormed,
    DynCompatible(TraitId),
    /// The first is a subtype of the second.
    Subtype,
    Coerce,
    ConstEqual,
    /// Can never be decided.
    Ambiguous,
    /// `for<..>` with so many lifetimes, of a goal.
    ForAll(u16),
    /// A goal that the solver does not handle.
    Other,
}

holds! { impl<T: From<Held>> Holds<T> for enum Kind {
    Erased, Static, Named(number), LifetimeVar(number), Bound(outwards, number), Placeholder(number),
    Primitive(which), Adt(id), Foreign(id), Array, Slice, Ref(mutability), Pointer(mutability), Tuple,
    FnPointer(header, lifetimes), Function(id), Closure(id), AsyncClosure(id), Coroutine(id), Witness(id), Dyn,
    DynTrait(id, lifetimes), DynAssoc(id, lifetimes), DynAuto(id), Assoc(id), Opaque(id), Alias(id), Param(number),
    Pattern, UnsafeBinder(lifetimes), Error,
    TypeVar(number), IntVar(number), FloatVar(number), ConstVar(number), Slot(kind, number),
    Value(low, high), Unevaluated(id),
    Trait(id), NotTrait(id), Equal, Outlives, TypeOutlives, ConstHasType, WellFormed, DynCompatible(id), Subtype,
        Coerce,
    ConstEqual, Ambiguous, ForAll(lifetimes), Other,
} }
holds! { impl<T: From<Held>> Holds<T> for struct FnHeader { abi, safe, variadic } }
holds_nothing!(Mutability, VarKind, Primitive, Abi, Flags, Params);

impl Kind {
    /// What lies behind its number in memory, with 0 where this kind has nothing.
    fn fields(self) -> [u32; 2] {
        use Kind::*;
        let two = |low: u16, high: u16| u32::from(low) | u32::from(high) << 16;
        match self {
            Named(n) | LifetimeVar(n) | Placeholder(n) | Param(n) => [n, 0],
            TypeVar(n) | IntVar(n) | FloatVar(n) | ConstVar(n) => [n, 0],
            Bound(outwards, n) => [two(outwards, n), 0],
            Primitive(p) => [p as u32, 0],
            Ref(how) | Pointer(how) => [how as u32, 0],
            FnPointer(FnHeader { abi, safe, variadic }, n) => {
                [u32::from(abi.0) | u32::from(safe) << 8 | u32::from(variadic) << 16, n.into()]
            }
            Adt(AdtId(n)) | Foreign(ForeignId(n)) | Function(FnId(n)) | Closure(ClosureId(n)) => [n, 0],
            AsyncClosure(AsyncClosureId(n)) | Coroutine(CoroutineId(n)) | Witness(CoroutineId(n)) => [n, 0],
            DynTrait(TraitId(n), lifetimes) | DynAssoc(AssocId(n), lifetimes) => [n, lifetimes.into()],
            DynAuto(TraitId(n)) | Trait(TraitId(n)) | NotTrait(TraitId(n)) | DynCompatible(TraitId(n)) => [n, 0],
            Assoc(AssocId(n)) | Opaque(OpaqueId(n)) | Alias(AliasId(n)) | Unevaluated(ConstId(n)) => [n, 0],
            UnsafeBinder(lifetimes) | ForAll(lifetimes) => [lifetimes.into(), 0],
            Slot(kind, n) => [kind as u32, n],
            Value(low, high) => [low, high],
            Erased | Static | Array | Slice | Tuple | Dyn | Pattern | Error => [0; 2],
            Equal | Outlives | TypeOutlives | ConstHasType | WellFormed | Subtype | Coerce => [0; 2],
            ConstEqual | Ambiguous | Other => [0; 2],
        }
    }
    /// Whether the children stand inside a binder of this node.
    pub fn binds(self) -> bool {
        use Kind::*;
        matches!(
            self,
            FnPointer(..) | Function(_) | DynTrait(..) | DynAssoc(..) | DynAuto(_) | UnsafeBinder(_) | ForAll(_)
        )
    }
    pub fn is_lifetime(self) -> bool {
        use Kind::*;
        matches!(self, Erased | Static | Named(_) | LifetimeVar(_) | Bound(..) | Placeholder(_))
    }
    /// The number of an inference variable, which all kinds of variables share. Lifetimes are not among them.
    pub fn variable(self) -> Option<u32> {
        use Kind::*;
        match self {
            TypeVar(i) | IntVar(i) | FloatVar(i) | ConstVar(i) => Some(i),
            _ => None,
        }
    }
    /// Whether it is bound by the outermost binder that the walk has not passed.
    pub(crate) fn bound_at(self, depth: u16) -> Option<u16> {
        match self {
            Kind::Bound(outwards, i) if outwards == depth => Some(i),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Mutability {
    Not,
    Mut,
}

/// What stands before the arguments of a function pointer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(C)]
pub struct FnHeader {
    pub abi: Abi,
    pub safe: bool,
    pub variadic: bool,
}

/// How a function is called, by the place of its name in `Abi::ALL`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(transparent)]
pub struct Abi(u8);
impl Abi {
    pub const RUST: Abi = Abi(0);
    pub const RUST_CALL: Abi = Abi(1);
    pub const C: Abi = Abi(2);
    /// The text in the program is no name of one, which is an error that others tell.
    pub const UNKNOWN: Abi = Abi(3);
    const ALL: [&'static str; 41] = [
        "Rust", "rust-call", "C", "?", "system", "cdecl", "sysv64", "efiapi", "C-unwind", "system-unwind",
        "cdecl-unwind", "sysv64-unwind", "win64", "win64-unwind", "custom", "Swift", "aapcs", "aapcs-unwind",
        "avr-interrupt", "avr-non-blocking-interrupt", "cmse-nonsecure-call", "cmse-nonsecure-entry", "fastcall",
        "fastcall-unwind", "gpu-kernel", "msp430-interrupt", "ptx-kernel", "riscv-interrupt-m", "riscv-interrupt-s",
        "stdcall", "stdcall-unwind", "thiscall", "thiscall-unwind", "vectorcall", "vectorcall-unwind", "x86-interrupt",
        "interrupt", "rust-cold", "rust-preserve-none", "rust-intrinsic", "unadjusted",
    ];
    pub fn of(name: &str) -> Abi {
        let place = Self::ALL.iter().position(|known| *known == name);
        place.map_or(Self::UNKNOWN, |n| Abi(u8::try_from(n).expect("there are not so many")))
    }
    pub fn name(self) -> &'static str {
        Self::ALL[self.0 as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum VarKind {
    Type,
    Integer,
    Float,
    Const,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[rustfmt::skip]
#[repr(u8)]
pub enum Primitive {
    Bool, Char, Str, Never,
    I8, I16, I32, I64, I128, Isize, U8, U16, U32, U64, U128, Usize,
    F16, F32, F64, F128,
}

impl Primitive {
    #[rustfmt::skip]
    pub const ALL: [Primitive; 20] = {
        use Primitive::*;
        [Bool, Char, Str, Never, I8, I16, I32, I64, I128, Isize, U8, U16, U32, U64, U128, Usize, F16, F32, F64, F128]
    };
    const NAMES: [&'static str; 20] = [
        "bool", "char", "str", "!", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128",
        "usize", "f16", "f32", "f64", "f128",
    ];
    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }
    pub fn is_integer(self) -> bool {
        (Primitive::I8..=Primitive::Usize).contains(&self)
    }
    pub fn is_float(self) -> bool {
        self >= Primitive::F16
    }
}

/// What occurs anywhere in a term.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Flags(u16);

impl Flags {
    pub const NONE: Flags = Flags(0);
    /// An inference variable, but not one for a lifetime.
    pub const VAR: Flags = Flags(1);
    pub const PARAM: Flags = Flags(1 << 1);
    /// An associated type.
    pub const ASSOC: Flags = Flags(1 << 2);
    pub const OPAQUE: Flags = Flags(1 << 3);
    pub const PLACEHOLDER: Flags = Flags(1 << 4);
    /// A lifetime that is neither bound nor a placeholder.
    pub const LIFETIME: Flags = Flags(1 << 5);
    pub const NAMED: Flags = Flags(1 << 6);
    pub const ERROR: Flags = Flags(1 << 7);
    pub const LIFETIME_VAR: Flags = Flags(1 << 8);
    pub const SLOT: Flags = Flags(1 << 9);
    /// Something with a declaration that marks rest on: a type, a function, the trait of a `dyn` type.
    pub const DECLARED: Flags = Flags(1 << 10);

    pub const STATIC: Flags = Flags(1 << 11);
    /// `dyn Trait`.
    pub const OBJECT: Flags = Flags(1 << 12);
    /// A closure or coroutine.
    pub const CLOSURE: Flags = Flags(1 << 13);
    /// Of an empty place in the table.
    const GONE: Flags = Flags(1 << 15);
    /// Lifetimes that a term of a try that relates them may have where others have an erased one.
    pub const TOLD_LIFETIME: Flags = Flags::LIFETIME_VAR.or(Flags::NAMED).or(Flags::STATIC);

    pub const fn or(self, other: Flags) -> Flags {
        Flags(self.0 | other.0)
    }
    #[inline]
    pub const fn any_of(self, others: Flags) -> bool {
        self.0 & others.0 != 0
    }
    /// Only terms of a body can have one of these: what has a variable or slot in it is entered there, never in the
    /// project's table. So of any other term nobody need look for them.
    pub(crate) const OF_BODY: Flags = Flags::VAR.or(Flags::SLOT).or(Flags::LIFETIME_VAR);
    #[inline]
    pub(crate) const fn without(self, others: Flags) -> Flags {
        Flags(self.0 & !others.0)
    }

    fn of(kind: Kind) -> Flags {
        match kind {
            Kind::TypeVar(_) | Kind::IntVar(_) | Kind::FloatVar(_) | Kind::ConstVar(_) => Flags::VAR,
            Kind::Param(_) => Flags::PARAM,
            Kind::Assoc(_) => Flags::ASSOC,
            Kind::Opaque(_) => Flags::OPAQUE,
            Kind::Placeholder(_) => Flags::PLACEHOLDER,
            Kind::Named(_) => Flags::NAMED.or(Flags::LIFETIME),
            Kind::Erased => Flags::LIFETIME,
            Kind::Static => Flags::STATIC.or(Flags::LIFETIME),
            Kind::LifetimeVar(_) => Flags::LIFETIME_VAR.or(Flags::LIFETIME),
            Kind::Error => Flags::ERROR,
            Kind::Slot(..) => Flags::SLOT,
            Kind::Adt(_) | Kind::Function(_) | Kind::DynTrait(..) => Flags::DECLARED,
            Kind::Dyn => Flags::OBJECT,
            Kind::Closure(_) | Kind::AsyncClosure(_) | Kind::Coroutine(_) | Kind::Witness(_) => Flags::CLOSURE,
            _ => Flags::NONE,
        }
    }
}

/// The parameters that something mentions, one bit for each; all from the 64th on share one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct Params(u64);

impl Params {
    pub fn one(i: u32) -> Self {
        Params(1 << i.min(63))
    }
    pub fn and(self, other: Self) -> Self {
        Params(self.0 | other.0)
    }
    pub fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
    pub fn within(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }
    /// With the `i`-th, unless it shares its bit with others.
    pub fn with_single(self, i: u32) -> Self {
        if i < 63 {
            self.and(Self::one(i))
        } else {
            self
        }
    }
}

/// A term as it lies in the table. Up to six children stand in the term itself; more lie in a row, of which it says the
/// beginning.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct Node {
    pub kind: Kind,
    few: [Term; Node::FEW],
    count: u32,
    pub params: Params,
    /// Where its children are, if they are more.
    first: u32,
    pub flags: Flags,
    /// How many binders outside of it it refers to.
    pub outer: u16,
    generation: Generation,
}
const _: () = assert!(Generation::ARE_CHECKED || size_of::<Node>() == 56);
derust_rows::zeroed_by! {
    Abi = Abi::RUST;
    Flags = Flags::NONE;
    Params = Params(0);
    Term = Term::UNIT;
}
derust_rows::zeroed_by! { Kind: u32 = Kind::Erased }
#[cfg(not(feature = "trial"))]
derust_rows::plain_keys! { Term: u32; }
// With the generation that tests look at.
#[cfg(feature = "trial")]
derust_rows::plain_keys! { Term: u64; }
derust_rows::zeroed! { Node { kind few count params first flags outer generation } }

impl Node {
    pub const FEW: usize = 6;

    /// `more`: where children lie that are more than have room in it.
    pub fn new(
        kind: Kind,
        children: &[Term],
        flags_of: impl Fn(Term) -> (Flags, u16, Params),
        more: impl FnOnce(&[Term]) -> u32,
    ) -> Node {
        let (mut flags, mut outer, mut params) = (Flags::of(kind), 0, Params::default());
        for &child in children {
            let of = flags_of(child);
            flags = flags.or(of.0);
            outer = outer.max(of.1);
            params = params.and(of.2);
        }
        match kind {
            Kind::Param(i) => params = Params::one(i),
            Kind::Bound(depth, _) => outer = depth.checked_add(1).expect("types are not nested that deep"),
            _ if kind.binds() => outer = outer.saturating_sub(1),
            _ => {}
        }
        let (mut few, mut first) = ([Term::ERASED; Self::FEW], 0);
        match few.get_mut(..children.len()) {
            Some(few) => few.copy_from_slice(children),
            None => first = more(children),
        }
        let count = children.len() as u32;
        Node { kind, few, count, params, first, flags, outer, generation: Generation::FIRST }
    }
    #[inline]
    pub fn said(&self) -> (Flags, u16, Params) {
        (self.flags, self.outer, self.params)
    }
    /// `more`: the rows of those that have more of them.
    #[inline]
    pub fn children<'a>(&'a self, more: impl FnOnce(u32, u32) -> &'a [Term]) -> &'a [Term] {
        match self.few.get(..self.count as usize) {
            Some(few) => few,
            None => more(self.first, self.count),
        }
    }
}
/// Whether two lists are the same, one by one: most have one or two, for which a call that compares memory takes longer.
#[inline]
pub(crate) fn same(a: &[Term], b: &[Term]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a == b)
}

pub(crate) fn hash_of(kind: Kind, children: &[Term]) -> u64 {
    FxBuildHasher.hash_one((kind, children))
}

/// Where in the note of a type the reference to it stands.
pub(crate) fn reference_shift(mutability: Mutability) -> u32 {
    match mutability {
        Mutability::Not => 0,
        Mutability::Mut => 32,
    }
}
