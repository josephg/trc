//! What the numbers in the tables of `G` stand for, as types. One that may be a row of several tables is an enum; where
//! it lies in a table it has a packed form, which nobody sees outside of here.

use crate::{
    glob::{d, di, dk, mkdef, Def},
    types::Ty,
};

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
/// Of the tables that have something for each type: a row, so neither local nor a pointer.
impl Key for Ty {
    type New = Ty;
    #[inline(always)]
    fn new(row: usize) -> Ty {
        Ty::at(row as u32)
    }
    #[inline(always)]
    fn row_of(new: Ty) -> usize {
        new.bits() as usize
    }
    #[inline(always)]
    fn of_row(row: usize) -> Ty {
        Ty::at(row as u32)
    }
    #[inline(always)]
    fn row(self) -> usize {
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
        /// Numbers that lie in a table of numbers.
        #[inline(always)]
        pub fn slice(l: &[u32]) -> &[Self] {
            // SAFETY: `repr(transparent)`.
            unsafe { std::slice::from_raw_parts(l.as_ptr().cast(), l.len()) }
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
    // SAFETY: row 0.
    unsafe impl crate::zeroed::Zeroed for $key {}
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
}
/// A key in a row that may have none, in 4 bytes: 0, or the number of the row + 1. Whoever wants to know asks `get`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct Maybe<K>(u32, std::marker::PhantomData<K>);
impl<K: Key> Maybe<K> {
    pub const NONE: Self = Maybe(0, std::marker::PhantomData);
    /// For a number that has room for something else, too, at another time.
    #[inline(always)]
    pub fn bits(self) -> u32 {
        self.0
    }
    #[inline(always)]
    pub fn of_bits(bits: u32) -> Self {
        Maybe(bits, std::marker::PhantomData)
    }
    #[inline(always)]
    pub fn get(self) -> Option<K> {
        (self.0 != 0).then(|| K::of_row(self.0 as usize - 1))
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
impl<K: Key> From<Option<K>> for Maybe<K> {
    #[inline(always)]
    fn from(x: Option<K>) -> Self {
        Maybe(x.map_or(0, |k| k.row() as u32 + 1), std::marker::PhantomData)
    }
}
impl<K> Default for Maybe<K> {
    fn default() -> Self {
        Maybe(0, std::marker::PhantomData)
    }
}
// SAFETY: none.
unsafe impl<K> crate::zeroed::Zeroed for Maybe<K> {}

/// What a bound asks of its arguments.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked {
    /// They have this trait.
    Trait(TraitId),
    /// `Trait<Item = Type>`: this associated type is that. The arguments are the tuple (trait reference, type).
    Item(ATyId),
    /// Only in `Fx::pending`: this operator is there for operands whose types are not known yet. The arguments are the
    /// types of both and of the result.
    Operator(u8),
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
            Asked::Operator((self.0 - Self::OPERATOR) as u8)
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
    #[inline(always)]
    pub fn as_operator(self) -> Option<u8> {
        (self.0 >= Self::OPERATOR).then(|| (self.0 - Self::OPERATOR) as u8)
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
// SAFETY: trait 0.
unsafe impl crate::zeroed::Zeroed for Asks {}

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
        Ty::at(self.0 - 1)
    }
}
impl From<Def> for ImplItem {
    #[inline(always)]
    fn from(x: Def) -> Self {
        ImplItem(x.bits())
    }
}
// SAFETY: `NONE`.
unsafe impl crate::zeroed::Zeroed for ImplItem {}
// SAFETY: trait 0, and `Own`.
unsafe impl crate::zeroed::Zeroed for GiverBits {}
unsafe impl crate::zeroed::Zeroed for HomeBits {}
// SAFETY: `None`.
unsafe impl crate::zeroed::Zeroed for ProofBits {}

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
// SAFETY: `Result`.
unsafe impl crate::zeroed::Zeroed for StandsBits {}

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
// SAFETY: fn 0.
unsafe impl crate::zeroed::Zeroed for CallableBits {}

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
