// E0502
#![allow(warnings)]
fn f() { let mut w = vec![1, 2]; let l = w.iter().find_map(|x| if *x > 1 { Some(x) } else { None }); w.push(1); drop(l); } //~ ERROR
fn main() {}
