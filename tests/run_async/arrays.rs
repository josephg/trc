// Arrays of constants in async bodies: some are read where the data is, some live in the frame.
use std::{future::Future, pin::Pin, task::{Context, Poll, Waker}};
struct Y(bool);
impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 { Poll::Ready(()) } else { self.0 = true; Poll::Pending } } }
fn sum(x: &[u32]) -> u32 { let mut s = 0; for v in x { s = s * 3 + *v; } s }
async fn f(n: usize) -> u32 {
    let a = [1u32, 2, 3, 4, 5, 6, 7, 8];
    let mut b = [10u32, 20, 30, 40, 50, 60];
    let r = &a[2..];
    Y(false).await;
    b[n] += a[n];
    let c = [7u32, 8, 9, 10, 11, 12];
    let mut t = 0;
    for i in 0..3 { t += c[i] * b[i + 1]; Y(false).await; let d = [i as u32, 1, 2, 3, 4, 5]; b[i] = d[i] + c[n]; }
    t + sum(r) + sum(&b) + a[n]
}
// The future in the frame is of a type that is known only later.
async fn g(k: usize) -> usize { k + 1 }
async fn h(k: usize) -> u32 { let a = [1, 2, 3, k as u32 + 4]; let b = [5, 6, 7, 8]; let i = g(k).await; let c = [{ let f = g(k); drop(f); 9 }, 10, 11, 12]; a[i & 3] * 100 + b[i & 3] * 10 + c[g(i).await & 3] }
fn main() { let mut x = std::pin::pin!(h(1)); if let Poll::Ready(v) = x.as_mut().poll(&mut Context::from_waker(Waker::noop())) { println!("{v}"); }
    let mut x = std::pin::pin!(f(3)); let mut c = Context::from_waker(Waker::noop()); let mut k = 0; loop { k += 1; if let Poll::Ready(v) = x.as_mut().poll(&mut c) { println!("{k} {v}"); break; } } }
