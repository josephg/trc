// E0373
#![allow(warnings)]
fn s2(n: String) { std::thread::spawn(|| n.len()); } //~ ERROR
fn main() {}
