// flags: -O -C debug-assertions=on
// Values known when compiling: floats have the same bits as at run time, tests that are decided, what is known behind a join and in a loop.
extern "C" { fn putchar(c: i32) -> i32; }
fn mix(h: u64, x: u64) -> u64 { (h ^ x).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(23) }
fn show(h: u64) { let mut i = 60; loop { let d = (h >> i & 15) as i32; unsafe { putchar(if d > 9 { 87 + d } else { 48 + d }); } if i == 0 { break; } i -= 4; } unsafe { putchar(10); } }
static mut H: u64 = 0;
fn p(x: u64) { unsafe { H = mix(H, x); } }
fn end() { unsafe { show(H); H = 0; } }
#[inline(never)] fn b<T>(x: T) -> T { x }
fn f(x: f64) { p(if x.is_nan() { 7 } else { x.to_bits() }); }
fn g(x: f32) { p(if x.is_nan() { 7 } else { x.to_bits() as u64 }); }
#[inline(always)] fn all(a: f64, c: f64) { f(a + c); f(a - c); f(a * c); f(a / c); f(a % c); f(-a); f(a as f32 as f64); g(a as f32 * c as f32); g(a as f32 / c as f32); g(c as f32 - a as f32);
    p((a < c) as u64 | ((a <= c) as u64) << 1 | ((a == c) as u64) << 2 | ((a != c) as u64) << 3 | ((a > c) as u64) << 4 | ((a >= c) as u64) << 5);
    p(a as i8 as u64); p(a as u8 as u64); p(a as i32 as u64); p(a as u32 as u64); p(a as i64 as u64); p(a as u64); p(a as i64 as f64 as u64); p((a as u64 as f32).to_bits() as u64); }
macro_rules! pairs { ($($a:expr, $c:expr;)*) => { $( all($a, $c); let h = unsafe { H }; end(); all(b($a), b($c)); let k = unsafe { H }; end(); unsafe { putchar(if h == k { 61 } else { 33 }); putchar(10); } )* } }
fn sel(k: u32) -> u32 { if k > 5 { if k > 3 { 1 } else { 2 } } else if k == 5 { 3 } else if k != 5 { 4 } else { 5 } }
fn kind(k: u32) -> Option<u32> { if k < 3 { None } else { Some(k - 3) } }
fn main() {
    pairs! { 0.1, 0.2; 1.0, 3.0; -0.0, 0.0; 0.0, 0.0; 1e300, 1e300; 5e-324, 2.0; f64::INFINITY, 1.0; f64::INFINITY, f64::INFINITY; f64::NAN, 1.0; -7.5, 2.0; 1e10, -3.3; 255.9, 1e-40; 16777217.0, 0.1; 9.3e18, 1.9e19; }
    let mut i = 0; while i < 9 { p(sel(b(i)) as u64); p(kind(i).unwrap_or(50) as u64); i += 1; } p(sel(5) as u64 + sel(9) as u64 * 10 + sel(1) as u64 * 100); end();
    // Known before the loop, not in it.
    let mut a = 1u32; let mut c = 2u32; let mut s = 0; i = 0; while i < 6 { s = s * 3 + a; if i == 3 { a = c; } if a == 1 { c += 1; } i += 1; } p(s as u64); p(a as u64); p(c as u64);
    let z = if b(true) { 4 } else { 4 }; let y = if b(false) { a = 9; 1 } else { a = 9; 2 }; p(z + y * 10 + a as u64 * 100); end();
    let mut t = [0u32; 4]; let q = &mut t; q[0] = 5; let v = q[0]; q[b(0)] = 6; p((v * 10 + q[0]) as u64); let r = t[0]; t[1] = r; t[0] = 1; p((r * 100 + t[1] * 10 + t[0]) as u64); end();
    let mut n = 0u64; 'o: loop { let mut j = 0; loop { n += j; if n > 50 { break 'o; } if j > 4 { continue 'o; } j += 1; } } p(n);
    let mut x = b(1u8); let mut k = 0; let e = loop { x = x.wrapping_mul(3); k += 1; if x == 1 { break k; } if k > 300 { break 0; } }; p(e); end();
    let w = b(200u8); p((w as i8) as u64); p((w as i8 as i32 as u32) as u64); p((w as u32 as u8 == w) as u64); p(((w as u16) << 8) as i16 as i64 as u64); p((b(0x1_0000_0005u64) as u32 as u64) & 0xffff_ffff); end();
}
