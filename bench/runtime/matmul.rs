//! Matrix product of f64 with indices into flat slices, and an LU step.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 280;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// Memory that stays: `n` copies of `v`.
#[allow(dead_code)]
fn slice<T: Copy>(n: usize, v: T) -> &'static mut [T] {
    unsafe { let p = malloc(n * core::mem::size_of::<T>()) as *mut T; let mut i = 0; while i < n { p.add(i).write(v); i += 1; } core::slice::from_raw_parts_mut(p, n) }
}
fn show(n: u64) { if n > 9 { show(n / 10); } unsafe { putchar((b'0' + (n % 10) as u8) as i32); } }
/// A small random generator (xorshift).
#[allow(dead_code)]
struct Rng { s: u64 }
#[allow(dead_code)]
impl Rng {
    fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s }
    fn float(&mut self) -> f64 { (self.next() >> 11) as f64 / 9007199254740992.0 }
}

struct Mat { n: usize, d: &'static mut [f64] }
impl Mat {
    fn new(n: usize) -> Mat { Mat { n, d: slice(n * n, 0.0) } }
    fn at(&self, r: usize, c: usize) -> f64 { self.d[r * self.n + c] }
    fn set(&mut self, r: usize, c: usize, v: f64) { let n = self.n; self.d[r * n + c] = v; }
}
fn mul(a: &Mat, b: &Mat, out: &mut Mat) {
    let n = a.n;
    for i in 0..n {
        for j in 0..n {
            let mut s = 0.0;
            for k in 0..n { s += a.at(i, k) * b.at(k, j); }
            out.set(i, j, s);
        }
    }
}
/// Elimination without pivoting, on raw indices.
fn lu(a: &mut Mat) -> f64 {
    let n = a.n;
    let d = &mut *a.d;
    let mut det = 1.0;
    for k in 0..n {
        let p = d[k * n + k];
        det *= p / n as f64;
        for i in k + 1..n {
            let f = d[i * n + k] / p;
            for j in k..n { d[i * n + j] -= f * d[k * n + j]; }
        }
    }
    det
}
fn main() {
    let n = size();
    let mut r = Rng { s: 88172645463325252 };
    let (mut a, mut b, mut c) = (Mat::new(n), Mat::new(n), Mat::new(n));
    for i in 0..n { for j in 0..n { a.set(i, j, r.float()); b.set(i, j, r.float() + if i == j { n as f64 } else { 0.0 }); } }
    let mut sum = 0.0;
    for _ in 0..12 {
        mul(&a, &b, &mut c);
        for i in 0..n { let v = c.at(i, i); sum += v; for j in 0..n { let x = c.at(i, j) / n as f64; a.set(i, j, x); } }
    }
    for _ in 0..6 { for i in 0..n { for j in 0..n { let x = b.at(i, j); c.set(i, j, x + sum * 1e-9); } } sum += lu(&mut c); }
    show(sum.to_bits());
}
