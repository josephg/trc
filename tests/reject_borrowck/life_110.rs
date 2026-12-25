// lifetimes
#![allow(warnings)]
fn f<'a>(x: &'a mut Vec<u8>) { let mut c = || { x.push(1); &x[0] }; c(); } //~ ERROR
fn main() {}
