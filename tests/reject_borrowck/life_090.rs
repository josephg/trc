// E0521
#![allow(warnings)]
fn f() { let mut o: Option<&u8> = None; let c = |x: &u8| { o = Some(x); }; } //~ ERROR
fn main() {}
