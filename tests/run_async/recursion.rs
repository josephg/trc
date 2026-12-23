// A future that holds itself behind a pointer.
use std::{future::Future, pin::{pin, Pin}, task::{Context, Poll, Waker}};
struct D(i32);
impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0); } }
struct Y(u8);
impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { return Poll::Ready(()); } self.0 -= 1; Poll::Pending } }
async fn one(n: i32) -> i32 { if n == 0 { return 0; } let d = D(n); Y(1).await; Box::pin(one(n - 1)).await + d.0 }
async fn even(n: u32) -> bool { if n == 0 { true } else { let _d = D(n as i32); Box::pin(odd(n - 1)).await } }
async fn odd(n: u32) -> bool { Y(2).await; if n == 0 { false } else { even(n - 1).await } }
async fn object(n: i32, d: D) -> D { if n == 0 { return d; } let f: Pin<Box<dyn Future<Output = D>>> = Box::pin(object(n - 1, d)); Y(1).await; f.await }
/// Polls at most `most` times, then the future is dropped where it is.
fn run<T>(f: impl Future<Output = T>, most: u32) -> Option<T> {
    let mut f = pin!(f);
    for i in 0..most { if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { print!("[{i}] "); return Some(x); } }
    None
}
fn main() {
    for n in 0..6 { println!("{:?}", run(one(4), n)); }
    println!("{:?} {:?} {:?}", run(even(5), 100), run(even(4), 100), run(even(9), 3));
    for n in 0..5 { println!("{:?}", run(object(3, D(7)), n).map(|d| d.0)); }
}
