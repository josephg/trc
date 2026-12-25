// lifetimes
#![allow(warnings)]
fn t(x:
impl FnOnce(&u32)) {}
fn f() { let g = |_| (); t(g); } //~ ERROR
fn main() {}
