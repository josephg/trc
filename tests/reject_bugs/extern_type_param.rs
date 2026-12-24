#![feature(extern_types)]
extern "C" { type A; }
fn f(_: A) {} fn main() {}
