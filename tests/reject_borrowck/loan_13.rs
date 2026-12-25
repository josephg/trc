// E0716
#![allow(warnings)]
fn f13() { let s = String::from("a").as_str(); println!("{s}"); } //~ ERROR
fn main() {}
