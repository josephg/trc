// E0521
use std::cell::Cell; fn d2<F: Fn(&Cell<&i32>, &i32)>(f: F) {} fn d3<F: FnMut(&i32)>(f: F) {} fn d4<F: Fn(&mut Vec<&i32>, &i32)>(f: F) {}
fn a() { let mut v: Vec<&i32> = vec![]; d3(|y| { v.push(y); }); } //~ ERROR
fn main() {}
