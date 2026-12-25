// A number and a signalling NaN: the number, for vectors too (arm64's fminnm alone gives NaN).
#![feature(core_intrinsics, repr_simd)]
#![allow(internal_features, non_camel_case_types)]
use std::intrinsics::simd::*; use std::hint::black_box as b;
#[repr(simd)] #[derive(Copy, Clone)] struct V([f32; 4]);
#[repr(simd)] #[derive(Copy, Clone)] struct D([f64; 2]);
fn main() { unsafe {
    let s = f32::from_bits(f32::NAN.to_bits() - 1); let d = f64::from_bits(f64::NAN.to_bits() - 1);
    let r: [f32; 4] = std::mem::transmute(simd_minimum_number_nsz(b(V([1., 2., 3., 4.])), b(V([f32::NAN, f32::NAN, s, s])))); println!("{r:?}");
    let r: [f32; 4] = std::mem::transmute(simd_maximum_number_nsz(b(V([f32::NAN, s, s, 0.])), b(V([1., 2., 3., 4.])))); println!("{r:?}");
    let r: [f64; 2] = std::mem::transmute(simd_maximum_number_nsz(b(D([d, d])), b(D([1., 2.])))); println!("{r:?}");
} }
