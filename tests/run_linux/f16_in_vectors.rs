// Vectors of `f16`: by lanes, as this processor has no instructions for them, and what the fns of AVX-512 become.
#![feature(f16, portable_simd)]
use std::arch::x86_64::*;
use std::simd::{prelude::*, StdFloat};

#[target_feature(enable = "avx512fp16,avx512vl")]
unsafe fn with_instructions(a: __m128h, b: __m512h) -> (__m128h, __mmask32, __m512) {
    let sum = _mm_fmadd_ph(a, _mm_add_ph(a, a), a);
    (sum, _mm512_cmp_ph_mask::<_CMP_LT_OQ>(b, _mm512_sqrt_ph(b)), _mm512_castph_ps(_mm512_fcmul_pch(b, b)))
}

fn main() {
    if is_x86_feature_detected!("avx512fp16") {
        unsafe { with_instructions(std::mem::zeroed(), std::mem::zeroed()) };
    }
    let a = f16x8::from_array([1.0, -2.5, 3.25, 0.1, 65504.0, 6e-8, f16::INFINITY, 0.333]);
    let b = f16x8::splat(1.7);
    println!("{:?}\n{:?}\n{:?}", a + b, a * b, a / b);
    println!("{:?}\n{:?}", a.mul_add(b, a), a.abs().sqrt());
    println!("{:?} {:?}", a.simd_lt(b), a.is_finite());
    println!("{:?} {}", a.cast::<f32>(), a.reduce_max());
    println!("{:?}", a.cast::<i16>());
    println!("{:?}", f32x4::from_array([1.0, 2.0, 1e9, 0.1]).cast::<f16>());
    // The product alone has more digits than are left: only one rounding is right.
    let x = f16x4::from_array([1.0009766, 1.0019531, 0.9995117, 1.5]);
    println!("{:?}", x.mul_add(x, f16x4::splat(-1.0)));
}
