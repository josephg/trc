// E0506
#![allow(warnings)]
fn f21() { struct D<'a>(&'a i32); impl Drop for D<'_> { fn drop(&mut self) {} } let mut x = 1; let mut v = vec![D(&x)]; v.clear(); x = 2; } //~ ERROR
fn main() {}
