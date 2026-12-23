// Futures: what a panic drops in them, that they cannot go on then, and what is dropped if one is given up half way.
use std::{future::Future, panic::{catch_unwind, AssertUnwindSafe}, pin::Pin, task::{Context, Poll, Waker}};
struct D(u32); impl Drop for D { fn drop(&mut self) { println!("  drop {}", self.0); if self.0 >= 100 { panic!("drop {}", self.0); } } }
struct Y(u32); impl Future for Y { type Output = u32; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u32> { if self.0 == 0 { Poll::Ready(7) } else { self.0 -= 1; Poll::Pending } } }
struct B(u32, D); impl Future for B { type Output = D; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<D> { if self.0 == 0 { panic!("poll") } else { self.0 -= 1; Poll::Pending } } }
fn boom(c: bool) -> D { if c { panic!("boom") } D(50) }
async fn simple(a: D) { let _b = D(2); B(1, D(3)).await; drop(a); }
async fn cond(a: D, c: bool) { let x; let y = D(4); if c { x = D(5); Y(1).await; println!("  x {}", x.0); drop(y); } Y(1).await; boom(true); drop(a); }
async fn parts(a: (D, D), n: u32) { let b = [D(10), D(11)]; let [c, _] = b; Y(1).await; drop(a.0); Y(n).await; let _t = (D(12), boom(true)); drop(c); }
async fn lops(v: Vec<D>) -> u32 { let mut n = 0; for d in v { n += Y(1).await; if d.0 == 22 { boom(true); } } n }
async fn done(_a: D) -> D { Y(1).await; D(9) }
async fn bad(_a: D, _b: D, _c: D) { let _x = D(101); Y(2).await; }
async fn empty() { Y(1).await; panic!("empty"); }
async fn moved(a: D, c: bool) { let v = vec![a]; if c { drop(v); } Y(1).await; boom(true); }
async fn gener<T, U, F: Fn() -> U>(a: T, f: F) { let b = Some(f()); Y(1).await; let _c = [f(), f()]; Y(1).await; boom(true); drop((a, b)); }
async fn nested(d: D) { let e = D(31); simple(d).await; drop(e); }
fn run<F: Future>(name: &str, polls: u32, f: F) {
    println!("{name} {polls}");
    let mut f = Box::pin(f); let mut cx = Context::from_waker(Waker::noop());
    for i in 0..polls { match catch_unwind(AssertUnwindSafe(|| f.as_mut().poll(&mut cx).is_ready())) { Ok(r) => println!(" {i}: {r}"), Err(e) => println!(" {i}: panic {:?}", e.downcast_ref::<String>().map(|s| s.as_str()).or(e.downcast_ref::<&str>().copied())) } }
    println!(" end {:?}", catch_unwind(AssertUnwindSafe(move || drop(f))).is_err());
}
fn main() {
    for n in 0..5 {
        run("simple", n, simple(D(1))); run("cond", n, cond(D(1), true)); run("cond2", n, cond(D(1), false)); run("parts", n, parts((D(1), D(6)), 1)); run("loop", n, lops(vec![D(20), D(21), D(22), D(23)]));
        run("done", n, done(D(1))); run("bad", n, bad(D(40), D(41), D(42))); if n == 0 { run("bad arg", n, bad(D(40), D(104), D(42))); } run("empty", n, empty()); run("moved", n, moved(D(1), true)); run("moved2", n, moved(D(1), false));
        run("gener", n, gener(D(1), || D(60))); run("gener2", n, gener(String::from("x"), || vec![D(61)])); run("nested", n, nested(D(1)));
        let k = D(70); run("block", n, async move { let s = &k; Y(1).await; let t = D(71); println!("  {}", s.0); boom(n > 1); drop(t); });
    }
}
