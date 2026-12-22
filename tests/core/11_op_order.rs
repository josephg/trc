// What is evaluated first: with builtin `op=` the right side, with one from an impl the place.
use std::ops::{Add, AddAssign, Index, IndexMut, Deref, DerefMut, Neg};
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
fn t<T>(c: u8, x: T) -> T { p(c); x }
struct W(i32);
impl AddAssign<i32> for W { fn add_assign(&mut self, r: i32) { p(b'+'); self.0 += r; } }
impl AddAssign for W { fn add_assign(&mut self, r: W) { p(b'*'); self.0 += r.0; } }
impl Add for W { type Output = W; fn add(self, r: W) -> W { p(b'a'); W(self.0 + r.0) } }
impl PartialEq for W { fn eq(&self, r: &W) -> bool { p(b'='); self.0 == r.0 } }
impl PartialOrd for W { fn partial_cmp(&self, r: &W) -> Option<std::cmp::Ordering> { p(b'<'); self.0.partial_cmp(&r.0) } }
struct V { a: [i32; 4], w: W }
impl Index<usize> for V { type Output = i32; fn index(&self, i: usize) -> &i32 { p(b'i'); &self.a[i] } }
impl IndexMut<usize> for V { fn index_mut(&mut self, i: usize) -> &mut i32 { p(b'I'); &mut self.a[i] } }
impl Index<u8> for V { type Output = W; fn index(&self, _: u8) -> &W { p(b'j'); &self.w } }
impl IndexMut<u8> for V { fn index_mut(&mut self, _: u8) -> &mut W { p(b'J'); &mut self.w } }
struct B(V);
impl Deref for B { type Target = V; fn deref(&self) -> &V { p(b'd'); &self.0 } }
impl DerefMut for B { fn deref_mut(&mut self) -> &mut V { p(b'D'); &mut self.0 } }
fn n() { p(10); }
fn show(x: i32) { if x < 0 { p(b'-'); return show(-x); } if x > 9 { show(x / 10); } p(b'0' + (x % 10) as u8); }
fn main() {
    let mut w = W(1); let mut x = 1i32; let mut a = [1i32, 2, 3]; let mut v = V { a: [1; 4], w: W(5) };
    *t(b'1', &mut w) += t(b'2', 5); n();
    *t(b'1', &mut w) += W(t(b'2', 5)); n();
    *t(b'1', &mut x) += t(b'2', 5); n();
    *t(b'1', &mut x) += &t(b'2', 5); n();
    *t(b'1', &mut x) = t(b'2', 5); n();
    a[t(b'1', 1)] += t(b'2', 5); n();
    a[t(b'1', 1)] = t(b'2', 5); n();
    v[t(b'1', 1usize)] += t(b'2', 5); n();
    v[t(b'1', 1usize)] = t(b'2', 5); n();
    v[t(b'1', 1u8)] += t(b'2', 5); n();
    v[t(b'1', 1u8)] += W(t(b'2', 5)); n();
    v[t(b'1', 1u8)] = W(t(b'2', 5)); n();
    v[0usize] += v[1usize]; n();
    let mut b = B(v);
    b[t(b'1', 1usize)] += t(b'2', 5); n();
    b.w += t(b'2', 5); n();
    b.a[t(b'1', 1)] += t(b'2', 5); n();
    b.w = W(t(b'2', 5)); n();
    (*b).w.0 += t(b'2', 3); n();
    let _ = W(t(b'1', 1)) + W(t(b'2', 2)); n();
    let _ = W(t(b'1', 1)) == W(t(b'2', 2)); n();
    let _ = W(t(b'1', 1)) < W(t(b'2', 2)); n();
    let _ = t(b'1', 1) + t(b'2', 2); n();
    let _ = &t(b'1', 1) + &t(b'2', 2); n();
    let mut k = 1; k += { k += 10; k }; show(k); n();
    let mut k = 1; let r = k + { k += 10; k }; show(r); n();
    let mut k = W(1); k += { p(b'q'); 3 }; show(k.0); n();
    let mut i = 0usize; a[i] += { i = 2; 100 }; show(a[0]); p(b','); show(a[2]); n();
    let mut i = 0usize; let mut z = [W(1), W(2), W(3)]; z[i] += { i += 2; 100 }; show(z[0].0); p(b','); show(z[2].0); n();
    let mut i = 0usize; let y = a[i] + { i = 1; a[i] }; show(y); n();
    let mut s = (W(1), 2); s.0 += { s.1 += 1; s.1 }; show(s.0.0); n();
}
