// `.p2align` in assembly means the address, also on arm64, where code begins at each multiple of 4. See also
// run_linux/asm_align.rs.
#[cfg(target_arch = "aarch64")]
fn low_bits<const N: usize>(x: &mut [u64; N]) -> u64 {
    let mut out: u64;
    for y in x.iter_mut() {
        *y += N as u64;
    }
    unsafe {
        std::arch::asm!("adr {0}, 2f", "b 3f", ".p2align 6", "2:", "nop", "3:", "add {0}, {0}, {1}", out(reg) out, in(reg) x[0]);
    }
    (out - x[0]) % 64
}
#[cfg(not(target_arch = "aarch64"))]
fn low_bits<const N: usize>(_: &mut [u64; N]) -> u64 {
    0
}

fn main() {
    println!("{} {} {}", low_bits(&mut [1]), low_bits(&mut [1, 2]), low_bits(&mut [1, 2, 3]));
}
