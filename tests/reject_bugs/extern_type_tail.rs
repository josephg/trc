#![feature(extern_types)]
extern "C" { type A; }
struct S { x: u8, a: A } fn f<T>() {} fn main() { f::<S>(); }
