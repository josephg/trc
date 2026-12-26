// Names in quotes, `.word` of 16 bits as on the 8086, and numbers of labels that are there more than once
// (private-gemm-x86).
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::{asm, global_asm};
    global_asm!(
        ".globl \"asm_words\"",
        "\"asm_words\":",
        "lea rax, [rip + \"asm_words_data\"]",
        "movzx eax, word ptr [rax + 2 * rdi]",
        "ret",
        ".p2align 1",
        "\"asm_words_data\":",
        ".word 7, 0b1010, 300",
    );
    extern "C" {
        fn asm_words(i: usize) -> u32;
    }
    pub fn go() {
        unsafe {
            println!("{} {} {}", asm_words(0), asm_words(1), asm_words(2));
        }
        let mut n = 3u32;
        unsafe {
            asm!(
                "jmp 2f",
                "3:",
                "add {n:e}, 100",
                "2:",
                "add {n:e}, 10",
                "cmp {n:e}, 200",
                "jb 3b",
                "jmp 2f",
                "ud2",
                "2:",
                "add {n:e}, 1",
                n = inout(reg) n,
            );
        }
        println!("{n}");
    }
}
fn main() {
    #[cfg(target_arch = "x86_64")]
    x::go();
}
