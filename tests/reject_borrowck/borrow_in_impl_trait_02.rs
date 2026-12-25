// E0373
#![allow(warnings)]
fn r2(n: String) -> impl Fn() -> usize { || n.len() } //~ ERROR
fn main() {}
