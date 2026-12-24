// What an `.await` in an argument gives is dropped with the other temporaries, also if the future is dropped in between (edition 2024).
//@ main.rs:; --edition 2024
use std::{future::Future, pin::{Pin, pin}, task::{Context, Poll, Waker}};
struct D(i32);
impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0); } }
struct Y<T>(u8, Option<T>);
impl<T> Unpin for Y<T> {}
impl<T> Future for Y<T> {
    type Output = T;
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> {
        if self.0 == 0 { return Poll::Ready(self.1.take().unwrap()); }
        self.0 -= 1;
        Poll::Pending
    }
}
fn y<T>(n: u8, x: T) -> Y<T> { Y(n, Some(x)) }
fn refs(_: &D, x: bool) -> bool { print!("refs "); x }

async fn inner() -> bool { refs(&y(0, D(1)).await, async { { let _v = D(2); y(1, ()).await; } true }.await) }
async fn block() -> bool { refs(&y(0, D(3)).await, { let _v = D(4); y(1, ()).await; true }) }
async fn pattern() -> bool { refs(&y(0, D(5)).await, async { let (v, _) = &(D(6), D(7)); y(1, ()).await; v.0 == 6 }.await) }

fn poll(n: u32, f: impl Future<Output = bool>) {
    {
        let mut f = pin!(f);
        for _ in 0..n { if f.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_ready() { print!("done "); break; } }
    }
    println!();
}
fn main() { for n in 1..3 { poll(n, inner()); poll(n, block()); poll(n, pattern()); } }
//@ expected
d2 d1 
d4 d3 
d6 d7 d5 
d2 refs d1 done 
d4 refs d3 done 
d6 d7 refs d5 done 
