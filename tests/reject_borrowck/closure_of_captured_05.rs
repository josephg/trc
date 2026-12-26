// lifetime
#![allow(warnings)]
fn e5(mut v: Vec<u8>) { let mut c = || &mut v; } //~ ERROR
fn main() {}
