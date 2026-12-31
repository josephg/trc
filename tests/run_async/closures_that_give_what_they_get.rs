// An `async` closure whose future comes to something with the lifetime of its argument.
use std::{future::Future, pin::pin, task::{Context, Poll, Waker}};
fn run<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    loop {
        if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return x;
        }
    }
}
async fn first(f: impl AsyncFn(&str) -> &str) -> usize {
    let text = String::from("one two");
    f(&text).await.len()
}
async fn each(mut f: impl AsyncFnMut(&mut Vec<u32>, u32) -> &mut u32) -> Vec<u32> {
    let mut all = vec![];
    for n in 0..3 {
        *f(&mut all, n).await += 1;
    }
    all
}
fn main() {
    println!("{}", run(first(async |x| x)));
    println!("{}", run(first(async |x| x.split(' ').next().unwrap())));
    let mut calls = 0;
    println!("{:?}", run(each(async |all, n| {
        calls += 1;
        all.push(n * 10);
        all.last_mut().unwrap()
    })));
    println!("{calls}");
}
