use std::pin::Pin;
extern "C" { fn putchar(c: i32) -> i32; }
fn o(x: i64) { fn d(x: u64) { if x > 9 { d(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } } if x < 0 { unsafe { putchar(45); } } d(x.unsigned_abs()); unsafe { putchar(32); } }
trait T { fn g(&self) -> i64; fn h(&mut self) {} fn f(&self, p: P) -> i64 { p.n + self.g() } }
struct P { n: i64 }
struct N(i64);
struct Z;
impl T for N { fn g(&self) -> i64 { self.0 } fn h(&mut self) { self.0 += 1; } }
impl T for Z { fn g(&self) -> i64 { 5 } }
struct D(i64);
impl Drop for D { fn drop(&mut self) { o(-self.0); } }
trait M {}
impl M for Box<D> {} impl M for D {} impl M for Box<Box<D>> {} impl M for [Box<D>; 2] {}
struct W { t: Box<dyn T>, s: Box<[i64]>, r: &'static [i64], x: &'static str }
trait X { extern "C" fn b(self: Box<Self>, k: f64) -> i64; extern "C" fn c(&self, p: (u8, u8)) -> i64; }
impl X for D { extern "C" fn b(self: Box<Self>, k: f64) -> i64 { self.0 + k as i64 } extern "C" fn c(&self, p: (u8, u8)) -> i64 { self.0 * p.1 as i64 } }
fn m(b: Box<dyn T>) -> i64 { let f = || b.f(P { n: 4 }); f() }
fn main() {
    let b: Box<dyn T> = Box::new(N(3)); let f = || b.g(); o(f()); o(f()); o(m(Box::new(Z))); o(m(b));
    let mut b: Box<dyn T> = Box::new(N(3)); { let mut f = || b.h(); f(); f(); } o(b.g());
    { let mut g = || { let mut i = || b.h(); i(); i(); b.g() }; o(g()); }
    let s: Box<[i64]> = Box::new([1, 2, 3]); let f = || s.len() as i64 + s[2]; o(f()); let it = || s.iter().sum::<i64>(); o(it());
    let mut w = W { t: Box::new(N(8)), s: Box::new([4, 5]), r: &[6, 7, 8], x: "abcd" };
    { let f = || w.t.g() + w.s[1] + w.r[2] + w.x.len() as i64; o(f()); } { let mut f = || { w.t.h(); w.s[0] = 40; }; f(); } o(w.t.g() + w.s[0]);
    let mut p: Pin<Box<dyn T>> = Box::pin(N(9)); { let f = || p.g(); o(f()); } p = Box::pin(Z); o((|| p.g())());
    { let _a: Box<dyn M> = Box::new(Box::new(D(1))); let _b: Box<dyn M> = Box::new(Box::new(Box::new(D(2)))); let _c: Box<dyn M> = Box::new([Box::new(D(3)), Box::new(D(4))]); }
    let d: Box<dyn X> = Box::new(D(10)); o(d.c((2, 3))); o(d.b(2.5));
}
