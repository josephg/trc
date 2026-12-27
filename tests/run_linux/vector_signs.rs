// The highest bits of lanes: a comparison with 0 before `_mm_movemask_epi8` and the like is left out only where that is the same.
#![feature(core_intrinsics, repr_simd)]
#![allow(internal_features, non_camel_case_types)]
#[cfg(target_arch = "x86_64")]
mod x {
use std::arch::x86_64::*;
use std::hint::black_box as b;
use std::intrinsics::simd::{simd_bitmask, simd_lt};
#[derive(Clone, Copy)] #[repr(simd)] struct i8s([i8; 16]);
#[derive(Clone, Copy)] #[repr(simd)] struct u8s([u8; 16]);
#[derive(Clone, Copy)] #[repr(simd)] struct f32s([f32; 4]);
#[derive(Clone, Copy)] #[repr(simd)] struct i32s([i32; 4]);
const ZERO: i8s = i8s([0; 16]);
#[inline(never)] fn signs(x: i8s) -> u16 { unsafe { let m: i8s = simd_lt(x, ZERO); simd_bitmask::<_, u16>(m) } }
#[inline(never)] fn twice(x: i8s) -> (u16, i8s) { unsafe { let m: i8s = simd_lt(x, ZERO); (simd_bitmask::<_, u16>(m), m) } }
#[inline(never)] fn after(x: i8s) -> (u16, i8) { unsafe { let m: i8s = simd_lt(x, ZERO); let n = simd_bitmask::<_, u16>(m); let a: [i8; 16] = std::mem::transmute(m); (n, a[(n & 15) as usize]) } }
#[inline(never)] fn one(x: i8s) -> u16 { unsafe { let m: i8s = simd_lt(x, i8s([1; 16])); simd_bitmask::<_, u16>(m) } }
#[inline(never)] fn most(x: i8s) -> u16 { unsafe { let m: i8s = simd_lt(x, i8s([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5])); simd_bitmask::<_, u16>(m) } }
#[inline(never)] fn swapped(x: i8s) -> u16 { unsafe { let m: i8s = simd_lt(ZERO, x); simd_bitmask::<_, u16>(m) } }
#[inline(never)] fn unsigned(x: u8s) -> u16 { unsafe { let m: i8s = simd_lt(x, u8s([0; 16])); simd_bitmask::<_, u16>(m) } }
#[inline(never)] fn floats(x: f32s) -> u8 { unsafe { let m: i32s = simd_lt(x, f32s([0.0; 4])); simd_bitmask::<_, u8>(m) } }
#[inline(never)] fn wide(x: i32s) -> u8 { unsafe { let m: i32s = simd_lt(x, i32s([0; 4])); simd_bitmask::<_, u8>(m) } }
#[inline(never)] fn itself(mut x: i8s) -> (u16, i8s) { unsafe { x = simd_lt(x, ZERO); (simd_bitmask::<_, u16>(x), x) } }
#[inline(never)] fn around(l: &[i8s]) -> (u32, u16) {
    let (mut n, mut m) = (0, ZERO);
    for x in l { unsafe { m = simd_lt(*x, ZERO); n = n * 3 + simd_bitmask::<_, u16>(m) as u32; } }
    (n, unsafe { simd_bitmask::<_, u16>(m) })
}
#[target_feature(enable = "avx2")]
unsafe fn find(text: &[u8], byte: u8) -> Vec<usize> {
    let (v, mut out, mut at) = (_mm256_set1_epi8(byte as i8), vec![], 0);
    while at + 64 <= text.len() {
        let x = _mm256_cmpeq_epi8(_mm256_loadu_si256(text.as_ptr().add(at).cast()), v);
        let y = _mm256_cmpeq_epi8(_mm256_loadu_si256(text.as_ptr().add(at + 32).cast()), v);
        if _mm256_movemask_epi8(_mm256_or_si256(x, y)) != 0 {
            let mut bits = _mm256_movemask_epi8(x) as u32 as u64 | (_mm256_movemask_epi8(y) as u32 as u64) << 32;
            while bits != 0 { out.push(at + bits.trailing_zeros() as usize); bits &= bits - 1; }
        }
        at += 64;
    }
    out
}
#[target_feature(enable = "avx512f,avx512bw,avx512dq")]
unsafe fn large(x: __m512i) -> (u16, u8, u64, u32) { (_mm512_movepi32_mask(x), _mm512_movepi64_mask(x), _mm512_movepi8_mask(x), _mm512_movepi16_mask(x)) }
#[target_feature(enable = "avx2")]
unsafe fn middle(x: __m256i) -> (i32, i32, i32) { (_mm256_movemask_epi8(x), _mm256_movemask_ps(_mm256_castsi256_ps(x)), _mm256_movemask_pd(_mm256_castsi256_pd(x))) }
fn show(x: i8s) -> [i8; 16] { unsafe { std::mem::transmute(x) } }
pub fn main() {
    let x = b(i8s([1, -1, 0, -128, 127, 5, -7, 0, 0, 3, -3, 1, 1, -1, -1, 4]));
    println!("{:x} {:x} {:?} {:?}", signs(x), twice(x).0, show(twice(x).1), after(x));
    println!("{:x} {:x} {:x}", one(x), most(x), swapped(x));
    println!("{:x}", unsigned(unsafe { std::mem::transmute(x) }));
    println!("{:x} {:x}", floats(b(f32s([-0.0, -1.0, f32::NAN, -f32::NAN]))), wide(b(i32s([-5, 0, 5, i32::MIN]))));
    println!("{:x} {:?} {:?}", itself(x).0, show(itself(x).1), around(&[x, ZERO, x]));
    let text: Vec<u8> = (0..1000u32).map(|i| (i * i % 251) as u8).collect();
    let l: [u32; 16] = b(std::array::from_fn(|i| (i as u32).wrapping_mul(0x9e37_79b9) >> (i % 3)));
    if is_x86_feature_detected!("avx512bw") && is_x86_feature_detected!("avx512dq") { println!("{:x?}", unsafe { large(std::mem::transmute(l)) }); }
    if is_x86_feature_detected!("avx2") { println!("{:x?}", unsafe { middle(std::mem::transmute([l[0], l[1], l[2], l[3], l[4], l[5], l[6], l[7]])) }); }
    if is_x86_feature_detected!("avx2") { println!("{:?}", unsafe { find(&text, b(4)) }); }
}
}
fn main() {
    #[cfg(target_arch = "x86_64")]
    x::main();
}
