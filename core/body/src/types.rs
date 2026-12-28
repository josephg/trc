//! Types as the checker reads them: a view of the solver's terms, made on the fly. Nothing is copied or kept twice.

use crate::world::{AdtId, FnId, TraitId, World};
use traits::term::{prim, Terms, K};

pub use traits::term::{D, T as Ty};

id!(
    /// An associated type of a trait.
    AssocId,
);

/// Several types: children of a term, or a list of the body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tys {
    pub at: u32,
    pub len: u32,
    pub skip: u32,
}
impl Tys {
    /// `skip` of a list of the body, which begins at `at`.
    pub const LIST: u32 = u32::MAX;
    pub const NONE: Tys = Tys { at: 0, len: 0, skip: Tys::LIST };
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
        traits::term::PRIMS[self.prim() as usize]
    }
    pub fn from_name(name: &str) -> Option<IntTy> {
        Self::ALL.into_iter().find(|ty| ty.name() == name)
    }
    pub fn prim(self) -> u8 {
        prim::I8 + self as u8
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
    /// By its number among the solver's plain types.
    Float(u8),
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
    /// By its item; its parts are at the end of its arguments: kind, signature, captures.
    Closure(D, Tys),
    /// The trait that has methods, if there is one, and its arguments without `Self`.
    Dyn(Option<TraitId>, Tys),
    /// `<T as Trait<..>>::Name` that cannot be resolved.
    Assoc(AssocId, Tys),
    Opaque(D, Tys),
    Error,
    /// Of any kind; also one for a constant.
    Var(u32),
    /// Lifetimes, constants, and types that no body here looks into.
    Other,
}

/// What this term is.
#[inline]
pub fn kind(ts: &Terms, ty: Ty) -> TyKind {
    let node = ts.node(ty);
    let kids = |skip: u32| Tys { at: ty.0, len: node.kids.len() as u32 - skip, skip };
    match node.k {
        K::Prim(p) => match p {
            0 => TyKind::Bool,
            1 => TyKind::Char,
            prim::STR => TyKind::Str,
            prim::NEVER => TyKind::Never,
            p if p <= prim::USIZE => TyKind::Int(IntTy::ALL[(p - prim::I8) as usize]),
            p => TyKind::Float(p),
        },
        K::Tuple => TyKind::Tuple(kids(0)),
        K::Array => TyKind::Array(node.kids[0], node.kids[1]),
        K::Slice => TyKind::Slice(node.kids[0]),
        K::Ref(mutable) => TyKind::Ref { mutable, to: node.kids[1] },
        K::Ptr(mutable) => TyKind::Ptr { mutable, to: node.kids[0] },
        K::Adt(d) => TyKind::Adt(AdtId(d.0), kids(0)),
        K::Param(n) => TyKind::Param(n),
        K::FnDef(d) => TyKind::FnDef(FnId(d.0), kids(0)),
        K::FnPtr(..) => TyKind::FnPtr(kids(0)),
        K::Closure(d) => TyKind::Closure(d, kids(0)),
        K::Dyn => dyn_kind(ts, &node.kids),
        K::Proj(d) => TyKind::Assoc(AssocId(d.0), kids(0)),
        K::Opaque(d) => TyKind::Opaque(d, kids(0)),
        K::Err => TyKind::Error,
        K::Var(n) | K::IntVar(n) | K::FloatVar(n) | K::ConstVar(n) => TyKind::Var(n),
        _ => TyKind::Other,
    }
}

#[inline(never)]
fn dyn_kind(ts: &Terms, kids: &[Ty]) -> TyKind {
    match kids[1..].iter().find_map(|&p| {
        if let K::DynTrait(d, _) = ts.k(p) {
            Some((d, p))
        } else {
            None
        }
    }) {
        Some((d, p)) => TyKind::Dyn(Some(TraitId(d.0)), Tys { at: p.0, len: ts.kids(p).len() as u32, skip: 0 }),
        None => TyKind::Dyn(None, Tys::NONE),
    }
}

/// A number as the length of an array.
pub fn length(world: &World, n: u64) -> Ty {
    match world.lengths.get(n as usize) {
        Some(ty) => *ty,
        None => world
            .g
            .mk(K::Value(world.g.text(&format!("{n:x}/8"))), &[world.plain_int(IntTy::Usize)]),
    }
}
pub fn length_of(world: &World, ty: Ty) -> Option<u64> {
    if ty.is_local() {
        return None;
    }
    if let Some(n) = world.lengths.iter().position(|t| *t == ty) {
        return Some(n as u64);
    }
    let K::Value(text) = world.g.node(ty).k else {
        return None;
    };
    let texts = world.g.texts.lock().expect("no thread died with it");
    u64::from_str_radix(texts.1[text as usize].split('/').next()?, 16).ok()
}

/// The types that a body has beyond those that are known to all: none but variables that nothing told.
pub type OwnTypes = ();
