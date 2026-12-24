#![feature(extern_types)]
extern "C" { type A; }
fn f<T: ?Sized + Sync>(_: &T) {} fn g(a: &A) { f(a) } fn main() {}
