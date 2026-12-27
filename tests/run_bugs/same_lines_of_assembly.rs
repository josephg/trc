// Lines that say the same are encoded once, unless they name a label: that is another distance each time.
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
fn sum(n: u64) -> u64 {
    let mut total = 0u64;
    unsafe {
        asm!(
            "mov {i}, {n}",
            "2: add {total}, {i}",
            "dec {i}",
            "jnz 2b",
            "mov {i}, {n}",
            "2: add {total}, {i}",
            "add {total}, 1; add {total}, 1",
            "dec {i}",
            "jnz 2b",
            "lea {i}, [rip + 3f]",
            "mov {i:e}, dword ptr [{i}]",
            "add {total}, {i}",
            "lea {i}, [rip + 3f]",
            "mov {i:e}, dword ptr [{i}]",
            "add {total}, {i}",
            "jmp 4f",
            "3: .long 1000",
            ".long 1000",
            "4:",
            total = inout(reg) total,
            i = out(reg) _,
            n = in(reg) n,
        );
    }
    total
}
#[cfg(target_arch = "aarch64")]
fn sum(n: u64) -> u64 {
    let mut total = 0u64;
    unsafe {
        asm!(
            "mov {i}, {n}",
            "2: add {total}, {total}, {i}",
            "subs {i}, {i}, #1",
            "b.ne 2b",
            "mov {i}, {n}",
            "2: add {total}, {total}, {i}",
            "add {total}, {total}, #1",
            "add {total}, {total}, #1",
            "subs {i}, {i}, #1",
            "b.ne 2b",
            "adr {i}, 3f",
            "ldr {i:w}, [{i}]",
            "add {total}, {total}, {i}",
            "adr {i}, 3f",
            "ldr {i:w}, [{i}]",
            "add {total}, {total}, {i}",
            "b 4f",
            "3: .long 1000",
            "4:",
            total = inout(reg) total,
            i = out(reg) _,
            n = in(reg) n,
        );
    }
    total
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn sum(n: u64) -> u64 {
    n * (n + 1) + 2 * n + 2000
}
fn main() {
    println!("{} {}", sum(3), sum(100));
}
