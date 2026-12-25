// E0621
#![allow(warnings)]
fn f<'a>(x: &str, y: &'a str) -> usize { let z = x as &'a str; z.len() } //~ ERROR
fn main() {}
