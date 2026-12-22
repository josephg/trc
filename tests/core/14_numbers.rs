// Floats and 128-bit integers with the traits of core: operators in generics, comparisons, derives, ranges, sums, conversions, defaults, hashes.
use std::ops::*; use std::cmp::Ordering;
extern "C" { fn putchar(c: i32) -> i32; }
fn hex(v: u64) { let mut i = 60; loop { let d = (v >> i) as u32 & 15; unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); } if i == 0 { break; } i -= 4; } }
fn u(v: u128) { hex((v >> 64) as u64); hex(v as u64); unsafe { putchar(10); } }
fn f(v: f64) { hex(unsafe { *(&v as *const f64 as *const u64) }); unsafe { putchar(10); } }
#[derive(Clone, Copy, PartialEq, PartialOrd, Default, Debug)] struct P { x: f64, y: i128, z: f32 }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)] struct Q(u128, i128);
#[derive(Clone, PartialEq, Debug)] enum V { A(f32), B { t: u128 }, C }
impl Add for P { type Output = P; fn add(self, o: P) -> P { P { x: self.x + o.x, y: self.y + o.y, z: self.z + o.z } } }
impl Mul<f64> for P { type Output = P; fn mul(self, o: f64) -> P { P { x: self.x * o, y: self.y * o as i128, z: self.z * o as f32 } } }
impl Neg for P { type Output = P; fn neg(self) -> P { P { x: -self.x, y: -self.y, z: -self.z } } }
fn poly<T: Copy + Add<Output = T> + Mul<Output = T>>(a: T, b: T, x: T) -> T { a * x * x + b * x + a }
fn all<T: Copy + Add<Output = T> + Sub<Output = T> + Mul<Output = T> + Div<Output = T> + Rem<Output = T> + PartialOrd + AddAssign + Neg<Output = T>>(a: T, b: T) -> T { let mut r = (a + b) * a - b / a; r += a % b; if r > a && a != b { -r } else { r } }
fn ord(o: Option<Ordering>) -> u128 { match o { None => 9, Some(Ordering::Less) => 1, Some(Ordering::Equal) => 2, Some(Ordering::Greater) => 3 } }
fn big<T: PartialOrd + Copy>(l: &[T]) -> T { let mut m = l[0]; for x in l { if *x > m { m = *x; } } m }
struct H(u64); impl std::hash::Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0.wrapping_mul(31).wrapping_add(*x as u64); } } }
fn main() {
    f(poly(1.5, 2.0, 3.0)); f(poly(1.5f32, 0.1, 3.0) as f64); u(poly(1u128 << 60, 5, 1 << 30)); f(all(7.5, 2.0)); f(all(-7.5f32, 2.0) as f64); u(all(-1i128 << 50, 77) as u128);
    let p = P { x: 1.0, y: 2, z: 3.0 }; let q = -(p + p * 2.5); f(q.x); u(q.y as u128); f(q.z as f64); u((p == p) as u128 + (p < q) as u128 * 2 + (p != P::default()) as u128 * 4);
    let nan = 0.0 / 0.0; u(ord(nan.partial_cmp(&1.0))); u(ord(1.0f32.partial_cmp(&2.0))); u(ord(5i128.partial_cmp(&5))); u(ord(P { x: nan, ..p }.partial_cmp(&p))); u(ord(P { z: 9.0, ..p }.partial_cmp(&p)));
    u(ord(Some(Q(1, -5).cmp(&Q(1, 5))))); u(Q(1 << 100, 0).max(Q(5, 5)).0); u((3u128).max(1 << 65)); f(big(&[1.0, 5.5, -3.0])); u(big(&[1, 1 << 90, 3u128]));
    u((V::A(1.0) == V::A(1.0)) as u128 * 100 + (V::B { t: 5 } == V::B { t: 6 }) as u128 * 10 + (V::C.clone() == V::C) as u128);
    let mut s = 0i128; for x in -5i128..20 { s = s * 3 + x; } for x in (0..=3u128).rev() { s += x as i128; } u(s as u128);
    f([0.1, 0.2, 0.3].iter().sum::<f64>()); f([1.5f32, 2.5].iter().map(|x| x * 2.0).sum::<f32>() as f64); u((1..=30u128).sum()); f(f64::from(1.5f32) + f64::from(7u8) + f64::from(-3i32)); u((i128::from(-5i64) + 97) as u128); u(u128::from('a')); let w: u128 = 5u32.into(); u(w);
    let mut a = [1.0f64; 3]; a[1] += 2.0; a[2] *= &4.0; a[0] -= a[1] / a[2]; a[1] %= 2.0; for x in &a { f(*x); } let r = &a[0]; f(r * 2.0 + *r - -r); let k = &(1u128 << 70); u(k + k); u(!k >> 3);
    let mut h = H(7); std::hash::Hash::hash(&Q(1 << 70, -1), &mut h); u(std::hash::Hasher::finish(&h) as u128); let o: Option<f64> = Some(2.5); f(o.map(|x| x * x).unwrap_or(0.0)); let e: Result<i128, f32> = Err(1.0); u(e.unwrap_or(-3) as u128);
    match p { P { x, y: 2, .. } if x < 1.5 => f(x), _ => f(0.0) } let t = (1.0, 2i128); u((t < (1.0, 3)) as u128); u(ord((2.0, 1).partial_cmp(&(1.0, 1))));
}
