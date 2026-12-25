// E0373
#![allow(warnings)]
fn f42() { let x = 1; std::thread::spawn(move || 1); std::thread::spawn(|| x + 1); } //~ ERROR
fn main() {}
