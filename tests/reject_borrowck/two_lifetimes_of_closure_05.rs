// lifetime
use std::cell::Cell; fn d2<F: Fn(&Cell<&i32>, &i32)>(f: F) {} fn d3<F: FnMut(&i32)>(f: F) {} fn d4<F: Fn(&mut Vec<&i32>, &i32)>(f: F) {}
fn a() { let c = |x: &mut &i32, y: &i32| { *x = y; }; } //~ ERROR
fn main() {}
