// Shifts of vectors in `asm!`: by a constant, by a register, and with a `v`.
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::asm;
    macro_rules! by { ($($n:literal $c:literal)*) => { $({
        let mut l = [0x8123456789abcdefu64, 0xfedcba9876543210];
        unsafe { asm!("movups {x}, [{p}]", concat!($n, " {x}, ", $c), "movups [{p}], {x}", p = in(reg) &mut l, x = out(xmm_reg) _); }
        println!("{} {:016x} {:016x}", $n, l[0], l[1]);
    })* } }
    macro_rules! with { ($($n:literal)*) => { $({
        let mut l = [0x8123456789abcdefu64, 0xfedcba9876543210];
        unsafe { asm!("movups {x}, [{p}]", "movq {y}, {c}", concat!($n, " {x}, {y}"), "movups [{p}], {x}", p = in(reg) &mut l, c = in(reg) 5u64, x = out(xmm_reg) _, y = out(xmm_reg) _); }
        println!("{} {:016x} {:016x}", $n, l[0], l[1]);
    })* } }
    #[target_feature(enable = "avx2")]
    fn wide() {
        let mut l = [0x8123456789abcdefu64, 0xfedcba9876543210, 3, 0x8000000000000000];
        unsafe { asm!("vmovdqu ymm9, [{p}]", "vpsrldq ymm10, ymm9, 3", "vpsllq ymm10, ymm10, 4", "vmovd xmm1, {c:e}", "vpsrad ymm9, ymm9, xmm1", "vpxor ymm9, ymm9, ymm10", "vmovdqu [{p}], ymm9", p = in(reg) &mut l, c = in(reg) 7, out("ymm9") _, out("ymm10") _, out("xmm1") _); }
        println!("{l:x?}");
    }
    pub fn show() {
        by!("psrlw" 3 "psraw" 3 "psllw" 3 "psrld" 9 "psrad" 9 "pslld" 9 "psrlq" 33 "psllq" 33 "psrldq" 5 "pslldq" 5);
        with!("psrlw" "psraw" "psllw" "psrld" "psrad" "pslld" "psrlq" "psllq");
        if is_x86_feature_detected!("avx2") { unsafe { wide() } }
    }
}
#[cfg(target_arch = "x86_64")]
fn main() { x::show(); }
#[cfg(not(target_arch = "x86_64"))]
fn main() {}
