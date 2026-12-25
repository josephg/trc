// E0515
#![allow(warnings)]
fn f7() -> Vec<&'static str> { let s = String::new(); let mut v = vec![]; v.push(s.as_str()); return v; } //~ ERROR
fn main() {}
