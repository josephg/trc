// E0521
#![allow(warnings)]
struct S { a: u8 }
impl S {
fn g(&self) { std::thread::spawn(move || println!("{}", self.a)); } } //~ ERROR
fn main() {}
