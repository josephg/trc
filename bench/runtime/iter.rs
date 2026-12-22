//! Chains of iterators with closures over slices.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 200000;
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

fn dot(a: &[i32], b: &[i32]) -> i64 { a.iter().zip(b.iter()).map(|(x, y)| *x as i64 * *y as i64).sum() }
fn odd(a: &[i32]) -> i64 { a.iter().enumerate().filter(|(i, x)| i % 3 == 0 || **x % 2 != 0).map(|(i, x)| i as i64 ^ *x as i64).sum() }
fn best(a: &[i32]) -> i64 { a.iter().copied().filter(|x| x % 7 != 3).fold(i64::MIN, |m, x| m.max(x as i64)) }
fn runs(a: &[i32]) -> usize { a.iter().zip(a.iter().skip(1)).filter(|(x, y)| x > y).count() }
fn spread(a: &[i32], out: &mut [i32]) { for (o, x) in out.iter_mut().zip(a.iter().rev()) { *o = (*o >> 1) + (*x >> 2); } }
fn main() {
    let n = size();
    let mut r = Rng { s: 424242 };
    let (a, b) = (slice(n, 0), slice(n, 0));
    for x in a.iter_mut().chain(b.iter_mut()) { *x = (r.next() % 20001) as i32 - 10000; }
    let mut sum = 0i64;
    for k in 0..100 {
        sum += dot(a, b) + odd(a) + best(b) + runs(a) as i64;
        spread(a, b);
        a[k] += sum as i32 & 7;
        if a.iter().take(k * 100).any(|x| *x == 77777) { sum += 1; }
    }
    show(sum as u64);
}
