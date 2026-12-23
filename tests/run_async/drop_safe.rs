// A body that is read once more, as a variable changes while a value read from it still waits: a future that is dropped before it is ready drops what it holds, not itself.
use std::{future::Future, pin::{pin, Pin}, task::{Context, Poll, Waker}};
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("d{}", self.0); } }
struct Y(u8, f32); impl Future for Y { type Output = f32; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<f32> { if self.0 == 0 { return Poll::Ready(self.1); } self.0 -= 1; Poll::Pending } }
fn say(x: f32) -> f32 { println!("{x}"); x }
async fn f(k: i32, d: D) -> f32 {
    let mut n = 1;
    let m = n + { n += k; n } + if k == 3 { n } else { n -= 1; n };
    let a = Y(0, m as f32).await;
    let b = Y(2, a).await - { say(D(47).0 as f32); a };
    let e = D(5);
    say(b + Y(1, 2.0).await + e.0 as f32 + d.0 as f32)
}
async fn g(k: i32) -> f32 { let mut n = 1; let m = n + { n += k; n } + if k == 3 { n } else { n -= 1; n }; let e = D(m); let r = Y(1, 1.0).await; r + e.0 as f32 }
fn main() {
    for k in 0..5 {
        println!("- {k}");
        let mut x = pin!(f(3, D(9))); let mut y = pin!(g(k));
        for _ in 0..k { if let Poll::Ready(r) = x.as_mut().poll(&mut Context::from_waker(Waker::noop())) { println!("= {r}"); break; } }
        if k > 0 { for _ in 0..2 { if let Poll::Ready(r) = y.as_mut().poll(&mut Context::from_waker(Waker::noop())) { println!("y {r}"); break; } } }
    }
}
