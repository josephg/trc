// E0597
#![allow(warnings)]
fn f19() { struct D<'a>(&'a i32); impl Drop for D<'_> { fn drop(&mut self) {} } let d; let x = 1; d = D(&x); } //~ ERROR
fn main() {}
