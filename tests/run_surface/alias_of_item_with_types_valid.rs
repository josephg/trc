
 use std::marker::PhantomData as Ph; #[derive(Clone, Copy)] pub struct Di<'n>(usize, Ph<fn(&'n ()) -> &'n ()>); #[derive(Clone, Copy)] pub struct Ib<'n, I = usize>(I, Ph<fn(&'n ()) -> &'n ()>); pub trait Sh { type Ix<I: Copy>: Copy; type Mx<I: Copy>: Copy; fn zero(&self) -> Self::Ix<usize>; } impl Sh for usize { type Ix<I: Copy> = I; type Mx<I: Copy> = I; fn zero(&self) -> usize { 0 } } impl<'n> Sh for Di<'n> { type Ix<I: Copy> = Ib<'n, I>; type Mx<I: Copy> = (Ib<'n>, I); fn zero(&self) -> Ib<'n> { Ib(0, Ph) } } pub type Idx<D, I = usize> = <D as Sh>::Ix<I>; pub struct Col<'a, T, R>(&'a T, R); pub trait Ci<R> { type To; fn get(this: Self, r: R) -> Self::To; }
 macro_rules! im { ($R:ty $(, $tt:tt)?) => { impl<'a $(, $tt)?, T> Ci<Idx<$R>> for Col<'a, T, $R> { type To = &'a T; fn get(this: Self, r: Idx<$R>) -> &'a T { let _ = r; this.0 } } } } impl<'a, T, R: Sh> Col<'a, T, R> { fn at(&self, i: R::Ix<usize>) -> &'a T { let _ = i; self.0 } fn first(&self) -> Idx<R> { self.1.zero() } } im!(usize); im!(Di<'n>, 'n);
impl<'n> Di<'n> { fn x(self, i: Idx<Self>) -> Ib<'n> { i } } fn j() {}
fn a() {}
fn b<'a, 'n>(c: Col<'a, u8, Di<'n>>, i: Idx<Di<'n>>) -> &'a u8 { c.at(i) }
fn d<'n>(c: Col<'_, u8, Di<'n>>) -> Idx<Di<'n>> { c.first() }
fn f<'a, 'n>(c: Col<'a, u8, Di<'n>>, i: Idx<Di<'n>, u8>) -> Ib<'n, u8> { let _ = c; i }
fn h<'a, D: Sh>(c: Col<'a, u8, D>, i: Idx<D>) -> &'a u8 { c.at(i) }
fn i<'a, R: Sh<Ix<usize> = Ib<'a>>>(c: Col<'a, u8, R>) -> Ib<'a> { c.first() }
fn k<'a, 'n>(c: Col<'a, u8, Di<'n>>, i: Ib<'n>) -> &'a u8 { Ci::get(c, i) }
fn m<'n, D: Sh<Mx<usize> = (Ib<'n>, usize)>>(i: D::Mx<usize>) -> Ib<'n> { i.0 }
fn main() {}
