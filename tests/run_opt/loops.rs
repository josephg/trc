// flags: -O -C debug-assertions=on
// What is made in one loop and used in the next: it stays where it is for all of that one, not just up to its first use.
extern "C" { fn putchar(c: i32) -> i32; }
fn out(mut v: u64) { while v != 0 { unsafe { putchar(97 + (v & 15) as i32); } v >>= 4; } unsafe { putchar(10); } }
#[derive(Clone, Copy)] struct P<'a> { a: &'a usize, b: [u32; 4], c: u64 }
#[inline(never)] fn put(a: u16, b: u64, c: u64, d: u64) -> u64 { let mut r = 7u64; for x in [a as u64, b, c, d] { r = (r ^ x).wrapping_mul(0x9e3779b97f4a7c15).rotate_left(23); } out(r); r }
#[inline(never)] fn f(p: &P, q: &P, n: u32, k: u64) -> u64 {
    let (x, y, mut i, mut s, mut t);
    loop { x = *p.a; break }
    i = 0u32; s = k; t = 1u64;
    loop { let z = q.b[x & 3] as u16; i += 1; s = s.wrapping_mul(q.c ^ i as u64).rotate_left(5); t = t.wrapping_add(s ^ p.c).wrapping_mul(k | 1); if i > n { y = z; break } }
    put(y, s, t, i as u64)
}
#[inline(never)] fn g(p: &P, n: u32) -> u64 {
    let (x, mut z); loop { x = *p.a; break } let mut i = 0;
    loop { z = p.b[x & 3] as u16; if n > 2 { break } i += 1; if i > 3 { break } }
    put(z, i, 0, 0)
}
#[inline(never)] fn h(p: &P, n: u32) -> u64 {
    let mut r = 0; let mut j = 0;
    while j < 3 { let x; loop { x = *p.a + j; break } let mut i = 0; while i < n { r = (r + p.b[(x + i as usize) & 3] as u64) * 3 % 1000003; i += 1; } j += 1; }
    r
}
fn main() {
    let (a, b) = (2, 7); let p = P { a: &a, b: [10, 20, 30, 40], c: 9 }; let q = P { a: &b, b: [1, 2, 3, 4], c: 77 };
    let mut r = 0; for n in 0..5 { r ^= f(&p, &q, n, 3) ^ f(&q, &p, n, 1 << 40) ^ g(&p, n) ^ g(&q, n) ^ h(&p, n) ^ h(&q, n); } out(r);
}
