// pin, task and future by hand.
use std::pin::{pin, Pin}; use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker, ready}; use std::future::{self, Future, IntoFuture}; use std::cell::Cell; use std::marker::PhantomPinned;
struct Count(u32);
impl Future for Count { type Output = &'static str; fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> { if self.0 == 0 { Poll::Ready("done") } else { self.0 -= 1; cx.waker().wake_by_ref(); Poll::Pending } } }
struct Then<A, F> { a: A, f: Option<F> }
impl<A: Future + Unpin, T, F: FnOnce(A::Output) -> T + Unpin> Future for Then<A, F> { type Output = T;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> { let x = ready!(Pin::new(&mut self.a).poll(cx)); Poll::Ready((self.f.take().unwrap())(x)) } }
static mut WAKES: [u32; 4] = [0; 4];
fn hit(i: usize) { unsafe { WAKES[i] += 1 } }
const RW: RawWaker = { const V: RawWakerVTable = RawWakerVTable::new(|_| { hit(0); RW }, |_| hit(1), |_| hit(2), |_| hit(3)); RawWaker::new(std::ptr::null(), &V) };
fn block_on<F: IntoFuture>(f: F) -> (F::Output, u32) {
    let w = unsafe { Waker::from_raw(RW) }; let mut cx = Context::from_waker(&w); let mut f = pin!(f.into_future()); let mut n = 0;
    loop { n += 1; if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { return (x, n); } }
}
struct Into2; impl IntoFuture for Into2 { type Output = u8; type IntoFuture = future::Ready<u8>; fn into_future(self) -> future::Ready<u8> { future::ready(7) } }
struct Pinned { x: u32, _p: PhantomPinned }
impl Pinned { fn x(self: Pin<&mut Self>) -> &mut u32 { unsafe { &mut self.get_unchecked_mut().x } } fn rx(self: Pin<&Self>) -> u32 { self.get_ref().x } }
fn erased<'a>(f: Pin<&'a mut dyn Future<Output = &'static str>>) -> &'static str { let mut f = f; let mut cx = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { return x; } } }
struct D<'a>(&'a Cell<u32>); impl Drop for D<'_> { fn drop(&mut self) { self.0.set(self.0.get() + 1) } }
fn main() {
    assert!(block_on(Count(3)) == ("done", 4));
    unsafe { assert!(WAKES[0] == 0 && WAKES[1] == 0 && WAKES[2] == 3 && WAKES[3] == 1); }
    assert!(block_on(Then { a: Count(2), f: Some(|x: &'static str| x.len()) }) == (4, 3));
    assert!(block_on(Into2) == (7, 1));
    let mut k = 0; assert!(block_on(future::poll_fn(move |cx| { k += 1; if k < 5 { cx.waker().clone().wake(); Poll::Pending } else { Poll::Ready(k) } })) == (5, 5));
    unsafe { assert!(WAKES[0] == 4 && WAKES[1] == 4); }
    assert!(erased(pin!(Count(2))) == "done");
    let mut p = pin!(Pinned { x: 1, _p: PhantomPinned }); *p.as_mut().x() += 4; assert!(p.as_ref().rx() == 5); p.set(Pinned { x: 9, _p: PhantomPinned }); assert!(p.as_ref().rx() == 9);
    let y = unsafe { p.as_mut().map_unchecked_mut(|p| &mut p.x) }; *y.get_mut() = 11; assert!(p.x == 11);
    let c = Cell::new(0); { let d = pin!(D(&c)); assert!(c.get() == 0); let _e = d.as_ref(); } assert!(c.get() == 1);
    let w = Waker::noop(); assert!(w.will_wake(w)); let v = w.clone(); assert!(v.will_wake(w)); assert!(!unsafe { Waker::from_raw(RW) }.will_wake(w));
    let a = Poll::Ready(3).map(|x| x + 1); assert!(a == Poll::Ready(4) && a.is_ready() && !a.is_pending() && Poll::<i32>::Pending < a || a < Poll::Pending);
    let q: Poll<Result<u8, ()>> = Poll::Ready(Ok(2)); assert!(q.map_ok(|x| x * 2) == Poll::Ready(Ok(4))); let f: Poll<u8> = 5.into(); assert!(f == Poll::Ready(5));
    fn t(p: Poll<Result<u8, u8>>) -> Result<Poll<u8>, u16> { let x = p?; Ok(x) } assert!(t(Poll::Ready(Err(3))) == Err(3u16) && t(Poll::Pending) == Ok(Poll::Pending) && t(Poll::Ready(Ok(1))) == Ok(Poll::Ready(1)));
    let mut b = pin!(5); *b += 1; assert!(*b == 6 && Pin::into_inner(b) == &mut 6); static S: u8 = 4; assert!(*Pin::static_ref(&S) == 4);
    let _: fn() -> future::Pending<u8> = future::pending;
}
