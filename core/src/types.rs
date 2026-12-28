//! Types as numbers: what is in a `Ty`, how one is made of others (`intern`), and questions about what occurs in one.
use crate::{fx::wide::is_wide, glob::*, layout::*, limits, util::*};
use std::hash::BuildHasher;

/// Types that lie side by side in `G::tylist`: the arguments of a type, the parameters of a fn. Only `G::add_list`
/// makes one, so all of it is there. What it holds is `G::list`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(C)]
pub struct List {
    start: u32,
    n: u32,
}
crate::zeroed_by! {
    List = List::EMPTY;
}
impl List {
    pub const EMPTY: List = List { start: 0, n: 0 };
    /// For `Told`.
    #[inline(always)]
    pub fn bits(self) -> u64 {
        (self.start as u64) << 32 | self.n as u64
    }
    #[inline(always)]
    pub fn of_bits(bits: u64) -> List {
        List { start: (bits >> 32) as u32, n: bits as u32 }
    }
    /// Its place in `tylist`, for `Lt`.
    #[inline(always)]
    pub const fn start(self) -> u32 {
        self.start
    }
    #[inline(always)]
    pub const fn len(self) -> u32 {
        self.n
    }
    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        self.n == 0
    }
    /// `n` of them, from number `from` on.
    #[inline]
    pub fn part(self, from: u32, n: u32) -> List {
        assert!(from <= self.n && n <= self.n - from);
        List { start: self.start + from, n }
    }
}
impl G {
    /// What `t` itself is: nothing for a pointer, for a local type or none.
    #[inline(always)]
    pub fn itself(&self, t: Ty) -> Option<Tk> {
        t.is_row().then(|| self.tys[t])
    }
    /// What `t` is behind its pointers. It is not a local one.
    #[inline(always)]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn kind(&self, t: Ty) -> Tk {
        self.tys[t.base()]
    }
    pub fn add_list(&self, l: &[Ty]) -> List {
        List { start: self.tylist.extend(l), n: l.len() as u32 }
    }
    #[inline]
    pub fn list(&self, l: List) -> &[Ty] {
        self.tylist.slice(l.start as usize, l.n as usize)
    }
}

/// Type = 23-bit base index, bit 23 = body-local (inference) base, then two inline pointer levels
/// of 3 bits (innermost first). `&T`, `*mut T`, deref etc. never touch memory.
#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct Ty(u32);
crate::zeroed_by! {
    Ty = t::UNIT;
}
pub const LOCAL: u32 = 1 << 23;
const BASE: u32 = (1 << 24) - 1;
/// The length of an array type: a number below 2^31, or a type that stands for it. That is a parameter, in `Fx` also a
/// variable, or the `Tk::Val` of a larger number: never one whose value fits here.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(transparent)]
pub struct Len(u32);
/// What a `Len` is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Length {
    Number(u32),
    Type(Ty),
}
impl Len {
    /// One more than the largest number.
    pub const END: u32 = 1 << 31;
    pub const ZERO: Len = Len(0);
    /// `n` is less than `END`.
    #[inline(always)]
    pub const fn of(n: u32) -> Len {
        debug_assert!(n < Self::END);
        Len(n)
    }
    /// `G::len_of` makes a number of a type whose value is known.
    #[inline(always)]
    pub const fn of_ty(t: Ty) -> Len {
        Len(Self::END | t.0)
    }
    #[inline(always)]
    pub const fn get(self) -> Length {
        if self.0 < Self::END {
            Length::Number(self.0)
        } else {
            Length::Type(Ty(self.0 & !Self::END))
        }
    }
    #[inline(always)]
    pub fn number(self) -> Option<u32> {
        (self.0 < Self::END).then_some(self.0)
    }
    #[inline(always)]
    pub fn ty(self) -> Option<Ty> {
        (self.0 >= Self::END).then_some(Ty(self.0 & !Self::END))
    }
    /// The number, where it must be one: there are no parameters any more, and the array is not too large.
    #[inline(always)]
    #[track_caller]
    pub fn known(self) -> u32 {
        debug_assert!(self.0 < Self::END, "the length of an array is not known: {self:?}");
        self.0
    }
    /// The number to compare others with: if a type stands for it, one that is larger than all of them.
    #[inline(always)]
    pub const fn or_many(self) -> u32 {
        self.0
    }
    /// Known to be 0.
    #[inline(always)]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }
    /// Are both numbers?
    #[inline(always)]
    pub const fn are_numbers(a: Len, b: Len) -> bool {
        a.0 | b.0 < Self::END
    }
    /// In a message; `name` is that of a type.
    pub fn said(self, name: impl FnOnce(Ty) -> String) -> String {
        match self.get() {
            Length::Number(n) => n.to_string(),
            Length::Type(t) => name(t),
        }
    }
    /// For the words of the IR and hashes.
    #[inline(always)]
    pub const fn bits(self) -> u32 {
        self.0
    }
    #[inline(always)]
    pub const fn of_bits(bits: u32) -> Len {
        Len(bits)
    }
}
pub const REF: u32 = 1;
pub const MUTREF: u32 = 2;
pub const CPTR: u32 = 3;
pub const MPTR: u32 = 4;
pub mod t {
    pub const UNIT: super::Ty = super::Ty(0);
    pub const NEVER: super::Ty = super::Ty(1);
    pub const BOOL: super::Ty = super::Ty(2);
    pub const CHAR: super::Ty = super::Ty(3);
    pub const I128: super::Ty = super::Ty(4);
    pub const I8: super::Ty = super::Ty(5);
    pub const I16: super::Ty = super::Ty(6);
    pub const I32: super::Ty = super::Ty(7);
    pub const I64: super::Ty = super::Ty(8);
    pub const ISIZE: super::Ty = super::Ty(9);
    pub const U8: super::Ty = super::Ty(10);
    pub const U16: super::Ty = super::Ty(11);
    pub const U32: super::Ty = super::Ty(12);
    pub const U64: super::Ty = super::Ty(13);
    pub const USIZE: super::Ty = super::Ty(14);
    pub const U128: super::Ty = super::Ty(15);
    pub const STR: super::Ty = super::Ty(16);
    pub const F32: super::Ty = super::Ty(17);
    pub const F64: super::Ty = super::Ty(18);
    pub const F16: super::Ty = super::Ty(19);
    pub const F128: super::Ty = super::Ty(20);
    pub const NPRIM: u32 = 21;
    /// After the result in the tuple of a `FnPtr`: the pointer is `extern "C"`. A result is never `str`.
    pub const CABI: super::Ty = STR;
    /// In place of the mark of a `FnPtr` or `Dyn`, see slots.rs: it has none.
    pub const UNMARKED: super::Ty = UNIT;
    /// `PARAM0 + i` is generic parameter `i` of the enclosing item (impl parameters come first).
    pub const PARAM0: super::Ty = super::Ty(NPRIM);
    pub const NPARAM: u32 = 512;
    /// More parameters than any list has had so far, and at least 64: what makes room for all of them need not do so
    /// for `NPARAM`.
    #[inline]
    pub fn params() -> u32 {
        ROOM.load(Relaxed)
    }
    static ROOM: AtomicU32 = AtomicU32::new(64);
    /// There is a parameter `n`, of which no type has been made yet.
    #[cold]
    pub fn one_more(n: u32) {
        ROOM.fetch_max(n + 1, Relaxed);
    }
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
/// `App(adt, args)`: generic struct or enum applied to these. `Proj(item, args)`: associated
/// type `item` of the trait reference `args`, see `Bound`. Those that depend on no parameter are replaced by what they
/// stand for once impls are known; the others are opaque in bodies, like parameters. `FnDef(fn, args)`: the zero-sized
/// type of fn item `fn` with type arguments `args` (a tuple). `FnPtr(t, m)`: `t` is the tuple (parameters.., result),
/// `m` its mark or 0, as that of `Dyn`, see slots.rs. `Val(ty, lo, hi)`: a constant as generic argument; `ty` is
/// `NEVER` for an integer literal of a type not known yet. `Closure(c, args)`: closure `clos[c]`, with the arguments of
/// the fn it is in.
#[repr(u32)]
pub enum Tk {
    Prim,
    Struct(AdtId),
    Enum(AdtId),
    Tuple(List),
    Array(Ty, Len),
    Slice(Ty),
    Ptr(Ty),
    Param(u32),
    App(AdtId, List),
    Proj(ATyId, Ty),
    FnDef(FnId, Ty),
    FnPtr(Ty, Ty),
    Closure(CloId, Ty),
    Val(Ty, u32, u32),
    Dyn(u32, Ty, Ty),
}
crate::zeroed_by! { Tk: u32 = Tk::Prim }
impl Tk {
    /// Its four words in memory, with 0 for those that this kind of type does not have. A copy of the row has there
    /// what was in memory before, and an image with that would be another one each time.
    fn words(self) -> [u32; 4] {
        match self {
            Tk::Prim => [0; 4],
            Tk::Struct(a) => [1, a.bits(), 0, 0],
            Tk::Enum(a) => [2, a.bits(), 0, 0],
            Tk::Tuple(l) => [3, l.start, l.n, 0],
            Tk::Array(t, n) => [4, t.bits(), n.bits(), 0],
            Tk::Slice(t) => [5, t.bits(), 0, 0],
            Tk::Ptr(t) => [6, t.bits(), 0, 0],
            Tk::Param(i) => [7, i, 0, 0],
            Tk::App(a, l) => [8, a.bits(), l.start, l.n],
            Tk::Proj(i, t) => [9, i.bits(), t.bits(), 0],
            Tk::FnDef(f, t) => [10, f.bits(), t.bits(), 0],
            Tk::FnPtr(t, m) => [11, t.bits(), m.bits(), 0],
            Tk::Closure(c, t) => [12, c.bits(), t.bits(), 0],
            Tk::Val(t, lo, hi) => [13, t.bits(), lo, hi],
            Tk::Dyn(d, t, m) => [14, d, t.bits(), m.bits()],
        }
    }
}
impl G {
    /// Writes the types as `Tk::words` has them, for an image. No other thread may read them now. Those of the images
    /// below are so already; those that are built in are of no crate.
    pub fn clean_types(&self) {
        const SIZE: usize = std::mem::size_of::<Tk>();
        const { assert!(SIZE == 16) };
        let rows = self.tys.memory(self.tys.len());
        for i in 0..self.tys.len() {
            let k = self.tys[Ty::at(i as u32)];
            let at = crate::util::FRONT + i * SIZE;
            for (n, w) in k.words().into_iter().enumerate() {
                if rows.word(at + 4 * n) != w {
                    rows.put_word(at + 4 * n, w);
                }
            }
            // The words above are in the order in which the compiler lays the fields.
            debug_assert!(self.tys[Ty::at(i as u32)] == k, "a type is laid out in another way");
        }
    }
}

/// What is written before the type below a pointer of each kind.
pub const POINTERS: [&str; 5] = ["", "&", "&mut ", "*const ", "*mut "];

impl Ty {
    /// No type: nothing is expected, or it is not known.
    pub const NONE: Ty = Ty(u32::MAX);
    /// Row `row` of `G::tys`. A whole type, perhaps a pointer, that lies in a word is `of_bits`.
    #[inline(always)]
    #[cfg_attr(debug_assertions, track_caller)]
    pub const fn at(row: u32) -> Ty {
        debug_assert!(row < LOCAL, "no row of the table of types");
        Ty(row)
    }
    /// Generic parameter `i`.
    #[inline(always)]
    pub const fn param(i: u32) -> Ty {
        Ty(t::PARAM0.0 + i)
    }
    /// A pointer of this kind to it, which has none itself: `REF`, for example. `G::ptr_to` does the same for any type.
    #[inline(always)]
    pub const fn with_pointer(self, kind: u32) -> Ty {
        Ty(self.0 | kind << 24)
    }
    /// Which parameter it is, if it is one or lies behind the parameters: to look it up in a list of them.
    #[inline(always)]
    pub fn param_row(self) -> Option<u32> {
        self.0.checked_sub(t::PARAM0.0)
    }
    /// The type that lies `n` rows behind it.
    #[inline(always)]
    pub const fn nth(self, n: u32) -> Ty {
        Ty(self.0 + n)
    }
    /// As what a name stands for: a struct, an enum or one of `t`.
    #[inline(always)]
    pub fn def(self) -> Def {
        mkdef(d::TYPE, self.0)
    }
    /// For images, hashes and the words of the IR.
    #[inline(always)]
    pub const fn bits(self) -> u32 {
        self.0
    }
    #[inline(always)]
    pub const fn of_bits(bits: u32) -> Ty {
        Ty(bits)
    }
    #[inline(always)]
    pub fn local(i: u32) -> Ty {
        Ty(LOCAL | i)
    }
    #[inline(always)]
    pub fn is_local(self) -> bool {
        self.0 & LOCAL != 0
    }
    #[inline(always)]
    pub fn any_local<const N: usize>(l: [Ty; N]) -> bool {
        l.iter().fold(0, |x, t| x | t.0) & LOCAL != 0
    }
    #[inline(always)]
    pub fn local_number(self) -> u32 {
        self.0 & (LOCAL - 1)
    }
    #[inline(always)]
    pub fn base(self) -> Ty {
        Ty(self.0 & BASE)
    }
    #[inline(always)]
    pub fn is_row(self) -> bool {
        self.0 < LOCAL
    }
    #[inline(always)]
    pub fn is_prim(self) -> bool {
        self.0 < t::NPRIM
    }
    #[inline(always)]
    pub fn is_param(self) -> bool {
        self.param_number() < t::NPARAM
    }
    #[inline(always)]
    pub fn param_number(self) -> u32 {
        self.0.wrapping_sub(t::PARAM0.0)
    }
}
#[inline]
pub fn mods(t: Ty) -> u32 {
    t.0 >> 24
}
#[inline]
pub fn is_ptr(t: Ty) -> bool {
    mods(t) != 0
}
#[inline]
pub fn is_int(t: Ty) -> bool {
    t.0.wrapping_sub(t::I128.0) <= t::U128.0 - t::I128.0
}
#[inline]
pub fn is_float(t: Ty) -> bool {
    t.0.wrapping_sub(t::F32.0) <= t::F128.0 - t::F32.0
}
#[inline]
pub fn is_signed(t: Ty) -> bool {
    t.0.wrapping_sub(t::I128.0) <= t::ISIZE.0 - t::I128.0
}
/// The first `n` parameters, as types: the arguments of an item within itself.
pub fn params(n: u32) -> Vec<Ty> {
    (0..n).map(|i| Ty::param(i)).collect()
}
impl std::ops::Index<std::ops::RangeFull> for VArr<u32> {
    type Output = VArr<u32>;
    fn index(&self, _: std::ops::RangeFull) -> &VArr<u32> {
        self
    }
}

/// Resolves inferred types and those that depend on generic parameters (see `Body::keep`).
#[inline]
pub fn res(g: &G, lt: &[Ty], t: Ty) -> Ty {
    if !t.is_local() {
        return t;
    }
    let r = lt[t.local_number() as usize];
    let m = mods(t);
    if m == 0 {
        r
    } else {
        let r = g.ptr_to(r, m & 7);
        if m >> 3 != 0 {
            g.ptr_to(r, m >> 3)
        } else {
            r
        }
    }
}

/// What is known of a type by what it is made of, a bit for each.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct Nature(u8);
impl Nature {
    pub const NONE: Nature = Nature(0);
    #[inline(always)]
    pub fn bits(self) -> u8 {
        self.0
    }
    #[inline(always)]
    pub fn of_bits(bits: u8) -> Nature {
        Nature(bits)
    }
    /// A generic parameter occurs in it.
    pub const PARAM: Nature = Nature(1);
    /// See `G::canon`.
    pub const CANON: Nature = Nature(1 << 1);
    /// The next two are known, see `G::builtin`.
    pub const ASKED: Nature = Nature(1 << 2);
    pub const IS_COPY: Nature = Nature(1 << 3);
    pub const IS_CLONE: Nature = Nature(1 << 4);
    /// A `Tk::Proj` is in it.
    pub const PROJ: Nature = Nature(1 << 5);
    /// A closure is in it, or something else whose layout is not known while bodies are read.
    pub const CLOSURE: Nature = Nature(1 << 6);
    /// A struct or enum is in it that is not visible in the whole crate.
    pub const HIDDEN: Nature = Nature(1 << 7);
    /// What holds for a type if it does for a part of it.
    pub const OF_PARTS: Nature = Self::PARAM.and(Self::PROJ).and(Self::CLOSURE).and(Self::HIDDEN);
    #[inline(always)]
    pub const fn and(self, more: Nature) -> Nature {
        Nature(self.0 | more.0)
    }
    /// Those of them that are among `these`.
    #[inline(always)]
    pub const fn only(self, these: Nature) -> Nature {
        Nature(self.0 & these.0)
    }
    #[inline(always)]
    pub const fn without(self, these: Nature) -> Nature {
        Nature(self.0 & !these.0)
    }
    /// `builtins` has a bit for each builtin trait that it has, as `Adt::derive`.
    #[inline]
    pub fn asked(builtins: u8) -> Nature {
        Self::ASKED
            .and(Self::IS_COPY.when(builtins >> COPY.bits() & 1 != 0))
            .and(Self::IS_CLONE.when(builtins >> CLONE.bits() & 1 != 0))
    }
    /// Has it `COPY` or `CLONE`, if that was asked before?
    #[inline(always)]
    pub fn has_builtin(self, tr: TraitId) -> Option<bool> {
        let bit = if tr == COPY { Self::IS_COPY } else { Self::IS_CLONE };
        self.has_any(Self::ASKED).then_some(self.has_any(bit))
    }
    #[inline(always)]
    pub const fn when(self, holds: bool) -> Nature {
        Nature(if holds { self.0 } else { 0 })
    }
    #[inline(always)]
    pub const fn has_any(self, of: Nature) -> bool {
        self.0 & of.0 != 0
    }
    #[inline(always)]
    pub const fn has_all(self, of: Nature) -> bool {
        self.0 & of.0 == of.0
    }
}
crate::zeroed_by! {
    Nature = Nature::NONE;
}

impl G {
    pub fn intern(&self, k: Tk) -> Ty {
        Ty::at(self.tymap.get(
            Bh.hash_one(k),
            |t| self.tys[Ty::at(t)] == k,
            || {
                let nature = match k {
                    Tk::Array(e, n) => n.ty().map_or(Nature::NONE, |n| self.of_part(n)).and(self.of_part(e)),
                    Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.of_part(e),
                    // What `impl Trait` in the result of a fn is, is known late, as what a closure is.
                    Tk::FnDef(f, e) => self.of_part(e).and(Nature::CLOSURE.when(self.fns[f].opaques.is_some())),
                    Tk::Proj(i, e) => self.of_part(e).and(Nature::PROJ).and(Nature::PARAM.when(self.opaque(i))),
                    Tk::Closure(_, e) => self.of_part(e).and(Nature::CLOSURE),
                    _ => Nature::NONE,
                };
                self.new_ty(k, nature).bits()
            },
        ))
    }
    /// `[e; n]`, `n` a type that stands for the length.
    pub fn array(&self, e: Ty, n: Ty) -> Ty {
        self.intern(Tk::Array(e, self.len_of(n)))
    }
    pub fn len_of(&self, n: Ty) -> Len {
        match self.tys[n] {
            Tk::Val(_, lo, hi) if hi == 0 && lo < Len::END => Len::of(lo),
            _ => Len::of_ty(n),
        }
    }
    /// The type that stands for a length. One of 2^31 or more is always that: what needs a layout then fails, as the
    /// type is too large.
    pub fn len_ty(&self, n: Len) -> Ty {
        match n.get() {
            Length::Number(n) => self.val(t::USIZE, n as i64),
            Length::Type(t) => t,
        }
    }
    /// `i128` and `u128`: two types for the halves.
    pub fn val128(&self, ty: Ty, v: u128) -> Ty {
        let (a, b) = (self.val(t::U64, v as i64), self.val(t::U64, (v >> 64) as i64));
        self.intern(Tk::Val(ty, a.bits(), b.bits()))
    }
    /// The number that `Tk::Val` of another type than these stands for.
    pub fn num(&self, t: Ty) -> i64 {
        let Tk::Val(_, lo, hi) = self.tys[t] else {
            fail(0, "a constant argument without a value")
        };
        lo as i64 | (hi as i64) << 32
    }
    pub fn val(&self, ty: Ty, v: i64) -> Ty {
        self.intern(Tk::Val(ty, v as u32, (v >> 32) as u32))
    }
    /// A length in the IR, whose types are in `lt`, of an array with elements of `z` bytes: none if they take no memory
    /// and are too many to count.
    #[inline]
    pub fn flen(&self, lt: &[Ty], n: Len, z: u32) -> u32 {
        match n.get() {
            Length::Number(n) => n,
            Length::Type(t) => match self.len_of(res(self, lt, t)).get() {
                Length::Number(n) => n,
                Length::Type(_) if z == 0 => 0,
                Length::Type(_) => fail(0, "unsupported: an array of 2^31 or more elements in memory"),
            },
        }
    }
    /// The length `n` of an array whose elements take no memory, or are few enough to be looked at.
    pub fn count(&self, n: Len) -> u64 {
        match n.get() {
            Length::Number(n) => n as u64,
            Length::Type(t) => self.num(t) as u64,
        }
    }
    /// Several threads may be here: elements of `tys`, `lay` and `natures` are claimed first and published by `tymap`.
    pub fn new_ty(&self, k: Tk, nature: Nature) -> Ty {
        let t = self.tys.extend(&[k]);
        if t.0 as usize >= limits::end(limits::Shared::Types) {
            limits::is_full("too many types");
        }
        self.set_ty(t, k, nature);
        t
    }
    /// The type of struct or enum `a`, whose number is `t`.
    pub fn new_adt(&self, t: Ty, a: AdtId, is_enum: bool, vis: ModId) {
        let k = if is_enum { Tk::Enum(a) } else { Tk::Struct(a) };
        self.tys.set(t, k);
        self.set_ty(t, k, Nature::HIDDEN.when(!self.open(vis)));
    }
    fn set_ty(&self, t: Ty, k: Tk, nature: Nature) {
        self.lay.row(t).set(match k {
            Tk::FnPtr(_, _) => Layout { size: self.pw, lg: self.pk & 3, kind: self.pk },
            _ => UNSET,
        });
        self.set_nature(t, nature);
    }
    #[inline]
    pub fn nature(&self, t: Ty) -> Nature {
        self.natures.row(t).peek()
    }
    pub fn set_nature(&self, t: Ty, nature: Nature) {
        self.natures.row(t).put(nature);
    }
    /// What a type has by its part `t`.
    #[inline]
    fn of_part(&self, t: Ty) -> Nature {
        self.nature(t.base()).only(Nature::OF_PARTS)
    }
    /// Does a generic parameter occur in this (global) type?
    #[inline]
    pub fn hasp(&self, t: Ty) -> bool {
        self.nature(t.base()).has_any(Nature::PARAM)
    }
    /// Neither a parameter nor a closure occurs in it: the layout can be computed while bodies are checked.
    #[inline]
    pub fn plain(&self, t: Ty) -> bool {
        !self.nature(t.base()).has_any(Nature::PARAM.and(Nature::CLOSURE))
    }
    /// Does an associated type occur in this (global) type?
    #[inline]
    pub fn hasj(&self, t: Ty) -> bool {
        self.nature(t.base()).has_any(Nature::PROJ)
    }
    /// May `subst` change this (global) type?
    #[inline]
    pub fn hasv(&self, t: Ty) -> bool {
        self.nature(t.base()).has_any(Nature::PARAM.and(Nature::PROJ))
    }
    /// Is this (global, pointer-free) type a tuple of, or a generic type applied to exactly the parameters `0..n`, as
    /// `Self` is in most impls? Substituting its arguments then changes nothing.
    #[inline]
    pub fn canon(&self, t: Ty) -> bool {
        debug_assert!(mods(t) == 0);
        self.nature(t).has_any(Nature::CANON)
    }
    pub fn intern_tuple(&self, l: &[Ty]) -> Ty {
        self.intern_list(None, l)
    }
    pub fn intern_app(&self, adt: AdtId, l: &[Ty]) -> Ty {
        self.intern_list(Some(adt), l)
    }
    /// Tuple (without `adt`) or applied generic type.
    fn intern_list(&self, adt: Option<AdtId>, l: &[Ty]) -> Ty {
        let mut h = mix(adt.map_or(NONE, AdtId::bits) as u64 ^ 0x243f_6a88_85a3_08d3, 0x9E37_79B9_7F4A_7C15);
        for x in l {
            h = mix(h ^ x.bits() as u64 ^ 0x5bd1, 0x9E37_79B9_7F4A_7C15);
        }
        Ty::at(self.tymap.get(
            h,
            |t| match self.tys[Ty::at(t)] {
                Tk::Tuple(a) if adt.is_none() => same(self.list(a), l),
                Tk::App(d, a) if Some(d) == adt => same(self.list(a), l),
                _ => false,
            },
            || {
                let a = self.add_list(l);
                let canon = !l.is_empty() && l.iter().enumerate().all(|(i, t)| *t == Ty::param(i as u32));
                let own = adt.map_or(Nature::NONE, |a| self.nature(self.adts[a].ty));
                let nature = l
                    .iter()
                    .fold(Nature::CANON.when(canon), |x, t| x.and(self.of_part(*t)))
                    .and(own.only(Nature::CLOSURE.and(Nature::HIDDEN)));
                self.new_ty(
                    match adt {
                        None => Tk::Tuple(a),
                        Some(adt) => Tk::App(adt, a),
                    },
                    nature,
                )
                .bits()
            },
        ))
    }
    /// Re-applies pointer levels to a base type.
    pub fn remod(&self, mut b: Ty, ms: u32) -> Ty {
        if ms & 7 != 0 {
            b = self.ptr_to(b, ms & 7);
        }
        if ms >> 3 != 0 {
            b = self.ptr_to(b, ms >> 3);
        }
        b
    }
    /// Has `t` only types of the crates this one uses in it? The impls of their traits for it are theirs too, and there
    /// from the start.
    #[cold]
    fn of_base(&self, t: Ty) -> bool {
        let list = |a: List| self.list(a).iter().all(|t| self.of_base(*t));
        match self.kind(t) {
            Tk::Prim => true,
            Tk::Struct(a) | Tk::Enum(a) => a < self.base.adts,
            Tk::App(a, s) => a < self.base.adts && list(s),
            Tk::Tuple(s) => list(s),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.of_base(e),
            _ => false,
        }
    }
    /// Replaces generic parameters by `args`, and associated types that are then known.
    pub fn subst(&self, t: Ty, args: &[Ty]) -> Ty {
        if !self.hasv(t) {
            return t;
        }
        let r = match self.kind(t) {
            Tk::Param(i) => args[i as usize],
            Tk::Array(e, n) => {
                let e = self.subst(e, args);
                match n.ty() {
                    None => self.intern(Tk::Array(e, n)),
                    Some(n) => self.array(e, self.subst(n, args)),
                }
            }
            Tk::Slice(e) => self.intern(Tk::Slice(self.subst(e, args))),
            Tk::Ptr(e) => self.intern(Tk::Ptr(self.subst(e, args))),
            Tk::FnDef(f, e) => self.intern(Tk::FnDef(f, self.subst(e, args))),
            Tk::FnPtr(o, m) => {
                let e = self.subst(o, args);
                self.intern(Tk::FnPtr(
                    e,
                    if m == t::UNMARKED {
                        m
                    } else {
                        self.mark_with(m, o, e, NONE)
                    },
                ))
            }
            Tk::Dyn(d, o, m) => {
                let e = self.subst(o, args);
                self.intern(Tk::Dyn(
                    d,
                    e,
                    if m == t::UNMARKED {
                        m
                    } else {
                        self.mark_with(m, o, e, d)
                    },
                ))
            }
            Tk::Closure(c, e) => self.intern(Tk::Closure(c, self.subst(e, args))),
            Tk::Tuple(a) => self.intern_tuple(Few::new().fill(self.list(a).iter().map(|t| self.subst(*t, args)))),
            Tk::App(d, a) => self.intern_app(d, Few::new().fill(self.list(a).iter().map(|t| self.subst(*t, args)))),
            Tk::Proj(it, a) => {
                let a = self.subst(a, args);
                if self.opaque(it) {
                    if shown() {
                        self.reveal(it, a)
                    } else {
                        self.intern(Tk::Proj(it, a))
                    }
                } else if self.hasp(a)
                    || self.ready.peek() == 1 && self.hasj(a)
                    || self.ready.peek() == 0 && !self.metadata(it) && !(it < self.base.atys && self.of_base(a))
                {
                    self.intern(Tk::Proj(it, a))
                } else {
                    self.proj(it, a)
                }
            }
            _ => t.base(),
        };
        self.remod(r, mods(t))
    }
    /// `t` with `to` for `from`.
    #[cold]
    pub fn swap(&self, t: Ty, from: Ty, to: Ty) -> Ty {
        let on = |t: Ty| self.swap(t, from, to);
        if t.base() == from {
            return self.remod(to, mods(t));
        }
        let r = match self.kind(t) {
            Tk::Array(e, n) => self.intern(Tk::Array(on(e), n)),
            Tk::Slice(e) => self.intern(Tk::Slice(on(e))),
            Tk::Ptr(e) => self.intern(Tk::Ptr(on(e))),
            Tk::FnDef(f, e) => self.intern(Tk::FnDef(f, on(e))),
            Tk::FnPtr(e, m) => self.intern(Tk::FnPtr(on(e), m)),
            Tk::Dyn(d, e, m) => self.intern(Tk::Dyn(d, on(e), m)),
            Tk::Proj(it, a) => self.intern(Tk::Proj(it, on(a))),
            Tk::Tuple(a) => self.intern_tuple(Few::new().fill(self.list(a).iter().map(|t| on(*t)))),
            Tk::App(d, a) => self.intern_app(d, Few::new().fill(self.list(a).iter().map(|t| on(*t)))),
            _ => return t,
        };
        self.remod(r, mods(t))
    }
    pub fn tuple_of(&self, t: Ty) -> &[Ty] {
        match self.tys[t] {
            Tk::Tuple(a) => self.list(a),
            _ if t == t::UNIT => &[],
            _ => unreachable!(),
        }
    }
    /// See `Fx::plist`.
    pub fn plist(&self, l: &[Ty]) -> Ty {
        if l.is_empty() {
            t::UNIT
        } else {
            self.intern_tuple(l)
        }
    }
    /// Is there a type with bounds in the (global) type `t`?
    pub fn asks(&self, t: Ty) -> bool {
        let t = if t == Ty::NONE { return false } else { t.base() };
        let any = |s: List| self.list(s).iter().any(|t| self.asks(*t));
        match self.tys[t] {
            Tk::App(d, s) => self.adts[d].nb != 0 || any(s),
            Tk::Tuple(s) => any(s),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.asks(e),
            Tk::Proj(..) => true,
            _ => false,
        }
    }
    /// Does a closure occur in this (global) type?
    #[inline]
    pub fn hasc(&self, t: Ty) -> bool {
        self.nature(t.base()).has_any(Nature::CLOSURE)
    }
    pub fn proj(&self, it: ATyId, args: Ty) -> Ty {
        self.try_proj(it, args).unwrap_or_else(|| self.no_proj(it, args))
    }
    /// The two parts of the arguments of a bound on an associated type.
    pub fn pair(&self, t: Ty) -> (Ty, Ty) {
        let Tk::Tuple(a) = self.tys[t] else { unreachable!() };
        let l = self.list(a);
        (l[0], l[1])
    }
    /// The type a bound is about.
    pub fn bself(&self, b: &Bound) -> Ty {
        if !b.tr.is_trait() {
            let it = b.tr.expect_item();
            let a = self.own_split(it, self.pair(b.args).0).0;
            self.trargs(self.trait_of(it), &a)[0]
        } else {
            self.trargs(b.tr.expect_trait(), &b.args)[0]
        }
    }
    /// Is it an associated or opaque type, itself?
    pub fn is_proj(&self, t: Ty) -> bool {
        (t.bits() as usize) < self.tys.len() && matches!(self.tys[t], Tk::Proj(..))
    }
    /// The outermost constructor of a type.
    pub fn head(&self, t: Ty) -> u32 {
        if mods(t) != 0 {
            return 1 << 25 | 2 + self.deref(t).0;
        }
        match self.tys[t] {
            Tk::Param(_) => ANY,
            // `impl<T: Tr> For<T> for T::Item` may be for any type.
            Tk::Proj(it, _) if !self.opaque(it) => ANY,
            Tk::App(a, ..) => self.adts[a].ty.bits(),
            Tk::Tuple(l) => 1 << 24 | l.len(),
            Tk::Array(..) => 1 << 25,
            Tk::Slice(_) => 1 << 25 | 1,
            Tk::FnPtr(_, _) => 1 << 25 | 9,
            Tk::FnDef(..) | Tk::Closure(..) => 1 << 25 | 10,
            Tk::Dyn(..) => 1 << 25 | 11,
            _ => t.bits(),
        }
    }
    /// The arguments of trait reference `args`, `Self` first.
    pub fn trargs<'a>(&'a self, tr: TraitId, args: &'a Ty) -> &'a [Ty] {
        if self.traits[tr].np == 1 {
            return std::slice::from_ref(args);
        }
        let Tk::Tuple(a) = self.tys[*args] else { unreachable!() };
        self.list(a)
    }
    /// Does parameter `i` occur in `t`?
    pub fn occurs(&self, t: Ty, i: u32) -> bool {
        self.hasp(t)
            && match self.kind(t) {
                Tk::Param(j) => i == j,
                Tk::Array(e, n) => self.occurs(e, i) || n.ty().is_some_and(|n| self.occurs(n, i)),
                Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.occurs(e, i),
                Tk::Proj(..) => false,
                Tk::Tuple(a) | Tk::App(_, a) => self.list(a).iter().any(|e| self.occurs(*e, i)),
                _ => false,
            }
    }
    /// Does a parameter for which `f` holds occur in `t`, also in associated types?
    pub fn mentions(&self, t: Ty, f: &dyn Fn(u32) -> bool) -> bool {
        self.hasp(t)
            && match self.kind(t) {
                Tk::Param(j) => f(j),
                Tk::Array(e, n) => self.mentions(e, f) || n.ty().is_some_and(|n| self.mentions(n, f)),
                Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) | Tk::Proj(_, e) => self.mentions(e, f),
                Tk::Tuple(a) | Tk::App(_, a) => self.list(a).iter().any(|e| self.mentions(*e, f)),
                _ => false,
            }
    }
    /// Does associated type `it`, of any type, occur in `t`?
    pub fn names_type(&self, t: Ty, it: ATyId) -> bool {
        self.names_proj(t, &|x| matches!(self.tys[x], Tk::Proj(i, _) if i == it))
    }
    /// Does an associated type for which `f` holds occur in `t`?
    pub fn names_proj(&self, t: Ty, f: &dyn Fn(Ty) -> bool) -> bool {
        self.hasj(t)
            && match self.kind(t) {
                Tk::Proj(_, e) => f(t.base()) || self.names_proj(e, f),
                Tk::Array(e, n) => self.names_proj(e, f) || n.ty().is_some_and(|n| self.names_proj(n, f)),
                Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.names_proj(e, f),
                Tk::FnDef(_, e) | Tk::Closure(_, e) => self.names_proj(e, f),
                Tk::Tuple(a) | Tk::App(_, a) => self.list(a).iter().any(|e| self.names_proj(*e, f)),
                _ => true,
            }
    }
    /// Is there an associated type of an associated type in `t`, and so on, more than `n` times?
    pub fn projects(&self, t: Ty, n: u32) -> bool {
        self.hasj(t)
            && match self.kind(t) {
                Tk::Proj(_, e) => n == 0 || self.projects(e, n - 1),
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.projects(e, n),
                Tk::Tuple(a) | Tk::App(_, a) => self.list(a).iter().any(|e| self.projects(*e, n)),
                _ => false,
            }
    }
    /// Does closure `c` occur in `t`?
    pub fn has_closure(&self, t: Ty, c: CloId) -> bool {
        if t.is_local() || !self.hasc(t) {
            return false;
        }
        let list = |a: List| self.list(a).iter().any(|t| self.has_closure(*t, c));
        match self.kind(t) {
            Tk::Closure(x, _) => x == c,
            Tk::App(_, a) | Tk::Tuple(a) => list(a),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.has_closure(e, c),
            _ => false,
        }
    }
    /// Pushes a pointer level.
    #[inline]
    pub fn ptr_to(&self, t: Ty, m: u32) -> Ty {
        let ms = mods(t);
        if ms >> 3 == 0 {
            return Ty(t.0 | m << if ms == 0 { 24 } else { 27 });
        }
        if t.is_local() {
            fail(0, "pointer to inferred type nested too deeply");
        }
        self.intern(Tk::Ptr(t)).with_pointer(m)
    }
    /// Pops the outermost pointer level: (kind, pointee).
    #[inline]
    pub fn deref(&self, t: Ty) -> (u32, Ty) {
        let ms = mods(t);
        if ms >> 3 != 0 {
            return (ms >> 3, Ty(t.0 & (BASE | 7 << 24)));
        }
        let b = t.base();
        if !b.is_local() {
            if let Tk::Ptr(i) = self.tys[b] {
                return (ms, i);
            }
        }
        (ms, b)
    }
    #[inline]
    pub fn enc(&self, t: Ty) -> &Enc {
        static NO: Enc = NOENC;
        let mut i = self.lxi.row(t).get();
        if i == 0 {
            self.layout(t);
            i = self.lxi.row(t).get();
        }
        if i == 0 {
            &NO
        } else {
            &self.lxs[i as usize - 1].enc
        }
    }
    pub fn tyname(&self, t: Ty) -> String {
        if t == Ty::NONE {
            return "?".into();
        }
        if is_ptr(t) {
            let (k, i) = self.deref(t);
            return format!("{}{}", POINTERS[k as usize], self.tyname(i));
        }
        if t.is_local() {
            return "_".into();
        }
        if !crate::typenames::has_room() {
            return match self.tys[t] {
                Tk::Closure(..) => "{closure@...}".into(),
                _ => "_".into(),
            };
        }
        match self.tys[t] {
            Tk::Prim => [
                "()", "!", "bool", "char", "i128", "i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32", "u64",
                "usize", "u128", "str", "f32", "f64", "f16", "f128",
            ][t.bits() as usize]
                .into(),
            Tk::Struct(a) | Tk::Enum(a) => self.name_of_adt(a, &[]),
            Tk::Tuple(a) if a.len() == 1 => format!("({},)", self.tyname(self.list(a)[0])),
            Tk::Tuple(a) => {
                format!("({})", self.list(a).iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", "))
            }
            Tk::Array(e, n) => {
                format!("[{}; {}]", self.tyname(e), n.said(|n| self.tyname(n)))
            }
            Tk::Val(ty, a, b) if is_wide(ty) => {
                let v = self.num(Ty::of_bits(a)) as u64 as u128 | (self.num(Ty::of_bits(b)) as u64 as u128) << 64;
                if ty == t::I128 {
                    (v as i128).to_string()
                } else {
                    v.to_string()
                }
            }
            Tk::Val(ty, ..) if mods(ty) != 0 || ty == t::UNIT || !ty.is_prim() && !self.is_cenum(ty) => {
                format!("{{const {}}}", self.tyname(ty))
            }
            Tk::Val(ty, lo, hi) => {
                let v = lo as i64 | (hi as i64) << 32;
                if ty == t::BOOL {
                    (v != 0).to_string()
                } else if ty == t::CHAR {
                    char::from_u32(lo).map_or("?".into(), |c| format!("{c:?}"))
                } else if ty >= t::U8 {
                    (v as u64).to_string()
                } else {
                    v.to_string()
                }
            }
            Tk::Slice(e) => format!("[{}]", self.tyname(e)),
            Tk::Ptr(i) => self.tyname(i),
            Tk::Param(i) => format!("{}{i}{}", crate::wording::PARAM, crate::wording::PARAM_END),
            Tk::Proj(it, a) if self.opaque(it) => self.name_of_opaque(it, a),
            Tk::Proj(it, a) => {
                let x = &self.atys[it];
                let (a, o) = self.own_split(it, a);
                let own = if o == t::UNIT {
                    String::new()
                } else {
                    format!("<{}>", self.tuple_of(o).iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", "))
                };
                format!(
                    "<{} as {}>::{}{own}",
                    self.tyname(self.trargs(x.of.peek().expect_trait(), &a)[0]),
                    self.name_of_trait(x.of.peek().expect_trait(), &a),
                    self.name(x.name)
                )
            }
            Tk::FnPtr(l, _) => {
                let (p, r, m) = self.ptr_sig(l);
                let more = if m & 4 == 0 {
                    ""
                } else if p.is_empty() {
                    "..."
                } else {
                    ", ..."
                };
                let params = p.iter().map(|x| self.tyname(*x)).collect();
                let result = (r != t::UNIT).then(|| self.tyname(r));
                let (lifetimes, signature) = self.signature(params, more, result, false);
                format!("{lifetimes}{}{}{signature}", if m & 2 != 0 { "unsafe " } else { "" }, abi_text(m))
            }
            Tk::FnDef(f, args) => {
                let args: Vec<String> = self.tuple_of(args).iter().map(|x| self.tyname(*x)).collect();
                self.name_of_fn(f, &args)
            }
            Tk::Closure(c, _) => crate::closures::name(self, &self.clos[c]),
            Tk::Dyn(..) => self.dyn_name(t),
            Tk::App(d, a) => {
                let l = self.list(a);
                let written = l.len() - self.by_default(d, l);
                let l: Vec<String> = l[..written].iter().map(|x| self.tyname(*x)).collect();
                self.name_of_adt(d, &l)
            }
        }
    }
}
