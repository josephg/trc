// `.p2align` in assembly means the address, not the distance from where the text begins: `movaps` reads only from
// places that are aligned.
use std::arch::{asm, global_asm};

macro_rules! tables {
    ($($name:ident $odd:literal)*) => {$(
        global_asm!(
            concat!(".globl ", stringify!($name)),
            concat!(stringify!($name), ":"),
            "movaps xmm0, [rip + 3f]",
            "movd eax, xmm0",
            "ret",
            concat!(".zero ", $odd, ", 0xcc"),
            ".p2align 6",
            "3:",
            ".octa 5, 6, 0xffffffffffffffffffffffffffffffff",
        );
        extern "C" {
            fn $name() -> u32;
        }
    )*};
}
tables!(first 1 second 2 third 3 fourth 7);

/// The code before the assembly is of another length for each `N`.
fn near<const N: usize>(x: &mut [u32; N]) -> u32 {
    let mut out: u32;
    for y in x.iter_mut() {
        *y += N as u32;
    }
    unsafe {
        asm!(
            "movaps xmm1, [rip + 2f]",
            "movd {0:e}, xmm1",
            "add {0:e}, {1:e}",
            "jmp 4f",
            ".p2align 5",
            "2:",
            ".int 7, 0, 0, 0",
            "4:",
            out(reg) out,
            in(reg) x[0],
            out("xmm1") _,
        );
    }
    out
}

fn main() {
    unsafe { println!("{} {} {} {}", first(), second(), third(), fourth()) };
    println!("{} {} {}", near(&mut [1]), near(&mut [1, 2]), near(&mut [1, 2, 3]));
}
