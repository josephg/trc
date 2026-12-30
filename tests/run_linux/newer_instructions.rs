// Vector instructions of newer processors: each fn has its instruction. Those that this processor has are run.
#![allow(dead_code)]
use std::arch::x86_64::*;
macro_rules! w { ($($f:literal $n:ident ($($a:ident: $t:ty),*) $(-> $r:ty)? = $e:expr;)*) => { $( #[no_mangle] #[inline(never)] #[target_feature(enable = $f)] pub unsafe fn $n($($a: $t),*) $(-> $r)? { $e } )* 
  fn main() { let a: &[*const ()] = &[$($n as *const ()),*]; std::hint::black_box(a); run() } } }
w! {
 "sha512" t_512m1(a: __m256i, b: __m128i) -> __m256i = _mm256_sha512msg1_epi64(a, b);
 "sha512" t_512m2(a: __m256i, b: __m256i) -> __m256i = _mm256_sha512msg2_epi64(a, b);
 "sha512" t_512r(a: __m256i, b: __m256i, k: __m128i) -> __m256i = _mm256_sha512rnds2_epi64(a, b, k);
 "sm3" t_sm31(a: __m128i, b: __m128i, c: __m128i) -> __m128i = _mm_sm3msg1_epi32(a, b, c);
 "sm3" t_sm32(a: __m128i, b: __m128i, c: __m128i) -> __m128i = _mm_sm3msg2_epi32(a, b, c);
 "sm3" t_sm3r(a: __m128i, b: __m128i, c: __m128i) -> __m128i = _mm_sm3rnds2_epi32::<10>(a, b, c);
 "sm4" t_sm4k(a: __m128i, b: __m128i) -> __m128i = _mm_sm4key4_epi32(a, b);
 "sm4" t_sm4r(a: __m256i, b: __m256i) -> __m256i = _mm256_sm4rnds4_epi32(a, b);
 "avxvnniint8" t_vn1(a: __m128i, b: __m128i, c: __m128i) -> __m128i = _mm_dpbssd_epi32(a, b, c);
 "avxvnniint8" t_vn2(a: __m256i, b: __m256i, c: __m256i) -> __m256i = _mm256_dpbsuds_epi32(a, b, c);
 "avxvnniint16" t_vn3(a: __m256i, b: __m256i, c: __m256i) -> __m256i = _mm256_dpwusds_epi32(a, b, c);
 "tbm" t_be4(a: u32) -> u32 = _bextri_u32::<0x1234>(a);
 "tbm" t_be8(a: u64) -> u64 = _bextri_u64::<0x804>(a);
 "kl" t_iw(c: u32, i: __m128i, l: __m128i, h: __m128i) = _mm_loadiwkey(c, i, l, h);
 "kl" t_e1(p: u32, k: __m128i, h: *mut u8) -> u32 = _mm_encodekey128_u32(p, k, h);
 "kl" t_e2(p: u32, k: __m128i, l: __m128i, h: *mut u8) -> u32 = _mm_encodekey256_u32(p, k, l, h);
 "kl" t_a1(o: *mut __m128i, i: __m128i, h: *const u8) -> u8 = _mm_aesenc128kl_u8(o, i, h);
 "kl" t_a2(o: *mut __m128i, i: __m128i, h: *const u8) -> u8 = _mm_aesdec256kl_u8(o, i, h);
 "widekl" t_w1(o: *mut __m128i, i: *const __m128i, h: *const u8) -> u8 = _mm_aesencwide128kl_u8(o, i, h);
 "widekl" t_w2(o: *mut __m128i, i: *const __m128i, h: *const u8) -> u8 = _mm_aesdecwide256kl_u8(o, i, h);
}
#[target_feature(enable = "sse4a")] unsafe fn four() {
  let a = _mm_set_epi64x(5, 0x1234_5678_9abc_def0); let p = |x: __m128i| println!("{:x}", _mm_cvtsi128_si64(x));
  p(_mm_extracti_si64::<12, 9>(a)); p(_mm_extract_si64(a, _mm_set_epi64x(0, 9 << 8 | 12)));
  p(_mm_inserti_si64::<12, 9>(a, _mm_set1_epi64x(-1))); p(_mm_insert_si64(a, _mm_set_epi64x(9 << 8 | 12, 0x777)));
}
fn run() { if is_x86_feature_detected!("sse4a") { unsafe { four() } } println!("{}", is_x86_feature_detected!("sse4a")); }
