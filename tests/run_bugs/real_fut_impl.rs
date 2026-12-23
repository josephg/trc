use std::panic::AssertUnwindSafe; use std::{future::Future, pin::pin, task::{Context, Poll, Waker}};
fn main() { let f = pin!(AssertUnwindSafe(async { 5 })); let mut c = Context::from_waker(Waker::noop()); match f.poll(&mut c) { Poll::Ready(x) => println!("{x}"), _ => println!("p") } }
