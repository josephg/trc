// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &mut Vec<&'a u8>, y: &'b u8) { let mut c = || v.push(y); c(); } //~ ERROR
fn main() {}
