// lifetimes
#![allow(warnings)]
fn f<'a>(x: &'a str) { let y: &'static str = x; } //~ ERROR
fn main() {}
