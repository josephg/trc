// edition: 2024
#![feature(async_fn_traits, unboxed_closures)]
use std::{pin::pin, ops::*, future::Future, task::{Context, Waker, Poll}}; fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); let mut c = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut c) { return x } } }
async fn o(f: impl AsyncFnOnce(u8) -> u16) -> u16 { f(1).await }
fn main() { let n = 5u16; println!("{}", run(o(async move |x: u8| x as u16 + n))); println!("{}", run(o(Box::new(async move |x: u8| x as u16 + n)))); }
