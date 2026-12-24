#![feature(extern_types)]
extern "C" { type A; }
extern "C" { type B; } fn f(a: &A) -> &B { a } fn main() {}
