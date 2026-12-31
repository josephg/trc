//! Types as numbers: what is in a `Ty`, how one is made of others (`intern`), and questions about what occurs in one.
use crate::{glob::*, layout::*, fx::object::Object, plain::{bytes, list as rows_in}, util::*};
use derust_traits::{
    ids,
    term::{Abi, Flags, FnHeader, Kind, Mutability, Primitive, Term},
};

/// Types that lie side by side: the children of a type, or some of them, such as the arguments of a struct. What it
/// holds is `G::list`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(C)]
pub struct List {
    of: Ty,
    from: u16,
    n: u16,
}
crate::zeroed_by! {
    List = List::EMPTY;
}
impl List {
    pub const EMPTY: List = List { of: t::UNIT, from: 0, n: 0 };
    /// For `Told`.
    #[inline(always)]
    pub fn bits(self) -> u64 {
        (self.of.bits() as u64) << 32 | (self.from as u64) << 16 | self.n as u64
    }
    #[inline(always)]
    pub fn of_bits(bits: u64) -> List {
        List { of: Ty::of_bits((bits >> 32) as u32), from: (bits >> 16) as u16, n: bits as u16 }
    }
    #[inline(always)]
    pub const fn len(self) -> u32 {
        self.n as u32
    }
    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        self.n == 0
    }
    /// `n` of them, from number `from` on.
    #[inline]
    pub fn part(self, from: u32, n: u32) -> List {
        assert!(from <= self.len() && n <= self.len() - from);
        List { from: self.from + from as u16, n: n as u16, ..self }
    }
}
/// What has types in it, one behind the other: a `List`, or a tuple.
pub trait HasTypes {
    fn types(self, g: &G) -> &[Ty];
}
impl HasTypes for List {
    #[inline]
    fn types(self, g: &G) -> &[Ty] {
        g.list(self)
    }
}
impl HasTypes for Ty {
    #[inline]
    fn types(self, g: &G) -> &[Ty] {
        g.children(self)
    }
}
impl G {
    /// What `t` itself is: nothing for a pointer, for a local type or none.
    #[inline(always)]
    pub fn itself(&self, t: Ty) -> Option<Tk> {
        t.is_row().then(|| self.look(t))
    }
    /// What `t` is behind its pointers. It is not a local one.
    #[inline(always)]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn kind(&self, t: Ty) -> Tk {
        self.look(self.base(t))
    }
    /// `t` without its pointers.
    #[inline]
    pub fn base(&self, mut t: Ty) -> Ty {
        while !t.is_local() && is_ptr(t) {
            t = self.deref(t).1;
        }
        t
    }
    /// What a type is made of, lifetimes among it.
    #[inline]
    pub fn children(&self, t: Ty) -> &[Ty] {
        rows_in(bytes(self.terms.children(t.0)))
    }
    /// All children of `t`: of a tuple what is in it.
    pub fn all_of(&self, t: Ty) -> List {
        List { of: t, from: 0, n: self.terms.children(t.0).len() as u16 }
    }
    /// A tuple of these, as a list.
    pub fn add_list(&self, l: &[Ty]) -> List {
        self.all_of(self.intern_tuple(l))
    }
    /// The same types as a tuple: the arguments of an instance.
    pub fn as_tuple(&self, l: List) -> Ty {
        match self.terms.kind(l.of.term()) {
            Kind::Tuple if l.len() as usize == self.children(l.of).len() => l.of,
            _ => self.intern_tuple(self.list(l)),
        }
    }
    #[inline]
    pub fn list(&self, l: List) -> &[Ty] {
        if l.is_empty() {
            return &[];
        }
        &self.children(l.of)[l.from as usize..][..l.n as usize]
    }
}

/// A type as layouts, instances and instructions know it: a term of the project without variables whose free lifetimes
/// are erased, `G::erased` makes it. In the instructions of a generic body a number may stand for one that is another
/// for each instance: `local`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Ty(Term);
impl std::fmt::Debug for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ty({:#x})", self.bits())
    }
}
impl Default for Ty {
    fn default() -> Ty {
        t::UNIT
    }
}
crate::zeroed_by! {
    Ty = t::UNIT;
}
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
    /// Whether the type that stands for it is a local one.
    const LOCAL: u32 = 1 << 30;
    const fn of_type(self) -> Ty {
        let is_local = self.0 & Self::LOCAL != 0;
        Ty::of_bits((is_local as u32) << 31 | self.0 & !(Self::END | Self::LOCAL))
    }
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
        debug_assert!((t.bits() & !LOCAL) >> 28 == 0, "no pointer is a length");
        Len(Self::END | (t.bits() >> 31) * Self::LOCAL | t.bits() & !LOCAL)
    }
    #[inline(always)]
    pub const fn get(self) -> Length {
        if self.0 < Self::END {
            Length::Number(self.0)
        } else {
            Length::Type(self.of_type())
        }
    }
    #[inline(always)]
    pub fn number(self) -> Option<u32> {
        (self.0 < Self::END).then_some(self.0)
    }
    #[inline(always)]
    pub fn ty(self) -> Option<Ty> {
        (self.0 >= Self::END).then(|| self.of_type())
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
    use super::{Primitive, Term, Ty};
    pub const UNIT: Ty = Ty(Term::UNIT);
    pub const NEVER: Ty = Ty(Term::primitive(Primitive::Never));
    pub const BOOL: Ty = Ty(Term::primitive(Primitive::Bool));
    pub const CHAR: Ty = Ty(Term::primitive(Primitive::Char));
    pub const I128: Ty = Ty(Term::primitive(Primitive::I128));
    pub const I8: Ty = Ty(Term::primitive(Primitive::I8));
    pub const I16: Ty = Ty(Term::primitive(Primitive::I16));
    pub const I32: Ty = Ty(Term::primitive(Primitive::I32));
    pub const I64: Ty = Ty(Term::primitive(Primitive::I64));
    pub const ISIZE: Ty = Ty(Term::primitive(Primitive::Isize));
    pub const U8: Ty = Ty(Term::primitive(Primitive::U8));
    pub const U16: Ty = Ty(Term::primitive(Primitive::U16));
    pub const U32: Ty = Ty(Term::primitive(Primitive::U32));
    pub const U64: Ty = Ty(Term::primitive(Primitive::U64));
    pub const USIZE: Ty = Ty(Term::primitive(Primitive::Usize));
    pub const U128: Ty = Ty(Term::primitive(Primitive::U128));
    pub const STR: Ty = Ty(Term::primitive(Primitive::Str));
    pub const F32: Ty = Ty(Term::primitive(Primitive::F32));
    pub const F64: Ty = Ty(Term::primitive(Primitive::F64));
    pub const F16: Ty = Ty(Term::primitive(Primitive::F16));
    pub const F128: Ty = Ty(Term::primitive(Primitive::F128));
    /// `u8` for 0, up to `u64` for 3.
    #[track_caller]
    pub fn unsigned(log2: u32) -> Ty {
        [U8, U16, U32, U64][log2 as usize]
    }
    /// The same with a sign.
    #[track_caller]
    pub fn signed(log2: u32) -> Ty {
        [I8, I16, I32, I64][log2 as usize]
    }
    /// Where a lifetime stands, and a type that is wrong already.
    pub const ERASED: Ty = Ty(Term::ERASED);
    pub const ERROR: Ty = Ty(Term::ERROR);
    /// `PARAM0 + i` is generic parameter `i` of the enclosing item (impl parameters come first).
    pub const PARAM0: Ty = Ty(Term::param(0));
    pub const NPARAM: u32 = Term::PARAMS;
}
/// The signature of a pointer to a fn: the types of its parameters and, last, that of the result.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FnSig {
    pub types: List,
    pub header: FnHeader,
    /// How many lifetimes its `for<..>` binds.
    pub binds: u16,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
/// What a type is, as `G::look` finds it. No table holds one.
///
/// `App(adt, args)`: struct or enum applied to these, of which lifetimes come first; `Struct` and `Enum` are those
/// without any. `Proj(item, args)`: associated type `item` of the trait whose arguments come first in `args`, then its
/// own; or an opaque type. Those that depend on no parameter are replaced by what they stand for once impls are known;
/// the others are opaque in bodies, like parameters. `FnDef(fn, args)`: the zero-sized type of fn item `fn`.
/// `Val(ty, bits)`: a constant as generic argument. `Closure(c, args)`: closure `clos[c]`, with the arguments of the fn
/// it is in. `Dyn`: see object.rs.
pub enum Tk {
    Prim,
    Struct(AdtId),
    Enum(AdtId),
    Tuple(List),
    Array(Ty, Len),
    Slice(Ty),
    /// What a pointer leads to.
    Ptr(Ty),
    Param(u32),
    App(AdtId, List),
    Proj(ATyId, List),
    FnDef(FnId, List),
    FnPtr(FnSig),
    Closure(CloId, List),
    Val(Ty, u128),
    Dyn(Object),
    /// Of numbers that a pattern restricts: the type, the least and the greatest.
    Pattern(Ty, u128, u128),
    /// No type, but a part of one: what an object says of a trait or an associated type.
    PartOfObject,
    /// No type, but what stands for a lifetime among arguments.
    Lifetime,
    Error,
}
impl G {
    /// What a type of the project is.
    #[inline]
    pub fn look(&self, t: Ty) -> Tk {
        debug_assert!(!t.is_local(), "a type that hangs on the instance is looked at");
        if t.is_prim() {
            return Tk::Prim;
        }
        let kids = || self.children(t);
        match self.terms.kind(t.0) {
            Kind::Primitive(_) => Tk::Prim,
            Kind::Param(n) => Tk::Param(n),
            Kind::Tuple => Tk::Tuple(self.all_of(t)),
            Kind::Array => Tk::Array(kids()[0], self.len_of(kids()[1])),
            Kind::Slice => Tk::Slice(kids()[0]),
            Kind::Ref(_) => Tk::Ptr(kids()[1]),
            Kind::Pointer(_) => Tk::Ptr(kids()[0]),
            Kind::Adt(id) => {
                let a = AdtId::at(id.0);
                match self.all_of(t) {
                    l if !l.is_empty() => Tk::App(a, l),
                    _ if self.adts[a].is_enum() => Tk::Enum(a),
                    _ => Tk::Struct(a),
                }
            }
            Kind::Assoc(id) => Tk::Proj(ATyId::at(id.0), self.all_of(t)),
            Kind::Opaque(id) => Tk::Proj(ATyId::at(id.0), self.all_of(t)),
            Kind::Function(id) => Tk::FnDef(self.fn_of_number(id), self.all_of(t)),
            Kind::FnPointer(header, binds) => Tk::FnPtr(FnSig { types: self.all_of(t), header, binds }),
            kind @ (Kind::Closure(_) | Kind::AsyncClosure(_) | Kind::Coroutine(_)) => {
                let l = self.all_of(t);
                let own = parts_of_closure(kind);
                let row = self.row_of_closure(kind).expect("only bodies have closures without a row");
                Tk::Closure(row, l.part(0, l.len() - own))
            }
            Kind::Value(..) => Tk::Val(kids()[0], self.terms.bits_of(t.0).expect("it is a value")),
            Kind::Pattern => {
                let end = |n: usize| self.terms.bits_of(kids()[n].0).expect("it is a value");
                Tk::Pattern(kids()[0], end(1), end(2))
            }
            Kind::Dyn => Tk::Dyn(Object::of(t)),
            Kind::DynTrait(..) | Kind::DynAssoc(..) | Kind::DynAuto(_) => Tk::PartOfObject,
            Kind::Error => Tk::Error,
            kind if kind.is_lifetime() => Tk::Lifetime,
            kind => unreachable!("no type of the project is a {kind:?}"),
        }
    }
}
/// How many children a closure has behind the arguments of what it stands in.
pub fn parts_of_closure(kind: Kind) -> u32 {
    match kind {
        Kind::Closure(_) => 3,
        Kind::AsyncClosure(_) => 4,
        _ => 5,
    }
}

/// What is written before the type below a pointer of each kind.
pub const POINTERS: [&str; 5] = ["", "&", "&mut ", "*const ", "*mut "];

impl Ty {
    /// No type: nothing is expected, or it is not known.
    pub const NONE: Ty = Ty::of_bits(u32::MAX);
    /// Row `row` of the tables by type. A type that lies in a word is `of_bits`.
    #[inline(always)]
    pub fn at(row: u32) -> Ty {
        Ty(<Term as Key>::of_row(row as usize))
    }
    /// The same type for the solver.
    #[inline(always)]
    pub fn term(self) -> Term {
        self.0
    }
    /// A term that `G::erased` would give back as it is.
    #[inline(always)]
    pub fn known_erased(term: Term) -> Ty {
        debug_assert!(!term.is_local());
        Ty(term)
    }
    /// Generic parameter `i`.
    #[inline(always)]
    pub const fn param(i: u32) -> Ty {
        Ty(Term::param(i))
    }
    /// As what a name stands for: a struct, an enum or one of `t`.
    #[inline(always)]
    pub fn def(self) -> Def {
        mkdef(d::TYPE, self.bits())
    }
    /// For images, hashes and the words of the IR.
    #[inline(always)]
    pub const fn bits(self) -> u32 {
        self.0.word()
    }
    #[inline(always)]
    pub const fn of_bits(bits: u32) -> Ty {
        Ty(Term::of_word(bits))
    }
    #[inline(always)]
    pub fn local(i: u32) -> Ty {
        Ty::of_bits(LOCAL | i)
    }
    /// The same, for one that is as much a pointer as `t`.
    #[inline(always)]
    pub fn local_like(i: u32, t: Ty) -> Ty {
        Ty::of_bits(LOCAL | mods(t) << 28 | i)
    }
    #[inline(always)]
    pub fn is_local(self) -> bool {
        self.0.is_local()
    }
    #[inline(always)]
    pub fn any_local<const N: usize>(l: [Ty; N]) -> bool {
        l.iter().any(|t| t.is_local())
    }
    #[inline(always)]
    pub fn local_number(self) -> u32 {
        self.bits() & ((1 << 28) - 1)
    }
    /// Neither a pointer nor local nor none.
    #[inline(always)]
    pub fn is_row(self) -> bool {
        !self.is_local() && !is_ptr(self)
    }
    #[inline(always)]
    pub fn is_prim(self) -> bool {
        self == t::UNIT || self.0.as_primitive().is_some()
    }
    /// A primitive type whose values have a size: any but `str`.
    #[inline(always)]
    pub fn is_sized_prim(self) -> bool {
        self.is_prim() && self != t::STR
    }
    #[inline(always)]
    pub fn is_param(self) -> bool {
        self.0.as_param().is_some()
    }
    #[inline(always)]
    #[track_caller]
    pub fn param_number(self) -> u32 {
        self.0.as_param().expect("it is a parameter")
    }
}
pub const LOCAL: u32 = 1 << 31;
/// More than there can be, for tables with a row for each.
pub const TYPES: usize = 1 << 27;
/// What kind of pointer it is, `REF` and the like, or 0.
#[inline]
pub fn mods(t: Ty) -> u32 {
    (t.bits() & !LOCAL) >> 28
}
#[inline]
pub fn is_ptr(t: Ty) -> bool {
    mods(t) != 0
}
#[inline]
pub fn is_int(t: Ty) -> bool {
    t.0.as_primitive().is_some_and(|p| p.is_integer())
}
/// Any number without a fraction, `bool` or `char`.
#[inline]
pub fn is_ordinal(t: Ty) -> bool {
    is_int(t) || matches!(t, t::BOOL | t::CHAR)
}
#[inline]
pub fn is_float(t: Ty) -> bool {
    t.0.as_primitive().is_some_and(|p| p.is_float())
}
#[inline]
pub fn is_signed(t: Ty) -> bool {
    use Primitive::*;
    matches!(t.0.as_primitive(), Some(I8 | I16 | I32 | I64 | I128 | Isize))
}
/// The first `n` parameters, as types: the arguments of an item within itself.
pub fn params(n: u32) -> Vec<Ty> {
    (0..n).map(|i| Ty::param(i)).collect()
}
/// Resolves inferred types and those that depend on generic parameters (see `Body::keep`).
#[inline]
pub fn res(_: &G, lt: &[Ty], t: Ty) -> Ty {
    if !t.is_local() {
        return t;
    }
    lt[t.local_number() as usize]
}

/// What was asked of a type and is known, a bit for each.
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
    /// The next two are known, see `G::builtin`.
    pub const ASKED: Nature = Nature(1);
    pub const IS_COPY: Nature = Nature(1 << 1);
    pub const IS_CLONE: Nature = Nature(1 << 2);
    /// The next one is known, see `G::is_hidden_type`.
    pub const LOOKED: Nature = Nature(1 << 3);
    /// A struct or enum is in it that is not visible in the whole crate.
    pub const HIDDEN: Nature = Nature(1 << 4);
    #[inline(always)]
    pub const fn and(self, more: Nature) -> Nature {
        Nature(self.0 | more.0)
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
}
crate::zeroed_by! {
    Nature = Nature::NONE;
}

impl G {
    /// The type of this kind with these children.
    #[inline]
    pub fn make(&self, kind: Kind, children: &[Ty]) -> Ty {
        Ty(self.terms.make(kind, rows_in(bytes(children))))
    }
    /// A pointer to a safe fn of Rust.
    pub fn fn_pointer(&self, params: &[Ty], ret: Ty) -> Ty {
        let header = FnHeader { abi: Abi::RUST, safe: true, variadic: false };
        self.make(Kind::FnPointer(header, 0), &[params, &[ret]].concat())
    }
    pub fn slice_of(&self, e: Ty) -> Ty {
        self.make(Kind::Slice, &[e])
    }
    /// Associated or opaque type `it` with these arguments.
    pub fn proj_ty(&self, it: ATyId, args: &[Ty]) -> Ty {
        let kind = if self.opaque(it) {
            Kind::Opaque(ids::OpaqueId(it.bits()))
        } else {
            Kind::Assoc(ids::AssocId(it.bits()))
        };
        self.make(kind, args)
    }
    pub fn fn_ty(&self, f: FnId, args: &[Ty]) -> Ty {
        self.make(Kind::Function(self.number_of_fn(f)), args)
    }
    /// The type of closure `c` within a fn with these arguments.
    pub fn closure_ty(&self, c: CloId, args: &[Ty]) -> Ty {
        self.subst(self.clos[c].ty.peek(), args)
    }
    /// `[e; n]`, `n` a type that stands for the length.
    pub fn array(&self, e: Ty, n: Ty) -> Ty {
        self.make(Kind::Array, &[e, n])
    }
    pub fn array_of(&self, e: Ty, n: Len) -> Ty {
        self.array(e, self.len_ty(n))
    }
    pub fn len_of(&self, n: Ty) -> Len {
        match self.terms.length_of(n.0) {
            Some(n) if n < Len::END as u64 => Len::of(n as u32),
            _ => Len::of_ty(n),
        }
    }
    /// The type that stands for a length. One of 2^31 or more is always that: what needs a layout then fails, as the
    /// type is too large.
    pub fn len_ty(&self, n: Len) -> Ty {
        match n.get() {
            Length::Number(n) => Ty(self.terms.length(n as u64)),
            Length::Type(t) => t,
        }
    }
    /// The constant of type `ty` with these bits, of which only those count that the type has.
    pub fn val128(&self, ty: Ty, v: u128) -> Ty {
        Ty(self.terms.value(v & self.mask(ty), ty.0))
    }
    /// The bits that a number of this type has.
    fn mask(&self, ty: Ty) -> u128 {
        use Primitive::*;
        let bits = match ty.0.as_primitive() {
            Some(Bool | I8 | U8) => 8,
            Some(I16 | U16) => 16,
            Some(I32 | U32 | Char) => 32,
            Some(I64 | U64) => 64,
            Some(Isize | Usize) => 8 * self.pw,
            Some(I128 | U128) => 128,
            _ => 64,
        };
        !0 >> (128 - bits)
    }
    /// The number that a constant stands for, with its sign if its type has one.
    pub fn num(&self, t: Ty) -> i64 {
        let Tk::Val(ty, bits) = self.look(t) else {
            fail(0, "a constant argument without a value")
        };
        let unused = self.mask(ty).leading_zeros();
        if is_signed(ty) {
            ((bits << unused).cast_signed() >> unused) as i64
        } else {
            bits as i64
        }
    }
    pub fn val(&self, ty: Ty, v: i64) -> Ty {
        self.val128(ty, v as i128 as u128)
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
    #[inline]
    pub fn nature(&self, t: Ty) -> Nature {
        self.natures.row(t).peek()
    }
    pub fn set_nature(&self, t: Ty, nature: Nature) {
        self.natures.row(t).put(nature);
    }
    #[inline]
    pub fn has(&self, t: Ty, flags: Flags) -> bool {
        self.terms.has(t.0, flags)
    }
    /// Does a generic parameter occur in this (global) type, or an opaque type? In bodies that is as open as one.
    #[inline]
    pub fn hasp(&self, t: Ty) -> bool {
        self.has(t, Flags::PARAM.or(Flags::OPAQUE))
    }
    /// Neither a parameter nor a closure occurs in it: the layout can be computed while bodies are checked.
    #[inline]
    pub fn plain(&self, t: Ty) -> bool {
        !self.hasp(t) && !self.hasc(t)
    }
    /// Does an associated or opaque type occur in this (global) type?
    #[inline]
    pub fn hasj(&self, t: Ty) -> bool {
        self.has(t, Flags::ASSOC.or(Flags::OPAQUE))
    }
    /// May `subst` change this (global) type?
    #[inline]
    pub fn hasv(&self, t: Ty) -> bool {
        self.has(t, Flags::PARAM.or(Flags::ASSOC).or(Flags::OPAQUE))
    }
    /// Is this (global, pointer-free) type a tuple of, or a generic type applied to exactly the parameters `0..n`, as
    /// `Self` is in most impls? Substituting its arguments then changes nothing.
    #[inline]
    pub fn canon(&self, t: Ty) -> bool {
        debug_assert!(mods(t) == 0);
        let l = self.children(t);
        !l.is_empty() && l.iter().zip(0..).all(|(t, i)| t.0.as_param() == Some(i))
    }
    /// Is a struct or enum in it that is not visible in the whole crate?
    pub fn is_hidden_type(&self, t: Ty) -> bool {
        let known = self.nature(t);
        if known.has_any(Nature::LOOKED) {
            return known.has_any(Nature::HIDDEN);
        }
        let is_own = match self.itself(t) {
            Some(Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, _)) => !self.open(self.adts[a].vis),
            _ => false,
        };
        let is = is_own || !t.is_prim() && self.children(t).iter().any(|t| self.is_hidden_type(*t));
        self.set_nature(t, self.nature(t).and(Nature::LOOKED).and(Nature::HIDDEN.when(is)));
        is
    }
    pub fn intern_tuple(&self, l: &[Ty]) -> Ty {
        self.make(Kind::Tuple, l)
    }
    pub fn intern_app(&self, adt: AdtId, l: &[Ty]) -> Ty {
        self.make(Kind::Adt(ids::AdtId(adt.bits())), l)
    }
    /// Replaces generic parameters by `args`, and associated types that are then known.
    pub fn subst(&self, t: Ty, args: &[Ty]) -> Ty {
        if !self.hasv(t) {
            return t;
        }
        if let Some(n) = t.0.as_param() {
            return args[n as usize];
        }
        let l = self.children(t);
        let mut few = Few::new();
        let l = few.fill(l.iter().map(|t| self.subst(*t, args)));
        let (Kind::Assoc(ids::AssocId(id)) | Kind::Opaque(ids::OpaqueId(id))) = self.terms.kind(t.0) else {
            return self.make(self.terms.kind(t.0), l);
        };
        let (it, is) = (ATyId::at(id), self.make(self.terms.kind(t.0), l));
        if self.opaque(it) {
            return if shown() { self.reveal(is) } else { is };
        }
        // What names a lifetime that something around it binds stays, as the solver has it.
        let stays = self.hasp(is)
            || self.terms.is_open(is.0)
            || self.ready.peek() == 1 && l.iter().any(|t| self.hasj(*t))
            || self.ready.peek() == 0 && !self.metadata(it) && !(it < self.base.atys && l.iter().all(|t| self.of_base(*t)));
        if stays {
            is
        } else {
            self.proj(is)
        }
    }
    /// Has `t` only types of the crates this one uses in it? The impls of their traits for it are theirs too, and there
    /// from the start.
    #[cold]
    fn of_base(&self, t: Ty) -> bool {
        match self.look(t) {
            Tk::Prim | Tk::Lifetime => true,
            Tk::Struct(a) | Tk::Enum(a) => a < self.base.adts,
            Tk::App(a, _) if a >= self.base.adts => false,
            Tk::App(..) | Tk::Tuple(_) | Tk::Array(..) | Tk::Slice(_) | Tk::Ptr(_) | Tk::Val(..) => {
                self.children(t).iter().all(|t| self.of_base(*t))
            }
            _ => false,
        }
    }
    /// `t` with `to` for `from`.
    #[cold]
    pub fn swap(&self, t: Ty, from: Ty, to: Ty) -> Ty {
        if t == from {
            return to;
        }
        let l: Vec<Ty> = self.children(t).iter().map(|t| self.swap(*t, from, to)).collect();
        self.make(self.terms.kind(t.0), &l)
    }
    /// The types in a tuple or list.
    #[inline]
    pub fn tuple_of(&self, t: impl HasTypes) -> &[Ty] {
        t.types(self)
    }
    /// See `Fx::plist`.
    pub fn plist(&self, l: &[Ty]) -> Ty {
        self.intern_tuple(l)
    }
    /// Is there a type with bounds in the (global) type `t`?
    pub fn asks(&self, t: Ty) -> bool {
        if t == Ty::NONE {
            return false;
        }
        let is_asking = match self.look(t) {
            Tk::App(d, _) => self.adts[d].nb != 0,
            Tk::Proj(..) => true,
            _ => false,
        };
        is_asking || self.children(t).iter().any(|t| self.asks(*t))
    }
    /// Does a closure occur in this (global) type? What `impl Trait` in the result of a fn is, is known late, as what a
    /// closure is.
    #[inline]
    pub fn hasc(&self, t: Ty) -> bool {
        self.has(t, Flags::CLOSURE) || self.has(t, Flags::DECLARED) && self.has_fn_with_opaques(t)
    }
    fn has_fn_with_opaques(&self, t: Ty) -> bool {
        match self.terms.kind(t.0) {
            Kind::Function(id) if self.fns[self.fn_of_number(id)].opaques.is_some() => true,
            _ => self.children(t).iter().any(|t| self.has_fn_with_opaques(*t)),
        }
    }
    /// What an associated type is, itself. It has an impl, or that is an error.
    pub fn proj(&self, t: Ty) -> Ty {
        self.try_proj(t).unwrap_or_else(|| self.no_proj(t))
    }
    /// The two parts of the arguments of a bound on an associated type.
    pub fn pair(&self, t: Ty) -> (Ty, Ty) {
        let l = self.children(t);
        (l[0], l[1])
    }
    /// The type a bound is about.
    pub fn bself(&self, b: &Bound) -> Ty {
        if !b.tr.is_trait() {
            self.children(self.pair(b.args).0)[0]
        } else {
            self.trargs(b.tr.expect_trait(), &b.args)[0]
        }
    }
    /// Is it an associated or opaque type, itself?
    pub fn is_proj(&self, t: Ty) -> bool {
        matches!(self.itself(t), Some(Tk::Proj(..)))
    }
    /// The outermost constructor of a type.
    pub fn head(&self, t: Ty) -> u32 {
        if mods(t) != 0 {
            return 1 << 25 | 2 + mods(t);
        }
        match self.look(t) {
            Tk::Param(_) => ANY,
            Tk::Pattern(of, ..) => self.head(of),
            // `impl<T: Tr> For<T> for T::Item` may be for any type.
            Tk::Proj(it, _) if !self.opaque(it) => ANY,
            Tk::App(a, ..) => self.adts[a].ty.bits(),
            Tk::Tuple(l) => 1 << 24 | l.len(),
            Tk::Array(..) => 1 << 25,
            Tk::Slice(_) => 1 << 25 | 1,
            Tk::FnPtr(_) => 1 << 25 | 9,
            Tk::FnDef(..) | Tk::Closure(..) => 1 << 25 | 10,
            Tk::Dyn(..) => 1 << 25 | 11,
            _ => t.bits(),
        }
    }
    /// These types, which stand right within a `for<..>` with so many lifetimes, without it.
    pub fn out_of_binder<'a>(&self, types: &'a [Ty], binds: u16) -> std::borrow::Cow<'a, [Ty]> {
        if !types.iter().any(|t| self.terms.is_open(t.0)) {
            return types.into();
        }
        let any = vec![Term::ERASED; binds.into()];
        let mut terms = derust_traits::terms::Terms::new(&self.terms);
        types.iter().map(|t| Ty(terms.open(t.0, &any))).collect()
    }
    /// The arguments of trait reference `args`, `Self` first.
    pub fn trargs<'a>(&'a self, tr: TraitId, args: &'a Ty) -> &'a [Ty] {
        if self.traits[tr].np == 1 {
            return std::slice::from_ref(args);
        }
        self.children(*args)
    }
    /// Does parameter `i` occur in `t`, but for the arguments of associated types?
    pub fn occurs(&self, t: Ty, i: u32) -> bool {
        self.hasp(t)
            && (t.0.as_param() == Some(i)
                || !self.is_proj(t) && self.children(t).iter().any(|part| self.occurs(*part, i)))
    }
    /// Does a parameter for which `f` holds occur in `t`, also in associated types?
    pub fn mentions(&self, t: Ty, f: &dyn Fn(u32) -> bool) -> bool {
        self.hasp(t) && (t.0.as_param().is_some_and(f) || self.children(t).iter().any(|part| self.mentions(*part, f)))
    }
    /// Does associated type `it`, of any type, occur in `t`?
    pub fn names_type(&self, t: Ty, it: ATyId) -> bool {
        self.names_proj(t, &|x| matches!(self.look(x), Tk::Proj(i, _) if i == it))
    }
    /// Does an associated type for which `f` holds occur in `t`?
    pub fn names_proj(&self, t: Ty, f: &dyn Fn(Ty) -> bool) -> bool {
        self.hasj(t)
            && (self.is_proj(t) && f(t) || self.children(t).iter().any(|part| self.names_proj(*part, f)))
    }
    /// Is there an associated type of an associated type in `t`, and so on, more than `n` times?
    pub fn projects(&self, t: Ty, n: u32) -> bool {
        let left = if self.is_proj(t) { n.checked_sub(1) } else { Some(n) };
        self.hasj(t) && left.is_none_or(|n| self.children(t).iter().any(|part| self.projects(*part, n)))
    }
    /// Does closure `c` occur in `t`?
    pub fn has_closure(&self, t: Ty, c: CloId) -> bool {
        !t.is_local()
            && self.has(t, Flags::CLOSURE)
            && (matches!(self.itself(t), Some(Tk::Closure(x, _)) if x == c)
                || self.children(t).iter().any(|part| self.has_closure(*part, c)))
    }
    /// A pointer of this kind to it, `REF` and the like.
    #[inline]
    pub fn ptr_to(&self, t: Ty, m: u32) -> Ty {
        match m {
            REF => self.make(Kind::Ref(Mutability::Not), &[t::ERASED, t]),
            MUTREF => self.make(Kind::Ref(Mutability::Mut), &[t::ERASED, t]),
            CPTR => self.make(Kind::Pointer(Mutability::Not), &[t]),
            _ => self.make(Kind::Pointer(Mutability::Mut), &[t]),
        }
    }
    /// The kind of a pointer, and what it leads to; 0 and the type itself if it is none.
    #[inline]
    pub fn deref(&self, t: Ty) -> (u32, Ty) {
        match mods(t) {
            0 => (0, t),
            kind => (kind, *self.children(t).last().expect("a pointer leads somewhere")),
        }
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
            return match self.look(t) {
                Tk::Closure(..) => "{closure@...}".into(),
                _ => "_".into(),
            };
        }
        match self.look(t) {
            Tk::Prim => t.0.as_primitive().map_or("()", |p| p.name()).into(),
            Tk::Lifetime => "'_".into(),
            Tk::Error => "{type error}".into(),
            Tk::PartOfObject => "dyn".into(),
            Tk::Pattern(of, ..) => self.tyname(of),
            Tk::Tuple(a) if a.is_empty() => "()".into(),
            Tk::Struct(a) | Tk::Enum(a) => self.name_of_adt(a, &[]),
            Tk::Tuple(a) if a.len() == 1 => format!("({},)", self.tyname(self.list(a)[0])),
            Tk::Tuple(a) => {
                format!("({})", self.list(a).iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", "))
            }
            Tk::Array(e, n) => {
                format!("[{}; {}]", self.tyname(e), n.said(|n| self.tyname(n)))
            }
            Tk::Val(ty, bits) => {
                if ty == t::BOOL {
                    (bits != 0).to_string()
                } else if ty == t::CHAR {
                    char::from_u32(bits as u32).map_or("?".into(), |c| format!("{c:?}"))
                } else if ty == t::I128 {
                    bits.cast_signed().to_string()
                } else if is_signed(ty) || self.is_cenum(ty) {
                    self.num(t).to_string()
                } else if is_int(ty) {
                    bits.to_string()
                } else {
                    format!("{{const {}}}", self.tyname(ty))
                }
            }
            Tk::Slice(e) => format!("[{}]", self.tyname(e)),
            Tk::Ptr(i) => self.tyname(i),
            Tk::Param(i) => format!("{}{i}{}", crate::wording::PARAM, crate::wording::PARAM_END),
            Tk::Proj(it, a) if self.opaque(it) => self.name_of_opaque(it, self.as_tuple(a)),
            Tk::Proj(it, _) => {
                let x = &self.atys[it];
                let tr = self.trait_of(it);
                let (of, own) = self.children(t).split_at(self.traits[tr].np as usize);
                let of = self.on_self(of[0], &of[1..]);
                let own: Vec<String> =
                    own.iter().filter(|t| **t != t::ERASED).map(|x| self.tyname(*x)).collect();
                let own = if own.is_empty() { String::new() } else { format!("<{}>", own.join(", ")) };
                format!(
                    "<{} as {}>::{}{own}",
                    self.tyname(self.trargs(tr, &of)[0]),
                    self.name_of_trait(tr, &of),
                    self.name(x.name)
                )
            }
            Tk::FnPtr(sig) => {
                let (p, r, m) = self.ptr_sig(sig);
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
                let args = self.list(args).iter().filter(|x| **x != t::ERASED);
                let args: Vec<String> = args.map(|x| self.tyname(*x)).collect();
                self.name_of_fn(f, &args)
            }
            Tk::Closure(c, _) => crate::closures::name(self, &self.clos[c]),
            Tk::Dyn(..) => self.dyn_name(t),
            Tk::App(d, a) => {
                let l = self.list(a);
                let written = l.len() - self.by_default(d, l);
                let l: Vec<String> = l[..written].iter().filter(|x| **x != t::ERASED).map(|x| self.tyname(*x)).collect();
                self.name_of_adt(d, &l)
            }
        }
    }
}
