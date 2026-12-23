// Traits of types without a size, and structs that lose the size of their end.
use std::marker::PhantomData;
trait A<T: ?Sized> { fn a(&self) -> u8 { 1 } } impl A<[u8]> for u8 {} impl A<str> for [u8] {}
trait B<T> where T: ?Sized { fn b(&self) -> u8 { 2 } } impl B<dyn Fn()> for u8 {}
trait C<'a, const N: usize, T: ?Sized + 'a, U = u8> { fn c(&self) -> u8 { 3 } } impl<'a> C<'a, 3, [u8]> for str {}
struct S<T: ?Sized, U> { p: PhantomData<U>, u: U, t: T } struct W<T: ?Sized>(u8, S<T, u16>);
fn main() {
    assert!(1u8.a() == 1 && B::b(&1u8) == 2 && "".c() == 3); let l: &[u8] = &[1]; assert!(A::<str>::a(l) == 1);
    let w: &W<[u8]> = &W(4, S { p: PhantomData, u: 5, t: [6u8, 7] }); assert!(w.1.t.len() == 2 && w.1.t[1] == 7 && w.1.u == 5 && w.0 == 4);
}
