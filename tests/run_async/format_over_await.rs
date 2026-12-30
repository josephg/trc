// edition: 2021
use std::{future::Future, pin::{Pin, pin}, task::{Context, Poll, Waker}};
struct Y(u8);
impl Future for Y { type Output = u8; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u8> { if self.0 == 0 { return Poll::Ready(7); } self.0 -= 1; Poll::Pending } }
struct D(u64);
impl D { fn get(&self) -> u64 { self.0 } }
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn d(x: u64) -> D { D(x) }
fn n(x: u64) -> [u64; 4] { [x, x + 1, x + 2, x + 3] }
#[inline(never)] fn waste() { let a = [0x7171717171717171u64; 160]; std::hint::black_box(&a); }
fn run<F: Future<Output = u64>>(f: F) { let mut f = pin!(f); let mut cx = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { println!("{x}"); return; } waste(); } }
// What `format_args!` refers to is there over an `await`, and what a call brings in does not overwrite what is still read.
async fn all() -> u64 {
    let a = format_args!("{} {:?}", d(4).get(), n(2)); Y(1).await; println!("{a}");
    let w = 9; let b = { format_args!("{:>w$?} {a}", n(3)[0]) }; Y(1).await; println!("{b}");
    let s: &str = &String::from("text"); let c = format_args!("{s} {}", s); Y(2).await; println!("{c}");
    println!("{} {}", Y(1).await, d(5).get());
    1
}
fn main() { run(all()); run(async { let x = 3u8; let y = [Y(1).await, x, Y(1).await + x]; y.iter().map(|x| *x as u64).sum() }) }
