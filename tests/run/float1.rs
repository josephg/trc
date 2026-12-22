// Arithmetic, comparisons and casts of floats, at run time and in constants.
extern "C" { fn putchar(c: i32) -> i32; }
fn hex(v: u64) { let mut i = 60; loop { let d = (v >> i) as u32 & 15; unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); } if i == 0 { break; } i -= 4; } unsafe { putchar(32); } }
fn nl() { unsafe { putchar(10); } }
fn b64(x: f64) -> u64 { unsafe { *(&x as *const f64 as *const u64) } }
fn b32(x: f32) -> u32 { unsafe { *(&x as *const f32 as *const u32) } }
// Which NaN it is does not matter.
fn d(x: f64) { hex(if x != x { 0x7ff8 } else { b64(x) }) }
fn s(x: f32) { hex(if x != x { 0x7fc0 } else { b32(x) as u64 }) }
const INF: f64 = 1.0 / 0.0; const NAN: f64 = 0.0 / 0.0;
const DS: [f64; 22] = [0.0, -0.0, 1.0, -1.0, 0.1, 1.5, 2.5, -2.5, 255.0, 256.5, -129.0, 32768.0, 2147483648.0, -2147483649.5, 4294967296.0, 9223372036854775807.0, -9223372036854775808.0, 18446744073709551615.0, 1e300, 5e-324, INF, NAN];
const FS: [f32; 16] = [0.0, -0.0, 1.0, -1.5, 0.1, 3.4028235e38, 1e-45, 16777217.0, 127.5, -128.9, 65535.0, 2147483600.0, 4.3e9, 9.3e18, 1.0 / 0.0, 0.0 / 0.0];
fn ops(a: f64, b: f64) { d(a + b); d(a - b); d(a * b); d(a / b); d(-a); hex((a == b) as u64 | (a != b) as u64 * 2 | (a < b) as u64 * 4 | (a > b) as u64 * 8 | (a <= b) as u64 * 16 | (a >= b) as u64 * 32); hex(branches(a, b)); }
fn ops32(a: f32, b: f32) { s(a + b); s(a - b); s(a * b); s(a / b); s(-a); hex((a == b) as u64 | (a != b) as u64 * 2 | (a < b) as u64 * 4 | (a > b) as u64 * 8 | (a <= b) as u64 * 16 | (a >= b) as u64 * 32); }
fn branches(a: f64, b: f64) -> u64 {
    let mut r = 0;
    if a == b { r |= 1; } if a != b { r |= 2; } if a < b { r |= 4; } if a > b { r |= 8; } if a <= b { r |= 16; } if a >= b { r |= 32; }
    if !(a == b) { r |= 64; } if !(a != b) { r |= 128; } if !(a < b) { r |= 256; } if !(a > b) { r |= 512; } if !(a <= b) { r |= 1024; } if !(a >= b) { r |= 2048; }
    if a < b || b < a { r |= 4096; } if !(a < b) && !(b < a) { r |= 8192; }
    let c = a < b; let e = !c; if e { r |= 16384; }
    let mut n = 0; let mut x = a; while x < b { x = x + 1e18; n += 1; if n > 3 { break; } } r | n << 16
}
fn casts(a: f64) { hex(a as u8 as u64); hex(a as i8 as u64); hex(a as u16 as u64); hex(a as i16 as u64); hex(a as u32 as u64); hex(a as i32 as u64); hex(a as u64); hex(a as i64 as u64); hex(a as usize as u64); hex(a as isize as u64); s(a as f32); }
fn casts32(a: f32) { hex(a as u8 as u64); hex(a as i8 as u64); hex(a as u16 as u64); hex(a as i16 as u64); hex(a as u32 as u64); hex(a as i32 as u64); hex(a as u64); hex(a as i64 as u64); d(a as f64); }
fn from(x: u64) {
    d(x as u8 as f64); d(x as i8 as f64); d(x as u16 as f64); d(x as i16 as f64); d(x as u32 as f64); d(x as i32 as f64); d(x as f64); d(x as i64 as f64);
    s(x as u8 as f32); s(x as i8 as f32); s(x as u16 as f32); s(x as i16 as f32); s(x as u32 as f32); s(x as i32 as f32); s(x as f32); s(x as i64 as f32);
}
struct P { x: f32, n: u8, y: f64 }
#[derive(Clone, Copy)] struct Q { a: f64, b: f32 }
fn many(a: f64, i: i32, b: f32, c: f64, d: f64, j: u8, e: f32, f: f64, g: f64, h: f32, k: f64) -> f64 { a + i as f64 * 2.0 + b as f64 * 3.0 + c * 5.0 + d * 7.0 + j as f64 + e as f64 * 11.0 + f * 13.0 + g * 17.0 + h as f64 * 19.0 + k * 23.0 }
fn pair(x: f64) -> (f64, f32) { (x * 2.0, x as f32 / 3.0) }
fn id<T>(x: T) -> T { x }
fn sum(a: &[f64]) -> f64 { let mut r = 0.0; let mut i = 0; while i < a.len() { r = r + a[i]; i += 1; } r }
// More values than registers, over calls.
fn press(x: f64) -> f64 {
    let a = x + 1.0; let b = x * 2.0; let c = x - 3.0; let e = x / 4.0; let f = a * b; let g = c * e; let h = a - e; let i = b + c; let j = f - g; let k = h * i; let l = j / 7.0; let m = k + 0.5; let n = l * m; let o = n - a;
    let z = id(o); let y = many(a, 1, b as f32, c, e, 2, f as f32, g, h, i as f32, j);
    a + b * (c + e * (f + g * (h + i * (j + k * (l + m * (n + o * (z + y))))))) - many(z, 2, y as f32, o, n, 3, m as f32, l, k, j as f32, i)
}
fn class(x: f64) -> i32 { match x { 0.0 => 1, 1.0..=2.0 => 2, -1.5 => 3, _ => 4 } }
const C1: f64 = { let mut x = 1.0; let mut i = 0; while i < 10 { x = x / 3.0 + 1.0; i += 1; } x };
const C2: u8 = 300.7 as u8; const C3: f32 = 16777217i32 as f32; const C4: i32 = -1e10f32 as i32; const C5: bool = NAN < 1.0;
static mut ST: f32 = 1.25;
fn main() {
    let mut i = 0; while i < DS.len() { let mut j = 0; while j < DS.len() { ops(DS[i], DS[j]); nl(); j += 1; } casts(DS[i]); nl(); i += 1; }
    let mut i = 0; while i < FS.len() { let mut j = 0; while j < FS.len() { ops32(FS[i], FS[j]); nl(); j += 1; } casts32(FS[i]); nl(); i += 1; }
    let xs = [0u64, 1, 127, 128, 255, 32768, 65535, 16777217, 33554433, 2147483648, 4294967295, 9007199254740993, 9223372036854775807, 9223372036854775808, 9223372036854776833, 18446744073709551615, 18446744073709549569, 18446742974197923841];
    let mut i = 0; while i < xs.len() { from(xs[i]); nl(); i += 1; }
    let p = P { x: 1.5, n: 7, y: -2.25 }; s(p.x); d(p.y); hex(p.n as u64); s(p.x * p.x); nl();
    let q = Q { a: 1.0, b: 2.0 }; let r = Q { b: 3.0, ..q }; d(r.a); s(r.b); nl();
    let (a, b) = pair(1.1); d(a); s(b); d(id(a)); s(id(b)); d(sum(&[1.0, 2.5, 1e-3, a])); nl();
    let mut z = [0.5f32; 7]; z[3] = 2.0; z[4] = z[3] + z[2]; s(z[0]); s(z[3]); s(z[4]); s(z[6]); let w = [NAN; 3]; d(w[2]); nl();
    d(press(0.7)); d(press(-3.0)); nl();
    hex(class(0.0) as u64); hex(class(-0.0) as u64); hex(class(1.3) as u64); hex(class(-1.5) as u64); hex(class(NAN) as u64); nl();
    d(C1); hex(C2 as u64); s(C3); hex(C4 as u64); hex(C5 as u64); unsafe { ST = ST * 2.0; s(ST); } nl();
    let v = 1.5; let mut t: f32 = v; t += 1.0; t *= 2.0; t -= 0.5; t /= 3.0; s(t); let u = -v; s(u); let m = 7 as f64; d(m); let k = 3.0 as f32; s(k); nl();
    let f = |x: f64, y| x * y + v as f64; d(f(2.0, 4.0)); let mut acc = 0.0; let mut add = |x| acc += x; add(1.5f32); add(2.0); s(acc); nl();
    let o = Som(2.5); if let Som(x) = o { d(x); } let t = (1.0, 2.0f32); d(t.0); s(t.1); let n = ((1, 2.5), 3); d(n.0.1); hex(n.0.0 as u64); nl();
}
#[derive(Clone, Copy)] enum Opt<T> { Non, Som(T) } use Opt::*;
