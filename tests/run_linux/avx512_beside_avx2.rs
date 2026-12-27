// A fn with instructions of AVX-512 and of AVX2, behind questions whether the processor has them: what vecs.rs leaves alone.
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::x86_64::*;
    #[target_feature(enable = "avx512f,avx512bw")]
    fn wide(h: &[u8; 64], x: u8) -> u64 { unsafe { _mm512_cmpeq_epi8_mask(_mm512_loadu_si512(h.as_ptr().cast()), _mm512_set1_epi8(x as i8)) } }
    #[target_feature(enable = "avx2")]
    fn half(h: &[u8; 64], x: u8) -> u64 {
        let v = _mm256_set1_epi8(x as i8);
        let one = |i: usize| unsafe { _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_loadu_si256(h.as_ptr().add(i).cast()), v)) as u32 as u64 };
        one(0) | one(32) << 32
    }
    #[inline(never)]
    pub fn find(h: &[u8; 64], x: u8) -> u64 {
        if is_x86_feature_detected!("avx512bw") { unsafe { wide(h, x) } }
        else if is_x86_feature_detected!("avx2") { unsafe { half(h, x) } }
        else { h.iter().rev().fold(0, |s, b| s << 1 | (*b == x) as u64) }
    }
}
#[cfg(target_arch = "x86_64")]
fn main() {
    let mut h = [0u8; 64];
    for i in 0..64 { h[i] = (i * i % 11) as u8; }
    for x in 0..11 { println!("{:x}", x::find(&h, x)); }
}
#[cfg(not(target_arch = "x86_64"))]
fn main() {}
