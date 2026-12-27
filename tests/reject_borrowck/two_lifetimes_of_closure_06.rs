// E0521
use std::cell::Cell; fn d2<F: Fn(&Cell<&i32>, &i32)>(f: F) {} fn d3<F: FnMut(&i32)>(f: F) {} fn d4<F: Fn(&mut Vec<&i32>, &i32)>(f: F) {}
fn a() { let c = |x: &Cell<&'static i32>, y: &i32| { x.set(y); }; } //~ ERROR
fn main() {}
