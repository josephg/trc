// i128 and u128 with the rest of the language: places, generics, traits, closures, late inference, drops, loops with breaks.
extern "C" { fn putchar(c: i32) -> i32; }
fn hex(v: u64) { let mut i = 60; loop { let d = (v >> i) as u32 & 15; unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); } if i == 0 { break; } i -= 4; } }
fn u(v: u128) { hex((v >> 64) as u64); hex(v as u64); unsafe { putchar(10); } }
fn i(v: i128) { u(v as u128); }
trait Tr { const B: Self; fn dbl(self) -> Self; fn name(&self) -> i32; }
impl Tr for i128 { const B: i128 = -77; fn dbl(self) -> i128 { self * 2 } fn name(&self) -> i32 { *self as i32 + 1 } }
impl Tr for u128 { const B: u128 = 1 << 100; fn dbl(self) -> u128 { self + self } fn name(&self) -> i32 { 2 } }
impl Tr for u8 { const B: u8 = 7; fn dbl(self) -> u8 { self * 2 } fn name(&self) -> i32 { 3 } }
fn twice<T: Tr>(x: T) -> T { x.dbl().dbl() }
struct W<T> { a: u8, v: T, z: [T; 2] }
impl<T: Copy> W<T> { fn get(&self, k: usize) -> T { if k == 2 { self.v } else { self.z[k] } } fn set(&mut self, t: T) { self.v = t; self.z[1] = t; } }
enum Opt<T> { No, Yes(T) }
fn opt(k: i32) -> Opt<i128> { if k > 0 { Opt::Yes(k as i128 * -3) } else { Opt::No } }
#[derive(Clone, Copy)] enum C { A = 5, B = -9 }
#[derive(Clone, Copy)] struct Pair(u128, i128);
struct D<'a>(i128, &'a mut i128); impl<'a> Drop for D<'a> { fn drop(&mut self) { *self.1 = *self.1 * 10 + self.0; } }
fn add(x: &mut i128, y: i128) { *x += y; *x -= 1; *x *= 2; *x ^= 5; *x <<= 3u8; *x >>= 1i64; *x %= 1_000_003; }
fn fact(n: u128) -> u128 { if n <= 1 { 1 } else { n * fact(n - 1) } }
fn gcd(a: u128, b: u128) -> u128 { let (mut a, mut b) = (a, b); while b != 0 { let t = a % b; a = b; b = t; } a }
fn dec(mut v: u128) { let mut b = [0u8; 40]; let mut n = 0; loop { b[n] = b'0' + (v % 10) as u8; v /= 10; n += 1; if v == 0 { break; } } while n > 0 { n -= 1; unsafe { putchar(b[n] as i32); } } unsafe { putchar(10); } }
fn app<F: Fn(i128) -> i128>(f: F, x: i128) -> i128 { f(f(x)) }
fn cmp(a: i128, b: i128) -> i32 { if a < b { -1 } else if a == b { 0 } else { 1 } }
fn wh(n: u128) -> u128 { let mut k = 0; let r = 'a: loop { let mut j = 0; loop { j += 1; if j * k > n { break 'a j * 1000 + k; } if j == 5 { break; } } k += 1; }; r }
fn sel(c: bool, a: i128, b: i128) -> i128 { let x = if c { a } else { b }; let y = match c { true => x + 1, false => -x }; y & !1 }
fn late(x: i128) -> i128 { let a = 3; let mut s = 0; let v = [a, 1, 2]; for e in 0..3 { s += v[e] * 1000; } let k = |q| q + a; s + k(x) }
fn late2(n: u32) -> u128 { let mut a = 0; let mut b = 1; let mut k = 0; while k < n { let t = a + b; a = b; b = t; k += 1; } a }
fn late3() -> (i128, u8) { let t = (1, 2); let (p, q) = t; let mut r = p; r = -r; (r, q) }
fn late4(x: &mut u128) { let y = 7; *x = y; let z = !0; if *x < z { *x = z - 5; } let mut w = 1; w <<= 90; *x -= w; }
fn late5() -> i128 { let x = if true { 1 } else { 2 }; let y = match x { 1 => 10, 2..=5 => 20, _ => -1 }; let z = { let q = y; q * 3 }; let mut a = [0; 3]; a[1] = z; a[1] - x }
fn main() {
    i(twice(-5i128)); u(twice(<u128 as Tr>::B)); i(i128::B + twice(3u8) as i128); u((5i128.name() + 6u128.name() + 7u8.name()) as u128);
    let mut w = W { a: 1, v: -1i128, z: [2, 3] }; w.set(1 << 90); i(w.get(0) + w.get(1) + w.get(2) + w.a as i128); w.z[0] -= 5; w.z[w.a as usize] /= -7; i(w.z[0]); i(w.z[1]);
    let mut k = -1; while k < 2 { match opt(k) { Opt::Yes(v) if v < -5 => i(v), Opt::Yes(v) => i(v - 100), Opt::No => i(0) } k += 1; }
    i(C::A as i128); i(C::B as i128); u(C::B as u128); u(true as u128); u('é' as u128); i(b'a' as i128);
    let (p, q) = (Pair(1, -1), Pair(1, 5)); u((p.0 == q.0) as u128 * 1000 + (p.1 < q.1) as u128 * 100 + (p.1 >= p.1) as u128 * 10 + (q.0 > p.0) as u128);
    let mut log = 0; { let _a = D(1, unsafe { &mut *(&mut log as *mut i128) }); let _b = D(2, unsafe { &mut *(&mut log as *mut i128) }); } i(log);
    let mut x = 12345678901234567890123i128; add(&mut x, -5); i(x); let r = &mut x; *r = -*r; i(*r); let pp = &r; i(**pp + 1);
    dec(fact(33)); dec(u128::MAX); dec(gcd(fact(20), 1 << 70)); u(u128::MIN); i(i128::MIN); i(i128::MAX);
    let c = 1i128 << 77; i(app(|v| v * 3 - c, 5)); let mut acc = 0u128; let mut f = |v| { acc += v; acc }; f(5); f(u64::MAX as u128); u(f(1)); u(acc);
    i((cmp(1, 2) * 100 + cmp(-1, 1 << 100) * 10 + cmp(i128::MIN, i128::MAX)) as i128); i(cmp(5, 5) as i128); u(wh(50)); i(sel(true, 5, 6)); i(sel(false, 5, 6));
    i(late(4)); u(late2(150)); i(late3().0); let mut z = 0; late4(&mut z); u(z); i(late5());
    let a = 5u128; let s = a << 3 >> 1 << a >> 2u8; u(s); u(1 << a); u((3u8 << a) as u128); let ptr = &a as *const u128; u((ptr as u128 & 15) + unsafe { *ptr }); u(!0 >> a);
    let arr = [[1u128, 2], [3, 1 << 127]]; let mut t = 0u128; for r in 0..2 { for c in 0..2 { t ^= arr[r][c] * if r == 1 && c == 1 { 1 } else { 3 }; } } u(t);
    let v = -170141183460469231731687303715884105728i128; i(v); i(-5 % 3 - v.wrapping_neg().wrapping_mul(-1) / 2); i(-0x7fffffffffffffffffffffffffffffff); let _ = 1i128; i({ let v = 9; v });
}
