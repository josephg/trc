#![feature(extern_types)]
extern "C" { type A; }
struct S { a: A, x: u8 } fn main() {}
