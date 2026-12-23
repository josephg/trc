#![feature(repr_simd)]
#[repr(simd)] #[derive(Clone, Copy)]
struct V([u8; 2]);
extern "C" { fn f(x: V); }
fn main() {}
