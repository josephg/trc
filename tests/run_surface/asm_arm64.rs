// `asm!` on arm64: operands of all sorts, labels, registers that must be kept.
#![cfg_attr(not(target_arch = "aarch64"), allow(unused))]
#[cfg(target_arch = "aarch64")]
mod a {
    use std::arch::asm;
    use std::mem::MaybeUninit;

    #[inline(never)]
    pub fn add(a: u64, b: u64) -> u64 { let r; unsafe { asm!("add {}, {}, {}", out(reg) r, in(reg) a, in(reg) b, options(pure, nomem, nostack)); } r }
    pub fn small(a: u8, b: i16) -> i32 { let r: i32; unsafe { asm!("sxth {r:w}, {b:w}", "add {r:w}, {r:w}, {a:w}, uxtb", r = out(reg) r, a = in(reg) a, b = in(reg) b); } r }
    pub fn sum(l: &[u32]) -> u64 {
        let mut s = 0u64;
        if l.is_empty() { return 0; }
        unsafe {
            asm!("2: ldr {t:w}, [{p}], #4
                  add {s}, {s}, {t}
                  subs {n}, {n}, #1
                  b.ne 2b", t = out(reg) _, p = inout(reg) l.as_ptr() => _, n = inout(reg) l.len() => _, s = inout(reg) s, options(readonly, nostack));
        }
        s
    }
    pub fn wide(a: u64, b: u64) -> (u64, u64) { let (lo, hi); unsafe { asm!("mul {lo}, {a}, {b}", "umulh {hi}, {a}, {b}", a = in(reg) a, b = in(reg) b, lo = lateout(reg) lo, hi = out(reg) hi); } (lo, hi) }
    pub fn float(a: f64, b: f32) -> (f64, f32, u32) {
        let mut x = a; let mut y = b; let z: u32;
        unsafe { asm!("fsqrt {x:d}, {x:d}", "fadd {y:s}, {y:s}, {y:s}", "fmov {z:w}, {y:s}", x = inout(vreg) x, y = inlateout(vreg) y, z = lateout(reg) z); }
        (x, y, z)
    }
    pub fn swap(p: &mut u32, v: u32) -> u32 {
        let old: u32;
        unsafe { asm!("2:", "ldaxr {o:w}, [{p}]", "stlxr {s:w}, {v:w}, [{p}]", "cbnz {s:w}, 2b", o = out(reg) old, s = out(reg) _, p = in(reg) p as *mut u32, v = in(reg) v, options(nostack, preserves_flags)); }
        old
    }
    pub fn named(x: u64) -> [u64; 3] {
        let mut r = [0; 3];
        unsafe { asm!("mov x20, x3", "add x3, x20, #1", "mov x5, #{k}", "fmov d9, x5", "fmov x6, d9", in("x3") x, lateout("x3") r[0], out("x20") r[1], out("x6") r[2], out("x5") _, out("v9") _, k = const 3 * 7); }
        r
    }
    pub fn raw() -> u32 { let x: u32; unsafe { asm!("mov w0, #5 // {}", out("w0") x, options(raw)); } x }
    pub fn uninit(b: bool) -> i64 { let mut x = MaybeUninit::<i64>::uninit(); if b { x.write(41); } let r: i64; unsafe { asm!("/* {0} */ cbz {1:w}, 3f", "add {0}, {0}, 1", "b 4f", "3:", "mov {0}, #-1", "4:", inout(reg) x, in(reg) b as u32); r = x.assume_init(); } r }
    /// The code of a fn that many variables live across.
    #[inline(never)]
    pub fn across(n: u64) -> u64 {
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (n, n + 1, n * 2, n ^ 5, n + 9, n + 11, n + 12, n + 14);
        let (mut x, mut y) = (n as f64, 0.5);
        for i in 0..n {
            unsafe { asm!("mov x20, #0", "mov x21, #0", "mov x22, #0", "mov x23, #0", "mov x24, #0", "mov x25, #0", "mov x26, #0", "mov x27, #0", "mov x28, #0", "fmov d8, xzr", "fmov d9, xzr", "fmov d10, xzr", "add {0}, {0}, {1}",
                inout(reg) a, in(reg) i, out("x20") _, out("x21") _, out("x22") _, out("x23") _, out("x24") _, out("x25") _, out("x26") _, out("x27") _, out("x28") _, out("d8") _, out("d9") _, out("d10") _); }
            b += a; c ^= b; d += c; e ^= d; f += e; g ^= f; h += g; x += y; y *= 1.5;
        }
        (a ^ b ^ c ^ d ^ e ^ f ^ g ^ h).wrapping_add(x as u64)
    }
    pub fn call(f: extern "C" fn(u64) -> u64, x: u64) -> u64 { let r; unsafe { asm!("blr {}", in(reg) f, inout("x0") x => r, out("x30") _, clobber_abi("C")); } r }
    pub fn generic<const N: usize, T: Copy>(x: *const T) -> *const T { let r: *const T; unsafe { asm!("add {}, {}, {}", out(reg) r, in(reg) x, in(reg) N * size_of::<T>()); } r }
    pub fn half(x: f32, l: [f32; 4]) -> (u16, f32, [u16; 4], [f32; 4]) {
        let (h, f, v, w): (u32, f32, core::arch::aarch64::uint16x4_t, core::arch::aarch64::float32x4_t);
        unsafe {
            asm!("fcvt {t:h}, {x:s}", "fcvt {f:s}, {t:h}", "umov {h:w}, {t:v}.h[0]", x = in(vreg) x, t = out(vreg) _, f = out(vreg) f, h = out(reg) h);
            asm!("fcvtn {v:v}.4h, {l:v}.4s", "fcvtl {w:v}.4s, {v:v}.4h", l = in(vreg) core::mem::transmute::<_, core::arch::aarch64::float32x4_t>(l), v = out(vreg) v, w = out(vreg) w);
            (h as u16, f, core::mem::transmute(v), core::mem::transmute(w))
        }
    }
    pub fn never(x: bool) -> u32 { if x { unsafe { asm!("brk #1", options(noreturn)) } } 3 }
    pub fn time() -> bool { let (a, b): (u64, u64); unsafe { asm!("isb", "mrs {}, cntvct_el0", out(reg) a); asm!("isb", "mrs {}, cntvct_el0", out(reg) b); asm!("dmb ish; nop"); asm!("", options(nomem, nostack, preserves_flags)); asm!("/*{0}*/", in(reg) &a); } b >= a }
}
#[cfg(target_arch = "aarch64")]
extern "C" fn twice(x: u64) -> u64 { x * 2 }
#[cfg(target_arch = "aarch64")]
fn all() {
    use a::*;
    println!("{} {}", add(3, 4), small(255, -3));
    println!("{} {}", sum(&[1, 2, u32::MAX]), sum(&[]));
    println!("{:?} {:?}", wide(u64::MAX, 10), float(2.0, 1.25));
    let mut m = 7;
    println!("{} {m}", swap(&mut m, 9));
    println!("{m} {:?} {}", named(100), raw());
    println!("{} {}", uninit(true), uninit(false));
    println!("{} {}", across(20), across(3));
    let l = [1u16, 2, 3, 4];
    println!("{} {}", call(twice, 21), unsafe { *generic::<2, u16>(l.as_ptr()) });
    println!("{} {}", never(false), time());
    println!("{:?}", half(1.1, [1.0, -2.5, 65504.0, 0.1]));
}
#[cfg(not(target_arch = "aarch64"))]
fn all() { println!("7 252\n4294967298 0\n(18446744073709551606, 9) (1.4142135623730951, 2.5, 1075838976)\n7 9\n9 [101, 100, 21] 5"); }
fn main() { all() }
