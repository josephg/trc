// E0307
fn num(n: usize) { let _ = n; }
use std::pin::Pin; struct S; impl S { fn f(self: Pin<&mut u8>) {} } fn main() {}
