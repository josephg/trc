use std::ops::{Deref, DerefMut, Index, IndexMut, Range};
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
fn n() { p(10); }
struct V { a: [u8; 3], n: usize }
impl Deref for V { type Target = [u8]; fn deref(&self) -> &[u8] { p(b's'); &self.a[..self.n] } }
impl DerefMut for V { fn deref_mut(&mut self) -> &mut [u8] { p(b'S'); &mut self.a[..self.n] } }
struct R(V);
impl Index<Range<usize>> for R { type Output = [u8]; fn index(&self, r: Range<usize>) -> &[u8] { p(b'i'); &self.0[r] } }
impl IndexMut<Range<usize>> for R { fn index_mut(&mut self, r: Range<usize>) -> &mut [u8] { p(b'I'); &mut self.0[r] } }
fn slm(x: &mut [u8]) { x[0] += 1; p(x[0]); n(); }
struct H { v: V, k: u8 }
fn main() {
    let mut v = V { a: [b'x', b'y', b'z'], n: 2 };
    slm(&mut *v); { let r = &mut *v; r[1] = b'q'; } n(); { let r: &mut [u8] = &mut v; r[1] = b'q'; } n();
    v[0] = 1; n(); v[0] += b'a'; n(); p(v[0]); n(); { let r = &mut v[..1]; r[0] += 1; } n(); slm(&mut v[1..]); { let ref mut q = v[0]; *q += 1; } n(); { let ref mut q = *v; q[0] += 1; } n();
    for x in v.iter_mut() { *x += 1; } n(); for x in v.iter() { p(*x); } n(); v.swap(0, 1); n();  p(v.len() as u8 + b'0'); n();
    let mut r = R(v); slm(&mut r[0..1]); { let q = &mut r[0..2]; q[1] = b'!'; } n(); r[0..2][1] = b'?'; n(); p(r[0..2][1]); n(); r[0..2].swap(0, 1); n(); for x in r[0..2].iter_mut() { *x += 1; } n(); for x in &mut r[0..2] { *x += 1; } n();
    let mut h = H { v: r.0, k: 1 }; { let H { v, k } = &mut h; v[0] += *k; slm(v); }
    let mut c = || { h.v[0] = b'c'; slm(&mut h.v) }; c(); c(); (|q: &mut H| q.v[1] += 1)(&mut h); n(); pats(&mut h);
}
fn pats(h: &mut H) { match *h.v { [ref mut a, ..] => *a = b'o', _ => {} } n(); match *h.v { [ref a, ..] => p(*a), _ => {} } n(); match &mut *h.v { [a, ..] => *a = b'm', _ => {} } n(); let [a, ..] = &mut *h.v else { return }; *a += 1; n(); let ref mut q = *h.v; q[0] += 1; n(); if let [ref mut x @ .., _] = *h.v { x[0] = b'z'; } n(); p(h.v[0]); n(); }
