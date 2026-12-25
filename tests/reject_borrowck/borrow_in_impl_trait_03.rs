// E0373
#![allow(warnings)]
fn r3(n: u8) -> Box<dyn Fn() -> u8> { Box::new(|| n) } //~ ERROR
fn main() {}
