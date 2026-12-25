// lifetimes
#![allow(warnings)]
fn t(x:
impl FnOnce(&u32, &u32, u32)) {}
fn f() { let g = |_, y: &u32, z| (); t(g); } //~ ERROR
fn main() {}
