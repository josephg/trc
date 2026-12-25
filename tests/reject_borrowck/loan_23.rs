// E0716
#![allow(warnings)]
fn f23() { fn g(a: &i32) -> &i32 { a } fn h() -> i32 { 1 } let x = g(&h()); let y = *x; } //~ ERROR
fn main() {}
