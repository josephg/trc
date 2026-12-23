// What futures drop, and when: each case is polled 0, 1, 2 .. times and dropped then, until it is ready. `p`: pending, `r`: ready, `dN`: a drop.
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
mod t0 { use super::*; async fn g(x: D) -> u8 { 1 } pub async fn test(k: i32) -> u64 { g(D(1)).await; 0 } }
mod t1 { use super::*; async fn g(x: D) -> D { x } pub async fn test(k: i32) -> u64 { g(D(1)).await; 0 } }
mod t2 { use super::*; async fn g<T>(x: T) -> u8 { 1 } pub async fn test(k: i32) -> u64 { g(D(1)).await; 0 } }
mod t3 { use super::*; async fn g<T>(x: T) -> T { x } pub async fn test(k: i32) -> u64 { g(D(1)).await; 0 } }
mod t4 { use super::*; async fn g<T>(x: T) { sink(x) } fn sink<T>(x: T) {} pub async fn test(k: i32) -> u64 { g(D(1)).await; 0 } }
mod t5 { use super::*; async fn g(x: D, _: D, y: D, (a, b): (D, D)) { y1().await; } async fn y1() { y(1, ()).await } pub async fn test(k: i32) -> u64 { g(D(1), D(2), D(3), (D(4), D(5))).await; 0 } }
mod t6 { use super::*; async fn g((a, b): (D, D), _: D, z: D) { let q = D(6); y(1, ()).await; drop(b); y(1, ()).await; } pub async fn test(k: i32) -> u64 { g((D(4), D(5)), D(2), D(3)).await; 0 } }
mod t7 { use super::*; async fn g((a, _): (D, D), _: D, z: D) { let q = D(6); y(1, ()).await; drop(a); y(1, ()).await; } pub async fn test(k: i32) -> u64 { g((D(4), D(5)), D(2), D(3)).await; 0 } }
mod t8 { use super::*; async fn g(p: P, k: i32) { if k > 2 { drop(p.a); } y(1, ()).await; if k > 3 { drop(p.b) } y(1, ()).await; } pub async fn test(k: i32) -> u64 { g(P { a: D(4), n: 5, b: D(5) }, k).await; 0 } }
mod t9 { use super::*; async fn g<T>(p: Option<T>, k: i32) -> Option<T> { if k > 2 { return None; } y(1, ()).await; p } pub async fn test(k: i32) -> u64 { g(Some(D(4)), k).await; 0 } }
mod t10 { use super::*; pub async fn test(k: i32) -> u64 { let f = gener(D(1), 2); let e = D(2); if k > 1 { f.await; }; 0 } }
mod t11 { use super::*; pub async fn test(k: i32) -> u64 { let d = D(1); let f = async { d }; f.await; 0 } }
mod t12 { use super::*; pub async fn test(k: i32) -> u64 { let d = D(1); let f = async { d.say(); y(1, ()).await; 1 }; f.await; 0 } }
mod t13 { use super::*; pub async fn test(k: i32) -> u64 { let d = D(1); let f = async move { d.say(); y(1, ()).await; 1 }; f.await; 0 } }
mod t14 { use super::*; pub async fn test(k: i32) -> u64 { let d = P { a: D(4), n: 5, b: D(5) }; let f = async move { d.a.say(); y(1, ()).await; 1 }; f.await; 0 } }
mod t15 { use super::*; pub async fn test(k: i32) -> u64 { let d = P { a: D(4), n: 5, b: D(5) }; let f = async move { if k == 2 { drop(d.a); } y(1, ()).await; 1 }; f.await; 0 } }
mod t16 { use super::*; pub async fn test(k: i32) -> u64 { let d = P { a: D(4), n: 5, b: D(5) }; let f = async move { if k == 2 { drop(d.a); } y(1, ()).await; d.b.say() }; let e = D(9); f.await; 0 } }
mod t17 { use super::*; pub async fn test(k: i32) -> u64 { let a = gener(D(1), 0).await; 0 } }
mod t18 { use super::*; pub async fn test(k: i32) -> u64 { y(2, gener(D(1), 0).await).await; 0 } }
mod t19 { use super::*; pub async fn test(k: i32) -> u64 { let a = &pass(y(2, D(1))).await; 0 } }
mod t20 { use super::*; pub async fn test(k: i32) -> u64 { let a = &(gener(D(1), 1).await, y(1, D(2)).await); y(1, ()).await; 0 } }
mod t21 { use super::*; pub async fn test(k: i32) -> u64 { let a = P { a: gener(D(4), 1).await, n: 5, b: D(5) }; y(1, ()).await; 0 } }
mod t22 { use super::*; pub async fn test(k: i32) -> u64 { let P { a, .. } = P { a: D(4), n: 5, b: y(1, D(5)).await }; y(1, ()).await; 0 } }
mod t23 { use super::*; pub async fn test(k: i32) -> u64 { if k & 1 == 0 { let d = D(3); y(1, ()).await; let e = D(4); if k > 2 { return 7; } }; 0 } }
mod t24 { use super::*; pub async fn test(k: i32) -> u64 { loop { let d = D(3); y(1, ()).await; let e = D(4); if k > 2 { break; } y(1, ()).await; if k == 1 { continue; } drop(d); y(1, ()).await }; 0 } }
mod t25 { use super::*; pub async fn test(k: i32) -> u64 { let o; if k > 1 { o = D(1); y(1, ()).await; } y(1, ()).await; 0 } }
mod t26 { use super::*; pub async fn test(k: i32) -> u64 { let mut o = D(1); y(1, ()).await; o = D(2); y(1, ()).await; drop(o); y(1, ()).await; o = D(3); y(1, ()).await; 0 } }
mod t27 { use super::*; pub async fn test(k: i32) -> u64 { let Some(o) = y(1, Some(D(1))).await else { return 1 }; y(1, ()).await; let Some(5) = y(1, Some(o.0)).await else { return D(8).say() }; 0 } }
mod t28 { use super::*; pub async fn test(k: i32) -> u64 { match y(1, D(3)).await { D(1) => {} ref d => { y(1, ()).await; d.say(); } }; 0 } }
mod t29 { use super::*; pub async fn test(k: i32) -> u64 { let x = 'a: { let d = D(1); y(1, ()).await; if k > 1 { break 'a D(2) } y(1, ()).await; d }; y(1, ()).await; 0 } }
mod t30 { use super::*; pub async fn test(k: i32) -> u64 { let v = [D(1), y(1, D(2)).await, D(3)]; let [a, ..] = v; y(1, ()).await; 0 } }
mod t31 { use super::*; pub async fn test(k: i32) -> u64 { let v = (D(1), D(2)); let c = move || v.0.say(); y(1, ()).await; c(); y(1, ()).await; 0 } }
mod t32 { use super::*; pub async fn test(k: i32) -> u64 { let v = async { D(1) }; let w = async { D(2); y(1, ()).await; v.await }; let mut w = std::pin::pin!(w); y(1, ()).await; w.as_mut().await; 0 } }
mod t33 { use super::*; pub async fn test(k: i32) -> u64 { D(1).0 + y(1, 2).await + D(3).0; y(1, ()).await; 0 } }
mod t34 { use super::*; pub async fn test(k: i32) -> u64 { { D(1) }.0 + { let d = D(4); y(1, 2).await }; y(1, ()).await; 0 } }
mod t35 { use super::*; pub async fn test(k: i32) -> u64 { let c = |x: D| async move { y(1, ()).await; x.say() }; c(D(1)).await; y(1, ()).await; c(D(2)).await; 0 } }
mod t36 { use super::*; pub async fn test(k: i32) -> u64 { for i in 0..3 { let d = D(i); if i == 1 { y(1, D(9)).await; continue; } y(1, &d).await.say(); }; 0 } }
mod t37 { use super::*; pub async fn test(k: i32) -> u64 { let mut v = D(1); let r = &mut v; y(1, ()).await; *r = D(2); y(1, ()).await; r.0 = 5; y(1, ()).await; v.say(); 0 } }
mod t38 { use super::*; async fn e(k: i32) -> Result<D, D> { let a = y(1, Ok::<D, D>(D(1))).await?; let b = y(1, if k > 3 { Ok(D(3)) } else { Err(D(2)) }).await?; drop(a); Ok(b) } pub async fn test(k: i32) -> u64 { match e(k).await { Ok(d) => d.say(), Err(d) => d.say() + 1 }; 0 } }
mod t39 { use super::*; pub async fn test(k: i32) -> u64 { if let D(3) = y(1, D(3)).await { y(1, ()).await; }; while let Some(D(n)) = y(1, if k > 2 { None } else { Some(D(5)) }).await { y(2, n).await; }; 0 } }
mod t40 { use super::*; async fn f0(k: i32) -> D { if k == 1 { return D(101); } y(1, ()).await; D(173) } pub async fn test(k: i32) -> u64 { f0(k).await.say(); 0 } }
fn all<F: Future<Output = u64>>(test: fn(i32) -> F) { let mut k = 0; loop {
    let mut done = false;
    { let f = test(k as i32); let mut f = std::pin::pin!(f); let mut cx = Context::from_waker(Waker::noop()); num(k); ch(b':');
      for _ in 0..k { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { x.say(); done = true; break; } ch(b'|'); } }
    ch(b'\n'); if done || k > 60 { break; } k += 1;
} }
fn main() { all(t0::test); all(t1::test); all(t2::test); all(t3::test); all(t4::test); all(t5::test); all(t6::test); all(t7::test); all(t8::test); all(t9::test); all(t10::test); all(t11::test); all(t12::test); all(t13::test); all(t14::test); all(t15::test); all(t16::test); all(t17::test); all(t18::test); all(t19::test); all(t20::test); all(t21::test); all(t22::test); all(t23::test); all(t24::test); all(t25::test); all(t26::test); all(t27::test); all(t28::test); all(t29::test); all(t30::test); all(t31::test); all(t32::test); all(t33::test); all(t34::test); all(t35::test); all(t36::test); all(t37::test); all(t38::test); all(t39::test); all(t40::test); }
