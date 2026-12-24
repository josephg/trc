// A panic in the drop of a future that waits: what the async closure holds, which the future took along, is dropped still.
use std::{future::Future, pin::Pin, task::{Context, Poll, Waker}};
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0); if self.0 > 100 { std::panic::resume_unwind(Box::new(1)); } } }
struct P { a: D, b: D }
struct Y(u8); impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { return Poll::Ready(()); } self.0 -= 1; Poll::Pending } }
async fn once<A, R>(a: A, f: impl AsyncFnOnce(A) -> R) -> R { f(a).await }
fn go(name: &str, f: impl Future) { print!("{name}: "); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let mut f = std::pin::pin!(f); let mut c = Context::from_waker(Waker::noop()); let _ = f.as_mut().poll(&mut c); })); println!("{}", r.is_err()); }
async fn t1() { let v = D(2); (async move { { let x = &(D(103), D(4)); Y(1).await; } drop(v); }).await; }
async fn t2() { let v = D(2); (async move { let x = D(103); Y(1).await; drop(v); }).await; }
async fn t3() { let v = D(2); let x = D(103); Y(1).await; drop(v); }
async fn t4(v: D) { let x = D(103); Y(1).await; drop(v); }
async fn t5(v: D) { let x = &(P { a: D(103), b: D(4) }, D(5)); Y(1).await; drop(v); }
async fn t6(v: D) { once(1, async move |_x: i32| { let x = D(103); Y(1).await; let _y = &v; }).await }
async fn t7(v: D) { once(1, async move |_x: i32| { let x = D(103); Y(1).await; let _y = v; }).await }
async fn t8(v: D) { once(D(7), async move |_x: D| { let x = D(103); Y(1).await; let _y = &v; }).await }
async fn t9(v: D) { once(D(7), async |_x: D| { let x = D(103); Y(1).await; let _y = &v; }).await }
async fn t10(v: D) { once(D(7), async move |_x: D| { Y(1).await; let _y = &v; }).await }
async fn t11(v: D) { once(D(107), async move |_x: D| { Y(1).await; let _y = &v; }).await }
async fn t12(v: D, w: D) { once(1, async move |_x: i32| { let x = D(103); Y(1).await; let _y = (&v, &w); }).await }
async fn t13(v: D, w: D) { once(1, async move |_x: i32| { let x = D(3); Y(1).await; let _y = (&v, &w); }).await }
async fn t14(v: D, w: D) { (async move || { let x = D(103); Y(1).await; let _y = (&v, &w); })().await }
async fn t15(v: D, w: D) { let mut c = async move || { let x = D(103); Y(1).await; let _y = (&v, &w); }; c().await }
async fn t16(v: D) { let y = (move || { async move { let x = D(103); Y(1).await; let _y = &v; } })(); y.await }
fn main() {
    go("t1", t1()); go("t2", t2()); go("t3", t3()); go("t4", t4(D(2))); go("t5", t5(D(2))); go("t6", t6(D(2))); go("t7", t7(D(2))); go("t8", t8(D(2))); go("t9", t9(D(2))); go("t10", t10(D(2))); go("t11", t11(D(2)));
    go("t12", t12(D(2), D(6))); go("t13", t13(D(102), D(6))); go("t14", t14(D(2), D(6))); go("t15", t15(D(2), D(6))); go("t16", t16(D(2)));
}
