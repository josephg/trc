// lifetimes
#![allow(warnings)]
fn pick<'c>(a: &'c u8, b: &'c u8) -> &'c u8 { a }
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> &'a u8 { pick(x, y) } //~ ERROR
fn main() {}
