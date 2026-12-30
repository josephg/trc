//! What the numbers in the tables of `G` stand for, as types. One that may be a row of several tables is an enum; where
//! it lies in a table it has a packed form, which nobody sees outside of here.

use crate::{
    glob::{d, di, dk, mkdef, Def},
    op::{Op, OpByte},
    types::Ty,
};
use std::marker::PhantomData;

/// What a table is indexed by: its own type of key, so that no table is read with the number of something else, or
/// `usize` for those that have none yet. For fns that are about rows of any table, such as `shared::crate_of_row`.
pub trait Key: Copy {
    /// What a new row is told by.
    type New;
    fn new(row: usize) -> Self::New;
    fn row_of(new: Self::New) -> usize;
    /// The key of a row that is there.
    fn of_row(row: usize) -> Self;
    fn row(self) -> usize;
    /// What `of_row` makes the same key from: for a `Ty` that is more than its row, as it may be a pointer.
    #[inline(always)]
    fn word(self) -> usize {
        self.row()
    }
}
impl Key for usize {
    type New = u32;
    #[inline(always)]
    fn new(row: usize) -> u32 {
        row as u32
    }
    #[inline(always)]
    fn row_of(new: u32) -> usize {
        new as usize
    }
    #[inline(always)]
    fn of_row(row: usize) -> usize {
        row
    }
    #[inline(always)]
    fn row(self) -> usize {
        self
    }
}
/// Of the tables that have something for each type: a row, so neither local nor a pointer. Each of them has room for
/// `LOCAL` rows, and `row` is cut to that: no `Ty` reads or writes outside of them. With one that is no row it is a
/// wrong row, though, or an empty one, and only debug assertions tell.
impl Key for Ty {
    type New = Ty;
    #[inline(always)]
    fn new(row: usize) -> Ty {
        Ty::at(row as u32)
    }
    #[inline(always)]
    #[cfg_attr(debug_assertions, track_caller)]
    fn row_of(new: Ty) -> usize {
        new.row()
    }
    #[inline(always)]
    fn of_row(row: usize) -> Ty {
        // `Maybe` holds any type this way.
        Ty::of_bits(row as u32)
    }
    #[inline(always)]
    #[cfg_attr(debug_assertions, track_caller)]
    fn row(self) -> usize {
        debug_assert!(self.is_row(), "no row of a table by type: {self:?}");
        self.local_number() as usize
    }
    #[inline(always)]
    fn word(self) -> usize {
        self.bits() as usize
    }
}
/// Types of keys, in 4 bytes. They have an order, which is that of the rows, but nothing can be added to one.
macro_rules! keys { ($($(#[$about:meta])* $key:ident $(= $kind:ident)?)*) => { $(
    $(#[$about])*
    #[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    #[repr(transparent)]
    pub struct $key(u32);
    impl $key {
        /// For numbers that come from an image or a `Def`, and those that the compiler knows.
        #[inline(always)]
        pub const fn at(row: u32) -> Self {
            $key(row)
        }
        /// For images, hashes and bit sets.
        #[inline(always)]
        pub const fn bits(self) -> u32 {
            self.0
        }
        /// The row `n` behind this one: rows of what belongs together lie so.
        #[inline(always)]
        pub fn nth(self, n: u32) -> Self {
            $key(self.0 + n)
        }
        /// How many rows it is behind `first`, which is not behind it.
        #[inline(always)]
        pub fn behind(self, first: Self) -> u32 {
            self.0 - first.0
        }
        /// This row and those behind it, `n` in all.
        #[inline(always)]
        pub fn run(self, n: u32) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator + Clone + use<> {
            (self.0..self.0 + n).map($key)
        }
    }
    $(impl $key {
        /// The item `x`, which is known to be one of these.
        #[inline(always)]
        #[track_caller]
        pub fn of(x: Def) -> Self {
            debug_assert_eq!(dk(x), d::$kind);
            $key(di(x) as u32)
        }
        #[inline(always)]
        pub fn def(self) -> Def {
            mkdef(d::$kind, self.0)
        }
    })?
    impl Key for $key {
        type New = $key;
        #[inline(always)]
        fn new(row: usize) -> $key {
            $key(row as u32)
        }
        #[inline(always)]
        fn row_of(new: $key) -> usize {
            new.row()
        }
        #[inline(always)]
        fn of_row(row: usize) -> $key {
            $key(row as u32)
        }
        #[inline(always)]
        fn row(self) -> usize {
            self.0 as usize
        }
    }
    crate::zeroed_by! { $key = $key(0); }
)* } }
keys! {
    /// A row of `G::traits`.
    TraitId = TRAIT
    /// A row of `G::consts`: a constant or a static.
    ConstId = CONST
    /// A row of `G::fns`.
    FnId = FN
    /// A row of `G::aliases`.
    AliasId = ALIAS
    /// A row of `G::timpls`, the impls of traits: not of `G::impls`, which has the impls as written.
    TImplId
    /// A row of `G::clos`: a closure, or the future of an `async` block.
    CloId
    /// A row of `G::atys`: an associated type, or an `impl Trait`.
    ATyId = ATYPE
    /// A row of `G::adts`: a struct, an enum or a union. The `Def` is that of its constructor; the type itself has the
    /// number of its `Ty`.
    AdtId = CTOR
    /// A row of `G::variants`, where those of one enum lie side by side.
    VariantId = VARIANT
    /// A row of `G::fields`: the fields of one struct or variant lie side by side, and so do all of one enum.
    FieldId
    /// A row of `G::bounds`, where those of one item lie side by side.
    BoundId
    /// A row of `G::impls` or `G::lib_impls`: an impl as it is written, of any kind.
    ImplId
    /// A row of `G::kinsts`: a constant for certain arguments.
    KInstId
    /// A batch of code of one program, see `link::Batch`: an index into `link::Order::batches`.
    BatchId
    /// A row of `G::modules`: a module, or a block with items in it. As a visibility it is the module in which
    /// something can be seen.
    ModId = MOD
    /// An impl as written, of this crate or one below it, as `G::impl_at` counts: those of the crates below come first.
    WrittenId
}
impl ModId {
    /// What stands above all crates: what is visible there is visible everywhere.
    pub const TOP: ModId = ModId(0);
}
/// Modules that lie side by side: that of a crate, and those in it.
#[derive(Clone, Copy, Default)]
pub struct ModuleRun {
    pub first: ModId,
    pub n: u32,
}
impl ModuleRun {
    /// This module and all that come behind it, while its crate is being compiled.
    pub fn from(first: ModId) -> ModuleRun {
        ModuleRun { first, n: u32::MAX }
    }
    /// Is its end not known yet?
    pub fn is_open(self) -> bool {
        self.n == u32::MAX
    }
    #[inline(always)]
    pub fn has(self, m: ModId) -> bool {
        m.0.wrapping_sub(self.first.0) < self.n
    }
}
/// Where a field or a fn of an impl can be seen, and whether it leaks: whether its type names one that can be seen in
/// fewer modules, see `G::hidden`.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct Vis(u32);
impl Vis {
    pub const EVERYWHERE: Vis = Vis(0);
    const LEAKS: u32 = 1 << 31;
    #[inline(always)]
    pub fn module(self) -> ModId {
        ModId(self.0 & !Self::LEAKS)
    }
    #[inline(always)]
    pub fn leaks(self) -> bool {
        self.0 & Self::LEAKS != 0
    }
    pub fn leaking(self, leaks: bool) -> Vis {
        Vis(self.module().0 | if leaks { Self::LEAKS } else { 0 })
    }
}
impl From<ModId> for Vis {
    #[inline(always)]
    fn from(module: ModId) -> Vis {
        Vis(module.0)
    }
}
crate::zeroed_by! { Vis = Vis(0); }
/// A key in a row that may have none, in 4 bytes: 0, or the number of the row + 1. Whoever wants to know asks `get`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct Maybe<K> {
    /// The number of the row + 1, or 0.
    row: u32,
    of: PhantomData<K>,
}
impl<K: Key> Maybe<K> {
    pub const NONE: Self = Maybe { row: 0, of: PhantomData };
    /// For a number that has room for something else, too, at another time.
    #[inline(always)]
    pub fn bits(self) -> u32 {
        self.row
    }
    #[inline(always)]
    pub fn of_bits(bits: u32) -> Self {
        Maybe { row: bits, of: PhantomData }
    }
    #[inline(always)]
    pub fn get(self) -> Option<K> {
        (self.row != 0).then(|| K::of_row(self.row as usize - 1))
    }
    #[inline(always)]
    pub fn is_some(self) -> bool {
        self.row != 0
    }
    #[inline(always)]
    pub fn is_none(self) -> bool {
        self.row == 0
    }
}
impl<K: Key> From<Option<K>> for Maybe<K> {
    #[inline(always)]
    fn from(x: Option<K>) -> Self {
        Maybe { row: x.map_or(0, |k| k.word() as u32 + 1), of: PhantomData }
    }
}
impl<K: Key> Default for Maybe<K> {
    fn default() -> Self {
        Self::NONE
    }
}
crate::zeroed! { Maybe<K> { row of } }

/// What a bound asks of its arguments.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked {
    /// They have this trait.
    Trait(TraitId),
    /// `Trait<Item = Type>`: this associated type is that. The arguments are the tuple (trait reference, type).
    Item(ATyId),
    /// Only in `Fx::pending`: this operator is there for operands whose types are not known yet. The arguments are the
    /// types of both and of the result.
    Operator(Op),
}
/// `Asked` in 4 bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Asks(u32);
impl Asks {
    /// For images and hashes.
    #[inline(always)]
    pub const fn bits(self) -> u32 {
        self.0
    }
    pub const fn of_bits(bits: u32) -> Asks {
        Asks(bits)
    }
    const ITEM: u32 = 1 << 30;
    const OPERATOR: u32 = Self::ITEM | 1 << 29;
    #[inline]
    pub fn get(self) -> Asked {
        if self.0 & Self::ITEM == 0 {
            Asked::Trait(TraitId(self.0))
        } else if self.0 < Self::OPERATOR {
            Asked::Item(ATyId(self.0 & !Self::ITEM))
        } else {
            Asked::Operator(OpByte::from_bits(self.0 - Self::OPERATOR).get())
        }
    }
    #[inline(always)]
    pub fn item(it: ATyId) -> Asks {
        Asks(Self::ITEM | it.0)
    }
    #[inline(always)]
    pub fn is_trait(self) -> bool {
        self.0 & Self::ITEM == 0
    }
    #[inline(always)]
    pub fn as_trait(self) -> Option<TraitId> {
        self.is_trait().then_some(TraitId(self.0))
    }
    #[inline(always)]
    pub fn as_item(self) -> Option<ATyId> {
        (self.0 & Self::OPERATOR == Self::ITEM).then_some(ATyId(self.0 & !Self::ITEM))
    }
    /// The same as `as_trait` and `as_item` where it is known to be one.
    #[inline]
    #[track_caller]
    pub fn expect_trait(self) -> TraitId {
        match self.as_trait() {
            Some(tr) => tr,
            None => self.is_other(),
        }
    }
    #[inline]
    #[track_caller]
    pub fn expect_item(self) -> ATyId {
        match self.as_item() {
            Some(it) => it,
            None => self.is_other(),
        }
    }
    #[cold]
    #[inline(never)]
    #[track_caller]
    fn is_other(self) -> ! {
        panic!("a bound is taken for one of another kind: {:?}", self.get())
    }
}
impl From<Asked> for Asks {
    #[inline]
    fn from(x: Asked) -> Self {
        Asks(match x {
            Asked::Trait(tr) => tr.0,
            Asked::Item(it) => Self::ITEM | it.0,
            Asked::Operator(op) => Self::OPERATOR + op as u32,
        })
    }
}
impl From<TraitId> for Asks {
    #[inline(always)]
    fn from(tr: TraitId) -> Self {
        Asks(tr.0)
    }
}
impl PartialEq<TraitId> for Asks {
    #[inline(always)]
    fn eq(&self, tr: &TraitId) -> bool {
        self.0 == tr.0
    }
}
crate::zeroed_by! {
    Asks = Asks(0);
}

/// Whose an associated or opaque type is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Giver {
    /// `type T;` in this trait, or what an `impl Trait` in the result of one of its fns stands for.
    Trait(TraitId),
    /// The `impl Trait` in the result of this fn.
    Fn(FnId),
    /// The same in an alias, while no fn is known that says what it is.
    Alias,
}
/// `Giver` in 4 bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct GiverBits(u32);
impl GiverBits {
    #[inline(always)]
    pub fn bits(self) -> u32 {
        self.0
    }
    #[inline(always)]
    pub fn of_bits(bits: u32) -> GiverBits {
        GiverBits(bits)
    }
    /// Not of a trait.
    const OPAQUE: u32 = 1 << 31;
    const ALIAS: u32 = u32::MAX;
    #[inline]
    pub fn get(self) -> Giver {
        if self.0 & Self::OPAQUE == 0 {
            Giver::Trait(TraitId(self.0))
        } else if self.0 == Self::ALIAS {
            Giver::Alias
        } else {
            Giver::Fn(FnId(self.0 & !Self::OPAQUE))
        }
    }
    /// The trait, if it is of one.
    #[inline(always)]
    pub fn as_trait(self) -> Option<TraitId> {
        (self.0 & Self::OPAQUE == 0).then_some(TraitId(self.0))
    }
    /// The same where it is known to be of one, as opaque types were sorted out before.
    #[inline]
    #[track_caller]
    pub fn expect_trait(self) -> TraitId {
        #[cold]
        #[inline(never)]
        #[track_caller]
        fn opaque(of: Giver) -> ! {
            panic!("an opaque type is taken for one of a trait: {of:?}")
        }
        match self.as_trait() {
            Some(tr) => tr,
            None => opaque(self.get()),
        }
    }
    #[inline]
    pub fn as_fn(self) -> Option<FnId> {
        match self.get() {
            Giver::Fn(f) => Some(f),
            _ => None,
        }
    }
    #[inline(always)]
    pub fn is_opaque(self) -> bool {
        self.0 & Self::OPAQUE != 0
    }
    /// Is it an associated type of this trait?
    #[inline(always)]
    pub fn is_trait(self, tr: TraitId) -> bool {
        !self.is_opaque() && self.0 == tr.0
    }
}
impl From<Giver> for GiverBits {
    #[inline]
    fn from(x: Giver) -> Self {
        let bits = match x {
            Giver::Trait(tr) => tr.0,
            Giver::Fn(f) => Self::OPAQUE | f.0,
            Giver::Alias => Self::ALIAS,
        };
        debug_assert!(Self(bits).get() == x);
        GiverBits(bits)
    }
}

/// What a fn or a constant is an item of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Home {
    /// Of a module, a block or a type itself.
    Own,
    /// Declared by this trait.
    Trait(TraitId),
    /// Of this impl of a trait, a row of `G::timpls`.
    Impl(TImplId),
}
/// `Home` in 4 bytes. All bits 0 is `Own`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct HomeBits(u32);
impl HomeBits {
    pub const OWN: HomeBits = HomeBits(0);
    const IMPL: u32 = 1 << 31;
    #[inline]
    pub fn get(self) -> Home {
        match self.0 {
            0 => Home::Own,
            x if x & Self::IMPL != 0 => Home::Impl(TImplId(x & !Self::IMPL)),
            x => Home::Trait(TraitId(x - 1)),
        }
    }
    /// The trait that declares it.
    #[inline(always)]
    pub fn as_trait(self) -> Option<TraitId> {
        // With 0 for `Own` this is one comparison.
        (self.0.wrapping_sub(1) < Self::IMPL - 1).then(|| TraitId(self.0 - 1))
    }
    /// The impl of a trait that it is in.
    #[inline(always)]
    pub fn as_impl(self) -> Option<TImplId> {
        (self.0 & Self::IMPL != 0).then_some(TImplId(self.0 & !Self::IMPL))
    }
    #[inline(always)]
    pub fn is_impl(self) -> bool {
        self.0 & Self::IMPL != 0
    }
    /// The same as `as_impl` and `as_trait` where it is known to be of one.
    #[inline]
    #[track_caller]
    pub fn expect_impl(self) -> TImplId {
        match self.as_impl() {
            Some(im) => im,
            None => self.is_other(),
        }
    }
    #[inline]
    #[track_caller]
    pub fn expect_trait(self) -> TraitId {
        match self.as_trait() {
            Some(tr) => tr,
            None => self.is_other(),
        }
    }
    #[cold]
    #[inline(never)]
    #[track_caller]
    fn is_other(self) -> ! {
        panic!("an item is taken for one of another kind: {:?}", self.get())
    }
    #[inline(always)]
    pub fn is_own(self) -> bool {
        self.0 == 0
    }
}
impl From<Home> for HomeBits {
    #[inline]
    fn from(x: Home) -> Self {
        let bits = match x {
            Home::Own => 0,
            Home::Trait(tr) => tr.0 + 1,
            Home::Impl(im) => Self::IMPL | im.0,
        };
        debug_assert!(Self(bits).get() == x);
        HomeBits(bits)
    }
}

/// What an impl has for an item of its trait, an element of `G::iitems`: a definition or a type. Its place says which:
/// the types stand behind the fns and constants.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct ImplItem(u32);
impl ImplItem {
    /// It has none, or the one of the trait, or has not said yet what the type is.
    pub const NONE: ImplItem = ImplItem(0);
    /// No item, but in the list behind all of them, see `impls::default_marks`: this one is `default`.
    pub const DEFAULT: ImplItem = ImplItem(1);
    #[inline(always)]
    pub fn of_ty(t: Ty) -> ImplItem {
        ImplItem(t.bits() + 1)
    }
    #[inline(always)]
    pub fn is_none(self) -> bool {
        self.0 == 0
    }
    #[inline(always)]
    pub fn is_some(self) -> bool {
        self.0 != 0
    }
    /// The fn or constant, or `Def::NONE`.
    #[inline(always)]
    pub fn def(self) -> Def {
        debug_assert!(matches!(self.0 >> 28, 0 | d::FN | d::CONST));
        Def::of_bits(self.0)
    }
    /// What the associated type is, where there is something.
    #[inline(always)]
    pub fn ty(self) -> Ty {
        debug_assert!(self.0 != 0);
        Ty::of_bits(self.0 - 1)
    }
}
impl From<Def> for ImplItem {
    #[inline(always)]
    fn from(x: Def) -> Self {
        ImplItem(x.bits())
    }
}
crate::zeroed_by! {
    ImplItem = ImplItem::NONE;
    GiverBits = GiverBits(0);
    HomeBits = HomeBits::OWN;
    ProofBits = ProofBits::NONE;
}

/// What a fn or static of an `extern` block is for this program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum External {
    /// Something from outside, under its own name.
    Declared,
    /// The same, under the name in this literal.
    Named(u32),
    /// This fn or static of the program.
    Same(LinkedBits),
}
impl External {
    const NAMED: u32 = 1 << 30;
    const SAME: u32 = 1 << 31;
    /// With the literal `lit`, where `u32::MAX` (`NONE`) stands for the own name.
    pub fn named(lit: u32) -> External {
        if lit == u32::MAX {
            External::Declared
        } else {
            External::Named(lit)
        }
    }
    /// For images. There it is one of a fn.
    pub fn bits(self) -> u32 {
        match self {
            External::Declared => 0,
            External::Named(lit) => Self::NAMED | lit,
            External::Same(x) => Self::SAME | x.as_fn().expect("it is one of a fn").bits(),
        }
    }
    pub fn of_bits(bits: u32) -> External {
        match bits {
            0 => External::Declared,
            x if x & Self::SAME != 0 => External::Same(FnId(x & !Self::SAME).into()),
            x => External::Named(x & !Self::NAMED),
        }
    }
}
/// `Konst::import`, in 4 bytes: `None`, or what a static from an `extern` block is.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct ExternalBits(u32);
impl ExternalBits {
    pub const NONE: ExternalBits = ExternalBits(0);
    const DECLARED: u32 = 1 << 29;
    pub fn get(self) -> Option<External> {
        match self.0 {
            0 => None,
            Self::DECLARED => Some(External::Declared),
            x if x & External::SAME != 0 => Some(External::Same(ConstId(x & !External::SAME).into())),
            x => Some(External::Named(x & !External::NAMED)),
        }
    }
    #[inline(always)]
    pub fn is_some(self) -> bool {
        self.0 != 0
    }
    #[inline(always)]
    pub fn is_none(self) -> bool {
        self.0 == 0
    }
}
impl From<External> for ExternalBits {
    fn from(x: External) -> Self {
        ExternalBits(match x {
            External::Declared => Self::DECLARED,
            External::Named(lit) => External::NAMED | lit,
            External::Same(x) => External::SAME | x.expect_static().bits(),
        })
    }
}
/// Who gives a fn its body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FnCode {
    /// Nobody: one that a trait asks for, or one of an `extern` block that comes from outside under its own name.
    None,
    /// The text: this is the token of the `{`.
    Text(u32),
    /// A `derive`. It has no text, its struct or enum is that of `Func::self_ty`, which trait it is says `Func::name`.
    Derived,
    /// It makes this struct or variant of its fields.
    Constructor(Def),
    /// The compiler makes what the program begins with: `main` of tests and macros, or what calls the `main` of the
    /// program. Its place, or 0 as long as that is not known.
    Start(u32),
    /// Nobody, as there was an error in it: its text is not to be looked at again.
    Lost,
    /// Alloc declares it, and it does nothing.
    NoAlloc,
    /// Alloc declares it: this one of the four fns of the global allocator.
    Alloc(u32),
    /// Alloc declares it for when there is no memory: it calls the fn with `#[alloc_error_handler]`.
    AllocFailed,
    /// From outside, under the name in this literal.
    Named(u32),
    /// Only declared, but it is this fn of the program.
    Same(FnId),
    /// The compiler makes instructions of a call.
    Intrinsic,
    /// The same for one that LLVM has, with the literal of its name there.
    Llvm(u32),
}
/// `FnCode` in 8 bytes, all of which have a value: images have them. All bits 0 is `None`. The kinds are in an order
/// that makes each question below one comparison: loops over all fns ask them.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct FnCodeBits {
    kind: u32,
    of: u32,
}
impl FnCodeBits {
    pub const NONE: FnCodeBits = FnCodeBits { kind: 0, of: 0 };
    const TEXT: u32 = 1;
    const DERIVED: u32 = 2;
    const CONSTRUCTOR: u32 = 3;
    const START: u32 = 4;
    const NO_ALLOC: u32 = 5;
    const ALLOC: u32 = 6;
    const ALLOC_FAILED: u32 = 7;
    /// Those from here on have no body.
    const LOST: u32 = 8;
    const START_LATER: u32 = 13;
    const NAMED: u32 = 9;
    const SAME: u32 = 10;
    const INTRINSIC: u32 = 11;
    const LLVM: u32 = 12;
    #[inline]
    pub fn get(self) -> FnCode {
        let of = self.of;
        match self.kind {
            Self::TEXT => FnCode::Text(of),
            Self::DERIVED => FnCode::Derived,
            Self::CONSTRUCTOR => FnCode::Constructor(Def::of_bits(of)),
            Self::START | Self::START_LATER => FnCode::Start(of),
            Self::NO_ALLOC => FnCode::NoAlloc,
            Self::ALLOC => FnCode::Alloc(of),
            Self::ALLOC_FAILED => FnCode::AllocFailed,
            Self::LOST => FnCode::Lost,
            Self::NAMED => FnCode::Named(of),
            Self::SAME => FnCode::Same(FnId(of)),
            Self::INTRINSIC => FnCode::Intrinsic,
            Self::LLVM => FnCode::Llvm(of),
            _ => FnCode::None,
        }
    }
    /// The token of the `{`, for one that has a text.
    #[inline(always)]
    pub fn text(self) -> Option<u32> {
        (self.kind == Self::TEXT).then_some(self.of)
    }
    #[inline(always)]
    pub fn is_text(self) -> bool {
        self.kind == Self::TEXT
    }
    /// Has it a body, whoever makes that?
    #[inline(always)]
    pub fn has_body(self) -> bool {
        self.kind.wrapping_sub(Self::TEXT) < Self::LOST - Self::TEXT
    }
    /// Is it one with a body that the compiler makes?
    #[inline(always)]
    pub fn is_made(self) -> bool {
        self.kind.wrapping_sub(Self::DERIVED) < Self::LOST - Self::DERIVED
    }
    /// `None` or `Text`: is what there is to know of it in the text?
    #[inline(always)]
    pub fn is_written(self) -> bool {
        self.kind <= Self::TEXT
    }
    /// One of those that alloc declares and the compiler makes?
    #[inline(always)]
    pub fn is_of_alloc(self) -> bool {
        self.kind.wrapping_sub(Self::NO_ALLOC) <= Self::ALLOC_FAILED - Self::NO_ALLOC
    }
    /// `Same`, `Intrinsic` or `Llvm`: is it declared, but nothing from outside?
    #[inline(always)]
    pub fn is_ours(self) -> bool {
        self.kind.wrapping_sub(Self::SAME) <= Self::LLVM - Self::SAME
    }
    /// The fn of this program that it is, although it is only declared.
    #[inline(always)]
    pub fn same(self) -> Option<FnId> {
        (self.kind == Self::SAME).then_some(FnId(self.of))
    }
}
impl From<FnCode> for FnCodeBits {
    fn from(x: FnCode) -> Self {
        let (kind, of) = match x {
            FnCode::None => (0, 0),
            FnCode::Text(at) => (Self::TEXT, at),
            FnCode::Derived => (Self::DERIVED, 0),
            FnCode::Constructor(x) => (Self::CONSTRUCTOR, x.bits()),
            FnCode::Start(0) => (Self::START_LATER, 0),
            FnCode::Start(at) => (Self::START, at),
            FnCode::Lost => (Self::LOST, 0),
            FnCode::NoAlloc => (Self::NO_ALLOC, 0),
            FnCode::Alloc(which) => (Self::ALLOC, which),
            FnCode::AllocFailed => (Self::ALLOC_FAILED, 0),
            FnCode::Named(lit) => (Self::NAMED, lit),
            FnCode::Same(f) => (Self::SAME, f.0),
            FnCode::Intrinsic => (Self::INTRINSIC, 0),
            FnCode::Llvm(lit) => (Self::LLVM, lit),
        };
        let bits = FnCodeBits { kind, of };
        debug_assert!(bits.get() == x);
        bits
    }
}
impl FnCode {
    /// What one without a body is for the linker.
    pub fn external(self) -> External {
        match self {
            FnCode::Named(lit) => External::Named(lit),
            FnCode::Same(f) => External::Same(f.into()),
            _ => External::Declared,
        }
    }
}
impl From<External> for FnCode {
    fn from(x: External) -> Self {
        match x {
            External::Declared => FnCode::None,
            External::Named(lit) => FnCode::Named(lit),
            External::Same(x) => FnCode::Same(x.as_fn().expect("a fn is a static")),
        }
    }
}
crate::zeroed_by! {
    ExternalBits = ExternalBits::NONE;
    FnCodeBits = FnCodeBits::NONE;
}

/// What has a closure in its body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CloIn {
    /// This fn, and which of the closures there it is.
    Fn(FnId, u32),
    /// The value of this constant or static.
    Const(ConstId),
    /// Something else, or the second body of a fn, see `G::wclos`.
    Other,
}
/// `CloIn` in 8 bytes. All bits 0 is `Other`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct CloInBits {
    of: Maybe<FnId>,
    /// Which of the closures there, or without a fn the constant.
    then: u32,
}
impl CloInBits {
    pub const OTHER: CloInBits = CloInBits { of: Maybe::NONE, then: 0 };
    /// For `Told`.
    #[inline(always)]
    pub fn bits(self) -> u64 {
        (self.of.bits() as u64) << 32 | self.then as u64
    }
    #[inline(always)]
    pub fn of_bits(bits: u64) -> CloInBits {
        CloInBits { of: Maybe::of_bits((bits >> 32) as u32), then: bits as u32 }
    }
    #[inline]
    pub fn get(self) -> CloIn {
        match (self.of.get(), Maybe::of_bits(self.then).get()) {
            (Some(f), _) => CloIn::Fn(f, self.then),
            (None, Some(c)) => CloIn::Const(c),
            (None, None) => CloIn::Other,
        }
    }
    #[inline(always)]
    pub fn as_fn(self) -> Option<FnId> {
        self.of.get()
    }
}
impl From<CloIn> for CloInBits {
    fn from(x: CloIn) -> Self {
        match x {
            CloIn::Fn(f, nth) => CloInBits { of: Some(f).into(), then: nth },
            CloIn::Const(c) => CloInBits { of: Maybe::NONE, then: Maybe::from(Some(c)).bits() },
            CloIn::Other => Self::OTHER,
        }
    }
}
crate::zeroed_by! {
    CloInBits = CloInBits::OTHER;
}

/// Where the `impl Trait` stands that an opaque type is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stands {
    /// In the result of a fn, whose body says what it is.
    Result,
    /// In a type alias. The bodies of the items that `opaque::link` finds define it.
    Alias,
    /// In an associated type of this impl. Defined like that of an alias.
    Impl(TImplId),
    /// Nowhere: this is an entry in the list of a fn, which defines that opaque type of an alias or impl.
    Defines(ATyId),
    /// The same for a fn that names some, of which it is not known that it defines them.
    DefinesNone,
}
/// `Stands` in 4 bytes. All bits 0 is `Result`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct StandsBits(u32);
impl StandsBits {
    pub const RESULT: StandsBits = StandsBits(0);
    pub const ALIAS: StandsBits = StandsBits(1);
    pub const DEFINES_NONE: StandsBits = StandsBits(u32::MAX);
    const DEFINES: u32 = 1 << 31;
    #[inline]
    pub fn get(self) -> Stands {
        match self {
            Self::RESULT => Stands::Result,
            Self::ALIAS => Stands::Alias,
            Self::DEFINES_NONE => Stands::DefinesNone,
            Self(x) if x & Self::DEFINES != 0 => Stands::Defines(ATyId(x & !Self::DEFINES)),
            Self(x) => Stands::Impl(TImplId(x - 2)),
        }
    }
    /// Is it one of an alias or of an impl, not an entry for a fn that defines such a one?
    #[inline]
    pub fn is_open(self) -> bool {
        self != Self::RESULT && self.0 & Self::DEFINES == 0
    }
}
impl From<Stands> for StandsBits {
    #[inline]
    fn from(x: Stands) -> Self {
        let bits = match x {
            Stands::Result => return Self::RESULT,
            Stands::Alias => return Self::ALIAS,
            Stands::DefinesNone => return Self::DEFINES_NONE,
            Stands::Impl(im) => Self(im.0 + 2),
            Stands::Defines(it) => Self(Self::DEFINES | it.0),
        };
        debug_assert!(bits.get() == x);
        bits
    }
}
crate::zeroed_by! {
    StandsBits = StandsBits::RESULT;
}

/// Why something has a trait.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Proof {
    /// It hasn't.
    None,
    /// Because of what the type is, as for a `dyn` type, and by no impl.
    Itself,
    Impl(TImplId),
}
/// `Proof` in 4 bytes. All bits 0 is `None`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct ProofBits(u32);
impl ProofBits {
    pub const NONE: ProofBits = ProofBits(0);
    pub const ITSELF: ProofBits = ProofBits(u32::MAX);
    #[inline(always)]
    pub fn get(self) -> Proof {
        match self {
            Self::NONE => Proof::None,
            Self::ITSELF => Proof::Itself,
            Self(x) => Proof::Impl(TImplId(x - 1)),
        }
    }
    #[inline(always)]
    pub fn by(im: TImplId) -> Self {
        Self(im.0 + 1)
    }
    #[inline(always)]
    pub fn is_some(self) -> bool {
        self != Self::NONE
    }
}

/// What has code of its own: `Instance::f`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Callable {
    /// Below `NBF` one that the compiler makes, as `FDROP`.
    Fn(FnId),
    Closure(CloId),
}
/// `Callable` in 4 bytes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct CallableBits(u32);
impl CallableBits {
    const CLOSURE: u32 = 1 << 31;
    /// For images and hashes.
    #[inline(always)]
    pub const fn bits(self) -> u32 {
        self.0
    }
    #[inline(always)]
    pub const fn of_bits(bits: u32) -> Self {
        CallableBits(bits)
    }
    #[inline(always)]
    pub fn closure(c: CloId) -> Self {
        CallableBits(Self::CLOSURE | c.0)
    }
    #[inline(always)]
    pub fn get(self) -> Callable {
        match self.as_fn() {
            Some(f) => Callable::Fn(f),
            None => Callable::Closure(CloId(self.0 & !Self::CLOSURE)),
        }
    }
    #[inline(always)]
    pub fn as_fn(self) -> Option<FnId> {
        (self.0 & Self::CLOSURE == 0).then_some(FnId(self.0))
    }
    #[inline(always)]
    pub fn as_closure(self) -> Option<CloId> {
        (self.0 & Self::CLOSURE != 0).then_some(CloId(self.0 & !Self::CLOSURE))
    }
    #[inline(always)]
    #[track_caller]
    pub fn expect_closure(self) -> CloId {
        self.as_closure().expect("a fn is taken for a closure")
    }
    /// The fn, where it is known to be one.
    #[inline(always)]
    #[track_caller]
    pub fn expect_fn(self) -> FnId {
        self.as_fn().expect("a closure is taken for a fn")
    }
    #[inline(always)]
    pub fn is_closure(self) -> bool {
        self.0 & Self::CLOSURE != 0
    }
}
impl From<FnId> for CallableBits {
    #[inline(always)]
    fn from(f: FnId) -> Self {
        CallableBits(f.0)
    }
}
impl PartialEq<FnId> for CallableBits {
    #[inline(always)]
    fn eq(&self, f: &FnId) -> bool {
        self.0 == f.0
    }
}
crate::zeroed_by! {
    CallableBits = CallableBits(0);
}

/// What a linker knows by a name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Linked {
    Fn(FnId),
    Static(ConstId),
}
/// `Linked` in 4 bytes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct LinkedBits(u32);
impl LinkedBits {
    const STATIC: u32 = 1 << 31;
    /// For images.
    #[inline(always)]
    pub const fn bits(self) -> u32 {
        self.0
    }
    #[inline(always)]
    pub const fn of_bits(bits: u32) -> Self {
        LinkedBits(bits)
    }
    #[inline(always)]
    pub fn get(self) -> Linked {
        if self.0 & Self::STATIC == 0 {
            Linked::Fn(FnId(self.0))
        } else {
            Linked::Static(ConstId(self.0 & !Self::STATIC))
        }
    }
    #[inline(always)]
    pub fn as_fn(self) -> Option<FnId> {
        (self.0 & Self::STATIC == 0).then_some(FnId(self.0))
    }
    /// The static, where it is known to be one.
    #[inline(always)]
    #[track_caller]
    pub fn expect_static(self) -> ConstId {
        self.as_static().expect("a fn is taken for a static")
    }
    #[inline(always)]
    pub fn as_static(self) -> Option<ConstId> {
        (self.0 & Self::STATIC != 0).then_some(ConstId(self.0 & !Self::STATIC))
    }
}
impl From<FnId> for LinkedBits {
    #[inline(always)]
    fn from(f: FnId) -> Self {
        LinkedBits(f.0)
    }
}
impl From<ConstId> for LinkedBits {
    #[inline(always)]
    fn from(c: ConstId) -> Self {
        LinkedBits(Self::STATIC | c.0)
    }
}
crate::plain_keys! {
    Def: u32;
    FnId: u32;
    ATyId: u32;
    TraitId: u32;
    crate::insts::CodeRef: u32;
    Ty: u32;
    CallableBits: u32;
    ModId: u32;
    Vis: u32;
}
