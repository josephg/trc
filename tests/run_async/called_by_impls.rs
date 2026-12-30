// edition: 2024
// Whoever is async and callable by an impl is called by the methods of `AsyncFn`, which say which future is meant.
use std::{cell::Cell, pin::pin, future::Future, sync::SyncView, task::{Context, Waker, Poll}};
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); let mut c = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut c) { return x } } }
struct D<'a>(&'a Cell<u32>); impl Drop for D<'_> { fn drop(&mut self) { self.0.set(self.0.get() + 1) } }
async fn once<A>(f: impl AsyncFnOnce(A, u8) -> u16, a: A) -> u16 { f(a, 1).await }
async fn twice(mut f: impl AsyncFnMut(u8) -> u16) -> u16 { f(1).await + f(2).await }
async fn by_ref(f: &mut impl AsyncFnMut(u8) -> u16) -> u16 { f(1).await + f(2).await }
async fn shared(f: impl AsyncFn() -> u16) -> u16 { let g = &f; f().await + g().await }
fn main() {
    let (c, n, s) = (Cell::new(0), 5u16, String::from("xyz"));
    let (d, e) = (D(&c), D(&c)); let t = s.clone();
    println!("{}", run(once(Box::new(async move |a: String, x| { let _d = &d; x as u16 + n + a.len() as u16 + t.len() as u16 }), s.clone()))); println!("{}", c.get());
    let t = s.clone(); println!("{}", run(once(SyncView::new(async move |a: String, x| { let _e = &e; x as u16 + n + a.len() as u16 + t.len() as u16 }), s))); println!("{}", c.get());
    let mut k = 0; println!("{}", run(twice(Box::new(async |x| { k += 1; x as u16 * 10 })))); println!("{}", run(twice(SyncView::new(async |x| { k += 1; x as u16 * 10 })))); println!("{k}");
    println!("{}", run(by_ref(&mut SyncView::new(async |x| { k += 1; x as u16 })))); println!("{}", run(shared(SyncView::new(async || k)))); println!("{}", run(shared(Box::new(async move || k + n))));
}
