// E0597
#![allow(warnings)]
fn f40() { struct S { a: &'static i32 } let x = 1; let _s = S { a: &x }; } //~ ERROR
fn main() {}
