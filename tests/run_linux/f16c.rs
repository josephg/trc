// The intrinsics of F16C. On other machines there is nothing to do.
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::x86_64::*;
    #[target_feature(enable = "f16c")]
    fn four(v: [u16; 4]) -> [f32; 4] { unsafe { let mut a = [0u16; 8]; a[..4].copy_from_slice(&v); let mut o = [0f32; 4]; _mm_storeu_ps(o.as_mut_ptr(), _mm_cvtph_ps(_mm_loadu_si128(a.as_ptr().cast()))); o } }
    #[target_feature(enable = "f16c")]
    fn eight(v: [u16; 8]) -> [f32; 8] { unsafe { let mut o = [0f32; 8]; _mm256_storeu_ps(o.as_mut_ptr(), _mm256_cvtph_ps(_mm_loadu_si128(v.as_ptr().cast()))); o } }
    #[target_feature(enable = "f16c")]
    fn back<const R: i32>(v: [f32; 8]) -> ([u16; 8], [u16; 8]) { unsafe {
        let (mut a, mut b) = ([0u16; 8], [0u16; 8]);
        _mm_storeu_si128(a.as_mut_ptr().cast(), _mm_cvtps_ph::<R>(_mm_loadu_ps(v.as_ptr())));
        _mm_storeu_si128(b.as_mut_ptr().cast(), _mm256_cvtps_ph::<R>(_mm256_loadu_ps(v.as_ptr())));
        (a, b)
    } }
    pub fn main() {
        if !is_x86_feature_detected!("f16c") { println!("no"); return; }
        unsafe {
            println!("{:?} {:?}", four([0x3c00, 0xc000, 1, 0x7c00]), eight([0, 0x8000, 0x3555, 0x7bff, 0xfc00, 0x3ff, 0x400, 0x5640]));
            let v = [1.0, -2.0, 0.1, 65519.0, 65520.0, 1e-8, -1e30, f32::INFINITY];
            println!("{:x?}\n{:x?}", back::<{ _MM_FROUND_TO_NEAREST_INT }>(v), back::<{ _MM_FROUND_TO_ZERO }>(v));
        }
    }
}
#[cfg(target_arch = "x86_64")]
fn main() { x::main() }
#[cfg(not(target_arch = "x86_64"))]
fn main() {}
