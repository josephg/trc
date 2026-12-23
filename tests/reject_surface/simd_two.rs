#![feature(repr_simd)]
#[repr(simd)] struct V([u32; 2], [u32; 2]); // multiple fields
fn main() {}
