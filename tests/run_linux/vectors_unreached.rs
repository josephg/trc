// C fns with vectors for which there is no feature are only wrong where the program gets to them, those with the feature never.
#![allow(dead_code)]
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::x86_64::*;
    extern "C" fn wide(x: __m256i) -> __m256i { x }
    unsafe extern "C" fn calls(f: extern "C" fn(__m512i)) { f(_mm512_setzero_si512()); wide(_mm256_setzero_si256()); }
    fn plain(x: __m256i) -> [u64; 4] { unsafe { std::mem::transmute(x) } }
    #[target_feature(enable = "avx2")]
    extern "C" fn told(x: __m256i, y: i64) -> i64 { unsafe { std::mem::transmute::<_, [i64; 4]>(x)[3] + y } }
    #[target_feature(enable = "avx")]
    fn caller() -> i64 { unsafe { told(std::mem::transmute([1i64, 2, 3, 4]), 5) } }
    pub fn main() {
        if is_x86_feature_detected!("avx2") { assert_eq!(unsafe { caller() }, 9); }
        assert_eq!(plain(unsafe { std::mem::transmute([1u64, 2, 3, 4]) }), [1, 2, 3, 4]);
        println!("ok");
    }
}
#[cfg(target_arch = "x86_64")]
use x::main;
#[cfg(not(target_arch = "x86_64"))]
fn main() {}
