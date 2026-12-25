// lifetimes
#![allow(warnings)]
fn f<'a>(x: &'a mut u8) { let mut c = move || &mut *x; c(); } //~ ERROR
fn main() {}
