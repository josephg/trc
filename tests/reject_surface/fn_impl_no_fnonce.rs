#![feature(unboxed_closures, fn_traits)]
struct S; impl FnMut<(u8,)> for S { extern "rust-call" fn call_mut(&mut self, a: (u8,)) -> u8 { a.0 } }
fn main() {}
