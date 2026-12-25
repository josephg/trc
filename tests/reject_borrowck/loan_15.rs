// E0515
#![allow(warnings)]
fn f15<'a>() -> &'a String { &String::new() } //~ ERROR
fn main() {}
