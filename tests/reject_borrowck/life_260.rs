// E0308
#![allow(warnings)]
fn f() { let g = |x| (); let h: fn(&u8) = g; h(&1); } //~ ERROR
fn main() {}
