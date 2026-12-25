// E0621
#![allow(warnings)]
fn f<'a>(w: &'a [&'a str], x: &str) -> Vec<&'a str> { w.iter().map(|y| if y.len() > 1 { *y } else { x }).collect() } //~ ERROR
fn main() {}
