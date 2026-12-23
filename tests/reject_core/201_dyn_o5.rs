// E0658
fn num(n: usize) { let _ = n; }
use std::ops::Deref; struct S; struct P<T>(T); impl<T> Deref for P<T> { type Target = T; fn deref(&self) -> &T { &self.0 } } impl S { fn f(self: P<Self>) {} } fn main() {}
