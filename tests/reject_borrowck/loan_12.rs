// E0597
#![allow(warnings)]
fn f12() { let mut l: Vec<Box<dyn Fn() -> i32>> = vec![]; { let x = 1; l.push(Box::new(|| x)); } } //~ ERROR
fn main() {}
