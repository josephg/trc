// E0373
#![allow(warnings)]
fn r8() -> impl Fn() -> usize { let n = String::new(); || n.len() } //~ ERROR
fn main() {}
