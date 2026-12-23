#![feature(repr_simd)]
#[repr(simd)] struct V([u32; 0]); // zero elements
fn main() { let _v = V([]); }
