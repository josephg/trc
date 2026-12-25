// E0373
#![allow(warnings)]
fn r5<'a>(n: String) -> Box<dyn Fn() -> usize + 'a> { Box::new(|| n.len()) } //~ ERROR
fn main() {}
