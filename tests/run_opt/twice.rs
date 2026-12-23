// flags: -O -C debug-assertions=on
// What was computed, checked or loaded before is not done again, but only while it is still the same.
use std::cell::Cell;
struct S { a: u32, b: [u32; 4], p: *mut u32, c: Cell<u32> }
#[inline(never)] fn poke(p: *mut u32) { unsafe { *p += 1; } }
fn cells(s: &S) -> u32 { let x = s.c.get(); s.c.set(x + 1); let y = s.c.get(); s.c.set(y * 2); x * 100 + y * 10 + s.c.get() }
fn alias(s: &mut S) -> [u32; 5] { let q = &raw mut s.a; s.p = q; unsafe { let x = *q; *s.p = x + 5; let y = *q; poke(q); let z = *q; s.b[2] = z; let w = s.b[2]; s.b[1] = 9; [x, y, z, w, s.b[2]] } }
fn looped(a: &mut [u32], n: usize) -> u32 { let mut t = a[0]; let mut i = 0; while i < n { t = t * 3 + a[0]; a[i] += 1; t += a[0] + a[i]; i += 1; } t + a[0] }
fn arms(a: &[u32], i: usize, k: u32) -> u32 { let x = if k > 1 { a[i] + k } else { k }; let y = if k > 2 { a[i] * 2 } else { a[i] + 7 }; x * 100 + y + a[i] }
fn var(mut i: usize, a: &[u32]) -> u32 { let x = a[i & 3]; i += 1; let y = a[i & 3]; i += 1; x * 1000 + y * 10 + a[i & 3] }
fn swap(mut a: u32, mut b: u32, n: u32) -> (u32, u32) { let mut i = 0; while i < n { let s = a + b; let t = a; a = b; b = t + 1; let u = a + b; if s == u { return (s, u); } i += 1; } (a, b) }
fn copies(s: &mut [[u32; 2]; 3]) -> u32 { let x = s[1][1]; s[1] = s[2]; let y = s[1][1]; s[2] = [x, x]; x * 100 + y * 10 + s[2][0] }
fn main() {
    let mut s = S { a: 1, b: [0; 4], p: std::ptr::null_mut(), c: Cell::new(3) };
    println!("{} {:?}", cells(&s), alias(&mut s));
    let mut a = [1, 2, 3, 4]; println!("{} {a:?}", looped(&mut a, 4));
    println!("{} {} {}", arms(&a, 1, 1), arms(&a, 2, 2), arms(&a, 3, 3)); println!("{} {}", var(0, &a), var(2, &a));
    println!("{:?} {:?} {}", swap(1, 2, 3), swap(5, 0, 6), copies(&mut [[1, 2], [3, 4], [5, 6]]));
}
