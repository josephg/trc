// E0521
#![allow(warnings)]
fn f(v: &str) { std::thread::spawn(move || println!("{}", v)); } //~ ERROR
fn main() {}
