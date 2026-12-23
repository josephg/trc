#![feature(repr_simd)]
#[repr(simd)] struct V([bool; 4]); // no element of a vector
fn main() { let _v = V([true; 4]); }
