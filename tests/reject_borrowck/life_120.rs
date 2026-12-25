// lifetimes
#![allow(warnings)]
fn g<F>(f: F) where F: Fn(&u8) -> &u8 {}
fn f(y: &u8) { g(|x| y); } //~ ERROR
fn main() {}
