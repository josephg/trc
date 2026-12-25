// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> &'a u8 { 'q: { if *y == 0 { break 'q y; } x } } //~ ERROR
fn main() {}
