// lifetime
 use std::marker::PhantomData as Ph; pub struct Ib<'n, I = usize>(I, Ph<&'n ()>); pub struct Di<'n>(Ph<&'n ()>); pub trait Sh { type Ix<I>; type Iy; } impl<'n> Sh for Di<'n> { type Ix<I> = Ib<'n, I>; type Iy = Ib<'n>; } pub type Idx<D, I = usize> = <D as Sh>::Ix<I>; pub type Idy<D> = <D as Sh>::Iy; pub trait Ci<R> { fn ge(r: R) {} } pub struct Co<'a, T, R>(&'a T, R); impl Sh for usize { type Ix<I> = I; type Iy = usize; }
fn g<'a, 'n, T>(r: Option<Idx<Di<'n>, T>>) -> Option<Ib<'a, T>> { r } //~ ERROR
fn main() {}
