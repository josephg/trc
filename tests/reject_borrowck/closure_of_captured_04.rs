// lifetime
#![allow(warnings)]
fn e4(mut v: Vec<u8>) { let mut c = || || v.push(1); } //~ ERROR
fn main() {}
