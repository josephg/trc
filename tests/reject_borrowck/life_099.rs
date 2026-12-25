// E0621
#![allow(warnings)]
fn f<'a>(v: &mut Vec<&'a str>, a: &str) { let mut add = |s: &'a str| v.push(s); add(a); } //~ ERROR
fn main() {}
