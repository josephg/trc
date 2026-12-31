// Parameters, associated types and arguments behind variants that are as they must be.
#![allow(warnings)]
use std::ops::*;
trait A { type X; fn a(&self) -> Self::X; } trait B: A { fn b(&self) -> Self::X; } trait C: A + B { }
fn f<T: A + B + C>(t: T) -> T::X { let x: T::X = t.a(); x }
fn g<T: Iterator + DoubleEndedIterator + ExactSizeIterator>(t: T) -> Option<T::Item> { let mut t = t; let x: Option<T::Item> = t.next(); x }
struct S; impl S { const N: usize = 3; fn m() -> [u8; Self::N] { [0; Self::N] } }
struct G<T>(T); impl<T> G<T> { const N: usize = 3; fn m() { let x = [0; 3]; } }
trait D { const N: usize; fn m(&self); } 
fn h(x: &dyn Add<u8, Output = u8>) {} 
enum E<T> { V(T), W { x: T }, U }
type L<T> = E<T>;
fn k() { let a = E::V::<u8>(1); let b = E::<u8>::V(1); let c = L::<u8>::V(1); let d = E::U::<u8>; let e = E::W::<u8> { x: 1 }; let f = None::<u8>; let z = L::W { x: 1u8 }; }
fn n<const N: usize>(x: usize) -> bool { const M: usize = 4; match x { M => true, _ => x == N } }
struct Q<T> { a: T, b: u8 } impl<T> Q<T> { fn q(self) -> Self { Self { b: 1, ..self } } fn r<U>(u: U, t: T) {} }
impl<T: Default> Q<T> { fn new() -> Self { Q { a: T::default(), b: 0 } } }
struct W1<T>(T); impl<T> W1<T> { fn n(t: T) -> Self { Self(t) } }
trait Sh<T> { fn s<U>(&self, t: T, u: U); fn i() { fn inner<T>(t: T) {} struct In<T>(T); } }
impl<T> Sh<T> for u8 { fn s<U>(&self, t: T, u: U) {} }
trait Foo2 { type Bar where Self: Sized; } fn foo2(_: &dyn Foo2) {}
fn main() {}
