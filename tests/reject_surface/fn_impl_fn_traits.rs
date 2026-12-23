#![feature(unboxed_closures)]
struct S; impl FnOnce<(u8,)> for S { type Output = u8; extern "rust-call" fn call_once(self, a: (u8,)) -> u8 { a.0 } } fn main() {}
