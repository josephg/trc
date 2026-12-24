#![feature(extern_types)]
extern "C" { type A; }
fn f(a: &A) { let _b = *a; } fn main() {}
