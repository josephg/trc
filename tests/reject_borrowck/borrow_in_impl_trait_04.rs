// E0373
#![allow(warnings)]
fn r4(n: String) -> Box<dyn Fn() -> usize> { Box::new(|| n.len()) } //~ ERROR
fn main() {}
