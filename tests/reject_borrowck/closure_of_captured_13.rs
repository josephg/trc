// E0502
#![allow(warnings)]
fn g3(mut v: Vec<u8>) { let c = || { let d = || v.len(); d() }; c(); v.push(1); c.clone(); } //~ ERROR
fn main() {}
