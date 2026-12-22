// i128 and u128: operators, casts, constants, comparisons, patterns, loops, inference.
extern "C" { fn putchar(c: i32) -> i32; }
fn hex(v: u64) { let mut i = 60; loop { let d = (v >> i) as u32 & 15; unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); } if i == 0 { break; } i -= 4; } }
fn u(v: u128) { hex((v >> 64) as u64); hex(v as u64); unsafe { putchar(32); } }
fn i(v: i128) { u(v as u128); }
fn n(v: u64) { hex(v); unsafe { putchar(32); } }
fn nl() { unsafe { putchar(10); } }
fn b(v: bool) { unsafe { putchar(48 + v as i32); } }
const K: u128 = 0x0123_4567_89ab_cdef_fedc_ba98_7654_3210;
const US: [u128; 12] = [0, 1, 2, 7, 0xffff_ffff_ffff_ffff, 0x1_0000_0000_0000_0000, 0x1_0000_0000_0000_0001, K, u128::MAX, 1 << 127, 340282366920938463463374607431768211454, 1_000_000_000_000_000_000_000];
const IS: [i128; 10] = [0, 1, -1, 7, -7, i128::MAX, i128::MIN, 0x7fff_ffff_ffff_ffff, -0x8000_0000_0000_0000, -170141183460469231731687303715884105728];
static S: i128 = -5 * 1_000_000_000_000_000_000_000 / 7 % 1000; static T: u128 = (K >> 3 | K << 100) ^ !K & 0xff; static F: f64 = K as f64; static G: u128 = 1.5e30 as u128; static H: i128 = -1e10f32 as i128; const C: bool = K > 5 && -1i128 < 0;
fn arith(x: u128, y: u128) {
    u(x.wrapping_add(y)); u(x.wrapping_sub(y)); u(x.wrapping_mul(y)); u(x.wrapping_neg()); u(!x); u(x & y); u(x | y); u(x ^ y); if y != 0 { u(x / y); u(x % y); }
    b(x == y); b(x != y); b(x < y); b(x > y); b(x <= y); b(x >= y);
    if x < y { b(true) } else { b(false) } if x >= y && x != 0 { b(true) } nl();
    let (p, q) = (x as i128, y as i128);
    if q != 0 && !(q == -1 && p == i128::MIN) { i(p / q); i(p % q); } b(p < q); b(p > q); b(p <= q); b(p >= q); if p < q { b(true) }
    if x >> 64 == 0 && y >> 64 == 0 { u(x * y); } if p >> 60 == 0 && q >> 60 == 0 { i(p.wrapping_mul(q) - p + q); } nl();
}
fn shifts(x: u128) { let mut k = 0; while k < 128 { u(x << k); u(x >> k); i(x as i128 >> k); u(x << (k as u128)); u(x >> k as i8); k += 5; } u(x << 0); u(x << 1); u(x << 63); u(x << 64); u(x << 65); u(x >> 1); u(x >> 63); u(x >> 64); u(x >> 127); i(x as i128 >> 64); i(x as i128 >> 100); i(x as i128 >> 3); nl(); }
fn casts(x: u128) {
    n(x as u8 as u64); n(x as i8 as u64); n(x as i16 as u64); n(x as u32 as u64); n(x as i32 as u64); n(x as i64 as u64); n(x as usize as u64); unsafe { let d = x as f64; n(*(&d as *const f64 as *const u64)); let d = x as i128 as f64; n(*(&d as *const f64 as *const u64)); let d = x as f32; n(*(&d as *const f32 as *const u32) as u64); let d = x as i128 as f32; n(*(&d as *const f32 as *const u32) as u64); }
    u(x as u8 as u128); i(x as i8 as i128); u(x as i16 as u128); i(x as u32 as i128); i(x as i32 as i128); i(x as i64 as i128); u(x as u64 as u128); u((x == 5) as u128); u('x' as u128); i(b'y' as i128); nl();
}
fn from(x: f64) { u(x as u128); i(x as i128); u(x as f32 as u128); i(x as f32 as i128); }
#[repr(C)] #[derive(Clone, Copy)] struct P { a: u8, b: i128, c: u16 }
enum E { A(u128), B { x: u8, y: i128 }, C }
fn pat(x: i128) -> i32 { match x { 0 => 1, -1 => 2, 5..=9 => 3, i128::MIN => 4, 170141183460469231731687303715884105727 => 5, -100..=-50 => 6, _ => 7 } }
fn en(e: &E) -> i128 { match e { E::A(5) => 55, E::A(v) => *v as i128, E::B { x, y } => *y + *x as i128, E::C => -1 } }
fn id<T>(x: T) -> T { x } fn pick<T: Copy>(a: &[T], k: usize) -> T { a[k] }
fn many(a: i128, b: u8, c: u128, d: &i128, e: i128, f: i128, g: u128) -> (i128, u8, u128) { (a + *d + e * f, b + 1, c + g) }
fn late() -> i128 { let x = 5; let mut y = x + 1; y = y * 3; let z = [x, 2, 3]; let w: i128 = y; w + z[0] - z[2] }
fn late2(c: bool) -> u128 { let mut t = 0; let mut k = 1; while k < 200 { t += k * k; k += 7; } if c { t } else { 340282366920938463463374607431768211455 } }
fn clo(x: u128) -> u128 { let k = x + 1; let mut m = 0; let mut f = |y: u128| { m += y; k * y }; let r = f(3) + f(4); r + m }
fn main() {
    let mut k = 0; while k < US.len() { let mut j = 0; while j < US.len() { arith(US[k], US[j]); j += 1; } shifts(US[k]); casts(US[k]); k += 1; }
    k = 0; while k < IS.len() { let mut j = 0; while j < IS.len() { arith(IS[k] as u128, IS[j] as u128); j += 1; } shifts(IS[k] as u128); casts(IS[k] as u128); n(pat(IS[k]) as u64); k += 1; }
    let mut x = 0x9e3779b97f4a7c15u64; k = 0;
    while k < 400 { let mut l = [0u128; 2]; let mut j = 0; while j < 4 { x ^= x << 13; x ^= x >> 7; x ^= x << 17; l[j / 2] = l[j / 2] << 64 | x as u128; j += 1; } let s = x as u32 % 120; arith(l[0] >> s, l[1] >> (x >> 40) as u32 % 120); casts(l[0] >> s); casts((l[0] as i128 >> s) as u128); k += 1; }
    i(S); u(T); unsafe { n(*(&F as *const f64 as *const u64)); } u(G); i(H); b(C); nl();
    from(0.0); from(-0.5); from(1.99); from(-1e20); from(1e38); from(-1.7e38); from(3.4028235e38); from(1e39); from(-1e39); from(0.0 / 0.0); from(18446744073709551616.0); from(123456789012345678901234567890.0); nl();
    let p = P { a: 1, b: -2, c: 3 }; let mut q = p; q.b -= 5; q.b *= -3; q.b <<= 70; q.b |= 1; q.b /= 3; i(q.b); i(p.b); n((q.a as u16 + q.c) as u64); n(size() as u64); n(&p.b as *const i128 as usize as u64 % 16); nl();
    i(en(&E::A(5))); i(en(&E::A(6))); i(en(&E::B { x: 3, y: -9 })); i(en(&E::C)); i(id(-7i128)); u(pick(&US, 7)); let r = many(1, 2, 3, &4, 5, 6, 7); i(r.0); n(r.1 as u64); u(r.2); nl();
    i(late()); u(late2(true)); u(late2(false)); u(clo(10)); nl();
    for a in 0..3u128 { u(a); } for a in -2..=1i128 { i(a); } let top = 1u128 << 64; for a in top - 1..top + 2 { if a == top { continue; } u(a); } for a in 254..=255 { u(a + 0u128); } nl();
    let f = u128::wrapping_add; u(f(u128::MAX, 5)); let g = |a, b| a + b; i(g(5i128, 6)); let s = [1i128; 5]; let mut t = 0; for a in 0..5 { t += s[a] << a; } i(t); n(1u64 << 5u128); let z = (3u8, -4i128); i(z.1); i(-z.1); u(5 as u128 + K); i(-(5 as i128)); nl();
}
fn size() -> usize { core::mem::size_of::<P>() + core::mem::size_of::<E>() * 1000 }
