// Futures in boxes and pins of `dyn`: a small executor.
use std::cell::Cell; use std::future::{self, Future}; use std::pin::Pin; use std::task::{Context, Poll, Waker};
type Fut<'a> = Pin<Box<dyn Future<Output = u32> + 'a>>;
struct Yield(u32, u32); impl Future for Yield { type Output = u32; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u32> { if self.0 == 0 { return Poll::Ready(self.1); } self.0 -= 1; Poll::Pending } }
struct Join<'a> { l: [Option<Fut<'a>>; 3], sum: u32 }
impl Future for Join<'_> { type Output = u32; fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
    let me = &mut *self; let mut open = false;
    for x in me.l.iter_mut() { let r = match x { Some(f) => f.as_mut().poll(cx), None => continue }; match r { Poll::Ready(n) => { me.sum += n; *x = None; } Poll::Pending => open = true } }
    if open { Poll::Pending } else { Poll::Ready(me.sum) } } }
struct D<'a>(&'a Cell<u32>, Yield); impl Drop for D<'_> { fn drop(&mut self) { self.0.set(self.0.get() + 1) } }
impl Future for D<'_> { type Output = u32; fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> { Pin::new(&mut self.1).poll(cx) } }
fn run<F: Future>(f: F) -> (F::Output, u32) { let mut f = Box::pin(f); let mut cx = Context::from_waker(Waker::noop()); let mut n = 1; loop { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { return (x, n); } n += 1; } }
fn main() {
    let c = Cell::new(0);
    let j = Join { l: [Some(Box::pin(Yield(2, 10))), Some(Box::pin(D(&c, Yield(4, 20)))), Some(Box::pin(future::ready(3)))], sum: 0 };
    assert!(run(j) == (33, 5) && c.get() == 1);
    let b: Box<dyn Future<Output = u32> + Unpin> = Box::new(Yield(1, 6)); assert!(run(b) == (6, 2));
    { let _f: Fut = Box::pin(D(&c, Yield(1, 1))); } assert!(c.get() == 2);
    let mut b: Pin<Box<u32>> = Box::pin(4); *b += 1; b.set(*b * 2); assert!(*b == 10 && *Pin::into_inner(b) == 10);
}
