// Borrowed constants of generic types with bounds, whose arguments are found from the values.
#![allow(warnings)]
trait Tr { fn n(&self) -> i32 { 1 } } impl<const N: usize> Tr for [i32; N] { fn n(&self) -> i32 { self[0] } } impl Tr for i32 {} impl Tr for u8 { fn n(&self) -> i32 { 8 } }
#[derive(Clone, Copy)] struct Keep<T: Tr>(T); struct Two<A: Tr, B: Tr + Copy> { a: A, b: B } impl<T: Tr> Keep<T> { fn g(&self) -> i32 { self.0.n() } } impl<A: Tr, B: Tr + Copy> Two<A, B> { fn g(&self) -> i32 { self.a.n() + self.b.n() } }
#[derive(Clone, Copy)] enum Op<T: Tr> { S(T), N } impl<T: Tr> Op<T> { fn g(&self) -> i32 { match self { Op::S(x) => x.n(), _ => 0 } } }
type A<T> = Keep<T>;
fn k8() -> &'static Keep<u8> { &Keep(4) } fn kk() -> &'static u8 { &Two::<_, u8> { a: 1, b: 3 }.b }
fn main() {
    assert!(Keep([5, 2]).g() == 5); assert!(Keep::<_>([5, 2]).g() == 5); assert!(Keep::<u8>(1).g() == 8); assert!(A::<_> { 0: [6] }.g() == 6); assert!(Two { a: [3, 1], b: 2u8 }.g() == 11);
    assert!(Two::<_, u8> { a: [3, 1], b: 2 }.g() == 11); assert!(Op::S([7]).g() == 7); assert!(Op::<_>::S([7]).g() == 7); assert!(Op::S::<_>(2u8).g() == 8); assert!(Op::N::<u8>.g() == 0);
    assert!((&Keep(Keep([9]).0[0])).g() == 1); assert!(k8().g() == 8 && *kk() == 3); let ref x = Keep::<_>([1, 2]); assert!(x.g() == 1);
}
