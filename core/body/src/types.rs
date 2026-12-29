//! Types as the checker reads them: a view of the solver's terms, made on the fly. Nothing is copied or kept twice.

use crate::items::{AdtId, FnId, TraitId};
use derust_traits::term::{Global, Kind as TermKind, Mutability, Primitive};
use derust_traits::terms::Terms;

pub use derust_traits::ids::{AssocId, ClosureId as ClosureItem, CoroutineId, OpaqueId};
pub use derust_traits::term::Term as Ty;

/// Several types.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tys {
    pub at: TysAt,
    pub len: u32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TysAt {
    /// They begin here in a list: that of the body, or `Code::tys`.
    List(u32),
    /// All children of a term.
    Term(Ty),
}
impl Tys {
    pub const NONE: Tys = Tys { at: TysAt::List(0), len: 0 };
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum IntTy {
    I8,
    I16,
    I32,
    I64,
    I128,
    Isize,
    U8,
    U16,
    U32,
    U64,
    U128,
    Usize,
}

impl IntTy {
    pub const ALL: [IntTy; 12] = {
        use IntTy::*;
        [I8, I16, I32, I64, I128, Isize, U8, U16, U32, U64, U128, Usize]
    };
    pub fn name(self) -> &'static str {
        self.primitive().name()
    }
    pub fn from_name(name: &str) -> Option<IntTy> {
        Self::ALL.into_iter().find(|ty| ty.name() == name)
    }
    pub fn primitive(self) -> Primitive {
        Primitive::ALL[Primitive::I8 as usize + self as usize]
    }
    pub fn bits(self) -> u32 {
        [8, 16, 32, 64, 128, 64][self as usize % 6]
    }
    pub fn signed(self) -> bool {
        (self as usize) < 6
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TyKind {
    Bool,
    Char,
    Str,
    Never,
    Int(IntTy),
    Float(Primitive),
    Tuple(Tys),
    /// The length is a term, too.
    Array(Ty, Ty),
    Slice(Ty),
    Ref {
        mutable: bool,
        to: Ty,
    },
    Ptr {
        mutable: bool,
        to: Ty,
    },
    Adt(AdtId, Tys),
    Param(u32),
    FnDef(FnId, Tys),
    /// Parameters, then the result.
    FnPtr(Tys),
    /// By its item; its parts are at the end of its arguments: kind, signature, captures. Also an `async` one, which
    /// has one part more.
    Closure(ClosureItem, Tys),
    /// Its parts are at the end of its arguments: kind, what a call takes, what it yields and returns, captures.
    Coroutine(CoroutineId, Tys),
    /// The trait that has methods, if there is one, and its arguments without `Self`.
    Dyn(Option<TraitId>, Tys),
    /// `<T as Trait<..>>::Name` that cannot be resolved.
    Assoc(AssocId, Tys),
    Opaque(OpaqueId, Tys),
    Error,
    /// Of any kind; also one for a constant.
    Var(u32),
    /// Lifetimes, constants, and types that no body here looks into.
    Other,
}

pub fn mutability(is_mutable: bool) -> Mutability {
    if is_mutable {
        Mutability::Mut
    } else {
        Mutability::Not
    }
}

/// What this term is.
#[inline]
pub fn kind(terms: &Terms, ty: Ty) -> TyKind {
    let (kind, children) = terms.kind_and_children(ty);
    let all = || Tys { at: TysAt::Term(ty), len: children.len() as u32 };
    match kind {
        TermKind::Primitive(p) => match p {
            Primitive::Bool => TyKind::Bool,
            Primitive::Char => TyKind::Char,
            Primitive::Str => TyKind::Str,
            Primitive::Never => TyKind::Never,
            p if p.is_integer() => TyKind::Int(IntTy::ALL[p as usize - Primitive::I8 as usize]),
            p => TyKind::Float(p),
        },
        TermKind::Tuple => TyKind::Tuple(all()),
        TermKind::Array => TyKind::Array(children[0], children[1]),
        TermKind::Slice => TyKind::Slice(children[0]),
        TermKind::Ref(m) => TyKind::Ref { mutable: m == Mutability::Mut, to: children[1] },
        TermKind::Pointer(m) => TyKind::Ptr { mutable: m == Mutability::Mut, to: children[0] },
        TermKind::Adt(id) => TyKind::Adt(id, all()),
        TermKind::Param(n) => TyKind::Param(n),
        TermKind::Function(id) => TyKind::FnDef(id, all()),
        TermKind::FnPointer(..) => TyKind::FnPtr(all()),
        TermKind::Closure(id) => TyKind::Closure(id, all()),
        TermKind::AsyncClosure(id) => TyKind::Closure(ClosureItem(id.0), all()),
        TermKind::Coroutine(id) => TyKind::Coroutine(id, all()),
        TermKind::Dyn => dyn_kind(terms, children),
        TermKind::Assoc(id) => TyKind::Assoc(id, all()),
        TermKind::Opaque(id) => TyKind::Opaque(id, all()),
        TermKind::Error => TyKind::Error,
        kind => kind.variable().map_or(TyKind::Other, TyKind::Var),
    }
}

#[inline(never)]
fn dyn_kind(terms: &Terms, children: &[Ty]) -> TyKind {
    let main = children[1..].iter().find_map(|&part| match terms.kind(part) {
        TermKind::DynTrait(id, _) => Some((id, part)),
        _ => None,
    });
    match main {
        Some((id, part)) => {
            TyKind::Dyn(Some(id), Tys { at: TysAt::Term(part), len: terms.children(part).len() as u32 })
        }
        None => TyKind::Dyn(None, Tys::NONE),
    }
}

/// A number as the length of an array. `known`: those of the first numbers.
pub fn length(global: &Global, known: &[Ty], n: u64) -> Ty {
    known.get(n as usize).copied().unwrap_or_else(|| {
        let text = global.text(&format!("{n:x}/8"));
        global.make(TermKind::Value(text), &[global.primitive(Primitive::Usize)])
    })
}
pub fn length_of(global: &Global, known: &[Ty], ty: Ty) -> Option<u64> {
    if ty.is_local() {
        return None;
    }
    if let Some(n) = known.iter().position(|t| *t == ty) {
        return Some(n as u64);
    }
    let TermKind::Value(text) = global.kind(ty) else {
        return None;
    };
    u64::from_str_radix(global.text_of(text).split('/').next()?, 16).ok()
}
