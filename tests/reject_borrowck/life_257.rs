// lifetimes
#![allow(warnings)]
fn t(x:
impl FnOnce(&u32, &u32, u32)) {}
fn f() { let g = |x, y: _, z: u32| (); t(g); } //~ ERROR
fn main() {}
