// Panics in a future, also in what it drops, and futures that are dropped after so many polls.
use std::future::{Future, IntoFuture};
use std::pin::{pin, Pin};
use std::task::{Context, Poll, Waker};
struct Twice(u32);
impl Future for Twice {
    type Output = u32;
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u32> {
        if self.0 == 0 { return Poll::Ready(7) }
        self.0 -= 1;
        Poll::Pending
    }
}
fn run<F: Future>(f: F) -> (F::Output, u32) {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    let mut n = 0;
    loop {
        n += 1;
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return (v, n) }
    }
}
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0) } }
async fn add(a: u32, b: u32) -> u32 { a + b }
use std::panic::{catch_unwind, AssertUnwindSafe};
async fn inner(a: D, at: u32) -> u32 { let b = D("b"); if at == 0 { panic!("zero") } Twice(1).await; let c = D("c"); if at == 1 { panic!("one") } drop(a); Twice(1).await; if at == 2 { panic!("two") } let _k = (b, c); 5 }
async fn outer(at: u32) -> u32 { let o = D("o"); let v = [D("v0"), D("v1")]; let n = inner(D("a"), at).await; let _ = &v; if at == 3 { panic!("three") } Twice(1).await; let _ = &o; n }
struct P(&'static str, bool);
impl Drop for P { fn drop(&mut self) { println!("drop P {}", self.0); if self.1 { panic!("in drop {}", self.0) } } }
async fn dropping(bad: u32) { let _a = P("a", bad == 0); let _b = P("b", bad == 1); let _c = P("c", bad == 2); Twice(1).await; let _d = P("d", bad == 3); Twice(1).await; }
async fn flags(n: u32) { let a = D("fa"); let b = D("fb"); if n & 1 == 0 { drop(a) } Twice(1).await; if n & 2 == 0 { drop(b) } Twice(2).await; if n & 4 == 0 { panic!("flags") } }
async fn looped(n: u32) { let mut v = None; for i in 0..n { let t = D("t"); if i % 2 == 0 { v = Some(t); } Twice(1).await; let _ = &v; } println!("end"); }
fn step<F: Future>(f: Pin<&mut F>) -> u32 { let mut cx = Context::from_waker(Waker::noop()); match catch_unwind(AssertUnwindSafe(|| f.poll(&mut cx).is_ready())) { Ok(true) => 1, Ok(false) => 0, Err(e) => { println!("panic {:?}", e.downcast_ref::<&str>().map(|s| s.to_string()).or(e.downcast_ref::<String>().cloned())); 2 } } }
fn all<F: Future>(name: &str, make: impl Fn() -> F) {
    for k in 0..9 { println!("-- {name} {k}"); let mut f = Box::pin(make()); let mut end = false;
        for _ in 0..k { let r = step(f.as_mut()); if r != 0 { println!("r {r}"); println!("again {}", step(f.as_mut())); end = true; break } }
        if let Err(_) = catch_unwind(AssertUnwindSafe(|| drop(f))) { println!("drop panicked") }
        if end { break } }
}
fn main() {
    // Nothing catches a panic there.
    if cfg!(target_family = "wasm") { return; }
    if cfg!(target_family = "wasm") { return; } // panics end the program there
    std::panic::set_hook(Box::new(|_| {}));
    for at in 0..5 { all("outer", || outer(at)); }
    for bad in 0..5 { all("dropping", || dropping(bad)); }
    for n in 0..8 { all("flags", || flags(n)); }
    for n in 0..5 { all("looped", || looped(n)); }
}
