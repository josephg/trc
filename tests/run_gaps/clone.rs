// `Clone` and `Copy` implemented by hand.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// basic
mod s0 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 1) } } pub fn main() { let a = D(1); let b = a.clone(); let c = b.clone(); say(c.0 + 100); let d = Clone::clone(&c); let e = <D as Clone>::clone(&d); let f = D::clone(&e); say(f.0 + 200); }
}
// derived holds hand
mod s1 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 1) } } #[derive(Clone)] struct P { a: u8, b: D, c: [D; 2], d: (D, i64) } pub fn main() { let p = P { a: 9, b: D(1), c: [D(10), D(20)], d: (D(30), 7) }; let q = p.clone(); say(q.a as i64 + 100); say(q.b.0); say(q.c[0].0); say(q.c[1].0); say(q.d.0.0); say(q.d.1); }
}
// enum
mod s2 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 1) } } #[derive(Clone)] enum E { A, B(D, u8, D), C { x: i64 }, F(i64, D) } fn t(e: &E) { match e { E::A => say(1000), E::B(a, b, c) => { say(a.0); say(*b as i64); say(c.0); } E::C { x } => say(*x), E::F(a, b) => { say(*a); say(b.0); } } } pub fn main() { let l = [E::A, E::B(D(1), 2, D(3)), E::C { x: 5 }, E::F(6, D(7))]; let m = l.clone(); let mut i = 0; while i < 4 { t(&m[i]); i += 1; } t(&l[1].clone()); }
}
// generics
mod s3 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 1) } } fn dup<T: Clone>(x: &T) -> (T, T) { (x.clone(), x.clone()) } pub fn main() { let (a, b) = dup(&D(4)); say(a.0 + b.0); let (a, b) = dup(&5u8); say(a as i64 + b as i64); let (a, b) = dup(&"abc"); say(a.len() as i64 + b.len() as i64); let (a, b) = dup(&(D(1), 2i64)); say(a.0.0 + a.1 + b.0.0); let (a, b) = dup(&[1i64; 40]); say(a[39] + b[0]); let (a, b) = dup(&()); let (a, b) = dup(&-3i32); say(a as i64); let (a, b) = dup(&true); say(b as i64); let (a, b) = dup(&[3u8, 4, 5]); say(b[2] as i64); let c = |x: i64| x + 1; let (a, b) = dup(&c); say(a(1) + b(2)); let (a, _) = dup(&&D(6)); say(a.0); let (a, _) = dup(&(3u8 as char)); let (a, _) = dup::<fn(i64)>(&(say as fn(i64))); a(12); }
}
// generic type with bound
mod s4 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 1) } } struct W<T> { x: T, n: i64 } impl<T: Clone> Clone for W<T> { fn clone(&self) -> Self { W { x: self.x.clone(), n: self.n + 1 } } } pub fn main() { let a = W { x: D(1), n: 5 }; let b = a.clone(); say(b.x.0); say(b.n); let c = W { x: 3u8, n: 6 }.clone(); say(c.x as i64); say(c.n); let d = (W { x: W { x: 1u8, n: 2 }, n: 3 }).clone(); say(d.x.n); say(d.n); }
}
// generic type without bound
mod s5 {
use super::*;
struct N(i64); struct R<T> { p: *const T, c: *mut i64 } impl<T> Clone for R<T> { fn clone(&self) -> R<T> { unsafe { *self.c += 1; } R { p: self.p, c: self.c } } } pub fn main() { let n = N(5); let mut c = 1; let r = R { p: &n, c: &mut c }; let s = r.clone(); let t = s.clone(); say(unsafe { (*t.p).0 + *t.c }); }
}
// rc with drop
mod s6 {
use super::*;
struct R<T> { p: *const T, c: *mut i64 } impl<T> Clone for R<T> { fn clone(&self) -> Self { unsafe { *self.c += 1; } R { ..*self } } } impl<T> Drop for R<T> { fn drop(&mut self) { unsafe { *self.c -= 1; say(*self.c); } } } #[derive(Clone)] struct H { a: R<u8>, b: R<i64>, n: u8 } pub fn main() { let mut c = 1; let mut d = 1; let x = 3u8; let y = 4i64; let h = H { a: R { p: &x, c: &mut c }, b: R { p: &y, c: &mut d }, n: 3 }; { let g = h.clone(); say(c * 10 + d); let k = [g.clone(), g]; say(c * 10 + d); let l = k.clone(); say(c * 10 + d); } say(c * 10 + d); }
}
// derive copy hand clone
mod s7 {
use super::*;
#[derive(Copy)] struct D(i64); impl Clone for D { fn clone(&self) -> D { *self } } pub fn main() { let a = D(1); let b = a; let c = a.clone(); say(a.0 + b.0 + c.0); }
}
// hand copy and clone
mod s8 {
use super::*;
struct D(i64); impl Copy for D {} impl Clone for D { fn clone(&self) -> D { say(77); *self } } #[derive(Clone, Copy)] struct P(D, D); #[derive(Clone)] struct Q(D, D); pub fn main() { let a = D(1); let b = a; let c = a.clone(); say(a.0 + b.0 + c.0); let p = P(a, b); let q = p.clone(); let r = Q(a, b).clone(); let s = [a, b].clone(); let t = (a, b).clone(); say(q.0.0 + r.1.0 + s[1].0 + t.0.0); let u = [a; 5]; say(u[4].0); }
}
// hand copy derive clone
mod s9 {
use super::*;
#[derive(Clone)] struct D(i64); impl Copy for D {} pub fn main() { let a = D(1); let b = a; let c = a.clone(); say(a.0 + b.0 + c.0); }
}
// generic copy
mod s10 {
use super::*;
struct P<T> { p: *const T } impl<T> Copy for P<T> {} impl<T> Clone for P<T> { fn clone(&self) -> Self { *self } } struct N(i64); fn cp<T: Copy>(x: T) -> (T, T) { (x, x) } pub fn main() { let n = N(7); let p = P { p: &n }; let q = p; let (a, b) = cp(p); say(unsafe { (*p.p).0 + (*a.p).0 + (*b.p).0 }); }
}
// generic copy bound
mod s11 {
use super::*;
#[derive(Clone)] struct W<T>(T); impl<T: Copy> Copy for W<T> {} fn cp<T: Copy>(x: T) -> (T, T) { (x, x) } pub fn main() { let (a, b) = cp(W(4u8)); say(a.0 as i64 + b.0 as i64); let (c, d) = cp((W(W(1i64)), 3)); say(c.0.0.0 + d.1); }
}
// c enum
mod s12 {
use super::*;
enum E { A, B, C } impl Clone for E { fn clone(&self) -> E { match self { E::A => E::B, E::B => E::C, E::C => E::A } } } fn n(e: &E) -> i64 { match e { E::A => 1, E::B => 2, E::C => 3 } } #[derive(Clone)] struct P(u8, E, E); #[derive(Clone)] enum Q { X(E), Y(i64, E) } fn d<T: Clone>(x: &T) -> T { x.clone() } pub fn main() { say(n(&E::A.clone())); let p = P(1, E::B, E::C).clone(); say(n(&p.1)); say(n(&p.2)); let l = [E::A, E::B, E::C].clone(); say(n(&l[0]) * 100 + n(&l[1]) * 10 + n(&l[2])); say(n(&d(&E::C))); if let Q::Y(a, b) = d(&Q::Y(5, E::A)) { say(a * 10 + n(&b)); } }
}
// unit struct
mod s13 {
use super::*;
struct U; impl Clone for U { fn clone(&self) -> U { say(5); U } } #[derive(Clone)] struct P(U, u8, U); pub fn main() { let a = U.clone(); let b = P(U, 3, U).clone(); say(b.1 as i64); let c = [U, U].clone(); let d = (U, U).clone(); let e = [U; 0].clone(); }
}
// closures capture
mod s14 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 1) } } fn d<T: Clone>(x: &T) -> T { x.clone() } pub fn main() { let a = D(3); let b = 5i64; let f = move |x: i64| a.0 * 10 + b + x; let g = f.clone(); say(g(100)); let h = d(&g); say(h(0)); }
}
// fn value
mod s15 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 1) } } fn ap<T, F: Fn(&T) -> T>(x: &T, f: F) -> T { f(x) } pub fn main() { let a = ap(&D(1), D::clone); let b = ap(&a, Clone::clone); let c = ap(&b, <D as Clone>::clone); let d = ap(&c, |x| x.clone()); let f: fn(&D) -> D = D::clone; let e = f(&d); say(e.0); }
}
// trait bound clone
mod s16 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 1) } } trait Tr: Clone { fn two(&self) -> (Self, Self) { (self.clone(), self.clone()) } } impl Tr for D {} impl Tr for u8 {} impl<T: Clone> Tr for (T, T) {} pub fn main() { let (a, b) = D(4).two(); say(a.0 + b.0); let (a, b) = 4u8.two(); say(a as i64); let ((a, b), c) = (D(8), D(9)).two(); say(a.0 + b.0); }
}
// specialised args
mod s17 {
use super::*;
struct W<T>(T); impl Clone for W<u8> { fn clone(&self) -> Self { W(self.0 + 1) } } impl Clone for W<u16> { fn clone(&self) -> Self { W(self.0 + 2) } } pub fn main() { say(W(1u8).clone().0 as i64); say(W(1u16).clone().0 as i64); }
}
// user trait bound
mod s18 {
use super::*;
trait Show { fn show(&self) -> i64; } impl Show for u8 { fn show(&self) -> i64 { *self as i64 } } struct W<T>(T); impl<T: Show + Copy> Clone for W<T> { fn clone(&self) -> Self { say(self.0.show()); W(self.0) } } fn d<T: Clone>(x: &T) -> T { x.clone() } fn e<T: Show + Copy>(x: T) -> i64 { let w = W(x); let v = d(&(w, 1u8)); let u = d(&v.0); u.0.show() } pub fn main() { say(e(7u8)); }
}
// recursion list
mod s19 {
use super::*;
struct N { v: i64, next: *mut N } struct L<T> { a: [T; 3], n: usize } impl<T: Clone> Clone for L<T> { fn clone(&self) -> Self { L { a: self.a.clone(), n: self.n } } } #[derive(Clone)] struct M { l: L<L<u8>>, k: L<(i64, char)> } pub fn main() { let m = M { l: L { a: [L { a: [1, 2, 3], n: 1 }, L { a: [4, 5, 6], n: 2 }, L { a: [7, 8, 9], n: 3 }], n: 4 }, k: L { a: [(1, 'a'), (2, 'b'), (3, 'c')], n: 5 } }; let k = m.clone(); say(k.l.a[2].a[1] as i64); say(k.l.a[1].n as i64); say(k.k.a[1].0); say(k.k.a[2].1 as i64); }
}
// big copy
mod s20 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { D(self.0 + 1) } } #[derive(Clone)] struct B { a: [i64; 100], d: D, b: [u8; 77] } fn d<T: Clone>(x: &T) -> T { x.clone() } pub fn main() { let mut b = B { a: [3; 100], d: D(1), b: [4; 77] }; b.a[99] = 9; b.b[76] = 8; let c = d(&b); say(c.a[99] + c.a[0] + c.d.0 + c.b[76] as i64 + c.b[0] as i64); let e = d(&[1i64; 90]); say(e[89]); }
}
// option like
mod s21 {
use super::*;
enum O<T> { N, S(T) } impl<T: Clone> Clone for O<T> { fn clone(&self) -> Self { match self { O::N => O::N, O::S(x) => O::S(x.clone()) } } } impl<T: Copy> Copy for O<T> {} struct D(i64); impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 1) } } pub fn main() { let a = O::S(D(1)); let b = a.clone(); if let O::S(x) = b { say(x.0); } let c = O::S(4u8); let d = c; if let O::S(x) = c { say(x as i64); } if let O::S(x) = d.clone() { say(x as i64); } }
}
// var arg
mod s22 {
use super::*;
enum O<T> { N, S(T) } impl<T: Clone> Clone for O<T> { fn clone(&self) -> Self { match self { O::N => O::N, O::S(x) => O::S(x.clone()) } } } pub fn main() { let mut a = O::N; let b = a.clone(); a = O::S(3u8); let c = O::S(5).clone(); if let O::S(x) = c { say(x); } let d = (O::S(6), 1u8).clone(); if let O::S(x) = d.0 { say(x); } }
}
// derive copy generic
mod s23 {
use super::*;
#[derive(Copy)] struct D<T>(T); impl<T: Clone> Clone for D<T> { fn clone(&self) -> Self { D(self.0.clone()) } } pub fn main() { let a = D(3u8); let b = a; say(a.0 as i64 + b.0 as i64); }
}
// temp and args
mod s24 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(-self.0); } } impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 100) } } fn mk(n: i64) -> D { D(n) } fn t(a: D, b: D) -> i64 { a.0 + b.0 } pub fn main() { let a = mk(1).clone(); say(t(a.clone(), mk(2).clone())); let mut b = mk(3); b = b.clone(); say(b.0); let c = &b.clone(); say(c.0); let l = [a.clone(), b.clone()]; for x in 0..2usize { say(l[x].clone().0); } let r = &l; let m = r.clone(); say(m[1].0); let v = r[0].clone(); }
}
// self method shadow
mod s25 {
use super::*;
struct D(i64); impl D { fn clone(&self) -> i64 { 5 } } impl Clone for D { fn clone(&self) -> D { D(6) } } fn d<T: Clone>(x: &T) -> T { x.clone() } pub fn main() { let a = D(1); say(a.clone()); say(d(&a).0); say(Clone::clone(&a).0); }
}
// through refs
mod s26 {
use super::*;
struct D(i64); impl Clone for D { fn clone(&self) -> D { D(self.0 + 1) } } pub fn main() { let a = D(1); let r = &a; let rr = &r; let b = r.clone(); let c = rr.clone(); let e: D = (*rr).clone(); say(b.0 + c.0 * 10 + e.0 * 100); }
}
// const and static
mod s27 {
use super::*;
#[derive(Copy)] struct D(i64); impl Clone for D { fn clone(&self) -> D { D(self.0 + 1) } } const C: D = D(4); static S: [D; 2] = [C; 2]; pub fn main() { say(C.clone().0); say(S[1].clone().0); let a = S[0]; say(a.0); }
}
// where clause
mod s28 {
use super::*;
struct D<T>(T); impl<T> Clone for D<T> where T: Clone { fn clone(&self) -> D<T> { D(self.0.clone()) } } impl<T> Copy for D<T> where T: Copy {} pub fn main() { let a = D(3u8); let b = a; say(a.clone().0 as i64 + b.0 as i64); }
}
// drop heavy
mod s29 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(-self.0); } } impl Clone for D { fn clone(&self) -> D { say(self.0); D(self.0 + 100) } } #[derive(Clone)] enum E { A(D), B(D, D), C } #[derive(Clone)] struct P<T> { x: T, e: E } fn d<T: Clone>(x: &T) -> T { let a = x.clone(); say(9); let b = a.clone(); say(8); b } pub fn main() { let p = P { x: (D(1), [D(2), D(3)]), e: E::B(D(4), D(5)) }; let q = d(&p); say(7); let r = d(&E::C); let s = P { x: (q.x.0.clone(), [D(60), D(61)]), ..q.clone() }; say(6); let t = (E::A(D(50)).clone(), 3).0; say(5); q.clone(); let _ = t.clone(); say(4); }
}
// match on clone, loops, returns
mod s30 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(-self.0); } } impl Clone for D { fn clone(&self) -> D { D(self.0 + 1) } } #[derive(Clone)] enum E { A(D), B } fn f(e: &E) -> E { match e.clone() { E::A(d) if d.0 > 5 => E::B, E::A(d) => { let k = E::A(d.clone()); return k; } E::B => E::B } } pub fn main() { let mut e = E::A(D(1)); loop { e = f(&e); match &e { E::A(x) => say(x.0), E::B => break } } say(99); }
}
// captured by closure
mod s31 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(-self.0); } } impl Clone for D { fn clone(&self) -> D { D(self.0 + 1) } } struct P { a: D, b: D } pub fn main() { let p = P { a: D(1), b: D(5) }; let f = || p.a.clone(); let x = f(); say(x.0); let g = move || (p.a.clone(), p.b.0); let y = g(); say(y.1); let h = g.clone(); say(h().0.0); }
}
// iterator like assoc
mod s32 {
use super::*;
trait It { type I: Clone; fn g(&self) -> Self::I; fn h(&self) -> Self::I { self.g().clone() } } struct D(i64); impl Clone for D { fn clone(&self) -> D { D(self.0 + 1) } } struct S; impl It for S { type I = (D, u8); fn g(&self) -> (D, u8) { (D(4), 2) } } fn t<T: It>(x: T) -> T::I { x.h().clone() } pub fn main() { say(t(S).0.0); }
}
// many args stack 2
mod s33 {
use super::*;
struct D(i64, i64, i64); impl Clone for D { fn clone(&self) -> D { D(self.0 + 1, self.1, self.2) } } fn t<T: Clone>(a: T, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: i64, i: &T, j: &T) -> (T, T, i64) { a.clone().clone(); (i.clone(), j.clone(), b + h) } pub fn main() { let r = t(D(1, 2, 3), 1, 2, 3, 4, 5, 6, 7, &D(4, 5, 6), &D(7, 8, 9)); say(r.0.0 + r.1.2 + r.2); let r = t(1u8, 1, 2, 3, 4, 5, 6, 7, &2, &3); say(r.0 as i64 + r.1 as i64 + r.2); let r = t("a", 1, 2, 3, 4, 5, 6, 7, &"bc", &"def"); say(r.0.len() as i64 + r.1.len() as i64 + r.2); }
}
// signed small and enum in dup
mod s34 {
use super::*;
#[derive(Clone)] enum E { A = -5, B = 300 } struct D; impl Clone for D { fn clone(&self) -> D { D } } fn d<T: Clone>(x: &T) -> T { x.clone() } pub fn main() { say(d(&E::B) as i64); say(d(&E::A) as i64); say(d(&-7i8) as i64); say(d(&-700i16) as i64); say(d(&(-7i64)) as i64); say(d(&250u8) as i64); say(d(&(1u8, -3i16)).1 as i64); say(d(&'x') as i64); say(d(&[[1u8; 3]; 3])[2][2] as i64); let s: &[u8] = &[1, 2, 3]; say(d(&s).len() as i64); let c: &dyn_ = &3; } type dyn_ = u8;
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
    s20::main(); ch(10);
    s21::main(); ch(10);
    s22::main(); ch(10);
    s23::main(); ch(10);
    s24::main(); ch(10);
    s25::main(); ch(10);
    s26::main(); ch(10);
    s27::main(); ch(10);
    s28::main(); ch(10);
    s29::main(); ch(10);
    s30::main(); ch(10);
    s31::main(); ch(10);
    s32::main(); ch(10);
    s33::main(); ch(10);
    s34::main(); ch(10);
}
