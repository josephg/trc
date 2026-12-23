#![feature(unboxed_closures)]
struct S; impl S { extern "rust-call" fn b(&self) {} }
fn main() {}
