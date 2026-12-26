// E0515
use std::ops::{Deref, Index}; pub struct In(pub u8); pub struct Mo { pub a: Vec<In>, pub b: Vec<In>, pub c: Option<In> }
pub struct Na(pub Vec<u64>); pub trait Wf<T> { fn wf(x: T) -> Self; } pub trait Cf<T> { fn cf(x: &T) -> bool; } pub struct Nt; impl<'a> TryFrom<&'a Na> for u8 { type Error = Nt; fn try_from(x: &'a Na) -> Result<u8, Nt> { Ok(x.0[0] as u8) } } impl<'a> Wf<&'a Na> for u8 { fn wf(x: &'a Na) -> u8 { x.0[0] as u8 } } impl Cf<u64> for u8 { fn cf(x: &u64) -> bool { *x < 256 } }
pub fn asl<T: for<'a> TryFrom<&'a Na> + Cf<u64> + for<'a> Wf<&'a Na>>(x: &Na, b: u64) -> Vec<T> where u64: TryFrom<T> { let _ = T::cf(&b); vec![T::wf(x)] }
pub trait Cs: 'static { fn eq(a: &str, b: &str) -> bool; } pub struct Se; impl Cs for Se { fn eq(a: &str, b: &str) -> bool { a == b } } pub struct Rc0(pub u8); pub struct Cr<S: Cs>(pub Rc0, pub std::marker::PhantomData<S>); impl<S: Cs> Cr<S> { const fn fr(r: &Rc0) -> &Self { unsafe { &*(r as *const Rc0 as *const Self) } } } pub trait Wr { type W<S: Cs>; fn cs(self) -> Self::W<Se>; }
pub type Bh<C> = fn(&mut Lx<C>) -> u8; pub trait Lc: Default { type Bs: Index<usize, Output = Bh<Self>>; fn bs(&self) -> &Self::Bs; } pub struct Lx<C: Lc> { pub c: C, pub i: usize }
pub trait Lo<'s>: Sized { type Er: Default + 's; type Ex; } pub struct Lr<'s, T: Lo<'s>> { pub s: &'s str, pub e: T::Ex } impl<'s, T: Lo<'s>> Lr<'s, T> { pub fn sl(&self) -> &'s str { self.s } } #[derive(Default)] pub enum Le<'s> { U(&'s str), #[default] O } pub struct Tk<'a>(&'a [u8]); impl<'a, 's> Lo<'s> for Tk<'a> { type Er = Le<'s>; type Ex = &'a Vec<u8>; }
pub trait Ms<'a, A: 'a, D> { type Output; fn mv(&self, v: (&'a mut [A], D)) -> Self::Output; } pub struct Ab<A, D>(pub Vec<A>, pub D); pub trait Df { type F<'a> where Self: 'a; type E; fn af(&self) -> Result<Option<Self::F<'_>>, Self::E>; }
fn g() {} impl<'a> Wr for &'a Rc0 { type W<S: Cs> = &'a Cr<S>; #[inline] fn cs(self) -> Self::W<Se> { let x = Rc0(1); Cr::<Se>::fr(&x) } } //~ ERROR
fn main() {}
