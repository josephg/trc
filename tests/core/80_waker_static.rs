// The vtable of a waker is a constant that lives for ever; macros defined in a fn with `.await`.
use std::{future::Future, pin::Pin, task::*};
unsafe fn c(_: *const ()) -> RawWaker { RawWaker::new(std::ptr::null(), t()) } unsafe fn n(_: *const ()) {}
fn t() -> &'static RawWakerVTable { &RawWakerVTable::new(c, n, n, n) }
macro_rules! vt { ($t:ty) => { &RawWakerVTable::new(c, h::<$t>, n, n) } }
unsafe fn h<T>(_: *const ()) {}
fn g<T: 'static>() -> &'static RawWakerVTable { vt!(T) }
trait W { fn v() -> &'static RawWakerVTable where Self: Sized { vt!(Self) } } impl W for i8 {}
#[inline(never)] fn over() -> usize { let x = [7usize; 80]; x.iter().sum() }
struct Y(bool);
impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> { if self.0 { Poll::Ready(()) } else { self.0 = true; cx.waker().wake_by_ref(); Poll::Pending } } }
fn run<F: Future>(f: F) -> (F::Output, u32) {
    let w = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), t())) }; over();
    let mut cx = Context::from_waker(&w); let mut f = Box::pin(f); let mut n = 0;
    loop { n += 1; if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { return (x, n); } }
}
async fn mac(a: u32) -> u32 {
    macro_rules! one { () => { { Y(false).await; 1 } } }
    let b = a + one!();
    macro_rules! two { ($e:expr) => { { let k = $e; one!() + k } } }
    let c = { macro_rules! one { () => { 5 } } Y(false).await; b + one!() };
    let d = two!(c);
    Y(false).await; a + b + c + d
}
fn main() {
    let (a, b) = (t(), g::<u8>()); assert!(over() == 560 && a == t() && b == g::<u8>()); let _ = <i8 as W>::v();
    assert_eq!(run(async { Y(false).await; 3 }), (3, 2));
    assert_eq!(run(mac(1)), (18, 5));
}
