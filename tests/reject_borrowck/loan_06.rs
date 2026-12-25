// E0515
#![allow(warnings)]
fn f6<'a>() -> &'a String { let s = String::new(); &s } //~ ERROR
fn main() {}
