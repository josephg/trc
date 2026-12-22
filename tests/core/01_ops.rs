extern "C" { fn putchar(c: i32) -> i32; }
fn put(c: u8) { unsafe { putchar(c as i32); } }
fn dig(n: u64) { if n >= 10 { dig(n / 10); } put(b'0' + (n % 10) as u8); }
fn pr(n: i64) { if n < 0 { put(b'-'); dig((n as u64).wrapping_neg()); } else { dig(n as u64); } put(b' '); }
fn pb(b: bool) { pr(b as i64); }
fn nl() { put(b'\n'); }
use std::ops::{Add, AddAssign, Index, IndexMut, Mul, Neg, Not, Sub, Deref, DerefMut};
#[derive(Clone, Copy, PartialEq)]
struct V2 { x: i32, y: i32 }
impl Add for V2 { type Output = V2; fn add(self, o: V2) -> V2 { V2 { x: self.x + o.x, y: self.y + o.y } } }
impl Sub for V2 { type Output = V2; fn sub(self, o: V2) -> V2 { V2 { x: self.x - o.x, y: self.y - o.y } } }
impl Mul<i32> for V2 { type Output = V2; fn mul(self, o: i32) -> V2 { V2 { x: self.x * o, y: self.y * o } } }
impl Neg for V2 { type Output = V2; fn neg(self) -> V2 { V2 { x: -self.x, y: -self.y } } }
impl Not for V2 { type Output = bool; fn not(self) -> bool { self.x == 0 } }
impl AddAssign for V2 { fn add_assign(&mut self, o: V2) { self.x += o.x; self.y += o.y; } }
struct Grid { w: usize, d: [i32; 12] }
impl Index<(usize, usize)> for Grid { type Output = i32; fn index(&self, i: (usize, usize)) -> &i32 { &self.d[i.0 * self.w + i.1] } }
impl IndexMut<(usize, usize)> for Grid { fn index_mut(&mut self, i: (usize, usize)) -> &mut i32 { put(b'm'); &mut self.d[i.0 * self.w + i.1] } }
struct Bx { v: V2, n: u32 }
impl Deref for Bx { type Target = V2; fn deref(&self) -> &V2 { &self.v } }
impl DerefMut for Bx { fn deref_mut(&mut self) -> &mut V2 { self.n += 1; &mut self.v } }
fn show(v: V2) { pr(v.x as i64); pr(v.y as i64); nl(); }
fn sum<T: Add<Output = T> + Copy>(a: &[T], z: T) -> T { let mut s = z; let mut i = 0; while i < a.len() { s = s + a[i]; i += 1; } s }
impl V2 { fn grow(&mut self) { self.x += 100; } fn len(&self) -> i32 { self.x + self.y } }
fn main() {
    let a = V2 { x: 1, y: 2 }; let b = V2 { x: 10, y: 20 };
    show(a + b); show(b - a * 3); show(-a); pb(!a); nl();
    let mut c = a; c += b; c += c; show(c);
    let mut g = Grid { w: 4, d: [0; 12] };
    g[(1, 2)] = 7; g[(1, 2)] += 5; let r = &mut g[(2, 3)]; *r = 9; pr(g[(1, 2)] as i64); pr(g[(2, 3)] as i64); pr(g.d[6] as i64); nl();
    let mut x = Bx { v: a, n: 0 };
    x.x = 5; x.grow(); pr(x.len() as i64); pr(x.n as i64); show(*x); x.y += 1; pr((*x).y as i64); pr(x.n as i64); nl();
    pr(sum(&[1, 2, 3u64], 0) as i64); show(sum(&[a, b, c], a));
    let (p, q) = (&3i32, &4i32); pr((p + q) as i64); pr((*p + q) as i64); pr((p * 2) as i64); let mut t = 1; t += p; pr(t as i64); nl();
    pb(a == b); pb(a == a); pb(a != b); pb(p == q); pb(p < q); nl();
}
