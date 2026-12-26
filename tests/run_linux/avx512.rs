// What a program that asks for AVX-512 gets: each kind of form that LLVM's names for it have. tools/simdfuzz.py --avx512
// compares all of them with rustc.
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::x86_64::*;

    fn lanes<T: Copy, const N: usize>(vector: &impl Copy) -> [T; N] {
        assert_eq!(size_of_val(vector), size_of::<[T; N]>());
        unsafe { std::ptr::from_ref(vector).cast::<[T; N]>().read_unaligned() }
    }

    /// Lanes from anywhere in two vectors, through a register of masks, and one of 64 bytes from memory that is not aligned.
    #[target_feature(enable = "avx512f,avx512bw,avx512vbmi")]
    unsafe fn bytes(text: &[u8; 129]) {
        let a = _mm512_loadu_si512(text.as_ptr().add(1).cast());
        let b = _mm512_loadu_si512(text.as_ptr().add(65).cast());
        let every_third: [u8; 64] = std::array::from_fn(|i| (i * 3) as u8);
        let picked = _mm512_permutex2var_epi8(a, _mm512_loadu_si512(every_third.as_ptr().cast()), b);
        println!("{:?}", lanes::<u8, 64>(&picked));
        let below = _mm512_cmplt_epu8_mask(picked, _mm512_set1_epi8(64));
        println!("{below:064b}");
        println!("{:?}", lanes::<u8, 64>(&_mm512_maskz_loadu_epi8(below, text.as_ptr().cast())));
        println!("{:?}", lanes::<i32, 16>(&_mm512_alignr_epi32::<15>(a, b)));
        println!("{:?}", lanes::<i16, 32>(&_mm512_subs_epu16(a, b)));
    }

    /// How to round, no exceptions, a comparison and lanes that a mask leaves.
    #[target_feature(enable = "avx512f,avx512dq")]
    unsafe fn floats() {
        let x = _mm512_set_pd(0.1, -0.7, 1.5, 2.5, -2.5, 1e300, f64::NAN, -0.0);
        let third = _mm512_set1_pd(3.0);
        println!("{:?}", lanes::<f64, 8>(&_mm512_div_round_pd::<{ _MM_FROUND_TO_NEG_INF | _MM_FROUND_NO_EXC }>(x, third)));
        println!("{:?}", lanes::<f64, 8>(&_mm512_div_round_pd::<{ _MM_FROUND_TO_POS_INF | _MM_FROUND_NO_EXC }>(x, third)));
        println!("{:?}", lanes::<f64, 8>(&_mm512_roundscale_pd::<{ 1 << 4 }>(x)));
        println!("{:08b}", _mm512_cmp_round_pd_mask::<_CMP_LT_OQ, _MM_FROUND_NO_EXC>(x, third));
        println!("{:?}", lanes::<i64, 8>(&_mm512_mask_cvttpd_epi64(_mm512_set1_epi64(-9), 0b1011_0101, x)));
        println!("{:?}", lanes::<f64, 8>(&_mm512_mask_max_pd(third, 0b1111_0000, x, _mm512_setzero_pd())));
        let row: [f32; 17] = std::array::from_fn(|i| i as f32 / 2.0);
        println!("{:?}", lanes::<f32, 16>(&_mm512_maskz_loadu_ps(0b1100_1001_0011_0101, row.as_ptr().add(1))));
        println!("{}", _mm512_reduce_add_epi32(_mm512_cvtps_epi32(_mm512_set1_ps(2.6))));
    }

    /// From and to places in memory.
    #[target_feature(enable = "avx512f")]
    unsafe fn places() {
        let from: [i32; 32] = std::array::from_fn(|i| i as i32 * 11);
        let at = _mm512_setr_epi32(31, 0, 5, 5, 8, 1, 30, 2, 29, 3, 28, 4, 27, 6, 26, 7);
        let got = _mm512_mask_i32gather_epi32::<4>(_mm512_set1_epi32(-1), 0b1110_1111_0111_1111, at, from.as_ptr().cast());
        println!("{:?}", lanes::<i32, 16>(&got));
        let mut to = [0; 32];
        _mm512_i32scatter_epi32::<4>(to.as_mut_ptr().cast(), at, got);
        println!("{to:?}");
        _mm512_mask_compressstoreu_epi32(to.as_mut_ptr().cast(), 0b1000_0001_0001_1000, got);
        println!("{to:?}");
    }

    pub fn main() {
        let text: [u8; 129] = std::array::from_fn(|i| (i * 37 % 251) as u8);
        if is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("avx512vbmi") {
            unsafe {
                bytes(&text);
                floats();
                places();
            }
        } else {
            println!("no AVX-512 here");
        }
    }
}

#[cfg(target_arch = "x86_64")]
fn main() {
    x::main()
}

#[cfg(not(target_arch = "x86_64"))]
fn main() {}
