// E0700
#![allow(warnings)]
fn f<'a>(x: &'a u8) -> Option<impl Copy> { Some(x) } //~ ERROR
fn main() {}
