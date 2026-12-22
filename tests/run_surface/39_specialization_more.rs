#![feature(specialization)]
#![allow(incomplete_features)]
use std::fmt::Debug;
// Three levels, own type parameters of fns, consts through types, opaque results, closures, items that are only provided.
trait Buf<A> { type S; const Z: usize; fn mk<B: Copy>(&self, a: A, b: B) -> (A, B, u8); fn it(&self) -> usize { Self::Z + std::mem::size_of::<Self::S>() } }
struct P<T, U>(T, U);
impl<T, U, A> Buf<A> for P<T, U> { default type S = [u8; 7]; default const Z: usize = 100; default fn mk<B: Copy>(&self, a: A, b: B) -> (A, B, u8) { (a, b, 1) } }
impl<T: Copy, U, A> Buf<A> for P<T, U> { default type S = [u16; 7]; default fn mk<B: Copy>(&self, a: A, b: B) -> (A, B, u8) { let f = |x| (x, b, 2); f(a) } default const Z: usize = 100; }
impl<T: Copy, U: Copy, A> Buf<A> for P<T, U> { default const Z: usize = 200; default fn mk<B: Copy>(&self, a: A, b: B) -> (A, B, u8) { (a, b, 3) } }
impl<T: Copy, U: Copy> Buf<u8> for P<T, U> { const Z: usize = 300; default fn mk<B: Copy>(&self, a: u8, b: B) -> (u8, B, u8) { (a, b, 5) } }
impl Buf<u8> for P<u8, u8> { fn mk<B: Copy>(&self, a: u8, b: B) -> (u8, B, u8) { (a + 1, b, 4) } }
struct N;
impl N { default fn own(&self) -> u32 { 6 } }
fn g<T, U, A>(p: &P<T, U>, a: A) -> (u8, usize) { let r = p.mk(a, 'x'); (r.2, <P<T, U> as Buf<A>>::it(p)) }
trait IsDbg { fn is(&self) -> bool; } impl<T> IsDbg for T { default fn is(&self) -> bool { false } } impl<T: Debug> IsDbg for T { fn is(&self) -> bool { true } }
trait Fold { fn fo<F: FnMut(u32)>(self, f: F) -> u32; }
impl<I: Iterator<Item = u32>> Fold for I { default fn fo<F: FnMut(u32)>(self, mut f: F) -> u32 { let mut n = 0; for x in self { f(x); n += 1; } n } }
impl Fold for std::ops::RangeInclusive<u32> { fn fo<F: FnMut(u32)>(self, mut f: F) -> u32 { f(*self.start()); 1 } }
struct Dr<T>(T); trait Dro { fn d(&mut self) -> u32; } impl<T> Dro for Dr<T> { default fn d(&mut self) -> u32 { 1 } } impl<T: Copy> Dro for Dr<T> { fn d(&mut self) -> u32 { 2 } }
static mut Q: u32 = 0; impl<T> Drop for Dr<T> { fn drop(&mut self) { let n = self.d(); unsafe { Q = Q * 10 + n; } } }
fn main() {
    assert_eq!(N.own(), 6);
    assert_eq!(g(&P(N, N), 0u8), (1, 107)); assert_eq!(g(&P(1u8, N), 0u8), (2, 114)); assert_eq!(g(&P(1u8, 'c'), 0u16), (3, 214));
    assert_eq!(g(&P(1u8, 2u8), 0u8), (4, 314));     assert_eq!(g(&P(1u16, 'c'), 0u8), (5, 314)); 
    assert!(5u8.is() && !N.is() && "x".is());
    let mut s = 0; assert_eq!((1..4).fo(|x| s += x), 3); assert_eq!((5..=9).fo(|x| s += x), 1); assert_eq!(s, 11);
    { let _a = Dr(N); let _b = Dr(1u8); } assert!(unsafe { Q } == 21);
}
