// An address in the frame, with an offset, is given up to make room while a load of its first half is made (x86-64, three registers).
extern "C" { fn putchar(c: i32) -> i32; }
#[inline(never)] fn show(n: u64) { if n > 9 { show(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
#[inline(never)] fn line(n: u64) { show(n); unsafe { putchar(10); } }
#[inline(never)] fn fill(a: &mut [u64; 4], b: &mut [u128; 4]) { let mut i = 0; while i < 4 { a[i] = i as u64; b[i] = (i as u128) << 64 | (7 + 3 * i as u128); i += 1; } }
fn f(r: &mut u128, i: usize) { let mut a = [0u64; 4]; let mut b = [0u128; 4]; fill(&mut a, &mut b); *r ^= b[i]; *r ^= a[i] as u128; }
fn g(r: &mut u128, i: usize) { let mut b = [0u128; 4]; let mut a = [0u64; 4]; fill(&mut a, &mut b); *r += b[i]; *r += a[i] as u128; }
fn h(r: &u128, i: usize) -> bool { let mut a = [0u64; 4]; let mut b = [0u128; 4]; fill(&mut a, &mut b); *r == b[i] && a[i] == 2 }
fn main() { let mut x = 1u128 << 65 | 1; f(&mut x, 1); line(x as u64); line((x >> 64) as u64); g(&mut x, 2); line(x as u64); line((x >> 64) as u64); line(h(&(2 << 64 | 13), 2) as u64); }
