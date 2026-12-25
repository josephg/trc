// lifetimes
#![allow(warnings)]
fn f<T, F>(mut a: F) where F: FnMut(&mut Vec<&'static u8>, &u8) -> T {}
fn g() { let p = |v: &mut Vec<&u8>, x: &u8| v.push(x); f(p); } //~ ERROR
fn main() {}
