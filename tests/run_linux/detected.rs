// What `is_x86_feature_detected!` says yes to must work: the program takes the widest way that there is for a product without carries, and a sum of squares.
#[cfg(target_arch = "x86_64")]
mod wide {
    use std::arch::x86_64::*;

    #[target_feature(enable = "avx512f,vpclmulqdq")]
    unsafe fn product_512(a: u64, b: u64) -> u128 {
        unsafe {
            let wide = |x: u64| _mm512_broadcast_i32x4(_mm_set_epi64x(0, x as i64));
            let r = _mm512_extracti32x4_epi32::<3>(_mm512_clmulepi64_epi128::<0>(wide(a), wide(b)));
            std::mem::transmute(r)
        }
    }
    #[target_feature(enable = "pclmulqdq")]
    unsafe fn product_128(a: u64, b: u64) -> u128 {
        unsafe { std::mem::transmute(_mm_clmulepi64_si128::<0>(_mm_set_epi64x(0, a as i64), _mm_set_epi64x(0, b as i64))) }
    }
    pub fn product(a: u64, b: u64) -> Option<u128> {
        if is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("vpclmulqdq") { return Some(unsafe { product_512(a, b) }); }
        is_x86_feature_detected!("pclmulqdq").then(|| unsafe { product_128(a, b) })
    }

    #[target_feature(enable = "avx512vnni,avx512vl")]
    unsafe fn squares_vnni(x: [i16; 8]) -> i32 {
        unsafe {
            let x = std::mem::transmute::<[i16; 8], __m128i>(x);
            std::mem::transmute::<__m128i, [i32; 4]>(_mm_dpwssd_epi32(_mm_setzero_si128(), x, x)).iter().sum()
        }
    }
    pub fn squares(x: [i16; 8]) -> Option<i32> {
        (is_x86_feature_detected!("avx512vnni") && is_x86_feature_detected!("avx512vl")).then(|| unsafe { squares_vnni(x) })
    }
}
#[cfg(not(target_arch = "x86_64"))]
mod wide {
    pub fn product(_: u64, _: u64) -> Option<u128> { None }
    pub fn squares(_: [i16; 8]) -> Option<i32> { None }
}

fn product(a: u64, b: u64) -> u128 { (0..64).filter(|i| b >> i & 1 != 0).fold(0, |r, i| r ^ (a as u128) << i) }

fn main() {
    let (a, b) = (0x9E37_79B9_7F4A_7C15, 0xF39C_C060_5CED_C834);
    println!("{:x}", wide::product(a, b).unwrap_or_else(|| product(a, b)));
    let x = [1, -2, 3, -4, 500, -600, 7, 8];
    println!("{}", wide::squares(x).unwrap_or_else(|| x.iter().map(|x| *x as i32 * *x as i32).sum()));
}
