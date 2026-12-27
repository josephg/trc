// E0521
use std::cell::Cell; fn d2<F: Fn(&Cell<&i32>, &i32)>(f: F) {} fn d3<F: FnMut(&i32)>(f: F) {} fn d4<F: Fn(&mut Vec<&i32>, &i32)>(f: F) {}
fn a<'a>(z: Cell<&'a i32>) { let c = |y: &i32| { z.set(y); }; } //~ ERROR
fn main() {}
