// Futures are no larger than those of rustc.
use std::future::{Future, IntoFuture};
use std::pin::{pin, Pin};
use std::task::{Context, Poll, Waker};
struct Twice(u32);
impl Future for Twice {
    type Output = u32;
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u32> {
        if self.0 == 0 { return Poll::Ready(7) }
        self.0 -= 1;
        Poll::Pending
    }
}
fn run<F: Future>(f: F) -> (F::Output, u32) {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    let mut n = 0;
    loop {
        n += 1;
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return (v, n) }
    }
}
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0) } }
async fn add(a: u32, b: u32) -> u32 { a + b }
use std::mem::size_of_val as sz;
async fn big(a: [u8; 100]) -> u8 { Twice(1).await; a[3] }
async fn two(a: u64) -> u64 { { let b = [1u8; 50]; Twice(1).await; std::hint::black_box(&b); } { let c = [1u8; 70]; Twice(1).await; std::hint::black_box(&c); } a }
async fn many(a: u8) { Twice(1).await; Twice(1).await; Twice(1).await; let s = String::new(); Twice(a as u32).await; drop(s) }
async fn nest() { big([0; 100]).await; big([1; 100]).await; }
async fn refs(v: &[u8], n: &mut u32) -> usize { for x in v { *n += *x as u32; Twice(1).await; } v.len() }
fn le(name: &str, ours: usize, rustc: usize) { println!("{name} {}", ours <= rustc); }
fn main() {
    le("big", sz(&big([0; 100])), 208); le("two", sz(&two(1)), 104); le("many", sz(&many(1)), 32); le("nest", sz(&nest()), 212); le("opt", sz(&Some(two(1))), 112);
    let mut n = 0; le("refs", sz(&refs(&[1], &mut n)), 72);
    let (f, g) = (two(1), Some(two(1))); println!("{}", sz(&f) == sz(&g));
}
