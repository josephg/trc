// A type of a parameter that is `Copy` by a `where` clause.
use std::ops::Sub;
#[derive(Clone, Copy)] struct U<A>(A, i32); struct B1; impl<A> Sub<B1> for U<A> { type Output = i32; fn sub(self, _: B1) -> i32 { self.1 - 1 } }
trait G<I> { fn g(&self, i: &I) -> i32; } impl<A> G<U<A>> for B1 where U<A>: Copy + Sub<B1, Output = i32> { fn g(&self, i: &U<A>) -> i32 { *i - B1 } }
trait H { fn h(&self) -> i32; } impl<A> H for U<A> where U<A>: Copy, Option<U<A>>: Clone { fn h(&self) -> i32 { let a = *self; let b = a; let c = a; b.1 + c.1 } }
fn main() { let v = vec![3]; assert!(B1.g(&U(3u8, 4)) == 3 && U("a", 5).h() == 10 && v.len() == 1); }
