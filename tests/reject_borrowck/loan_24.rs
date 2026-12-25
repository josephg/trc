// E0716
#![allow(warnings)]
fn f24() { fn h() -> i32 { 1 } let x; { let y = &h(); x = y; } let z = *x; } //~ ERROR
fn main() {}
