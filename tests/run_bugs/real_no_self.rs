use std::ops::{Deref, DerefMut};
struct In(i32); impl In { fn ptr(&mut self) -> i32 { self.0 += 1; self.0 } fn get(self) -> i32 { self.0 } }
struct B<T>(T); impl<T> B<T> { fn ptr(b: &mut Self) -> u8 { let _ = b; 7 } fn get(_: Self) -> u8 { 8 } }
impl<T> Deref for B<T> { type Target = T; fn deref(&self) -> &T { &self.0 } } impl<T> DerefMut for B<T> { fn deref_mut(&mut self) -> &mut T { &mut self.0 } }
trait Tr { fn t(x: &Self) -> i32; } impl Tr for B<In> { fn t(_: &Self) -> i32 { 1 } } trait T2 { fn t(&self) -> i32; } impl T2 for In { fn t(&self) -> i32 { 2 } }
fn main() { let mut b = B(In(1)); println!("{} {} {} {}", b.ptr(), B::ptr(&mut b), b.t(), B::get(b)); }
