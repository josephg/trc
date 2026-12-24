// edition: 2024
// The body of an async closure is a condition of which one side is known: the place after the jump is reached all the same.
use std::{future::*, pin::*, task::*};
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); let mut c = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut c) { return x; } } }
async fn once<A, R>(a: A, f: impl AsyncFnOnce(A) -> R) -> R { f(a).await }
fn main() {
    println!("{}", run(once(true, async |v: bool| false && v)));
    println!("{}", run(once(false, async |mut v: bool| (true || { v = !v; v }))));
    println!("{}", run((async || false && true)()));
    println!("{}", run((async |v: bool| false || v)(true)));
    println!("{}", run((async |v: bool| if false { v } else { true })(false)));
    println!("{}", run((async |v: bool| false && ready(v).await)(false)));
}
