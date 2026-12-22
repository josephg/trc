use std::ops::{Add, Deref}; use std::cell::Cell; use std::hash::{Hash, Hasher};
extern "C" { fn putchar(c: i32) -> i32; } fn pc(c: u8) { unsafe { putchar(c as i32); } } fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); } fn out(n: i64) { num(n); pc(b' '); }
struct D(i64); impl Drop for D { fn drop(&mut self) { pc(b'~'); out(self.0); } }
trait Shape { const K: i64; type Out; fn area(&self) -> i64; fn twice(&self) -> i64 { self.area() * 2 + Self::K } fn o(self) -> Self::Out; }
struct Sq(i64, D); impl Shape for Sq { const K: i64 = 5; type Out = D; fn area(&self) -> i64 { self.0 * self.0 } fn o(self) -> D { D(self.0 + self.1.0) } }
fn sh(n: i64) -> impl Shape<Out = D> { Sq(n, D(n * 100)) } fn show(s: &impl Shape) -> i64 { s.twice() } fn eat(s: impl Shape<Out = impl Drop>) { let x = s.o(); pc(b'e'); }
fn evens(n: u32) -> impl Iterator<Item = u32> + Clone { (0..n).filter(|x| x % 2 == 0).map(move |x| x * n) } fn total(it: impl IntoIterator<Item = impl Into<i64>>) -> i64 { it.into_iter().map(|x| x.into()).sum() }
fn adder(k: i64) -> impl Fn(i64) -> i64 + Copy { move |x| x + k } fn comp<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |x| g(f(x)) }
fn counter() -> impl FnMut() -> i64 { let mut n = 0; move || { n += 1; n } } fn once(d: D) -> impl FnOnce() -> i64 { move || { let d = d; d.0 } }
fn opt(b: bool) -> Option<impl Fn() -> i64> { if b { Some(|| 42) } else { None } } fn pair() -> (impl Fn(i64) -> i64, impl Copy + Into<i64>) { (|x| x * 3, 4i32) }
struct Tr { v: [i64; 4], c: Cell<u32> } impl Tr { fn big(&self, m: i64) -> impl Iterator<Item = &i64> + '_ { self.c.set(self.c.get() + 1); self.v.iter().filter(move |x| **x > m) } fn each(&self, mut f: impl FnMut(&i64)) -> &Self { for x in &self.v { f(x) } self } }
fn add<T: Add<Output = T> + Copy>(a: T) -> impl Fn(T) -> T { move |b| a + b } fn der<'a>(x: &'a [u8; 3]) -> impl Deref<Target = [u8; 3]> + 'a { struct W<'b>(&'b [u8; 3]); impl<'b> Deref for W<'b> { type Target = [u8; 3]; fn deref(&self) -> &[u8; 3] { self.0 } } W(x) }
fn fact(n: u64) -> impl Copy + Into<u64> { if n == 0 { return 1u64; } n * fact(n - 1).into() } fn send(_: impl Send + 'static) { pc(b's'); } fn arr() -> [impl Fn() -> i64; 2] { let f = || 9; [f, f] }
fn main() {
    let s = sh(3); out(show(&s)); out(s.area()); eat(s); pc(b'\n'); { let a = sh(1); let _b = sh(2); let _ = sh(4); pc(b'|'); drop(a); pc(b'|'); } pc(b'\n');
    let e = evens(7); out(e.clone().count() as i64); out(total(e)); out(total([1u8, 2])); out(total(Some(-5i32))); for x in evens(3).zip(evens(5)) { out((x.0 + x.1) as i64); } pc(b'\n');
    let f = adder(10); let g = f; out(f(1) + g(2)); out(comp(f, |x| x * 2)(5)); out(comp(|x: u8| x as i64, adder(-1))(200)); let mut c = counter(); c(); c(); out(c()); { let o = once(D(8)); let p = once(D(9)); pc(b'|'); out(o()); pc(b'|'); } pc(b'\n');
    out(opt(true).map_or(0, |f| f())); out(opt(false).is_none() as i64); let (p, q) = pair(); out(p(5) + q.into()); let t = Tr { v: [5, 1, 7, 3], c: Cell::new(0) }; out(t.big(2).count() as i64 + t.big(4).sum::<i64>()); out(t.c.get() as i64); let mut z = 0; t.each(|x| z += x).each(|x| z -= 2 * x); out(z); pc(b'\n');
    out(add(1i64)(2)); out((add(0.5)(2.25) * 4.0) as i64); out(der(&[1, 2, 3])[1] as i64 + der(&[4, 5, 6]).len() as i64); out(fact(10).into() as i64); send(adder(1)); send(evens(1)); out(arr().iter().map(|f| f()).sum()); out(std::mem::size_of_val(&adder(1)) as i64); pc(b'\n');
}
