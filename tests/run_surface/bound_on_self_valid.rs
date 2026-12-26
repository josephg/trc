use std::ops::Mul; use std::marker::PhantomData;
pub trait Ty { fn new() -> Self; type Of<'a> where Self: 'a; }
pub struct UInt<U, B>(PhantomData<(U, B)>); pub struct B0; pub struct B1; pub struct Term;
pub trait Unsigned: Copy { const N: usize; }
pub trait PrivatePow<Y, N> { type Output; fn private_pow(self, y: Y, n: N) -> Self::Output; }
pub type PrivatePowOut<A, Y, N> = <A as PrivatePow<Y, N>>::Output; pub type Prod<A, B> = <A as Mul<B>>::Output; pub type Square<A> = <A as Mul>::Output;
impl<Y: Unsigned, X: Unsigned> PrivatePow<Y, Term> for X { type Output = Y; fn private_pow(self, y: Y, _: Term) -> Y { y } }
impl<Y: Unsigned, U, B, X: Unsigned> PrivatePow<Y, UInt<UInt<U, B>, B0>> for X where X: Mul, Square<X>: PrivatePow<Y, UInt<U, B>> { type Output = PrivatePowOut<Square<X>, Y, UInt<U, B>>; fn private_pow(self, y: Y, n: UInt<UInt<U, B>, B0>) -> Self::Output { (self * self).private_pow(y, UInt(PhantomData)) } }
impl<Y: Unsigned, U, B, X: Unsigned> PrivatePow<Y, UInt<UInt<U, B>, B1>> for X where X: Mul + Mul<Y>, Square<X>: PrivatePow<Prod<X, Y>, UInt<U, B>> { type Output = PrivatePowOut<Square<X>, Prod<X, Y>, UInt<U, B>>; fn private_pow(self, y: Y, n: UInt<UInt<U, B>, B1>) -> Self::Output { (self * self).private_pow(self * y, UInt(PhantomData)) } }
pub trait Bits { type Store: Default + Copy; } pub struct Chunk<A, N: Bits>(Vec<A>, N::Store); pub type Size = UInt<UInt<UInt<Term, B1>, B0>, B0>;
impl Bits for Size { type Store = u32; } impl<A, N: Bits> Chunk<A, N> { pub fn new() -> Self { Chunk(vec![], N::Store::default()) } pub fn it(&self) -> Iter<'_, A, N> { Iter(&self.0, PhantomData) } }
pub struct Iter<'a, A, N>(&'a [A], PhantomData<N>); impl<'a, A, N> Iterator for Iter<'a, A, N> { type Item = &'a A; fn next(&mut self) -> Option<&'a A> { self.0.first() } }
pub trait Pow<E> { type Output; } impl<X: Unsigned, N: Unsigned> Pow<N> for X where X: PrivatePow<X, N> { type Output = PrivatePowOut<X, X, N>; }
impl Clone for Term { fn clone(&self) -> Self { Term } } impl Copy for Term {} impl Unsigned for Term { const N: usize = 0; } impl<U: Unsigned, B> Clone for UInt<U, B> { fn clone(&self) -> Self { UInt(PhantomData) } } impl<U: Unsigned, B> Copy for UInt<U, B> {} impl<U: Unsigned, B> Unsigned for UInt<U, B> { const N: usize = 1; }
impl Mul<UInt<Term, B1>> for UInt<Term, B1> { type Output = UInt<Term, B1>; fn mul(self, o: Self) -> Self { self } }
pub type U3 = UInt<UInt<Term, B1>, B1>; pub type Hw = <UInt<Term, B1> as Pow<U3>>::Output; pub struct No<A> { d: Ch<Vec<A>, Hw> } pub struct Ch<A, N>(Vec<A>, PhantomData<N>); impl<A, N> Ch<A, N> { pub fn new() -> Self { Ch(vec![], PhantomData) } pub fn g(&self) -> Option<&A> { self.0.first() } }
impl<Y: Unsigned, X: Unsigned + Mul<Y>> PrivatePow<Y, UInt<Term, B1>> for X { type Output = Prod<X, Y>; fn private_pow(self, y: Y, _: UInt<Term, B1>) -> Self::Output { self * y } }
fn a<A>() -> Chunk<A, Size> { Chunk::new() }
fn b<A>(c: &Chunk<A, Size>) -> Option<&A> { c.it().next() }
fn e<Y: Unsigned, X: Unsigned + PrivatePow<Y, Term, Output = Y>>(x: X, y: Y) -> Y { x.private_pow(y, Term) }
fn f<A>() -> No<A> { No { d: Ch::new() } }
fn g<A>(n: &No<A>) -> &A { &n.d.g().unwrap()[0] }
fn i<'a, A>(n: &'a Vec<No<&'a A>>) -> Option<&'a Ch<Vec<&'a A>, Hw>> { n.iter().map(|n| &n.d).next() }
fn j<A>(n: &No<A>) { std::mem::size_of::<Vec<Ch<A, Hw>>>(); Vec::<Ch<Vec<A>, Hw>>::new(); }
fn main() {}
