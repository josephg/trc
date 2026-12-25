// E0621
#![allow(warnings)]
fn f<'a>(x: &'a Box<String>, y: &Box<String>) -> &'a str { let z: &str = y; z } //~ ERROR
fn main() {}
