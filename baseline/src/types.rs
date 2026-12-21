//! Interned types.
use crate::util::FxMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum IntTy {
    I8, I16, I32, I64, Isize, U8, U16, U32, U64, Usize,
}
pub const INT_TYS: [IntTy; 10] = {
    use IntTy::*;
    [I8, I16, I32, I64, Isize, U8, U16, U32, U64, Usize]
};
impl IntTy {
    pub fn name(self) -> &'static str {
        ["i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32", "u64", "usize"][self as usize]
    }
    pub fn from_name(s: &str) -> Option<IntTy> {
        INT_TYS.into_iter().find(|t| t.name() == s)
    }
    pub fn signed(self) -> bool {
        (self as u8) < IntTy::U8 as u8
    }
    pub fn size(self) -> u32 {
        [1, 2, 4, 8, 8][self as usize % 5]
    }
    pub fn scalar(self) -> Scalar {
        Scalar { size: self.size() as u8, signed: self.signed() }
    }
    pub fn min(self) -> i128 {
        if self.signed() { -1 << (self.size() * 8 - 1) } else { 0 }
    }
    pub fn max(self) -> i128 {
        (1i128 << (self.size() * 8 - self.signed() as u32)) - 1
    }
}

/// The machine representation of a value that fits a register.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Scalar {
    pub size: u8,
    pub signed: bool,
}
impl Scalar {
    pub const BOOL: Scalar = Scalar { size: 1, signed: false };
    pub const CHAR: Scalar = Scalar { size: 4, signed: false };
    pub const PTR: Scalar = Scalar { size: 8, signed: false };
    pub fn bits(self) -> u32 {
        self.size as u32 * 8
    }
    /// Truncates to this width, then sign- or zero-extends to 64 bits: how registers hold the value.
    pub fn normalize(self, v: i64) -> i64 {
        let s = 64 - self.bits();
        if self.signed { v << s >> s } else { ((v as u64) << s >> s) as i64 }
    }
}

/// A type: an index into `Types`, or an inference variable of the body being checked.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Ty(pub u32);

const VAR: u32 = 1 << 31;
impl Ty {
    pub const BOOL: Ty = Ty(10);
    pub const CHAR: Ty = Ty(11);
    pub const STR: Ty = Ty(12);
    pub const NEVER: Ty = Ty(13);
    pub const UNIT: Ty = Ty(14);
    pub const fn int(i: IntTy) -> Ty {
        Ty(i as u32)
    }
    pub const USIZE: Ty = Ty::int(IntTy::Usize);
    pub const U8: Ty = Ty::int(IntTy::U8);
    pub fn var(n: usize) -> Ty {
        Ty(VAR | n as u32)
    }
    pub fn as_var(self) -> Option<usize> {
        (self.0 & VAR != 0).then_some((self.0 & !VAR) as usize)
    }
    pub fn as_int(self) -> Option<IntTy> {
        INT_TYS.get(self.0 as usize).copied()
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TyKind {
    Int(IntTy),
    Bool,
    Char,
    Str,
    Never,
    Tuple(Rc<[Ty]>),
    Array(Ty, u64),
    Slice(Ty),
    /// The flag is `mut`.
    Ref(Ty, bool),
    Ptr(Ty, bool),
    Adt(u32),
}

pub struct Types {
    kinds: Vec<TyKind>,
    /// Does the type mention inference variables?
    has_var: Vec<bool>,
    map: FxMap<TyKind, Ty>,
}
impl Types {
    pub fn new() -> Types {
        let mut t = Types { kinds: Vec::new(), has_var: Vec::new(), map: FxMap::default() };
        for i in INT_TYS {
            t.mk(TyKind::Int(i));
        }
        for k in [TyKind::Bool, TyKind::Char, TyKind::Str, TyKind::Never, TyKind::Tuple(Rc::new([]))] {
            t.mk(k);
        }
        t
    }
    pub fn mk(&mut self, kind: TyKind) -> Ty {
        if let Some(&t) = self.map.get(&kind) {
            return t;
        }
        let has_var = match &kind {
            TyKind::Tuple(ts) => ts.iter().any(|&t| self.has_var(t)),
            TyKind::Array(t, _) | TyKind::Slice(t) | TyKind::Ref(t, _) | TyKind::Ptr(t, _) => self.has_var(*t),
            _ => false,
        };
        let t = Ty(self.kinds.len() as u32);
        self.kinds.push(kind.clone());
        self.has_var.push(has_var);
        self.map.insert(kind, t);
        t
    }
    /// Must not be called on a variable.
    pub fn kind(&self, t: Ty) -> &TyKind {
        &self.kinds[t.0 as usize]
    }
    pub fn has_var(&self, t: Ty) -> bool {
        t.as_var().is_some() || self.has_var[t.0 as usize]
    }
    pub fn mk_ref(&mut self, t: Ty, mutable: bool) -> Ty {
        self.mk(TyKind::Ref(t, mutable))
    }
    pub fn is_unsized(&self, t: Ty) -> bool {
        t.as_var().is_none() && matches!(self.kind(t), TyKind::Slice(_) | TyKind::Str)
    }
    /// The pointee of a reference or raw pointer.
    pub fn pointee(&self, t: Ty) -> Ty {
        match self.kind(t) {
            TyKind::Ref(t, _) | TyKind::Ptr(t, _) => *t,
            k => unreachable!("pointee of {k:?}"),
        }
    }
}
