#![feature(repr_simd, rustc_attrs)]
#[repr(simd)]
#[rustc_simd_monomorphize_lane_limit = "8"]
struct V<T, const N: usize>([T; N]);
fn main() { let _v: V<i32, 16> = V([0; 16]); }
