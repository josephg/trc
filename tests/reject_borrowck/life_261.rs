// lifetimes
#![allow(warnings)]
fn f() { let g = |x| (); let b: Box<dyn Fn(&u8)> = Box::new(g); b(&1); } //~ ERROR
fn main() {}
