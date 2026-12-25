// lifetimes
#![allow(warnings)]
fn t(x:
impl FnOnce((&u32, u8))) {}
fn f() { let g = |(a, b)| (); t(g); } //~ ERROR
fn main() {}
