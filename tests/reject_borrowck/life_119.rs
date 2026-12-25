// E0521
#![allow(warnings)]
fn g<F: FnMut(&u8)>(f: F) {}
fn f() { let mut o: Option<&u8> = None; g(|x| o = Some(x)); } //~ ERROR
fn main() {}
