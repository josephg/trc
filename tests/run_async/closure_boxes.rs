// Futures of `async move` closures called by value: what the closure held is dropped once, also if the future is given up in the middle, and also what lies in boxes.
use std::{future::Future, pin::Pin, task::{Context, Poll, Waker}};
struct Y(u8); impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { return Poll::Ready(()); } self.0 -= 1; Poll::Pending } }
fn run<F: Future>(f: F) -> F::Output { let mut f = Box::pin(f); let mut cx = Context::from_waker(Waker::noop()); loop { junk(9); if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { return x; } } }
#[inline(never)] fn junk(n: u64) -> u64 { let a = std::hint::black_box([n; 60]); a[7] }
fn call<A, R>(a: A, f: impl FnOnce(A) -> R) -> R { f(a) }
fn mv<T>(t: T) -> T { junk(3); std::hint::black_box(t) }
struct D(u64); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct In { x: u8, w: [u64; 3], s: String, d: D } struct S { a: u8, i: In, t: (u16, In), b: Box<In> }
fn inn(n: u64) -> In { In { x: n as u8, w: [n, n + 1, n + 2], s: format!("s{n}"), d: D(n) } }
fn new(n: u64) -> S { S { a: 1, i: inn(n), t: (2, inn(n + 100)), b: Box::new(inn(n + 200)) } }
fn main() {
    { let mut f = Box::pin(async { let s = new(10); call(1, async move |_: i32| { Y(1).await; let r = &s; r.a }).await }); let _ = f.as_mut().poll(&mut Context::from_waker(Waker::noop())); println!("x"); drop(f); }
    { let mut f = Box::pin(async { let s = new(10); call(1, async move |_: i32| { Y(1).await; s.b.w[0] }).await }); let _ = f.as_mut().poll(&mut Context::from_waker(Waker::noop())); println!("x"); drop(f); }
    { let s = new(10); println!("{}", run(call(1, async move |_: i32| { Y(1).await; call(2, async |_: i32| { Y(1).await; s.b.w[1] }).await }))); }
    { let s = new(10); println!("{}", run(call(1, async move |_: i32| { Y(1).await; call(2, async |_: i32| { Y(1).await; s.b.w[1] }).await }))); }
    { let s = new(10); println!("{}", run(call(1, async move |_: i32| { Y(1).await; (async { Y(1).await; s.b.w[1] }).await }))); }
    { let s = new(10); let mut f = Box::pin(call(1, async move |_: i32| { Y(1).await; s.b.w[0] })); let _ = f.as_mut().poll(&mut Context::from_waker(Waker::noop())); println!("x"); drop(f); }
    { let mut f = Box::pin(async { let s = new(10); let g = call(1, async move |_: i32| { Y(1).await; s.b.w[0] }); println!("m"); }); run(f); }
    { let mut f = Box::pin(async { let s = new(10); let g = call(1, async move |_: i32| { Y(1).await; s.b.w[0] }); Y(1).await; println!("m"); }); run(f); }
    { let mut f = Box::pin(async { let s = new(10); let g = call(1, async move |_: i32| { Y(1).await; s.b.w[0] }); g.await; println!("m"); }); run(f); }
    { let s = (1, Box::new((7u64, 5u64))); println!("{}", run(call(1, async move |_: i32| { (async { s.1.0 }).await }))); }
    { let s = (1, Box::new((7u64, D(5)))); println!("{}", run(call(1, async move |_: i32| { (async { s.1.0 }).await }))); }
    { let s = (1, Box::new((7u64, D(5)))); println!("{}", run(call(1, async move |_: i32| { (|| s.1.0)() }))); }
    { let s = (D(1), Box::new((7u64, 6u64))); println!("{}", run(call(1, async move |_: i32| { (async { s.1.0 }).await }))); }
    { let s: (u8, Box<[u64]>) = (1, Box::new([5, 6, 7])); println!("{}", run(call(1, async move |i: usize| { Y(1).await; s.1[i] }))); }
    { let s: (u8, Box<[u64]>) = (1, Box::new([5, 6, 7])); println!("{}", run(call(1, async move |i: usize| { let r = &*s.1; Y(1).await; r[i] }))); }
    { let s: (u8, Box<dyn Fn(u64) -> u64>) = { let k = vec![1u64, 2]; (1, Box::new(move |n| k[1] + n)) }; println!("{}", run(call(1, async move |i: u64| { let r = &*s.1; Y(1).await; r(i) }))); }
    { let s: (D, Box<(D, Box<(D, u64)>)>) = (D(1), Box::new((D(2), Box::new((D(3), 6))))); println!("{}", run(call(1, async move |_: i32| { (async { let h = || s.1.1.1; Y(1).await; h() }).await }))); println!("m"); }
    { let s: (D, Box<(D, Box<(D, u64)>)>) = (D(1), Box::new((D(2), Box::new((D(3), 6))))); let f = async move { let g = async { let h = async { s.1.1.1 }; h.await }; g.await }; println!("{}", run(f)); println!("m"); }
}
