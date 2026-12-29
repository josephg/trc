// edition: 2024
// By the new core: legacy_generics.
use std::arch::x86_64::*;
#[target_feature(enable = "sse2")] unsafe fn f<const N: i32>(a: __m128i) -> __m128i { _mm_srli_epi32(a, N) }
const K: i32 = 2;
fn main() { unsafe {
    let a = _mm_set_epi32(64, 32, 16, 8);
    let mut o = [0i32; 4];
    _mm_storeu_si128(o.as_mut_ptr() as *mut _, _mm_srli_epi32(a, 3)); println!("{:?}", o);
    _mm_storeu_si128(o.as_mut_ptr() as *mut _, _mm_slli_epi32(a, K + 1)); println!("{:?}", o);
    _mm_storeu_si128(o.as_mut_ptr() as *mut _, f::<4>(a)); println!("{:?}", o);
    _mm_storeu_si128(o.as_mut_ptr() as *mut _, _mm_shuffle_epi32(a, 0b00_01_10_11)); println!("{:?}", o);
} }
