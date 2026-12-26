// E0373
#![allow(warnings)]
fn s1(n: u8) { std::thread::spawn(|| n + 1); } //~ ERROR
fn main() {}
