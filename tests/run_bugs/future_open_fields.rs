// Futures of `T: ?Sized` that keep `&mut T` across an `.await` beside other variables: the fields are the same for all instances.
use std::{future::Future, pin::{Pin, pin}, task::{Context, Poll, Waker}};
struct Y(u8); impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { return Poll::Ready(()); } self.0 -= 1; Poll::Pending } }
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return x; } } }
trait Say { fn say(&self) -> usize; fn poke(&mut self); }
impl Say for [u8] { fn say(&self) -> usize { self.iter().map(|x| *x as usize).sum() } fn poke(&mut self) { self[0] += 1 } }
fn sz<F>(f: &F) -> usize { std::mem::size_of::<F>() }
struct M<'a, T: ?Sized> { w: &'a mut T, n: usize }
async fn a<T: ?Sized + Say>(m: M<'_, T>) -> usize { let w = m.w; let r = { let x = &mut *w; Y(1).await; x.poke(); x.say() }; Y(1).await; r }
async fn b<T: ?Sized + Say>(m: M<'_, T>) -> usize { let (mut n, w) = (m.n, m.w); n = n * 7 + { let x = &mut *w; Y(1).await; x.poke(); x.say() }; n }
async fn c<T: ?Sized + Say>(m: M<'_, T>) -> usize { let w = m.w; { let x = &mut *w; Y(1).await; x.poke(); } { let x = &mut *w; Y(1).await; x.poke(); } w.say() }
async fn d<T: ?Sized + Say>(m: M<'_, T>) -> usize { let (n, w) = (m.n as u8, m.w); let k = (n, 7u64); { let x = &*w; Y(1).await; Y(k.0).await; x.say() + n as usize + k.1 as usize } }
fn same<X: ?Sized>(x: &X) -> &X { x }
async fn e<T: ?Sized + Say>(m: M<'_, T>) -> usize { Y(1).await; let w = &*m.w; (if m.n == 1 { w } else { same(w) }).say() }
impl Say for u8 { fn say(&self) -> usize { *self as usize } fn poke(&mut self) { *self += 1 } }
fn go<T: ?Sized + Say>(x: &mut T) {
    let l = [run(a(M { w: x, n: 1 })), run(b(M { w: x, n: 1 })), run(c(M { w: x, n: 1 })), run(d(M { w: x, n: 1 })), run(e(M { w: x, n: 1 })), run(e(M { w: x, n: 2 }))];
    println!("{l:?} {}", x.say());
}
fn main() { go::<[u8]>(&mut [1u8, 2, 3]); go(&mut 5u8); let mut o = 9u8; let o: &mut dyn Say = &mut o; go(o); }
