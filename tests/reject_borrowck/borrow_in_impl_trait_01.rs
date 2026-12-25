// E0373
#![allow(warnings)]
fn r1(n: u8) -> impl Fn(u8) -> u8 { |x| x + n } //~ ERROR
fn main() {}
