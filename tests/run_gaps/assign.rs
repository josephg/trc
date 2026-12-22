// Destructuring assignment and `_ = x`.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// basics
mod s0 {
use super::*;
struct S { x: u8, y: i64 } struct P(i64, u16);
fn se(n: i64) -> i64 { say(n); n }
pub fn main() {
    let (mut a, mut b) = (1i64, 2i64);
    (a, b) = (b, a); say(a); say(b);
    (a, _) = (7, 8); say(a); say(b);
    (_, b) = (se(1), se(2)); say(b);
    [a, b] = [b, a]; say(a); say(b);
    let mut c = 0u8;
    S { x: c, y: a } = S { x: 5, y: 6 }; say(c as i64); say(a);
    let mut y = 0; let mut x = 1;
    S { x, y } = S { x: 9, y: 10 }; say(x as i64); say(y);
    S { x, .. } = S { x: 19, y: 10 }; say(x as i64);
    let mut d = 3u16;
    P(a, d) = P(100, 200); say(a); say(d as i64);
    P(a, ..) = P(101, 200); say(a); P(.., d) = P(1, 2); say(d as i64);
    let mut v = [1i64, 2, 3];
    (v[0], v[2]) = (v[2], v[0]); say(v[0]); say(v[1]); say(v[2]);
    [v[1], .., a] = [10, 11, 12, 13]; say(v[1]); say(a);
    [_, a, _] = v; say(a);
    let mut t = (1i64, (2i64, 3i64));
    (t.0, (t.1.0, _)) = (4, (5, 6)); say(t.0); say(t.1.0); say(t.1.1);
    (t.1.0, t.1.1) = t.1; say(t.1.0);  (t.1.1, t.1.0) = t.1; say(t.1.0);
    (v[se(0) as usize], v[se(1) as usize]) = (se(20), se(21)); say(v[0]); say(v[1]);
    _ = se(3); _ = a; _ = (a, se(4)); _ = a == se(5) && b == se(6);
    ((a), (b, c)) = (1, (2, 3)); say(a); say(b); say(c as i64);
    ((a, b)) = (11, 12); say(a); say(b);
    (a) = 5; (b,) = (6,); say(a); say(b);
    (a, .., b) = (1, 2u8, 3u8, 4); say(a); say(b);
    (..) = (1, 2); () = (); (.., a) = (3, 4); say(a); (b, ..) = (3, 4); say(b);
}
}
// deferred plain
mod s1 {
use super::*;
pub fn main() { let a; let b; (a, b) = (3u8, 4i64); say(a as i64); say(b); let c; let d; [c, d] = [5, 6]; say(c as i64); say(d as i64); let e: u16 = c; }
}
// refs
mod s2 {
use super::*;
fn sw(a: &mut i64, b: &mut i64) { (*a, *b) = (*b, *a); } pub fn main() { let mut x = 1; let mut y = 2; sw(&mut x, &mut y); say(x); say(y); let mut r = &1; let mut q = &2i64; (r, q) = (q, r); say(*r); say(*q); let mut s: &[u8] = &[]; let mut z = "ab"; (s, z) = (&[1, 2, 3], "abc"); say(s.len() as i64); say(z.len() as i64); }
}
// generic
mod s3 {
use super::*;
struct G<T> { a: T, b: T } enum E<T> { V(T, T) } fn f<T>(mut p: T, mut q: T, r: T, s: T) -> (T, T) { G { a: p, b: q } = G { a: r, b: s }; (p, q) = (q, p); E::V(q, p) = E::V(q, p); (p, q) } pub fn main() { let (a, b) = f(1u8, 2, 3, 4); say(a as i64); say(b as i64); let (a, b) = f("a", "bb", "ccc", "dddd"); say(a.len() as i64); say(b.len() as i64); }
}
// module and alias
mod s4 {
use super::*;
mod m { pub struct S { pub x: u8 } pub struct P(pub u8); pub struct U; } type A = m::S; pub fn main() { let mut c = 0; m::S { x: c } = m::S { x: 3 }; say(c as i64); A { x: c } = m::S { x: 4 }; say(c as i64); m::P(c) = m::P(9); say(c as i64); m::P { 0: c } = m::P(10); say(c as i64); }
}
// self
mod s5 {
use super::*;
struct S { x: u8, y: u8 } impl S { fn f(&mut self) { (self.x, self.y) = (self.y, self.x); Self { x: self.y, y: self.x } = Self { x: self.x, y: self.y }; } } pub fn main() { let mut s = S { x: 1, y: 2 }; s.f(); say(s.x as i64); s.f(); say(s.y as i64); }
}
// closures and arms
mod s6 {
use super::*;
pub fn main() { let (mut a, mut b) = (1i64, 2i64); let mut f = || (a, b) = (b, a + 1); f(); f(); say(a); say(b); match a { 0 => (a, b) = (5, 6), _ => (b, a) = (7, 8) } say(a); say(b); let mut g = |x| { (a, _) = (x, 1); _ = b; }; g(4); say(a); if a == 4 { (a, b) = (0, 0) } else { _ = a } say(a); }
}
// closure swap captured fields
mod s7 {
use super::*;
struct S { x: i64, y: i64 } pub fn main() { let mut s = S { x: 1, y: 2 }; let mut t = [1i64, 2]; { let mut f = || { (s.x, s.y) = (s.y, s.x); [t[0], t[1]] = [t[1], t[0]]; }; f(); } say(s.x); say(t[0]); }
}
// loop
mod s8 {
use super::*;
pub fn main() { let (mut a, mut b) = (0u64, 1u64); for _ in 0..50 { (a, b) = (b, a + b); } say(a as i64); let mut i = 0; while i < 3 { (i, a) = (i + 1, a * 2); } say(a as i64); }
}
// drops
mod s9 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } fn mk(n: i64) -> D { say(n + 100); D(n) } struct P { a: D, b: D }
pub fn main() {
  let mut a = mk(1); let mut b = mk(2);
  (a, b) = (mk(3), mk(4)); say(1000);
  (a, _) = (mk(5), mk(6)); say(1001);
  (_, _) = (mk(7), mk(8)); say(1002);
  _ = mk(9); say(1003); _ = a; say(1004); _ = (mk(10), mk(11)); say(1005);
  (a, b) = (b, a); say(1006);
  P { a, .. } = P { b: mk(12), a: mk(13) }; say(1007);
  let mut p = P { a: mk(14), b: mk(15) };
  P { a: p.b, b: p.a } = p; say(1008); say(p.a.0);
  let t = (mk(16), mk(17)); (a, _) = t; say(1009); (_, b) = t; say(1010);
  let c; let d; (c, d) = (mk(18), mk(19)); say(1011); { let mut e = mk(20); (e, a) = (mk(21), mk(22)); say(1012); }
  [a, _] = [mk(23), mk(24)]; say(1013); 
  _ = &mk(25); say(1014); (a, _) = (mk(26), &mk(27)); say(1015);
}
}
// drops early exit
mod s10 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } fn mk(n: i64) -> D { say(n + 100); D(n) }
fn f(c: bool) -> i64 { let mut a = mk(1); let b; (a, b) = (mk(2), if c { return 5; } else { mk(3) }); say(b.0); 6 } pub fn main() { say(f(true)); say(f(false)); }
}
// drops conditional
mod s11 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } fn mk(n: i64) -> D { say(n + 100); D(n) }
fn f(c: bool) { let a; let b; let mut x = mk(9); if c { (a, b) = (mk(2), mk(3)); } else { (x, _) = (mk(4), mk(5)); } say(1); } pub fn main() { f(true); f(false); }
}
// move out ref
mod s12 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } struct O { d: D, n: i64 } impl Drop for O { fn drop(&mut self) { say(77); } }
pub fn main() { let mut o = O { d: D(1), n: 2 }; (o.d, o.n) = (D(3), 4); say(o.n); let r = &mut o; (r.d, r.n) = (D(5), 6); say(r.n); }
}
// nested expr rhs
mod s13 {
use super::*;
pub fn main() { let (mut a, mut b) = (1i64, 2i64); (a, b) = if a == 1 { (3, 4) } else { (5, 6) }; say(a + b); (a, b) = { let c = a; (c, c) }; say(a + b); (a, b) = match a { 3 => (b, 8), _ => return }; say(a + b); }
}
// rhs never
mod s14 {
use super::*;
fn f() -> i64 { let (mut a, mut b) = (1i64, 2i64); (a, b) = return 4; a } pub fn main() { say(f()); }
}
// in const
mod s15 {
use super::*;
const C: u8 = { let mut a = 1; let mut b = 2; (a, b) = (b, a); _ = a; a * 10 + b }; pub fn main() { say(C as i64); }
}
// unit struct
mod s16 {
use super::*;
struct U; pub fn main() { let mut a = 1; (U, a) = (U, 2); say(a); }
}
// drops arrays
mod s17 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } fn mk(n: i64) -> D { say(n + 100); D(n) } struct P { a: [D; 3], b: D }
pub fn main() { let mut a = mk(1); let mut b = mk(2); let mut c = mk(3);
 [_, a, _] = [mk(4), mk(5), mk(6)]; say(1000); [a, b, c] = [b, c, a]; say(1001); let r = [mk(7), mk(8)]; [b, c] = r; say(1002);
 P { a: [a, .., b], b: _ } = P { a: [mk(9), mk(10), mk(11)], b: mk(12) }; say(1003);  ([a, _, _], b) = ([mk(13), mk(14), mk(15)], mk(16)); say(1004); let p = P { a: [mk(17), mk(18), mk(19)], b: mk(20) }; P { a: [a, b, c], .. } = p; say(1005); }
}
// drops arrays runs
mod s18 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } fn m(b: i64) -> [D; 7] { [D(b+1), D(b+2), D(b+3), D(b+4), D(b+5), D(b+6), D(b+7)] }
pub fn main() { let mut a = D(1); let mut b = D(2);
 [_, _, a, _, _, b, _] = m(10); say(1000); [a, .., b] = m(20); say(1001); [.., a, _, _] = m(30); say(1002); [_, .., _] = m(40); say(1003); [_, a, ..] = m(50); say(1004); [..] = m(60); say(1005); [_, _, _, _, _, _, _] = m(70); say(1006); [_, _, .., _, a] = m(80); say(1007); }
}
// pairs in arrays
mod s19 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } 
pub fn main() { let mut a = D(1); let mut b = D(2);
 [(a, _), (_, b)] = [(D(3), D(4)), (D(5), D(6))]; say(1000); [_, (a, _), _] = [(D(13), D(14)), (D(15), D(16)), (D(17), D(18))]; say(1); }
}
fn main() {
    s0::main(); ch(10);
    s1::main(); ch(10);
    s2::main(); ch(10);
    s3::main(); ch(10);
    s4::main(); ch(10);
    s5::main(); ch(10);
    s6::main(); ch(10);
    s7::main(); ch(10);
    s8::main(); ch(10);
    s9::main(); ch(10);
    s10::main(); ch(10);
    s11::main(); ch(10);
    s12::main(); ch(10);
    s13::main(); ch(10);
    s14::main(); ch(10);
    s15::main(); ch(10);
    s16::main(); ch(10);
    s17::main(); ch(10);
    s18::main(); ch(10);
    s19::main(); ch(10);
}
