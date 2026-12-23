// flags: -O -C debug-assertions=on
// What a call copies stays a copy when the callee is taken in: parameters that change, arguments that alias, results that are arguments.
extern "C" { fn putchar(c: i32) -> i32; }
fn mix(h: u64, x: u64) -> u64 { (h ^ x).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(23) }
fn show(h: u64) { let mut i = 60; loop { let d = (h >> i & 15) as i32; unsafe { putchar(if d > 9 { 87 + d } else { 48 + d }); } if i == 0 { break; } i -= 4; } unsafe { putchar(10); } }
static mut H: u64 = 0;
fn p(x: u64) { unsafe { H = mix(H, x); } }
fn end() { unsafe { show(H); H = 0; } }
#[inline(never)] fn b<T>(x: T) -> T { x }
#[derive(Clone, Copy, PartialEq)]
struct P { x: u64, y: u64, z: u32 }
fn twice(mut x: u64) -> u64 { x = x.wrapping_add(x); x += 1; x }
fn bump(mut q: P) -> P { q.x += 1; q.y ^= q.x; q.z = q.z.rotate_left(3); q }
fn both(a: &mut P, c: P) -> u64 { a.x += 100; a.y += 1; c.x + a.x + c.y }
fn swap(a: &mut u64, c: &mut u64) { let t = *a; *a = *c; *c = t; }
fn same(x: u64) -> u64 { x }
fn first(q: P) -> u64 { q.x }
fn set(q: &mut P, v: P) -> P { let old = *q; *q = v; old }
fn grow(n: &mut u64, by: u64) -> u64 { *n += by; *n }
fn pick(c: bool, a: P, d: P) -> P { if c { a } else { d } }
fn arr(mut a: [u32; 4], i: usize) -> [u32; 4] { a[i] += 7; a[0] ^= a[i]; a }
fn slices(a: &mut [u32], k: u32) -> u32 { let mut s = 0; let mut i = 0; while i < a.len() { s += a[i]; a[i] = s * k; i += 1; } s }
fn put(q: P) { p(q.x); p(q.y); p(q.z as u64); }
struct Acc { sum: u64, n: u32 }
impl Acc { fn add(&mut self, x: u64) -> &mut Self { self.sum += x; self.n += 1; self } fn take(&mut self) -> u64 { let r = self.sum; self.sum = 0; r } fn eat(self) -> u64 { self.sum + self.n as u64 } }
fn main() {
    let mut x = b(5); let y = twice(x); p(x); p(y); x = twice(twice(x)); p(x);
    let q = b(P { x: 1, y: 2, z: 3 }); let r = bump(q); put(q); put(r); put(bump(bump(q))); end();
    let mut m = q; let c = m; p(both(&mut m, c)); put(m); let c = m; p(both(&mut m, c)); put(c); put(m); end();
    let (mut a, mut d) = (b(1), b(2)); swap(&mut a, &mut d); p(a); p(d);
    let k = same(a); a += 10; p(k); p(a); let k = { let t = same(a); a = 99; t }; p(k); p(same(a) + { a += 1; a }); end();
    let f = first(m); m.x = 0; p(f); let old = set(&mut m, q); put(old); put(m); m = set(&mut m, r); put(m); m = bump(m); put(m); end();
    let mut n = b(7u64); p(grow(&mut n, 1) * 1000 + grow(&mut n, 10)); let z = n; p(grow(&mut n, z)); p(z); n = grow(&mut n, 3) + n; p(n); end();
    let mut i = 0; let mut w = q; while i < 9 { w = pick(i % 3 == 0, bump(w), pick(w.x > 3, q, w)); put(w); let v = w; w.y += v.y; put(v); i += 1; } end();
    let a4 = b([1, 2, 3, 4]); let c4 = arr(a4, 2); let e4 = arr(arr(c4, 0), 3); i = 0; while i < 4 { p(a4[i as usize] as u64); p(c4[i as usize] as u64); p(e4[i as usize] as u64); i += 1; }
    let mut s4 = a4; p(slices(&mut s4, 3) as u64); p(slices(&mut s4[1..3], 2) as u64); p(slices(&mut [], 2) as u64); p(s4[1] as u64); p(s4[2] as u64); p(a4[1] as u64); end();
    let mut c = Acc { sum: 0, n: 0 }; c.add(3).add(b(4)).add(5); p(c.take()); p(c.add(1).take()); c.add(9); p(c.eat()); end();
    let (mut lo, mut hi) = (b(1u64), b(1u64)); i = 0; while i < 40 { (lo, hi) = (hi, same(lo) + hi); i += 1; } p(lo); p(hi); end();
    let mut g = 3u64; let mut h = |v: u64| { g += v; g * 2 }; p(h(1)); p(h(2) + h(3)); p(g); let t = |mut v: P| { v.x = 5; v }; let v = t(q); put(q); put(v); end();
}
