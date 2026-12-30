// Instructions of AVX-512 that newer processors have without it.
use std::arch::x86_64::*;
#[target_feature(enable = "avxvnni")] #[no_mangle] unsafe fn a(x: __m256i, y: __m256i, z: __m256i) -> __m256i { _mm256_dpbusds_avx_epi32(x, y, z) }
#[target_feature(enable = "avx512vnni,avx512vl")] #[no_mangle] unsafe fn b(x: __m256i, y: __m256i, z: __m256i) -> __m256i { _mm256_dpbusds_epi32(x, y, z) }
#[target_feature(enable = "avxifma")] #[no_mangle] unsafe fn c(x: __m128i, y: __m128i, z: __m128i) -> __m128i { _mm_madd52lo_avx_epu64(x, y, z) }
#[target_feature(enable = "avxneconvert")] #[no_mangle] unsafe fn d(x: __m128) -> __m128bh { _mm_cvtneps_avx_pbh(x) }
fn main() { println!("{:?}", [a as *const (), b as *const (), c as *const (), d as *const ()].len()); 
 println!("{:?}", [is_x86_feature_detected!("avxvnni"), is_x86_feature_detected!("avx512f"), is_x86_feature_detected!("avx512fp16"), is_x86_feature_detected!("sha512"), is_x86_feature_detected!("kl")]) }
