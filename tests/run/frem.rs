// `%` of floats: at run time (a routine of the runtime) and in constants.
extern "C" { fn putchar(c: i32) -> i32; }
fn hex(v: u64) { let mut i = 60; loop { let d = (v >> i) as u32 & 15; unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); } if i == 0 { break; } i -= 4; } unsafe { putchar(32); } }
fn d(x: f64) { hex(if x != x { 0x7ff8 } else { unsafe { *(&x as *const f64 as *const u64) } }) }
fn s(x: f32) { hex(if x != x { 0x7fc0 } else { unsafe { *(&x as *const f32 as *const u32) as u64 } }) }
const INF: f64 = 1.0 / 0.0; const NAN: f64 = 0.0 / 0.0;
const DS: [f64; 24] = [0.0, -0.0, 1.0, -1.0, 0.1, 1.5, 2.5, -2.5, 255.0, 3.0, -129.0, 32768.0, 2147483648.0, 1e15, 4294967296.0, 9007199254740991.0, 1.7976931348623157e308, 2.2250738585072014e-308, 2.225073858507201e-308, 5e-324, 1.5e-323, 1e300, INF, NAN];
const FS: [f32; 14] = [0.0, -0.0, 1.0, -1.5, 0.1, 3.4028235e38, 1e-45, 7e-45, 1.1754944e-38, 127.5, 16777215.0, 3.0, 1.0 / 0.0, 0.0 / 0.0];
const K: f64 = 1e300 % 7.0; const L: f32 = -5.5 % 2.0; static M: [f32; 2] = [0.1 % 0.03, 1e-45 % 1e-44];
struct P { a: f64, b: f32 }
fn mix(a: f64, b: f64, n: i32) -> f64 { let mut r = a; let mut i = 0; while i < n { r = (r * 3.0 + i as f64) % b + r % 1.0; i += 1; } r + a % b * (b % a) }
fn main() {
    d(K); s(L); s(M[0]); s(M[1]); unsafe { putchar(10); }
    let mut i = 0; while i < DS.len() { let mut j = 0; while j < DS.len() { d(DS[i] % DS[j]); d(-DS[i] % DS[j]); d(DS[i] % -DS[j]); j += 1; } unsafe { putchar(10); } i += 1; }
    i = 0; while i < FS.len() { let mut j = 0; while j < FS.len() { s(FS[i] % FS[j]); s(-FS[i] % FS[j]); j += 1; } unsafe { putchar(10); } i += 1; }
    let mut x = 88172645463325252u64; i = 0;
    while i < 3000 {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17; let a = x; x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        // Any bits, then exponents that are close.
        let y = if i % 3 == 0 { x } else { x & 0x800f_ffff_ffff_ffff | (a >> 52 & 0x7ff ^ x >> 60 & 7 ) << 52 };
        let (p, q) = unsafe { (*(&a as *const u64 as *const f64), *(&y as *const u64 as *const f64)) };
        d(p % q); s(p as f32 % q as f32);
        let (g, h) = (a as u32, if i & 1 == 0 { y as u32 } else { a as u32 ^ (y as u32 & 0x80ff_ffff) });
        let (g, h) = unsafe { (*(&g as *const u32 as *const f32), *(&h as *const u32 as *const f32)) }; s(g % h); i += 1;
    }
    let mut p = P { a: 17.25, b: 9.5 }; p.a %= 5.0; p.b %= 4.0; let z = 7.5; let w = 1f32 + z % p.b; d(p.a); s(p.b); s(w); d(mix(12345.678, 9.25, 20)); d(mix(-1e10, 0.37, 50));
}
