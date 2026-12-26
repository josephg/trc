// lifetime
#![allow(warnings)]
fn eat<T>(_: T) {}
fn f() { let w = String::new(); let c = move || { let r = &w; r.as_str() }; eat(c()); } //~ ERROR
fn main() {}
