// lifetimes
#![allow(warnings)]
fn o<T, F: FnOnce() -> T>(f: F) -> T { f() }
fn f(x: &mut u8) -> &mut u8 { let c = || &mut *x; o(c) } //~ ERROR
fn main() {}
