// The right side of an operator is coerced if there is one impl for the left side.
use std::ops::*;
extern "C" { fn putchar(c: i32) -> i32; }
fn d(x: i64) { if x > 9 { d(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } }
fn n(x: i64) { d(x); unsafe { putchar(10); } }
struct V { a: [i64; 4], n: usize }
impl Deref for V { type Target = [i64]; fn deref(&self) -> &[i64] { &self.a } }
impl DerefMut for V { fn deref_mut(&mut self) -> &mut [i64] { &mut self.a } }
impl MulAssign<&[i64]> for V { fn mul_assign(&mut self, r: &[i64]) { let mut i = 0; while i < r.len() { self.a[i] *= r[i]; i += 1; } self.n += 1; } }
impl Add<&[i64]> for &V { type Output = i64; fn add(self, r: &[i64]) -> i64 { self.a[0] + r[0] } }
impl Sub<&[i64]> for V { type Output = i64; fn sub(self, r: &[i64]) -> i64 { self.a[0] - r[1] } }
struct B { v: V }
impl MulAssign<&B> for B { fn mul_assign(&mut self, r: &B) { self.v *= &r.v; } }
struct G<T>(T);
impl<T: Copy + AddAssign> AddAssign<&T> for G<T> { fn add_assign(&mut self, r: &T) { self.0 += *r; } }
struct W(i64);
impl MulAssign<&W> for W { fn mul_assign(&mut self, r: &W) { self.0 *= r.0; } }
impl Add<&W> for W { type Output = i64; fn add(self, r: &W) -> i64 { self.0 + r.0 } }
fn main() {
    let mut a = W(3); let b = &mut W(2); a *= b; a *= &mut *b; b.0 += 1; n(a.0); n(a + b);
    let mut x = B { v: V { a: [1, 2, 3, 4], n: 0 } }; let y = B { v: V { a: [5, 6, 7, 8], n: 0 } };
    x *= &y; x.v *= &[2i64, 3][..]; n(x.v.a[0]); n(x.v.a[1]); n(x.v.a[3]); n(x.v.n as i64);
    let mut z = V { a: [1; 4], n: 0 }; z *= &mut x.v; n(z.a[3]); n(z - &y.v);
    let mut g = G(3i64); let k = &&4i64; g += k; g += &5; n(g.0);
}
