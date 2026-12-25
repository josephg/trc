// lifetime
#![allow(warnings)]
pub fn eat<T>(t: T) {}
fn e(v: Vec<String>) { let c = move || || v.len(); } //~ ERROR
fn main() {}
