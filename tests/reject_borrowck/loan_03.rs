// E0505
#![allow(warnings)]
fn f3() { let v = vec![1]; let a = &v; drop(v); println!("{a:?}"); } //~ ERROR
fn main() {}
