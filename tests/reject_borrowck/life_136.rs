// lifetimes
#![allow(warnings)]
fn o<'a, F: FnMut() -> &'a mut u8>(mut f: F) -> &'a mut u8 { f() }
fn f(x: &mut u8) -> &mut u8 { o(|| &mut *x) } //~ ERROR
fn main() {}
