// E0502
#![allow(warnings)]
fn f50() { let mut x = String::new(); let mut l: Vec<&str> = vec![]; for _ in 0..3 { x.push('a'); let t = x.as_str(); let u = t; l.push(u); } } //~ ERROR
fn main() {}
