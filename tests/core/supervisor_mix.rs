// A small program as people write them: a tokenizer and evaluator with Result and ?, operators, iterators, derives.
use std::ops::{Add, Mul, Index, IndexMut, AddAssign, Neg, Deref, DerefMut};
use std::cmp::Ordering;
extern "C" { fn putchar(c: i32) -> i32; }
fn put(s: &str) { for b in s.as_bytes().iter() { unsafe { putchar(*b as i32); } } }
fn num(n: i64) { if n < 0 { put("-"); } let mut b = [0u8; 20]; let mut i = 0; let mut m = if n < 0 { n.wrapping_neg() as u64 } else { n as u64 }; loop { b[i] = b'0' + (m % 10) as u8; m /= 10; i += 1; if m == 0 { break; } } while i > 0 { i -= 1; unsafe { putchar(b[i] as i32); } } put(" "); }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)] struct V { x: i64, y: i64 }
impl Add for V { type Output = V; fn add(self, o: V) -> V { V { x: self.x + o.x, y: self.y + o.y } } }
impl<'a> Add<&'a V> for V { type Output = V; fn add(self, o: &V) -> V { self + *o } }
impl Mul<i64> for V { type Output = V; fn mul(self, k: i64) -> V { V { x: self.x * k, y: self.y * k } } }
impl Mul<V> for i64 { type Output = V; fn mul(self, v: V) -> V { v * self } }
impl Neg for V { type Output = V; fn neg(self) -> V { V { x: -self.x, y: -self.y } } }
impl AddAssign for V { fn add_assign(&mut self, o: V) { *self = *self + o; } }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)] enum Tok { Num(i64), Op(u8), Open, Close }
#[derive(PartialEq, Eq)] enum Err { Bad(u8), End, Low(LowErr) } #[derive(PartialEq, Eq, Clone, Copy)] struct LowErr(i32);
impl From<LowErr> for Err { fn from(e: LowErr) -> Self { Err::Low(e) } }
struct Lex<'a> { s: &'a [u8], i: usize }
impl<'a> Iterator for Lex<'a> { type Item = Result<Tok, Err>;
    fn next(&mut self) -> Option<Self::Item> {
        while self.i < self.s.len() && self.s[self.i] == b' ' { self.i += 1; }
        let c = *self.s.get(self.i)?; self.i += 1;
        Some(Ok(match c { b'0'..=b'9' => { let mut n = (c - b'0') as i64; while let Some(d @ b'0'..=b'9') = self.s.get(self.i) { n = n * 10 + (d - b'0') as i64; self.i += 1; } Tok::Num(n) }
            b'+' | b'*' | b'-' => Tok::Op(c), b'(' => Tok::Open, b')' => Tok::Close, _ => return Some(Err(Err::Bad(c))) }))
    } }
fn low(n: i64) -> Result<i64, LowErr> { if n > 1000 { Err(LowErr(n as i32)) } else { Ok(n) } }
fn atom(l: &mut Lex) -> Result<i64, Err> { match l.next().ok_or(Err::End)?? { Tok::Num(n) => Ok(low(n)?), Tok::Open => { let v = expr(l, 0)?; Ok(v) } Tok::Op(b'-') => Ok(-atom(l)?), Tok::Op(c) => Err(Err::Bad(c)), Tok::Close => Err(Err::Bad(b')')) } }
fn expr(l: &mut Lex, min: u8) -> Result<i64, Err> { let mut a = atom(l)?;
    loop { let save = l.i; let t = match l.next() { None => return Ok(a), Some(t) => t? };
        match t { Tok::Close => { if min > 0 { l.i = save; } return Ok(a); }
            Tok::Op(o) => { let p = if o == b'*' { 2 } else { 1 }; if p <= min { l.i = save; return Ok(a); } let b = expr(l, p)?; a = match o { b'*' => a * b, b'+' => a + b, _ => a - b }; }
            _ => return Err(Err::End) } } }
struct Guard<'a> { v: &'a mut [V], n: &'a mut i64 }
impl<'a> Deref for Guard<'a> { type Target = [V]; fn deref(&self) -> &[V] { self.v } } impl<'a> DerefMut for Guard<'a> { fn deref_mut(&mut self) -> &mut [V] { *self.n += 1; self.v } }
impl<'a> Drop for Guard<'a> { fn drop(&mut self) { *self.n *= 100; } }
struct M([i64; 4]); impl Index<(usize, usize)> for M { type Output = i64; fn index(&self, i: (usize, usize)) -> &i64 { &self.0[i.0 * 2 + i.1] } } impl IndexMut<(usize, usize)> for M { fn index_mut(&mut self, i: (usize, usize)) -> &mut i64 { &mut self.0[i.0 * 2 + i.1] } }
fn show(s: &str) { match expr(&mut Lex { s: s.as_bytes(), i: 0 }, 0) { Ok(v) => num(v), Err(Err::Bad(c)) => { put("bad:"); unsafe { putchar(c as i32); } put(" "); } Err(Err::End) => put("end "), Err(Err::Low(LowErr(n))) => { put("low:"); num(n as i64); } } }
fn main() {
    for s in ["1 + 2 * 3", "(1+2)*3 - -4", "2 * (3 + 4) * 5", "7 $", "1 +", "5 * 2000", "10 - 3 - 2"].iter() { show(*s); } put("\n");
    let a = [V { x: 3, y: 1 }, V { x: 3, y: -1 }, V::default(), V { x: -5, y: 9 }];
    let mut t = V::default(); for v in &a { t += 2 * *v + v; } num(t.x); num((-t).y);
    let m = a.iter().max().unwrap(); num(m.x * 10 + m.y); num(a.iter().filter(|v| v.x > 0).map(|v| v.y + 5).sum::<i64>());
    num(match a[0].cmp(&a[1]) { Ordering::Less => 1, Ordering::Equal => 2, Ordering::Greater => 3 }); num((a[2] == V { x: 0, y: 0 }) as i64); num((Tok::Num(9) < Tok::Op(0)) as i64 + (Tok::Open > Tok::Num(1)) as i64);
    let mut n = 0; let mut b = a; { let mut g = Guard { v: &mut b, n: &mut n }; g[1].x = 77; g[2] += V { x: 1, y: 1 }; num(g.len() as i64 + g[1].x); } num(n); num(b[2].x);
    let mut k = M([1, 2, 3, 4]); k[(1, 0)] += 40; num(k[(1, 0)] + k[(0, 1)]); let mut s = 0; for (i, x) in (1..=5).rev().zip(k.0.iter()).skip(1).enumerate() { s = s * 10 + i as i64 + x.0 * *x.1; } num(s);
    put("\n");
}
