// flags: -O -C debug-assertions=on
// What stays the same in a loop is loaded before it, but not what may change there; small arrays are split if all indices are known.
use std::cell::Cell;
struct G { w: usize, k: u32, c: Cell<u32>, d: [u32; 6] }
struct P { a: u32, b: u32 }
fn row(g: &G, n: usize) -> u32 { let mut s = 0; let mut i = 0; while i < n { s += g.k * 2 + g.w as u32; g.c.set(g.c.get() + g.k); s ^= g.c.get(); i += 1; } s }
fn call(p: &P, n: u32, f: &dyn Fn(u32) -> u32) -> u32 { let mut s = 0; for i in 0..n { s = f(s) + p.a * i + p.b; } s }
fn moved<'a>(mut p: &'a P, q: &'a P, n: u32) -> u32 { let mut s = 0; for i in 0..n { s = s * 2 + p.a + p.b; if i == 1 { p = q; } } s }
fn own(p: &mut P, n: u32) -> u32 { let mut s = 0; for _ in 0..n { s += p.a; p.a += p.b; } s + p.a }
fn raw(p: *mut P, n: u32) -> u32 { let mut s = 0; for i in 0..n { unsafe { s = s * 3 + (*p).a; let q = &raw mut (*p).a; *q += i; } } s }
fn none(p: *const P, n: u32) -> u32 { let mut s = 1; let mut i = 0; while i < n { let r = unsafe { &*p }; s += r.a; i += 1; } s }
fn opt(p: Option<&P>, n: u32) -> u32 { let mut s = 0; for i in 0..n { s = s * 2 + i; if let Some(p) = p { s += p.b; } } s }
fn nest(g: &G) -> u32 { let mut s = 0; for y in 0..3 { for x in 0..2 { s = s * 5 % 1009 + g.d[y * 2 + x] * g.k; } } s }
fn mix(h: &mut [u32; 4], n: u32) { let mut s = *h; for i in 0..n { let t = s[0].wrapping_add(s[3]) ^ i; s = [t, s[0], s[1] + 1, s[2]]; } h[0] ^= s[0]; h[1] ^= s[1]; h[2] ^= s[2]; h[3] ^= s[3]; }
fn pairs() -> [(u8, [u16; 2]); 2] { let mut a = [(1u8, [2u16, 3]), (4, [5, 6])]; let b = a[1]; a[1] = a[0]; a[0] = b; a[0].1[1] += 1; let c = a; [c[0], (a[1].0 + 1, [c[1].1[1], 9])] }
fn some(k: usize) -> u32 { let mut a = [1, 2, 3]; a[1] = 7; let b = a; a[k] = 9; a[0] * 100 + a[1] * 10 + a[2] + b[k] }
fn main() {
    let g = G { w: 3, k: 7, c: Cell::new(1), d: [1, 2, 3, 4, 5, 6] }; println!("{} {} {}", row(&g, 5), row(&g, 0), nest(&g));
    let (mut p, q) = (P { a: 2, b: 3 }, P { a: 10, b: 20 });
    println!("{} {} {}", call(&p, 4, &|x| x / 2 + 1), moved(&p, &q, 4), own(&mut p, 5));
    println!("{} {} {}", raw(&mut p, 5), none(std::ptr::null(), 0), none(&q, 2)); println!("{} {}", opt(None, 4), opt(Some(&q), 4));
    let mut h = [1, 2, 3, 4]; mix(&mut h, 9); println!("{h:?} {:?} {} {}", pairs(), some(1), some(2));
}
