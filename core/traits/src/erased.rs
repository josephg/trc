//! Types as all behind the checks have them: layouts, instances, instructions. A type of its own, so that no term with a
//! lifetime or a variable gets there; the table is the same.
use crate::term::{Primitive, Term};
use derust_rows::key::Key;
use std::sync::atomic::AtomicU32;

/// A type as layouts, instances and instructions know it: a term of the project without variables whose free lifetimes
/// are erased. In the instructions of a generic body a number may stand for one that is another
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
derust_rows::zeroed_by! {
    Ty = t::UNIT;
}
#[cfg(not(feature = "trial"))]
derust_rows::plain_keys! { Ty: u32; }
// With the generation that tests look at.
#[cfg(feature = "trial")]
derust_rows::plain_keys! { Ty: u64; }
derust_rows::words! {
    Ty: AtomicU32, x => x.bits(), b => Ty::of_bits(b);
}
/// Of the tables that have something for each type.
impl Key for Ty {
    type New = Ty;
    #[inline(always)]
    fn new(row: usize) -> Ty {
        Ty::at(row as u32)
    }
    #[inline(always)]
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
        self.term().number() as usize
    }
    #[inline(always)]
    fn word(self) -> usize {
        self.bits() as usize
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
