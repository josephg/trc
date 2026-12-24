#![feature(extern_types)]
extern "C" { type A; }
fn f<T>() {} fn main() { f::<A>(); }
