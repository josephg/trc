// `options(att_syntax)`.
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::{asm, global_asm, naked_asm};
    #[unsafe(naked)]
    extern "C" fn sum(p: *const u32, n: usize) -> u32 {
        naked_asm!("xorl %eax, %eax", "testq %rsi, %rsi", "je 2f", "1: addl -4(%rdi,%rsi,4), %eax # the last one", "decq %rsi", "jne 1b", "2: retq", options(att_syntax))
    }
    global_asm!(".globl twice", "twice: leaq (,%rdi,2), %rax", "ret", options(att_syntax));
    unsafe extern "C" { fn twice(x: u64) -> u64; }
    static WORDS: [u16; 4] = [1, 0xfffe, 3, 4];
    pub fn main() {
        println!("{}", sum([1u32, 2, 3, 4].as_ptr(), 4));
        let (mut a, b, c): (u64, u64, u64); (a, b) = (100, 7);
        let mut low = 1u32;
        let mut mem = [5u64, 6];
        unsafe {
            asm!("subq {b}, {a}", "movq $-1, {c}", "shrq $60, {c}", "addl $0x10, {low:e}", b = in(reg) b, a = inout(reg) a, c = out(reg) c, low = inout(reg) low, options(att_syntax));
            println!("{a} {c} {low} {}", twice(21));
            asm!("incq ({0})", "movl $9, 8({0})", "lock xaddq {1}, ({0})", "lock; decq 8({0})", in(reg) mem.as_mut_ptr(), inout(reg) 10u64 => _, options(att_syntax, nostack));
            println!("{mem:?}");
            let (z, s, q): (u32, i64, i64);
            asm!("movzwl 2({p}), {z:e}", "movswq 2({p}), {s}", "movslq {z:e}, {q}", "movb $1, {z:l}", p = in(reg) WORDS.as_ptr(), z = out(reg) z, s = out(reg) s, q = out(reg) q, options(att_syntax, readonly));
            println!("{z:#x} {s} {q}");
            let (d, h, r): (f64, u64, u64);
            asm!("cvtsi2sdq {i}, {x}", "addsd {x}, {x}", "movq {x}, {h}", "cqto", "cmpq $3, {i}", "cmoveq {i}, {r}", "sete %al", i = in(reg) 3i64, x = out(xmm_reg) d, h = out(reg) h, r = inout(reg) 1u64 => r, out("rax") _, out("rdx") _, options(att_syntax));
            println!("{d} {h:#x} {r}");
            let mut to = [0u8; 4];
            asm!("rep movsb", inout("rcx") 4usize => _, inout("rsi") b"abcd".as_ptr() => _, inout("rdi") to.as_mut_ptr() => _, options(att_syntax));
            let t: u64;
            asm!("callq *{f}", "movabsq $0x123456789a, %rcx", f = in(reg) sum as extern "C" fn(*const u32, usize) -> u32, in("rdi") [40u32, 2].as_ptr(), in("rsi") 2usize, out("rcx") t, lateout("rax") a, clobber_abi("C"), options(att_syntax));
            println!("{to:?} {t:#x} {a}");
        }
    }
    // expect: 10
    // expect: 93 15 17 42
    // expect: [16, 8]
    // expect: 0xff01 -2 65534
    // expect: 6 0x4018000000000000 3
    // expect: [97, 98, 99, 100] 0x123456789a 42
}
#[cfg(target_arch = "x86_64")]
use x::main;
#[cfg(not(target_arch = "x86_64"))]
fn main() {}
