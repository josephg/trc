// `async fn` in traits: with and without a body, as `-> impl Future` on one side, generic, through bounds; each future is polled 0, 1, 2 .. times and dropped then, until it is ready.
use std::{future::Future, pin::Pin, task::{Context, Poll, Waker}};
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: u64) { if n >= 10 { num(n / 10); } ch(48 + (n % 10) as u8); }
struct Y<T>(u8, Option<T>);
impl<T> Unpin for Y<T> {}
impl<T> Future for Y<T> { type Output = T; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> { if self.0 == 0 { ch(b'r'); return Poll::Ready(self.1.take().unwrap()); } self.0 -= 1; ch(b'p'); Poll::Pending } }
fn y<T>(n: u8, x: T) -> Y<T> { ch(b'y'); Y(n, Some(x)) }
struct I<T>(T); impl<T> std::future::IntoFuture for I<T> { type Output = T; type IntoFuture = Y<T>; fn into_future(self) -> Y<T> { ch(b'i'); y(1, self.0) } }
trait V { fn v(&self) -> u64; fn say(&self) -> u64 { ch(b'='); num(self.v()); ch(b' '); self.v() } }
impl V for i32 { fn v(&self) -> u64 { *self as u32 as u64 } } impl V for u8 { fn v(&self) -> u64 { *self as u64 } } impl V for u64 { fn v(&self) -> u64 { *self } } impl V for bool { fn v(&self) -> u64 { *self as u64 } }
impl V for u128 { fn v(&self) -> u64 { (*self >> 64) as u64 ^ *self as u64 } } impl V for f64 { fn v(&self) -> u64 { self.to_bits() } } impl V for f32 { fn v(&self) -> u64 { self.to_bits() as u64 } }
impl V for &str { fn v(&self) -> u64 { let mut n = 0u64; for b in self.as_bytes() { n = n.wrapping_mul(31).wrapping_add(*b as u64); } n } }
impl V for [i32; 4] { fn v(&self) -> u64 { self[0].v() ^ self[1].v() << 8 ^ self[2].v() << 16 ^ self[3].v() << 24 } }
impl V for (u8, u64) { fn v(&self) -> u64 { self.0.v() ^ self.1 << 3 } }
#[derive(Clone, Copy)] struct S { a: i32, b: u8, c: u64, d: [i32; 4], e: (u8, u64) }
impl V for S { fn v(&self) -> u64 { self.a.v() ^ self.b.v() << 5 ^ self.c << 2 ^ self.d.v() ^ self.e.v() } }
impl S { fn get(&self, i: i32) -> i32 { self.a.wrapping_add(i) } fn set(&mut self, i: i32) -> i32 { self.a = self.a.wrapping_sub(i); self.a } }
impl V for Option<i32> { fn v(&self) -> u64 { match self { Some(x) => x.v() + 1, None => 0 } } }
impl V for Result<i32, u8> { fn v(&self) -> u64 { match self { Ok(x) => x.v(), Err(e) => e.v() + 7 } } }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(b'd'); num(self.0.v()); ch(b' '); } } impl V for D { fn v(&self) -> u64 { self.0.v() } }
struct P { a: D, n: u64, b: D } impl V for P { fn v(&self) -> u64 { self.a.v() * 3 + self.b.v() + self.n } }
fn at(a: i32) -> usize { (a & 3) as usize }
fn two<A: V, B: V>(a: A, b: B) -> u64 { a.say(); b.v() }
fn refs<A: V, B: V>(a: &A, b: B) -> u64 { a.say() ^ b.v() }
async fn gener<T: V>(x: T, n: u8) -> T { x.say(); y(n, ()).await; x.say(); x }
async fn pass<F: Future>(f: F) -> F::Output { ch(b'<'); let r = f.await; ch(b'>'); r }
async fn sum(a: &[i32], n: u8) -> i32 { let mut s = 0i32; for x in a.iter() { s = s.wrapping_add(*x); y(n, ()).await; } s }
mod t0 { use super::*; trait T { async fn f(&self) -> i32; } struct A(i32); impl T for A { async fn f(&self) -> i32 { y(1, ()).await; self.0 } } pub async fn test(k: i32) -> u64 { A(3).f().await.say(); 0 } }
mod t1 { use super::*; trait T { async fn f(&self) -> i32 { y(1, ()).await; 7 } } struct A(i32); impl T for A {} impl T for u8 { async fn f(&self) -> i32 { *self as i32 } } pub async fn test(k: i32) -> u64 { A(3).f().await.say(); 9u8.f().await.say(); 0 } }
mod t2 { use super::*; trait T { async fn f(&self, d: D) -> D; } impl T for u8 { async fn f(&self, d: D) -> D { y(1, ()).await; d } } async fn g<X: T>(x: X) -> i32 { x.f(D(4)).await.0 } pub async fn test(k: i32) -> u64 { g(1u8).await.say(); 0 } }
mod t3 { use super::*; trait T { fn f(&self) -> impl Future<Output = i32>; } impl T for u8 { async fn f(&self) -> i32 { y(1, 5).await } } pub async fn test(k: i32) -> u64 { 1u8.f().await.say(); 0 } }
mod t4 { use super::*; trait T { async fn f(&self) -> i32; } impl T for u8 { fn f(&self) -> impl Future<Output = i32> { y(2, 6) } } pub async fn test(k: i32) -> u64 { 1u8.f().await.say(); 0 } }
mod t5 { use super::*; trait T { async fn f(&self) -> i32; } impl T for u8 { fn f(&self) -> Y<i32> { y(2, 6) } } pub async fn test(k: i32) -> u64 { 1u8.f().await.say(); 0 } }
mod t6 { use super::*; trait T { type O; async fn f(self) -> Self::O; } impl T for D { type O = (D, i32); async fn f(self) -> (D, i32) { y(1, ()).await; (self, 1) } } async fn g<X: T>(x: X) -> X::O { x.f().await } pub async fn test(k: i32) -> u64 { g(D(4)).await.1.say(); 0 } }
mod t7 { use super::*; trait T<A> { async fn f<B: V>(&self, a: A, b: B) -> (A, B); } impl<A> T<A> for u8 { async fn f<B: V>(&self, a: A, b: B) -> (A, B) { b.say(); y(1, ()).await; b.say(); (a, b) } } async fn g<A, X: T<A>>(x: X, a: A) -> A { x.f(a, 3i32).await.0 } pub async fn test(k: i32) -> u64 { g(1u8, D(4)).await.0.say(); 0 } }
mod t8 { use super::*; trait T { async fn f(&mut self, n: i32) -> i32 { self.g(n).await + 1 } async fn g(&mut self, n: i32) -> i32; } struct A(i32); impl T for A { async fn g(&mut self, n: i32) -> i32 { let d = D(1); self.0 += n; y(1, ()).await; self.0 } } pub async fn test(k: i32) -> u64 { let mut a = A(1); a.f(3).await.say(); a.f(4).await.say(); a.0.say(); 0 } }
mod t9 { use super::*; trait T { async fn f() -> i32; const C: i32; } impl T for u8 { const C: i32 = 4; async fn f() -> i32 { y(1, Self::C).await } } impl<X: T> T for Option<X> { const C: i32 = X::C + 1; async fn f() -> i32 { X::f().await + Self::C } } pub async fn test(k: i32) -> u64 { <Option<u8>>::f().await.say(); 0 } }
mod t10 { use super::*; trait T { async fn f(&self) -> impl V; } impl T for u8 { async fn f(&self) -> impl V { y(1, 5i32).await } } pub async fn test(k: i32) -> u64 { 1u8.f().await.say(); 0 } }
mod t11 { use super::*; trait T { async fn f(&self) -> impl V { y(1, 5i32).await } } impl T for u8 { } pub async fn test(k: i32) -> u64 { 1u8.f().await.say(); 0 } }
mod t12 { use super::*; trait T { async fn f(self: &Self, x: &mut i32); } impl T for u8 { async fn f(self: &Self, x: &mut i32) { *x += 1; y(1, ()).await; *x += *self as i32; } } pub async fn test(k: i32) -> u64 { let mut k = 1; 7u8.f(&mut k).await; k.say(); 0 } }
mod t13 { use super::*; trait T { async fn f(self) -> Self where Self: Sized; } impl T for D { async fn f(self) -> D { self } } impl<A: T, B: T> T for (A, B) { async fn f(self) -> Self { let b = self.1.f().await; y(1, ()).await; (self.0.f().await, b) } } pub async fn test(k: i32) -> u64 { let x = (D(1), (D(2), D(3))).f().await; x.0.say(); 0 } }
mod t14 { use super::*; trait T { async fn r(&self, n: i32) -> i32; } impl T for u8 { async fn r(&self, n: i32) -> i32 { if n == 0 { return 0; } y(1, ()).await; Box::pin(self.r(n - 1)).await + 1 } } pub async fn test(k: i32) -> u64 { 1u8.r(4).await.say(); 0 } }
mod t15 { use super::*; trait T { async fn f(&self) -> i32; } impl<F: Fn() -> i32> T for F { async fn f(&self) -> i32 { y(1, ()).await; self() } } async fn all(l: &[impl T]) -> i32 { let mut s = 0; for x in l.iter() { s += x.f().await; } s } pub async fn test(k: i32) -> u64 { all(&[|| 4, || 4]).await.say(); 0 } }
mod t16 { use super::*; trait T { async fn f(&self, x: (i32, D, D2)) -> i32; } struct D2(i32); impl T for u8 { async fn f(&self, (a, d, D2(b)): (i32, D, D2)) -> i32 { y(1, ()).await; a + b } } pub async fn test(k: i32) -> u64 { 1u8.f((1, D(2), D2(3))).await.say(); 0 } }
fn all<F: Future<Output = u64>>(test: fn(i32) -> F) { let mut k = 0; loop {
    let mut done = false;
    { let f = test(k as i32); let mut f = std::pin::pin!(f); let mut cx = Context::from_waker(Waker::noop()); num(k); ch(b':');
      for _ in 0..k { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { x.say(); done = true; break; } ch(b'|'); } }
    ch(b'\n'); if done || k > 60 { break; } k += 1;
} }
fn main() { all(t0::test); all(t1::test); all(t2::test); all(t3::test); all(t4::test); all(t5::test); all(t6::test); all(t7::test); all(t8::test); all(t9::test); all(t10::test); all(t11::test); all(t12::test); all(t13::test); all(t14::test); all(t15::test); all(t16::test); }
