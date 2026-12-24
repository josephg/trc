// What `pin!` holds is there as long as the variable, also over an `.await` between them.
use std::{future::Future, pin::{Pin, pin}, task::{Context, Poll, Waker}};
struct Y(u8);
impl Future for Y {
    type Output = u8;
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u8> { if self.0 == 0 { return Poll::Ready(7); } self.0 -= 1; Poll::Pending }
}
struct D(i32);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
async fn bound() -> u8 { let w = async { let d = D(1); let r = Y(1).await; println!("{}", d.0); r }; let mut w = pin!(w); Y(1).await; Y(1).await; w.as_mut().await }
async fn plain() -> u8 { let mut w = pin!(Y(2)); Y(1).await; w.as_mut().await + Y(1).await }
async fn within() -> u8 { let r = pin!(async { Y(1).await; D(2) }).await.0 as u8; Y(1).await; r }
async fn two() -> u8 { let (mut a, mut b) = (pin!(Y(1)), pin!(async { D(3); Y(3).await })); let x = a.as_mut().await; Y(2).await; x + b.as_mut().await }
/// Overwrites the stack below.
#[inline(never)] fn waste() { fill(100); }
fn fill(n: u32) { let mut a = [0x7171717171717171u64; 16]; std::hint::black_box(&mut a); if n > 0 { fill(n - 1); } std::hint::black_box(&a); }
fn run<F: Future<Output = u8>>(f: F) {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    for i in 0..20 { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { println!("{i}: {x}"); return; } waste(); }
    println!("not ready");
}
fn main() { run(bound()); run(plain()); run(within()); run(two()); }
