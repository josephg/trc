// Instructions of AVX-512 that do the same in each lane of 16 bytes.
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::x86_64::*;
    type L = [[u64; 2]; 4];
    #[target_feature(enable = "avx512f,avx512bw,vpclmulqdq,vaes,pclmulqdq,aes")]
    fn all(a: &L, b: &L) -> [(L, L); 8] {
        let load = |l: &L| unsafe { _mm512_loadu_si512(l.as_ptr().cast()) };
        let store = |v: __m512i| { let mut l = L::default(); unsafe { _mm512_storeu_si512(l.as_mut_ptr().cast(), v) }; l };
        let one = |f: fn(__m128i, __m128i) -> __m128i| { let mut l = L::default(); for i in 0..4 { unsafe { _mm_storeu_si128(l[i].as_mut_ptr().cast(), f(_mm_loadu_si128(a[i].as_ptr().cast()), _mm_loadu_si128(b[i].as_ptr().cast()))) } } l };
        let (x, y) = (load(a), load(b));
        [
            (store(_mm512_clmulepi64_epi128::<0x10>(x, y)), one(|x, y| unsafe { _mm_clmulepi64_si128::<0x10>(x, y) })),
            (store(_mm512_clmulepi64_epi128::<0>(_mm512_clmulepi64_epi128::<0x11>(x, y), y)), one(|x, y| unsafe { _mm_clmulepi64_si128::<0>(_mm_clmulepi64_si128::<0x11>(x, y), y) })),
            (store(_mm512_aesenc_epi128(x, y)), one(|x, y| unsafe { _mm_aesenc_si128(x, y) })),
            (store(_mm512_aesdeclast_epi128(x, y)), one(|x, y| unsafe { _mm_aesdeclast_si128(x, y) })),
            (store(_mm512_avg_epu8(x, y)), one(|x, y| unsafe { _mm_avg_epu8(x, y) })),
            (store(_mm512_avg_epu16(x, y)), one(|x, y| unsafe { _mm_avg_epu16(x, y) })),
            (store(_mm512_mulhi_epi16(x, y)), one(|x, y| unsafe { _mm_mulhi_epi16(x, y) })),
            (store(_mm512_mulhi_epu16(x, y)), one(|x, y| unsafe { _mm_mulhi_epu16(x, y) })),
        ]
    }
    /// Asks the processor: `is_x86_feature_detected!` says no to AVX-512 as long as we do not have all of it.
    fn has() -> bool {
        #[target_feature(enable = "xsave")]
        fn saved() -> bool { unsafe { _xgetbv(0) & 0xe6 == 0xe6 } }
        if !is_x86_feature_detected!("xsave") || __cpuid(0).eax < 7 { return false; }
        let r = __cpuid_count(7, 0);
        r.ebx >> 16 & 1 != 0 && r.ebx >> 30 & 1 != 0 && r.ecx >> 9 & 3 == 3 && unsafe { saved() }
    }
    pub fn show() {
        if !has() { return; }
        let (mut a, mut b, mut n) = (L::default(), L::default(), 1u64);
        for x in a.iter_mut().chain(&mut b).flatten() { n = n.wrapping_mul(0x5851f42d4c957f2d).wrapping_add(0x14057b7ef767814f); *x = n; }
        for (all, lanes) in unsafe { super::x::all(&a, &b) } { assert!(all == lanes, "{all:x?} {lanes:x?}"); assert!(all[0] != all[1]); }
    }
}
#[cfg(target_arch = "x86_64")]
fn main() { x::show(); println!("ok"); }
#[cfg(not(target_arch = "x86_64"))]
fn main() { println!("ok"); }
