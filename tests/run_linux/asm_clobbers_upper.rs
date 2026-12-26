// Registers that only AVX-512 has are named as changed beside the lower ones, as gemm does around its kernels.
use std::arch::asm;

fn main() {
    let (x, y): (u64, u64);
    unsafe {
        asm!(
            "mov {x}, 5",
            x = out(reg) x,
            out("xmm0") _,
            out("xmm16") _,
            out("ymm17") _,
            out("k1") _,
        );
        asm!(
            "mov rax, 7",
            out("rax") y,
            out("zmm0") _,
            out("zmm1") _,
            out("zmm15") _,
            out("zmm16") _,
            out("zmm31") _,
            out("k1") _,
            out("k7") _,
        );
    }
    println!("{x} {y}");
}
