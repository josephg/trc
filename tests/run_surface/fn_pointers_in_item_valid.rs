use std::fmt; pub trait Cd<C, L: ?Sized, R: ?Sized> { fn f(&self, l: &L, r: &R) -> u8; } pub type Pd = unsafe fn(*const ()) -> &'static dyn Cd<*const (), dyn fmt::Debug, dyn fmt::Debug>; pub type Pb = unsafe fn(*const ()) -> &'static dyn fmt::Debug; pub struct Ce<O, L>(pub O, pub L); pub trait Rc { type Vt: 'static; type L; fn ev(v: &Self::Vt, l: &Self::L) -> u8; } pub struct Ms<'a, S: Rc + ?Sized> { pub vt: &'static S::Vt, pub l: &'a S::L }
pub struct Rf<'a, T: ?Sized + 'a>(pub &'a T); pub struct Ow<A, T: ?Sized>(pub A, pub Box<T>);
fn a() {} impl Rc for u8 { type Vt = Ce<(Pd, u8), Pb>; type L = *const (); fn ev(v: &Self::Vt, l: &Self::L) -> u8 { let _ = unsafe { (v.1)(*l) }; v.0.1 } } fn aa(m: &Ms<'_, u8>) -> u8 { let d = unsafe { (m.vt.0.0)(*m.l) }; let e = unsafe { (m.vt.1)(*m.l) }; d.f(e, e) }
fn c(v: Pd, l: *const (), e: Pb) -> u8 { let d = unsafe { v(l) }; let e = unsafe { e(l) }; d.f(e, e) }
fn d(v: &Ce<(Pd, u8), Pb>, l: *const ()) -> &'static dyn fmt::Debug { let _ = unsafe { (v.0.0)(l) }; unsafe { (v.1)(l) } }
fn e<'a>(v: &'a dyn Cd<u8, dyn fmt::Debug, dyn fmt::Debug>, x: &'a u8) -> u8 { v.f(x, x) }
fn f<'a>(v: &'a dyn Cd<u8, dyn fmt::Debug + 'a, dyn fmt::Debug>, x: &'a u8) -> u8 { v.f(x, &1) }
fn g<'a>(x: &'a u8) -> Rf<'a, dyn fmt::Debug> { Rf(x) }
fn i<'a>(x: &'a u8) -> Ow<u8, dyn fmt::Debug + 'a> { Ow(1, Box::new(x)) }
fn j(x: u8) -> Ow<u8, dyn fmt::Debug> { Ow(1, Box::new(x)) }
fn k() {} impl Rc for u16 { type Vt = Ow<u8, dyn fmt::Debug>; type L = u8; fn ev(v: &Self::Vt, l: &Self::L) -> u8 { v.0 } } fn kk(m: &Ms<'_, u16>) -> &'static dyn fmt::Debug { &*m.vt.1 }
fn main() {}
