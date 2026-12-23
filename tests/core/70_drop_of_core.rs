// A program without a `Drop` of its own that holds a value of core which has one, and never names its type.
use std::task::{Context, Poll, Waker, RawWaker, RawWakerVTable};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
static N: AtomicU32 = AtomicU32::new(0);
static V: RawWakerVTable = RawWakerVTable::new(|p| { N.fetch_add(1, Relaxed); RawWaker::new(p, &V) }, |_| {}, |_| {}, |_| { N.fetch_add(100, Relaxed); });
fn poll(cx: &mut Context<'_>) -> Poll<()> { let w = cx.waker().clone(); if w.will_wake(cx.waker()) { Poll::Ready(()) } else { Poll::Pending } }
fn main() { let w = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &V)) }; println!("{:?} {}", poll(&mut Context::from_waker(&w)), N.load(Relaxed)); let v = w; { v }; println!("{}", N.load(Relaxed)); }
