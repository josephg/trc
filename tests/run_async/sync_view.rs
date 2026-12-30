// edition: 2024
// `SyncView` of what can be called and awaited.
use std::{pin::pin, future::Future, task::{Context, Waker, Poll}, sync::SyncView};
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); let mut c = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut c) { return x } } }
async fn once(f: impl AsyncFnOnce(u8) -> u16) -> u16 { f(1).await }
async fn twice(mut f: impl AsyncFnMut(u8) -> u16) -> u16 { f(1).await + f(2).await }
async fn shared(f: impl AsyncFn(u8) -> u16) -> u16 { f(1).await + f(2).await }
fn main() {
    let s = String::from("xyz"); let mut n = 0;
    println!("{}", run(once(SyncView::new(async move |x| x as u16 + s.len() as u16))));
    println!("{}", run(twice(SyncView::new(async |x| { n += 1; x as u16 * 10 })))); println!("{n}");
    println!("{}", run(shared(SyncView::new(async |x| x as u16 * 7))));
    let b: Box<dyn Fn(u8) -> std::future::Ready<u16>> = Box::new(|x| std::future::ready(x as u16)); println!("{}", run(shared(b)));
}
