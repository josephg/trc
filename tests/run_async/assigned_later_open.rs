// `let x; x = &mut *w` across an `.await`: the fields of the future are the same whether `T` has a size or not.
use std::{future::Future, pin::{Pin, pin}, task::{Context, Poll, Waker}};
struct Y(u8); impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { return Poll::Ready(()); } self.0 -= 1; Poll::Pending } }
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return x; } } }
trait Say { fn say(&self) -> usize; fn poke(&mut self); }
impl Say for [u8] { fn say(&self) -> usize { self.iter().map(|x| *x as usize).sum() } fn poke(&mut self) { self[0] += 1 } }
async fn b<T: ?Sized + Say>(w: &mut T) -> usize { let n = { let x; x = &mut *w; Y(1).await; x.poke(); x.say() }; n }
fn main() { println!("{}", run(b::<[u8]>(&mut [1u8, 2, 3]))); }
