use std::fmt; pub trait Cd<C, L: ?Sized, R: ?Sized> { fn f(&self, l: &L, r: &R) -> u8; } pub type Pd = unsafe fn(*const ()) -> &'static dyn Cd<*const (), dyn fmt::Debug, dyn fmt::Debug>; pub type Pb = unsafe fn(*const ()) -> &'static dyn fmt::Debug; pub struct Ce<O, L>(pub O, pub L); pub trait Rc { type Vt: 'static; type L; fn ev(v: &Self::Vt, l: &Self::L) -> u8; } pub struct Ms<'a, S: Rc + ?Sized> { pub vt: &'static S::Vt, pub l: &'a S::L }
pub struct Rf<'a, T: ?Sized + 'a>(pub &'a T); pub struct Ow<A, T: ?Sized>(pub A, pub Box<T>);
fn b() {} impl Rc for u8 { type Vt = Pd; type L = *const (); fn ev(v: &Self::Vt, l: &Self::L) -> u8 { let _ = unsafe { v(*l) }; 1 } }
fn main() {}
