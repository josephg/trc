#![feature(unboxed_closures, fn_traits)]
fn g(f: &dyn Fn<&u8, Output = ()>) { f.call(&1); }
fn main() {}
