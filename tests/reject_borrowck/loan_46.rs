// E0597
#![allow(warnings)]
fn f46() { fn m<'a>(a: &mut &'a i32, b: &'a i32) { *a = b; } let y = 1; let mut p = &y; { let x = 2; m(&mut p, &x); } drop(p); } //~ ERROR
fn main() {}
