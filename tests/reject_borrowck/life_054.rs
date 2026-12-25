// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> &'a u8 { let p: fn(&'b u8) -> &'b u8 = |z| z; p(y) } //~ ERROR
fn main() {}
