// The smaller and the greater of two lanes, one of them a signalling NaN: the other one, also in vectors.
#![feature(repr_simd, core_intrinsics)]
#![allow(internal_features, non_camel_case_types)]
use std::hint::black_box as b;
use std::intrinsics::simd::{simd_maximum_number_nsz as max, simd_minimum_number_nsz as min};
#[repr(simd)]
#[derive(Copy, Clone)]
struct F4([f32; 4]);
#[repr(simd)]
#[derive(Copy, Clone)]
struct D2([f64; 2]);
fn f(x: F4) -> [f32; 4] { unsafe { std::mem::transmute(x) } }
fn d(x: D2) -> [f64; 2] { unsafe { std::mem::transmute(x) } }
fn main() {
    let (s, t) = (f32::from_bits(f32::NAN.to_bits() - 1), f64::from_bits(f64::NAN.to_bits() - 1));
    let (x, y) = (F4([1.0, s, -3.0, f32::NAN]), F4([s, 2.0, 5.0, 4.0]));
    let (v, w) = (D2([1.0, t]), D2([t, -2.0]));
    unsafe {
        println!("{:?} {:?}", f(min(b(x), b(y))), f(max(b(x), b(y))));
        println!("{:?} {:?}", d(min(b(v), b(w))), d(max(b(v), b(w))));
    }
    println!("{} {}", b(s).min(b(1.5)), b(2.5f64).max(b(t)));
}
