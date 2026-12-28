//! Types, each once. A type is counted by those who hold it; types cannot form rings, so counts are exact.
use super::{model::*, syntax::*};
use derust_facts::{holds, holds_nothing, Holds, Number, Slots};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Ty(Number);
impl<T: From<Ty>> Holds<T> for Ty {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        found((*self).into())
    }
}
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TyKind {
    Adt(Def, Box<[Ty]>),
    Prim(Sym),
    Param(u32),
    Ref(bool, Ty),
    Ptr(bool, Ty),
    Tuple(Box<[Ty]>),
    Slice(Ty),
    Array(Ty, ConstVal),
    Fn(Box<[Ty]>),
    Dyn(Box<[Def]>),
    Impl(Box<[Def]>),

    /// an associated type, not looked up further
    Proj(Ty, Sym),
    Lit(Sym),
    Never,
    Infer,
    Opaque,
    Bad,
}
holds! { impl Holds<Ty> for enum TyKind {
    Adt(def, args), Prim(sym), Param(number), Ref(is_mut, to), Ptr(is_mut, to), Tuple(parts), Slice(of), Array(of, len),
    Fn(parts), Dyn(traits), Impl(traits), Proj(of, name), Lit(sym), Never, Infer, Opaque, Bad,
} }
holds_nothing!(ConstVal, Def, ItemId, Sym, Ns, Cand);
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ConstVal {
    Int(i128),
    Opaque,
    Bad,
}
impl TyKind {
    pub fn parts(&self) -> &[Ty] {
        match self {
            TyKind::Adt(_, a) | TyKind::Tuple(a) | TyKind::Fn(a) => a,
            TyKind::Ref(_, t) | TyKind::Ptr(_, t) | TyKind::Slice(t) | TyKind::Array(t, _) | TyKind::Proj(t, _) => {
                std::slice::from_ref(t)
            }
            _ => &[],
        }
    }
    pub fn map(&self, mut f: impl FnMut(Ty) -> Ty) -> TyKind {
        match self {
            TyKind::Adt(d, a) => TyKind::Adt(*d, a.iter().map(|t| f(*t)).collect()),
            TyKind::Tuple(a) => TyKind::Tuple(a.iter().map(|t| f(*t)).collect()),
            TyKind::Fn(a) => TyKind::Fn(a.iter().map(|t| f(*t)).collect()),
            TyKind::Ref(m, t) => TyKind::Ref(*m, f(*t)),
            TyKind::Ptr(m, t) => TyKind::Ptr(*m, f(*t)),
            TyKind::Slice(t) => TyKind::Slice(f(*t)),
            TyKind::Array(t, n) => TyKind::Array(f(*t), *n),
            TyKind::Proj(t, s) => TyKind::Proj(f(*t), *s),
            k => k.clone(),
        }
    }
    /// Which box of implementations it looks in. `None`: a parameter; an implementation for one is for all types.
    pub fn head(&self) -> Option<Head32> {
        Some(Head32(
            match self {
                TyKind::Param(_) => return None,
                TyKind::Adt(d, _) => fx((1, d)),
                TyKind::Prim(s) => fx((2, s)),
                TyKind::Ref(m, _) => fx((3, m)),
                TyKind::Ptr(m, _) => fx((4, m)),
                TyKind::Tuple(a) => fx((5, a.len())),
                k => fx((6, std::mem::discriminant(k))),
            } as u32
                | 1,
        ))
    }
}
pub const BLANKET: Head32 = Head32(0);

struct Slot {
    kind: TyKind,
    uses: u32,
    deep: u32,
}
#[derive(Default)]
pub struct Types {
    slots: Slots<Slot>,
    shards: [Mutex<Map<TyKind, Ty>>; 32],
}
impl Types {
    /// The type, and whether it is new.
    pub fn intern(&self, k: TyKind) -> (Ty, bool) {
        let mut m = self.shards[(fx(&k) >> 59) as usize].lock().unwrap();
        if let Some(t) = m.get(&k) {
            return (*t, false);
        }
        let deep = 1 + k.parts().iter().map(|t| self.deep(*t)).max().unwrap_or(0);
        let t = Ty(self.slots.add(Slot { kind: k.clone(), uses: 0, deep }));
        m.insert(k, t);
        (t, true)
    }
    pub fn kind(&self, t: Ty) -> &TyKind {
        &self.slots.get(t.0).expect("a type that was given up").kind
    }
    pub fn deep(&self, t: Ty) -> u32 {
        self.slots.get(t.0).unwrap().deep
    }
    pub fn live(&self) -> usize {
        self.slots.len()
    }
    pub fn iter(&self) -> impl Iterator<Item = (Ty, &TyKind, u32)> {
        self.slots.iter().map(|(i, s)| (Ty(i), &s.kind, s.uses))
    }

    /// A new type holds its parts, once it is itself known to the counts.
    pub fn born(&mut self, t: Ty) {
        let mut parts = vec![];
        self.kind(t).each_held(&mut |part| parts.push(part));
        parts.into_iter().for_each(|part| self.hold(part));
    }
    pub fn hold(&mut self, t: Ty) {
        self.slots.get_mut(t.0).unwrap().uses += 1
    }
    pub fn release(&mut self, t: Ty) {
        let s = self.slots.get_mut(t.0).unwrap();
        s.uses -= 1;
        self.sweep(t)
    }
    pub fn sweep(&mut self, t: Ty) {
        if self.slots.get(t.0).is_none_or(|s| s.uses > 0) {
            return;
        }
        let s = self.slots.take(t.0).unwrap();
        self.shards[(fx(&s.kind) >> 59) as usize].get_mut().unwrap().remove(&s.kind);
        s.kind.each_held(&mut |part| self.release(part));
    }
}
