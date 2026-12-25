// lifetimes
#![allow(warnings)]
fn g<F>(f: F) where F: for<'a> Fn(&'a u8, &u8) -> &'a u8 {}
fn f(y: &u8) { g(|x, y| y); } //~ ERROR
fn main() {}
