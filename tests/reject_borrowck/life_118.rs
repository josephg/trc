// E0521
#![allow(warnings)]
fn g<F: FnMut(&u8)>(f: F) {}
fn f() { let mut o: Vec<&u8> = vec![]; g(|x| o.push(x)); } //~ ERROR
fn main() {}
