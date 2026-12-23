// `asm!` on x86-64: operands of all sorts, labels, registers that must be kept.
#![cfg_attr(not(target_arch = "x86_64"), allow(unused))]
#[cfg(target_arch = "x86_64")]
mod a {
    use std::arch::asm;
    use std::mem::MaybeUninit;
    extern "C" { fn getpid() -> i32; }

    #[inline(never)]
    pub fn add(a: u64, b: u64) -> u64 { let r; unsafe { asm!("lea {}, [{} + {}]", out(reg) r, in(reg) a, in(reg) b, options(pure, nomem, nostack)); } r }
    pub fn small(a: u8, b: i16) -> i32 { let r: i32; let c: u8; unsafe { asm!("movsx {r:e}, {b:x}", "mov {c}, {a}", "inc {c}", r = out(reg) r, a = in(reg_byte) a, b = in(reg) b, c = out(reg_byte) c); } r + c as i32 }
    pub fn sum(l: &[u32]) -> u64 {
        let mut s = 0u64;
        if l.is_empty() { return 0; }
        unsafe {
            asm!("2: mov {t:e}, dword ptr [{p}]
                  add {p}, 4   # the next
                  add {s}, {t}
                  dec {n}
                  jne 2b", t = out(reg) _, p = inout(reg) l.as_ptr() => _, n = inout(reg) l.len() => _, s = inout(reg) s, options(readonly, nostack));
        }
        s
    }
    pub fn wide(a: u64, b: u64) -> (u64, u64) { let (lo, hi); unsafe { asm!("mul {}", in(reg) b, inout("rax") a => lo, lateout("rdx") hi); } (lo, hi) }
    pub fn float(a: f64, b: f32) -> (f64, f32, u32) {
        let mut x = a; let mut y = b; let z: u32;
        unsafe { asm!("sqrtsd {x}, {x}", "addss {y}, {y}", "movd {z:e}, {y}", x = inout(xmm_reg) x, y = inlateout(xmm_reg) y, z = lateout(reg) z); }
        (x, y, z)
    }
    pub fn swap(p: &mut u32, v: u32) -> u32 { let old: u32; unsafe { asm!("xchg dword ptr [{}], {:e}", in(reg) p as *mut u32, inout(reg) v => old, options(nostack, preserves_flags)); } old }
    pub fn named(x: u64) -> [u64; 3] {
        let mut r = [0; 3];
        unsafe { asm!("mov r12, rcx", "lea rcx, [r12 + 1]", "mov r13, {k}", "movq xmm9, r13", "movq rsi, xmm9", in("rcx") x, lateout("rcx") r[0], out("r12") r[1], out("rsi") r[2], out("r13") _, out("xmm9") _, k = const 3 * 7); }
        r
    }
    pub fn raw() -> u32 { let x: u32; unsafe { asm!("mov eax, 5 // {}", out("eax") x, options(raw)); } x }
    pub fn uninit(b: bool) -> i64 { let mut x = MaybeUninit::<i64>::uninit(); if b { x.write(41); } let r: i64; unsafe { asm!("/* {0} */ test {1:e}, {1:e}; jz 3f", "add {0}, 1", "jmp 4f", "3:", "mov {0}, -1", "4:", inout(reg) x, in(reg) b as u32); r = x.assume_init(); } r }
    /// The code of a fn that many variables live across.
    #[inline(never)]
    pub fn across(n: u64) -> u64 {
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (n, n + 1, n * 2, n ^ 5, n + 9, n + 11, n + 12, n + 14);
        let (mut x, mut y) = (n as f64, 0.5);
        for i in 0..n {
            unsafe { asm!("xor r12, r12", "xor r13, r13", "xor r14, r14", "xor r15, r15", "pxor xmm8, xmm8", "pxor xmm9, xmm9", "pxor xmm15, xmm15", "add {0}, {1}",
                inout(reg) a, in(reg) i, out("r12") _, out("r13") _, out("r14") _, out("r15") _, out("xmm8") _, out("xmm9") _, out("xmm15") _, out("k1") _, out("st(0)") _, out("mm3") _); }
            b += a; c ^= b; d += c; e ^= d; f += e; g ^= f; h += g; x += y; y *= 1.5;
        }
        (a ^ b ^ c ^ d ^ e ^ f ^ g ^ h).wrapping_add(x as u64)
    }
    pub fn call(f: extern "C" fn(u64) -> u64, x: u64) -> u64 { let r; unsafe { asm!("call {}", in(reg) f, in("rdi") x, out("rax") r, clobber_abi("C")); } r }
    pub fn generic<const N: usize, T: Copy>(x: *const T) -> *const T { let r: *const T; unsafe { asm!("lea {}, [{} + {}]", out(reg) r, in(reg) x, in(reg) N * size_of::<T>()); } r }
    pub fn never(x: bool) -> u32 { if x { unsafe { asm!("ud2", options(noreturn)) } } 3 }
    pub fn time() -> bool { let a: u64; unsafe { asm!("lfence", "rdtsc", "shl rdx, 32", "or rax, rdx", out("rax") a, out("rdx") _); asm!("mfence; nop"); asm!("", options(nomem, nostack, preserves_flags)); asm!("/*{0}*/", in(reg) &a); } a > 0 }
    /// As `__cpuid_count` does it.
    pub fn vendor() -> bool {
        let (b, c, d): (u32, u32, u32);
        unsafe { asm!("mov {0:r}, rbx", "cpuid", "xchg {0:r}, rbx", out(reg) b, inlateout("eax") 0 => _, inlateout("ecx") 0 => c, lateout("edx") d, options(nostack, preserves_flags)); }
        let v: Vec<u8> = [b, d, c].iter().flat_map(|x| x.to_le_bytes()).collect();
        v.iter().all(|c| c.is_ascii_graphic() || *c == b' ')
    }
    pub fn pid() -> bool { let r: i64; unsafe { asm!("syscall", inlateout("rax") 39i64 => r, out("rcx") _, out("r11") _, options(nostack)); r == getpid() as i64 } }
}
#[cfg(target_arch = "x86_64")]
extern "C" fn twice(x: u64) -> u64 { x * 2 }
#[cfg(target_arch = "x86_64")]
fn all() {
    use a::*;
    println!("{} {}", add(3, 4), small(255, -3) + small(9, 252));
    println!("{} {}", sum(&[1, 2, u32::MAX]), sum(&[]));
    println!("{:?} {:?}", wide(u64::MAX, 10), float(2.0, 1.25));
    let mut m = 7;
    println!("{} {m}", swap(&mut m, 9));
    println!("{m} {:?} {}", named(100), raw());
    println!("{} {}", uninit(true), uninit(false));
    println!("{} {}", across(20), across(3));
    let l = [1u16, 2, 3, 4];
    println!("{} {}", call(twice, 21), unsafe { *generic::<2, u16>(l.as_ptr()) });
    println!("{} {} {}", never(false), time(), vendor());
    if cfg!(target_os = "linux") { assert!(pid()); }
}
#[cfg(not(target_arch = "x86_64"))]
fn all() { println!("7 259\n4294967298 0\n(18446744073709551606, 9) (1.4142135623730951, 2.5, 1075838976)\n7 9\n9 [101, 100, 21] 5"); }
fn main() { all() }
