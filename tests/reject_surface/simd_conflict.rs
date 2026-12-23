#![feature(repr_simd)]
#[repr(simd, C)] struct V([u32; 4]); //~ conflicting representation hints
fn main() {}
