// A panic in the future of an `async move` closure called by value: what the closure held is dropped all the same.
use std::{future::Future, pin::Pin, task::{Context, Poll, Waker}};
struct Y(u8); impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { return Poll::Ready(()); } self.0 -= 1; Poll::Pending } }
fn run<F: Future>(f: F) -> F::Output { let mut f = Box::pin(f); let mut cx = Context::from_waker(Waker::noop()); loop { junk(9); if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { return x; } } }
#[inline(never)] fn junk(n: u64) -> u64 { let a = std::hint::black_box([n; 60]); a[7] }
fn call<A, R>(a: A, f: impl FnOnce(A) -> R) -> R { f(a) }
fn mv<T>(t: T) -> T { junk(3); std::hint::black_box(t) }
struct D(u64); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct In { x: u8, w: [u64; 3], s: String, d: D } struct S { a: u8, i: In, t: (u16, In), b: Box<In> }
fn inn(n: u64) -> In { In { x: n as u8, w: [n, n + 1, n + 2], s: format!("s{n}"), d: D(n) } }
fn new(n: u64) -> S { S { a: 1, i: inn(n), t: (2, inn(n + 100)), b: Box::new(inn(n + 200)) } }
fn main() {
    { let d = D(9); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(call(1, async move |_: i32| { let r = &d; if r.0 == 9 { std::panic::resume_unwind(Box::new(1)); } r.0 })))); println!("{}", r.is_err()); }
    { let d = D(9); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(call(1, async move |_: i32| { Y(1).await; let r = &d; if r.0 == 9 { std::panic::resume_unwind(Box::new(1)); } r.0 })))); println!("{}", r.is_err()); }
    { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(async { let d = D(9); call(1, async move |_: i32| { let r = &d; if r.0 == 9 { std::panic::resume_unwind(Box::new(1)); } r.0 }).await }))); println!("{}", r.is_err()); }
    { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(async { let d = D(9); call(1, async move |_: i32| { let r = &d; if r.0 == 9 { std::panic::resume_unwind(Box::new(1)); } }).await; Y(1).await }))); println!("{}", r.is_err()); }
    { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(async { let d = D(9); if d.0 == 1 { return 5 } call(1, async move |_: i32| { let e = D(3); let r = &d; if r.0 == 9 { std::panic::resume_unwind(Box::new(1)); } r.0 }).await }))); println!("{}", r.is_err()); }
    { let d = D(9); let b = (1u8, 2u64); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(call(1, async move |mut x: i32| { let e = D(3); let r = &d; if r.0 == 9 { std::panic::resume_unwind(Box::new(1)); } b.0 })))); println!("{}", r.is_err()); }
    { let d = D(9); let b = (1u8, 2u64); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(call(1, async move |mut x: i32| { let r = &d; if r.0 == 9 { std::panic::resume_unwind(Box::new(1)); } let e = D(3); b.0 })))); println!("{}", r.is_err()); }
    { let d = D(9); let b = (1u8, 2u64); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(call(1, async move |mut x: i32| { mv(d.0); let k = 4; { let q = &k; let p = D(154 - d.0); if p.0 > 0 { std::panic::resume_unwind(Box::new(1)); } mv(*q); } let e = D(3); b.0 })))); println!("{}", r.is_err()); }
}
