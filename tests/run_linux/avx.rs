// Instructions of AVX, and of AVX-512 where the processor has it.
use std::arch::asm;

#[repr(align(64))]
struct Wide([f32; 16]);

fn main() {
    let numbers = Wide(std::array::from_fn(|i| i as f32));
    if is_x86_feature_detected!("avx") {
        let mut out = Wide([0.0; 16]);
        unsafe {
            asm!(
                "vmovups ymm0, [{0}]",
                "vmovss xmm1, [{0} + 12]",
                "vpinsrd xmm1, xmm1, [{0} + 20], 2",
                "vinsertf128 ymm1, ymm1, xmm1, 1",
                "vunpcklps ymm2, ymm0, ymm1",
                "vpermilps ymm2, ymm2, 0x1b",
                "vmovaps [{1}], ymm2",
                "vextractf128 [{1} + 32], ymm0, 1",
                "vzeroupper",
                in(reg) &numbers, in(reg) &mut out, out("ymm0") _, out("ymm1") _, out("ymm2") _,
            )
        }
        assert_eq!(out.0, [0.0, 1.0, 3.0, 0.0, 0.0, 5.0, 3.0, 4.0, 4.0, 5.0, 6.0, 7.0, 0.0, 0.0, 0.0, 0.0]);
    }
    if is_x86_feature_detected!("avx512f") {
        let mut out = Wide([1.0; 16]);
        unsafe {
            asm!(
                "mov {2:e}, 0xf0f",
                "kmovw k2, {2:e}",
                "vmovups zmm17 {{k2}}{{z}}, [{0}]",
                "vaddps zmm17, zmm17, dword ptr [{0} + 8]{{1to16}}",
                "vmovups [{1}] {{k2}}, zmm17",
                "vzeroupper",
                in(reg) &numbers, in(reg) &mut out, out(reg) _, out("k2") _, out("xmm17") _,
            )
        }
        assert_eq!(out.0, [2.0, 3.0, 4.0, 5.0, 1.0, 1.0, 1.0, 1.0, 10.0, 11.0, 12.0, 13.0, 1.0, 1.0, 1.0, 1.0]);
    }
    println!("fine");
}
