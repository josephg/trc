//! Integer loops: primes by a sieve, then the longest Collatz chain.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 9000000;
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

fn sieve(n: usize) -> u64 {
    let f = slice(n, true);
    let mut sum = 0;
    for i in 2..n {
        if f[i] {
            sum += i as u64;
            if i > 46340 { continue; } // i * i has to fit in 32 bits
            let mut j = i * i;
            while j < n { f[j] = false; j += i; }
        }
    }
    sum
}
fn collatz(n: u64) -> u64 {
    let (mut best, mut at) = (0, 0);
    for i in 1..n {
        let (mut x, mut len) = (i, 0u32);
        while x != 1 { x = if x % 2 == 0 { x / 2 } else { 3 * x + 1 }; len += 1; }
        if len > best { best = len; at = i; }
    }
    at * 1000 + best as u64
}
fn main() {
    let n = size();
    let mut sum = 0;
    for k in 0..6 { sum += sieve(n + k); }
    show(sum + collatz(n as u64 / 4)); show(0);
}
