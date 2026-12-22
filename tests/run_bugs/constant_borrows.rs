// What is borrowed from a constant expression lives on, also through a method or a pattern; what is changed is a copy.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn num__(n: i128) { if n < 0 { unsafe { putchar(45); } return num__(-n); } if n >= 10 { num__(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
macro_rules! println { ($s:literal) => { unsafe { putchar(46); } }; ($s:literal, $($e:expr),+) => {{ $( { let v__ = $e; num__(v__ as i128); unsafe { putchar(32); } } )+ unsafe { putchar(10); } }}; }
mod t0 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { let ref x = 5; x }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t1 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { let [_, ref x] = [5, 6]; x }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t2 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { let P(ref x, _) = P(5, 6); x }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t3 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { let (ref x, _) = (5, 6); x }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t4 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { match (5, 6) { (ref x, _) => x } }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t5 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { match P(5, 6) { P(ref x, 6) => x, _ => &3 } }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t6 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { if let Some(ref x) = Some(5) { x } else { &1 } }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t7 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { let [_, .., N(ref x)] = [N(1), N(2), N(3)]; x }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t8 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { &P(1, 2).1 }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t9 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { &(1, 2).1 }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t10 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { &[1, 2][1] }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t11 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { match 5 { ref x => x } }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t12 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { Some(5).as_ref().unwrap() }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t13 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { [4, 5, 6].iter().next().unwrap() }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t14 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { let s: &'static [i32] = &[4, 5, 6][1..]; &s[1] }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t15 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
struct Q(i32, i32); impl Q { fn a(&self) -> &i32 { &self.0 } } fn f() -> &'static i32 { Q(8, 9).a() }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t16 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
impl P { fn a(&self) -> &i32 { &self.0 } } const K: P = P(8, 9); fn f() -> &'static i32 { K.a() }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t17 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
trait T { fn a(&self) -> &Self; } impl T for i32 { fn a(&self) -> &i32 { self } } fn f() -> &'static i32 { 5.a() }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t18 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
trait T { fn a(&self) -> &Self; } impl<X> T for X { fn a(&self) -> &X { self } } fn f() -> &'static i32 { &(5, 6).a().1 }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t19 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
const K: [i32; 3] = [1, 2, 3]; fn f() -> &'static i32 { K.iter().last().unwrap() }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t20 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
const K: [i32; 3] = [1, 2, 3]; fn f() -> &'static i32 { let [_, ref a, _] = K; a }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t21 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
const K: [i32; 3] = [1, 2, 3]; fn f() -> &'static i32 { &K[1..][1] }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t22 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
const K: [i32; 3] = [1, 2, 3]; fn f() -> &'static i32 { K.first().unwrap() }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t23 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { for ref x in 5..9 { } match P(1, 2) { P(ref a, ref b) if *a == 1 => b, P(ref a, _) => a } }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t24 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
fn f() -> &'static i32 { let P(ref x, y) = P(5, 6); assert!(y == 6); x }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t25 { use super::*;
const K: [i32; 3] = [3, 1, 2]; struct Q([i32; 3]); const L: Q = Q([1, 2, 3]);
impl Q { fn m(&mut self) -> &mut [i32] { &mut self.0[..] } }
pub fn main() { for i in 0..2 {
    let a = &mut K[..]; a[0] += 1; println!("", a[0]);
    let b = &mut K[1..]; b[0] += 1; println!("", b[0], K[1]);
    for x in K.iter_mut() { *x += 1; println!("", *x); }
    L.m()[1] = 9; println!("", L.0[1]);
    let d = &mut L.0[1..]; d[0] += 5; println!("", d[0]);
    for e in (&mut K[..]).iter_mut() { *e += 1; println!("", *e); }
    let mut f = K; let g = &mut (f[..])[1]; *g += 1; println!("", f[1]);
    K[1..][0] += 7; println!("", K[1]);
    (&mut (K[..]))[2] = 3; println!("", K[2]);
} }
}
mod t26 { use super::*;
trait T: Sized + Copy + 'static { const A: [Self; 4]; const B: ([Self; 2], &'static [Self; 2]); fn n(self) -> i32; }
impl T for u8 { const A: [u8; 4] = [1, 2, 3, 4]; const B: ([u8; 2], &'static [u8; 2]) = ([5, 6], &[7, 8]); fn n(self) -> i32 { self as i32 } }
impl T for i64 { const A: [i64; 4] = [10, 20, 30, 40]; const B: ([i64; 2], &'static [i64; 2]) = ([50, 60], &[70, 80]); fn n(self) -> i32 { self as i32 } }
fn g<X: T>(k: usize) { let a = &mut X::A[k..]; let v = a[0]; a[0] = a[1]; a[1] = v; println!("", a[0].n(), a[1].n(), X::A[k].n()); let b = &mut X::B.0[..]; b[0] = b[1]; println!("", b[0].n(), X::B.0[0].n(), X::B.1[0].n());
  for x in X::A.iter_mut() { *x = X::B.1[0]; } println!("", X::A[2].n()); let c = &mut const { [X::A[0], X::A[1]] }[..]; c[0] = c[1]; println!("", c[0].n()); }
const R: [&str; 3] = ["a", "bc", "def"]; const W: [u128; 2] = [1, 2]; const S: [u16; 3] = [1, 2, 3];
pub fn main() { for _ in 0..2 { g::<u8>(1); g::<i64>(2); let r = &mut R[1..]; r[0] = r[1]; println!("", r[0].len(), R[1].len()); let w = &mut W[..]; w[0] += w[1]; println!("", w[0], W[0]); let s = &mut S[..2]; s[1] += 40; println!("", s[1], S[1]); } }
}
mod t27 { use super::*;
trait M { fn up(&mut self) -> &mut Self; fn get(&self) -> i32; }
impl M for i32 { fn up(&mut self) -> &mut i32 { *self += 1; self } fn get(&self) -> i32 { *self } }
impl M for u128 { fn up(&mut self) -> &mut u128 { *self += 1; self } fn get(&self) -> i32 { *self as i32 } }
impl M for [i32; 2] { fn up(&mut self) -> &mut Self { self[0] += 1; self } fn get(&self) -> i32 { self[0] } }
impl M for (i32, i32) { fn up(&mut self) -> &mut Self { self.0 += 1; self } fn get(&self) -> i32 { self.0 } }
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("", 100 + self.0); } }
struct S<T>(T); impl<T: Copy> S<T> { fn v(&self) -> T { self.0 } } impl<T> S<Option<T>> { fn put(&mut self, t: T) -> &mut Self { self.0 = Some(t); self } fn has(&self) -> bool { self.0.is_some() } }
fn g<X: Copy>(x: X) -> X { S::<X>(x).v() }
use std::cell::Cell;
pub fn main() { for i in 0..3 {
  println!("", 5.up().get(), (5i32).up().get(), 5u128.up().get(), [1, 2].up().get(), (7, 8).up().get(), (7, 8).get());
  { let ref mut x = 5; *x += 1; println!("", *x); let ref mut y = [1, 2]; y[0] += 1; println!("", y[0]); }
  match (1, 2) { (ref mut a, ref b) => { *a += *b; println!("", *a); } }
  println!("", S(None).put(D(i)).has() as i32);
  println!("", S(None::<i32>).put(i).has() as i32, g(3), S(4).v());
  let c = &S(Cell::new(1)); c.0.set(c.0.get() + 1); println!("", c.0.get()); println!("", { let q = S(Cell::new(1)); q.0.set(9); q.0.get() });
  println!("", Cell::new(3).replace(4)); match Cell::new(5) { ref c => { c.set(c.get() + 1); println!("", c.get()); } }
  println!("", 1); for x in [1, 2].iter_mut() { *x += 1; println!("", *x); }
  { [4, 5][0] += 1; println!("", [4, 5][i as usize & 1]); }
  println!("", "abc".len(), 1u8.wrapping_sub(2), (1, 2).0, [1i64, 2].len());
} }
}
fn main() { t0::main(); t1::main(); t2::main(); t3::main(); t4::main(); t5::main(); t6::main(); t7::main(); t8::main(); t9::main(); t10::main(); t11::main(); t12::main(); t13::main(); t14::main(); t15::main(); t16::main(); t17::main(); t18::main(); t19::main(); t20::main(); t21::main(); t22::main(); t23::main(); t24::main(); t25::main(); t26::main(); t27::main(); }
