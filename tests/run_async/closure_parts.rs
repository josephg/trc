// `async move` closures that are called by value and hold parts of variables: the future has references to where the whole variable would begin.
use std::{future::Future, pin::Pin, task::{Context, Poll, Waker}};
struct Y(u8);
impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { return Poll::Ready(()); } self.0 -= 1; Poll::Pending } }
fn run<F: Future>(f: F) -> F::Output { let mut f = std::pin::pin!(f); let mut cx = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { return x; } } }
fn call<A, F: Future>(a: A, f: impl FnOnce(A) -> F) -> F { f(a) }
fn boxed<A, F: Future>(a: A, f: Box<dyn FnOnce(A) -> F>) -> F { f(a) }
async fn once<A, R>(a: A, f: impl AsyncFnOnce(A) -> R) -> R { f(a).await }
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct S { a: u8, t: (u16, [u64; 3]), s: String, d: D, e: D }
fn new() -> S { S { a: 1, t: (2, [3, 4, 5]), s: "text".to_string(), d: D("d"), e: D("e") } }
struct Over(u32);
fn main() {
    let v = (87u8, 123523852960u64);
    println!("{}", run(call(1, async move |x: u64| v.1 + x)));
    println!("{}", run(call(1, async move |x: u64| { Y(1).await; v.1 + x })));
    println!("{}", run(boxed(1, Box::new(async move |x: u64| { Y(1).await; v.1 + x + v.0 as u64 }))));
    let mut w = (87u8, 5u64);
    println!("{}", run(call((), async move |()| { w.1 += 1; Y(1).await; w.1 += 1; w.1 })));
    println!("{}", w.1);
    let s = new();
    println!("{}", run(once(2, async move |n: usize| { let r = &s.t.1[n]; Y(2).await; let l = s.s.len(); Y(1).await; println!("{}", s.e.0); *r + l as u64 })));
    // References from outside stay as they are.
    let (s, o) = (new(), (Over(1), Over(70)));
    let (p, q) = (&s, &o);
    println!("{}", run(call(3u64, async move |n: u64| { let r = &p.t.1; Y(1).await; r[1] + n + q.1.0 as u64 + p.a as u64 })));
    // Given up before its end.
    let s = new();
    let f = call((), async move |()| { println!("{} {}", s.t.0, s.d.0); Y(9).await; println!("{}", s.s) });
    let mut f = Box::pin(f);
    let _ = f.as_mut().poll(&mut Context::from_waker(Waker::noop()));
    drop(f);
    println!("end");
}
