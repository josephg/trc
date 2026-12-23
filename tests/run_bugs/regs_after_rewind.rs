// The place of `^=` on 128 bits is made again after the value: locals of the first try start behind those of the second, and must not take registers of others.
extern "C" { fn putchar(c: i32) -> i32; }
fn mix(a: u64, b: u64) -> u64 { a & b & 0 }
static G2: [S1; 4] = [S1 { f0: None, f1: S0 { f0: 1.0, f1: [1.0; 4], f2: true }, f2: [0.0; 4] }, S1 { f0: None, f1: S0 { f0: 1.0, f1: [1.0; 4], f2: true }, f2: [0.0; 4] }, S1 { f0: None, f1: S0 { f0: 1.0, f1: [1.0; 4], f2: true }, f2: [0.0; 4] }, S1 { f0: None, f1: S0 { f0: 1.0, f1: [1.0; 4], f2: true }, f2: [0.0; 4] }];
#[inline(never)]
unsafe fn f4(p0: u32, p1: i64, p2: S0, p3: Option<u32>, p4: S1, p5: i32, p6: u32, mut p7: u64, mut p8: u32) -> u64 {
    let mut a38: [u128; 4] = [0, 0, 0, 0]; let a38p = &raw mut a38;
    let mut a39: [S1; 4] = [G2[0], G2[1], G2[2], G2[3]]; let a39p = &raw mut a39;
    (*a38p)[({
        if ({ let mut n43 = 0; loop { n43 += 1; { break (*a39p)[(p8 as u8) as usize].f1.f2 } } }) {}
        p7 = 0;
        ({ let mut n44 = 0; loop { n44 += 1; { break p4.f1.f1[(p1 as u64) as usize] as u8 } } })
    }) as usize] ^= 5;
    p8 = (p0 & p0) >> 2u32;
    let mut h = 1u64;
    h = mix(h, p0 as u64);
    h + a38[0] as u64
}
#[derive(Clone, Copy)] struct S0 { f0: f32, f1: [f32; 4], f2: bool }
#[derive(Clone, Copy)] struct S1 { f0: Option<&'static u64>, f1: S0, f2: [f64; 4] }
fn main() {
    let s = S0 { f0: 0.0, f1: [0.0; 4], f2: true };
    unsafe { putchar(48 + f4(1, 0, s, Some(0), S1 { f0: None, f1: s, f2: [0.0; 4] }, 0, 0, 0, 0) as i32); putchar(10); }
}
