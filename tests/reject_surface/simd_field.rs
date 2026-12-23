#![feature(repr_simd)]
#[repr(simd)] struct V(u32); // the only field must be an array
fn main() {}
