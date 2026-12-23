// `where` at associated types and at fns of traits, `Self: Sized` too: the impl may say it again, and types without a size need no such item.
trait T { type A where Self: Sized; type B: Copy where Self: Copy; fn make() -> Self where Self: Sized; fn f(&self) -> u8 { 1 } fn g(&self) -> u8 where Self: Sized { self.f() + 1 } }
impl T for u8 { type A = u16; type B = u8 where u8: Copy; fn make() -> u8 { 7 } fn f(&self) -> u8 { *self } }
struct Q { a: u8, b: [u8] }
struct W<X: ?Sized>(u8, X);
trait U { type A where Self: Sized; fn f(&self) -> u8; fn g(&self) -> Self::A where Self: Sized; }
impl<X: ?Sized> U for W<X> { type A = u8 where Self: Sized; fn f(&self) -> u8 { self.0 } fn g(&self) -> u8 where Self: Sized { self.0 + 1 } }
trait O { type A where Self: Sized; fn n(&self) -> usize; }
impl O for str { fn n(&self) -> usize { self.len() } }
impl O for [u8] { fn n(&self) -> usize { self.len() + 10 } }
impl O for Q { fn n(&self) -> usize { self.b.len() + self.a as usize } }
impl O for u8 { type A = u32; fn n(&self) -> usize { std::mem::size_of::<Self::A>() } }
trait C { type A where Self: Copy; }
impl<X> C for X { type A = X where X: Copy; }
fn c<Y: C<A = Y> + Copy>(y: Y::A) -> Y { y }
trait G { type A<V: Copy> where Self: Clone; }
impl G for u8 { type A<V: Copy> = (V, V); }
fn h<X: G + Clone, V: Copy>(_: &X, a: X::A<V>) -> X::A<V> { a }
fn w<X: T<A = u16>>(x: X) -> (u16, u8) { let a: X::A = x.g() as u16; (a, X::make().f()) }
fn r<X: O + ?Sized>(x: &X) -> usize { x.n() }
fn main() {
    assert!(w(3u8) == (4, 7) && c::<u8>(5) == 5 && h::<u8, _>(&1, ('a', 'b')) == ('a', 'b'));
    let v: &W<[u8]> = &W(3, [1, 2]); assert!(v.f() == 3 && W(5, 'x').g() == 6 && v.1.len() == 2);
    assert!(r("abc") == 3 && r(&[1u8, 2][..]) == 12 && r(&1u8) == 4 && "x".n() == 1);
}
