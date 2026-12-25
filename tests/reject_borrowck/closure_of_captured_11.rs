// lifetime
#![allow(warnings)]
fn f2(mut v: Vec<u8>) { let mut c = || async { v.push(1) }; let d = c(); } //~ ERROR
fn main() {}
