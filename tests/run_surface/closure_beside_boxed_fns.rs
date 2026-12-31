// The type of a closure whose own arguments hold `dyn FnOnce(mut T)`, within that of an iterator with the same: bevy.
use std::marker::PhantomData;
pub trait QD: 'static { fn n() -> u8; } impl<T: 'static> QD for &'static mut T { fn n() -> u8 { 1 } } impl<T: 'static> QD for &'static T { fn n() -> u8 { 2 } }
pub struct QB<'w, D: QD, F = ()>(u8, PhantomData<(&'w u8, D, F)>); pub struct QS<D: QD, F = ()>(u8, PhantomData<(D, F)>); pub struct Query<'w, 's, D: QD, F = ()>(&'s QS<D, F>, PhantomData<&'w u8>);
pub trait Param { type State; } impl<'w, 's, D: QD, F: 'static> Param for Query<'w, 's, D, F> { type State = QS<D, F>; } impl<T: Param> Param for Vec<T> { type State = Vec<T::State>; }
macro_rules! t { ($($P:ident $B:ident)*) => { impl<$($P: Param),*> Param for ($($P,)*) { type State = ($($P::State,)*); }
  impl<$($P: Param, $B: Bld<$P>),*> Bld<($($P,)*)> for ($($B,)*) { #[allow(non_snake_case)] fn build(self, w: &mut u8) -> <($($P,)*) as Param>::State { let ($($B,)*) = self; ($($B.build(w),)*) } } } }
pub trait Bld<P: Param>: Sized { fn build(self, w: &mut u8) -> P::State; } t!(P1 B1);
pub struct PB<T>(T);
impl<T> PB<T> { pub fn new<D: QD, F>(f: T) -> Self where T: FnOnce(&mut QB<D, F>) { PB(f) } }
impl<'f, D: QD, F> PB<Box<dyn FnOnce(&mut QB<D, F>) + 'f>> { pub fn new_box(f: impl FnOnce(&mut QB<D, F>) + 'f) -> Self { PB(Box::new(f)) } }
impl<'w, 's, D: QD, F: 'static, T: FnOnce(&mut QB<D, F>)> Bld<Query<'w, 's, D, F>> for PB<T> { fn build(self, w: &mut u8) -> QS<D, F> { let mut b = QB(*w, PhantomData); (self.0)(&mut b); QS(b.0 + D::n(), PhantomData) } }
impl<P: Param, B: Bld<P>> Bld<Vec<P>> for Vec<B> { fn build(self, w: &mut u8) -> <Vec<P> as Param>::State { self.into_iter().map(|b| b.build(w)).collect() } }
fn st<P: Param>(b: impl Bld<P>, w: &mut u8) -> P::State { b.build(w) }
struct A;
fn main() { let mut w = 3; let v = st::<Vec<Query<&'static mut A>>>(vec![PB::new_box(|b| b.0 += 1), PB::new_box(|b| { b.0 += 2; })], &mut w); println!("{:?}", v.iter().map(|q| q.0).collect::<Vec<_>>());
  let v = st::<(Vec<Query<&'static A>>,)>((vec![PB::new_box(|b| b.0 += 1)],), &mut w); println!("{}", v.0[0].0); }
