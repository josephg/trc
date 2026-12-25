// E0621
#![allow(warnings)]
fn h<'a, I: IntoIterator<Item = &'a u8>>(i: I) -> &'a u8 { todo!() }
fn f<'a>(v: &'a [u8], w: &[u8]) -> &'a u8 { h(w) } //~ ERROR
fn main() {}
