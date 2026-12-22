// Every operand says when it is evaluated.
use std::ops::*;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: char) { unsafe { putchar(c as i32); } }
#[derive(Clone, Copy, PartialEq, PartialOrd)] struct W(i32);
impl Add for W { type Output = W; fn add(self, o: W) -> W { p('+'); W(self.0 + o.0) } } impl Sub<i32> for W { type Output = W; fn sub(self, o: i32) -> W { p('-'); W(self.0 - o) } }
impl AddAssign for W { fn add_assign(&mut self, o: W) { p('~'); self.0 += o.0; } } impl ShlAssign<i32> for W { fn shl_assign(&mut self, o: i32) { p('<'); self.0 <<= o; } }
impl Drop for D { fn drop(&mut self) { p('d'); p(self.0); } } struct D(char);
struct Arr([W; 3]); impl Index<usize> for Arr { type Output = W; fn index(&self, i: usize) -> &W { p('i'); &self.0[i] } } impl IndexMut<usize> for Arr { fn index_mut(&mut self, i: usize) -> &mut W { p('m'); &mut self.0[i] } }
fn t<T>(c: char, v: T) -> T { p(c); v }
fn m(c: char, v: &mut W) -> &mut W { p(c); v } fn a(c: char, v: &mut Arr) -> &mut Arr { p(c); v } fn i(c: char, v: &mut i32) -> &mut i32 { p(c); v }
fn part(c: char, d: char) -> W { let _g = D(d); p(c); W(2) }
fn early(x: &mut Arr) -> Option<i32> { a('a', x)[t('b', 1)] += W(t('c', None::<i32>)?); p('!'); Some(1) }
fn main() {
    let mut w = W(1); let mut x = Arr([W(1), W(2), W(3)]); let mut n = 5; let mut b = [1, 2, 3];
    *m('a', &mut w) += t('b', W(2)); p(' '); a('a', &mut x)[t('b', 1)] += t('c', W(1)); p(' '); a('a', &mut x)[t('b', 1)] <<= t('c', 1); p(' ');
    *i('a', &mut n) += t('b', 2); p(' '); b[t('a', 1usize)] *= t('b', 7); p(' '); *i('a', &mut n) = t('b', 3); p(' '); a('a', &mut x)[t('b', 0)] = t('c', W(9)); p(' ');
    let r = t('a', W(1)) + t('b', W(2)) - t('c', 1); p(' '); let e = t('a', W(1)) == t('b', W(2)); let l = t('a', W(1)) < t('b', W(2)); p(' ');
    *m('a', &mut w) += part('b', '1') + part('c', '2'); p(' '); let _ = early(&mut x); p(' ');
    let s: W = { let g = D('3'); t('a', W(1)) } + { let g = D('4'); t('b', W(1)) }; p('\n');
    let v = [w.0, x.0[0].0, x.0[1].0, n, b[1], r.0, e as i32, l as i32, s.0]; for k in v.iter() { let mut q = 100; while q > 0 { p((b'0' + (*k / q % 10) as u8) as char); q /= 10; } p(' '); } p('\n');
}
