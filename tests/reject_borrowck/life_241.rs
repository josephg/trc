// E0502
#![allow(warnings)]
fn f() { let mut w = vec![1, 2]; let l: Vec<(usize, &i32)> = w.iter().enumerate().map_while(|(i, x)| if i < 1 { Some((i, x)) } else { None }).collect(); w.push(1); drop(l); } //~ ERROR
fn main() {}
