// lifetime
#![allow(warnings)]
fn e6(mut v: Vec<u8>) { let mut c = || v.iter_mut(); } //~ ERROR
fn main() {}
