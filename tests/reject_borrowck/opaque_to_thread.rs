// E0597
#![allow(warnings)]
fn eat<T>(_: T) {}
fn it(v: &Vec<u8>) -> impl Fn() + Send + '_ { move || { v.len(); } } fn f() { let v = vec![1]; std::thread::spawn(it(&v)); } //~ ERROR
fn main() {}
