extern "C" { fn putchar(c: i32) -> i32; }
fn pc(c: u8) { unsafe { putchar(c as i32); } } fn hx(mut n: u128) { let mut b = [0u8; 32]; let mut i = 0; loop { b[i] = b"0123456789abcdef"[(n & 15) as usize]; n >>= 4; i += 1; if n == 0 { break; } } while i > 0 { i -= 1; pc(b[i]); } pc(b' '); }
fn bits(x: f64) { hx(unsafe { *(&x as *const f64 as *const u64) } as u128); } fn b32(x: f32) { hx(unsafe { *(&x as *const f32 as *const u32) } as u128); }
fn sqrt(x: f64) -> f64 { let mut g = x / 2.0; for _ in 0..30 { g = 0.5 * (g + x / g); } g } fn gcd(a: u128, b: u128) -> u128 { if b == 0 { a } else { gcd(b, a % b) } }
#[derive(Clone, Copy, PartialEq, PartialOrd, Default)] struct V { x: f64, y: f32, z: i128 } const PI: f64 = 3.14159265358979323846; static T: [f32; 4] = [0.1, 1e10, -0.0, 1.5e-45]; const H: u128 = 0xdead_beef_0123_4567_89ab_cdef_0011_2233 / 3 + (PI * 1e20) as u128;
fn poly<T: Copy + std::ops::Mul<Output = T> + std::ops::Add<Output = T>>(x: T, a: T, b: T) -> T { x * x * a + x * b + a }
fn cls(x: f64) -> u8 { match x { 0.0 => 0, 1.0..=2.5 => 1, f64::INFINITY => 2, x if x != x => 3, _ => 4 } } fn c128(x: i128) -> u8 { match x { i128::MIN..=-1 => 0, 0 => 1, 1..=0xffff_ffff_ffff_ffff_ffff => 2, _ => 3 } }
fn main() {
    bits(sqrt(2.0)); bits(PI * 1e100 - 1.0 / 3.0); bits(7.5 % -2.0); bits(-7.25 % 2.0); b32(0.1 + 0.2); bits(0.1f32 as f64); b32(16777217.0f64 as f32); bits(u64::MAX as f64); b32(i128::MIN as f32); pc(b'\n');
    let big = 1e300 * 1e10; let nan = big - big; for x in [300.7, -5.5, 1e40, -1e40, big, nan].iter() { hx(*x as u8 as u128); hx(*x as i32 as u32 as u128); hx(*x as i128 as u128); hx(cls(*x) as u128); } hx(cls(0.0) as u128 * 10 + cls(2.5) as u128); pc(b'\n');
    hx((nan == nan) as u128 + (nan != nan) as u128 * 2 + (nan < 1.0) as u128 * 4 + (!(nan >= 1.0)) as u128 * 8 + (0.0 == -0.0) as u128 * 16); hx(H); hx(gcd(H, 3 << 70)); let m = -170141183460469231731687303715884105728i128; hx((m >> 100) as u128); hx((m / 1_000_000_007) as u128); hx((m % 1_000_000_007) as u128); hx(1u128 << 127 | 5); pc(b'\n');
    let v = V { x: 1.5, y: 2.5, z: -3 }; let w = V { z: 4, ..v }; hx((v < w) as u128 + (v == v) as u128 * 2 + (V::default() == V { x: -0.0, y: 0.0, z: 0 }) as u128 * 4); bits(poly(1.5, 2.0, 3.0)); b32(poly(1.5f32, 2.0, 3.0)); hx(poly(1i128 << 40, 3, -7) as u128); for t in T.iter() { b32(*t); } for x in [m, 0, 5, i128::MAX].iter().skip(1) { hx(c128(*x) as u128); } let t = (1.5, 2); bits(t.0); let n = ((1, 2.5), 3); bits(n.0.1); pc(b'\n');
    let mut s = 0.0f64; let mut k = 1.0; while k < 1000.0 { s += 1.0 / (k * k); k += 1.0; } bits(s); let mut f = 1u128; for i in 1..=34u128 { f *= i; } hx(f); hx((f as f64) as u128); bits(f as f64); hx('é' as u128); hx(0b1010_1010u8 as i8 as i128 as u128); pc(b'\n');
}
