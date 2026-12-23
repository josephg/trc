#![feature(fn_traits, unboxed_closures)] struct A; impl FnOnce<()> for A { type Output = u8; extern "rust-call" fn call_once(self, _: ()) -> u8 { 1 } } fn main() { A(); }
