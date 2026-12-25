// E0506
#![allow(warnings)]
fn f18() { struct D<'a>(&'a i32); impl Drop for D<'_> { fn drop(&mut self) {} } let mut x = 1; let d = D(&x); x = 2; } //~ ERROR
fn main() {}
