// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a &'b mut u8) -> &'b u8 { &**x } //~ ERROR
fn main() {}
