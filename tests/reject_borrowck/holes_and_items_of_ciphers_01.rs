// lifetime
use std::pin::Pin; #[derive(Clone)] pub struct Fc<'a>(&'a [u8]); pub fn pa<'a>(d: &'a [u8]) -> Result<Fc<'a>, u8> { Ok(Fc(d)) }  pub struct Ga<T, N>(Vec<T>, N); pub trait Al<T> {} pub type Bk<B> = Ga<u8, <B as Bc>::Bs>; pub type Pb<B> = Ga<Bk<B>, <B as Bc>::Pk>; pub trait Bc { type Bs: Al<u8>; type Pk: Al<Bk<Self>>; fn e(&self, b: &mut Bk<Self>); fn es(&self, b: &mut Pb<Self>) {} } pub trait Bm { type Bs: Al<u8>; fn e(&mut self, b: &mut Ga<u8, Self::Bs>); } impl<A: Bc> Bm for A { type Bs = A::Bs; fn e(&mut self, b: &mut Ga<u8, Self::Bs>) { <Self as Bc>::e(self, b); } }
fn a3<'a>(d: &'a Vec<u8>) -> Option<Fc<'static>> { std::convert::identity::<Option<_>>(pa(d).ok()) } //~ ERROR
fn main() {}
