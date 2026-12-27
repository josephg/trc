// Vectors whose lanes are all the same: constants, numbers that only the program knows, one that is changed in between, all sizes of lanes.
#[cfg(target_arch = "x86_64")]
mod x {
use std::arch::x86_64::*;
use std::hint::black_box as b;
fn show(x: __m256i) -> u64 { let l: [u64; 4] = unsafe { std::mem::transmute(x) }; l.iter().fold(7, |h, x| (h ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(23)) }
fn show16(x: __m128i) -> u64 { let l: [u64; 2] = unsafe { std::mem::transmute(x) }; l.iter().fold(7, |h, x| (h ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(23)) }
#[target_feature(enable = "avx2")]
unsafe fn masks(x: __m256i, n: u8) -> [u64; 9] {
    let mut m = 3i8;
    let a = _mm256_and_si256(x, _mm256_set1_epi8(m));
    m = -4;
    let c = _mm256_xor_si256(x, _mm256_set1_epi8(m));
    let d = _mm256_add_epi8(x, _mm256_set1_epi8(n as i8));
    [show(a), show(c), show(d), show(_mm256_set1_epi16(-300)), show(_mm256_set1_epi32(0x1234_5678)), show(_mm256_set1_epi64x(-0x1234_5678_9abc)),
     show(_mm256_castpd_si256(_mm256_set1_pd(-1.5))), show(_mm256_castps_si256(_mm256_set1_ps(0.1))), show(_mm256_set1_epi64x(n as i64 * -3))]
}
unsafe fn old(x: __m128i, n: u8) -> [u64; 5] {
    [show16(_mm_and_si128(x, _mm_set1_epi8(15))), show16(_mm_set1_epi16(n as i16)), show16(_mm_set1_epi32(-1)), show16(_mm_castpd_si128(_mm_set1_pd(2.0))), show16(_mm_add_epi8(x, _mm_set1_epi8(n as i8)))]
}
#[target_feature(enable = "avx2")]
unsafe fn nibbles(l: &[u8]) -> u64 {
    // As the search for several words does it.
    let (mut h, low) = (0u64, _mm256_set1_epi8(15));
    for c in l.chunks_exact(32) {
        let x = _mm256_loadu_si256(c.as_ptr().cast());
        let hi = _mm256_and_si256(_mm256_srli_epi16::<4>(x), _mm256_set1_epi8(15));
        let t = _mm256_shuffle_epi8(_mm256_set1_epi64x(0x0706_0504_0302_0100), _mm256_and_si256(x, low));
        let y = _mm256_alignr_epi8::<15>(_mm256_permute2x128_si256::<0x21>(t, hi), hi);
        h = h.wrapping_mul(31).wrapping_add(_mm256_movemask_epi8(_mm256_cmpeq_epi8(y, _mm256_setzero_si256())) as u32 as u64);
    }
    h
}
/// Tables of vectors that are passed by value, one within a larger struct, and one that changes after the copy.
#[derive(Clone, Copy)] struct Table { l: [[__m256i; 2]; 3], n: u32 }
#[derive(Clone, Copy)] struct Large { before: u8, l: [__m256i; 9], after: u8 }
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn tables(x: __m256i, l: &[u8]) -> [u64; 4] {
    let one = |t: Table, x: __m256i| t.l.iter().fold(x, |x, p| _mm256_xor_si256(_mm256_shuffle_epi8(p[0], x), _mm256_add_epi8(p[1], x)));
    let mut t = Table { l: std::array::from_fn(|i| [_mm256_set1_epi8(i as i8), _mm256_add_epi8(x, _mm256_set1_epi8(i as i8))]), n: 5 };
    let (mut h, first) = (x, t);
    for c in l.chunks_exact(32).take(20) {
        h = _mm256_xor_si256(one(t, h), _mm256_loadu_si256(c.as_ptr().cast()));
        t.l[1][0] = h;
        t.n += 1;
    }
    let mut g = Large { before: 1, l: [x; 9], after: 2 };
    let old = g;
    g.l[8] = h; g.l[0] = _mm256_set1_epi8(1); g.after = 9;
    let two = [old, g];
    let sum = two.iter().fold(x, |s, g| g.l.iter().fold(s, |s, v| _mm256_add_epi8(_mm256_slli_epi16::<1>(s), *v)));
    [show(h), show(one(first, x)), show(sum), (t.n + first.n) as u64 + two[0].before as u64 + two[0].after as u64 * 100 + two[1].after as u64 * 1000]
}
/// AVX only on one of the ways: before the question nothing may be AVX.
fn maybe(x: [u8; 32], ask: bool) -> u64 {
    let s: __m128i = unsafe { _mm_set1_epi8(x[0] as i8) };
    if ask && is_x86_feature_detected!("avx2") { return unsafe { masks(std::mem::transmute(x), x[1])[2] } ^ show16(s); }
    show16(s)
}
pub fn main() {
    let x: [u8; 32] = b(std::array::from_fn(|i| (i * 37) as u8));
    let l: Vec<u8> = (0..4096u32).map(|i| (i * i >> 3) as u8).collect();
    println!("{:x?}", unsafe { old(std::mem::transmute(*x.first_chunk::<16>().unwrap()), b(9)) });
    println!("{:x} ", maybe(x, false));
    if is_x86_feature_detected!("avx2") { println!("{:x?} {:x} {:x} {:x?}", unsafe { masks(std::mem::transmute(x), b(200)) }, unsafe { nibbles(&l) }, maybe(x, true), unsafe { tables(std::mem::transmute(x), &l) }); }
}
}
fn main() {
    #[cfg(target_arch = "x86_64")]
    x::main();
}
