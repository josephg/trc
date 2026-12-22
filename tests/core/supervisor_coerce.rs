use std::ops::{Deref, DerefMut, Index, IndexMut};
extern "C" { fn putchar(c: i32) -> i32; }
fn pc(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); }
fn out(n: i64) { num(n); pc(b' '); }
struct Bx<T>(T, char); impl<T> Deref for Bx<T> { type Target = T; fn deref(&self) -> &T { pc(b'r'); &self.0 } } impl<T> DerefMut for Bx<T> { fn deref_mut(&mut self) -> &mut T { pc(b'm'); &mut self.0 } }
struct V([i64; 4]); impl Deref for V { type Target = [i64]; fn deref(&self) -> &[i64] { pc(b's'); &self.0 } } impl DerefMut for V { fn deref_mut(&mut self) -> &mut [i64] { pc(b'w'); &mut self.0 } }
struct Ix([i64; 3]); impl Index<u8> for Ix { type Output = i64; fn index(&self, i: u8) -> &i64 { pc(b'i'); &self.0[i as usize] } } impl IndexMut<u8> for Ix { fn index_mut(&mut self, i: u8) -> &mut i64 { pc(b'x'); &mut self.0[i as usize] } }
fn st(s: &str) -> i64 { s.len() as i64 } fn sl(s: &[i64]) -> i64 { s.iter().sum() } fn one(x: &i64) -> i64 { *x } fn set(x: &mut i64, v: i64) { *x = v; } fn fill(s: &mut [i64]) { s[0] = 50; }
struct Holder<'a> { s: &'a str, v: &'a [i64] }
fn ret<'a>(b: &'a Bx<Bx<i64>>) -> &'a i64 { b }
fn pick<'a>(c: bool, a: &'a V, b: &'a [i64]) -> &'a [i64] { if c { a } else { b } }
fn take64(x: i64) -> i64 { x } fn f(x: i64) -> i64 { x + 1 } fn g(x: i64) -> i64 { x * 2 }
fn never(x: Option<i64>) -> i64 { let v: i64 = match x { Some(v) => v, None => return -1 }; v }
fn main() {
    let s = "four"; let ss = &&s; out(st(ss)); out(st(&ss)); let mut b = Bx(Bx(7i64, 'a'), 'b'); out(one(&b)); out(*ret(&b)); set(&mut b, 9); out(**b); pc(b'\n');
    let mut v = V([1, 2, 3, 4]); out(sl(&v)); fill(&mut v); out(sl(&&v)); v[1] += 5; out(v[1]); let r = &mut v[2..]; r[0] = 8; out(sl(&v[..3])); for x in v.iter_mut() { *x += 1; } out(sl(&v)); v.swap(0, 3); out(v[0]); pc(b'\n');
    match *v { [ref mut a, .., ref z] => { *a += *z; } _ => {} } out(v[0]); let h = Holder { s: &s, v: &v }; out(h.v.len() as i64 + h.s.len() as i64); out(sl(pick(true, &v, &[9]))); out(sl(pick(false, &v, &[9, 1]))); pc(b'\n');
    let mut x = Ix([1, 2, 3]); x[1] += 10; let p = &mut x[2]; *p = 4; out(x[1] + *&x[2]); set(&mut x[0], 30); out(x[0]);
    let a = &1; let c = &2; out(take64(a * 10 + c)); let mut t = 5; t += a; t *= &3; out(take64(t)); let k = -&4i64; out(take64(k - a));
    let ops = [f, g, |x| x - 3]; let mut z = 10; for o in ops.iter() { z = o(z); } out(z); let h = if z > 5 { f } else { g }; out(h(1)); let fp: fn(i64) -> i64 = |q| q * 7; out(fp(6)); out(never(None) + never(Some(3))); pc(b'\n');
    let arr: [&[i64]; 3] = [&[1, 2], &[], &v]; let mut n = 0; for q in arr.iter() { n = n * 10 + q.len() as i64; } out(n); let w: &[&str] = &["a", "bcd", ss]; out(w[2].len() as i64); let m = &mut *b; **m = 77; out(**b); pc(b'\n');
}
