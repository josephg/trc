// Async closures: by reference, by value, dropped early, in boxes.
#![allow(warnings)]
use std::{future::*, pin::*, task::*};
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); let mut c = Context::from_waker(Waker::noop()); let mut n = 0; loop { if let Poll::Ready(x) = f.as_mut().poll(&mut c) { return x; } n += 1; assert!(n < 100); } }
struct Y(u8); impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { Poll::Ready(()) } else { self.0 -= 1; Poll::Pending } } }
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("  drop {}", self.0); } }
async fn call(f: &impl AsyncFn()) { f().await; println!("  end call"); }
async fn call_mut(f: &mut impl AsyncFnMut()) { f().await; println!("  end call_mut"); }
async fn once(f: impl AsyncFnOnce()) { f().await; println!("  end once"); }
async fn once1<T>(f: impl AsyncFnOnce(i32) -> T) -> T { let r = f(5).await; println!("  end once1"); r }
fn plain<F: Future>(f: impl FnOnce() -> F) -> F { f() }
fn boxed<F: Future>(f: Box<dyn FnOnce() -> F>) -> F { f() }
fn t1() { let x = D(1); let c = async || { Y(1).await; println!("a {}", x.0); }; run(c()); run(call(&c)); run(once(c)); println!("t1"); }
fn t2() { let x = D(1); let c = async move || { Y(1).await; println!("a {}", x.0); Y(1).await; println!("b {}", x.0); }; run(c()); run(call(&c)); run(once(c)); println!("t2"); }
fn t3() { let x = D(1); let c = async || { Y(1).await; println!("a {}", x.0); drop(x); println!("b"); }; run(once(c)); println!("t3"); }
fn t4() { let (x, y) = (D(1), D(2)); let c = async move || { Y(1).await; println!("a {}", y.0); drop(x); println!("b"); }; run(once(c)); println!("t4"); }
fn t5() { let mut n = 0; let mut c = async || { Y(1).await; n += 1; }; run(c()); run(call_mut(&mut c)); run(call_mut(&mut c)); run(once(c)); println!("t5 {n}"); }
fn t6() { let mut n = 0; let mut c = async move || { Y(1).await; n += 1; println!("n {n}"); }; run(c()); run(call_mut(&mut c)); run(once(c)); println!("t6 {n}"); }
fn t7() { let x = D(1); println!("{}", run(once1(async move |i| { let d = D(9); Y(1).await; i + x.0 + d.0 }))); println!("t7"); }
fn t8() { let x = D(1); let f = plain(async move || { Y(1).await; println!("a {}", x.0); 7 }); println!("made"); let f = Box::pin(f); println!("{}", run(f)); println!("t8"); }
fn t9() { let x = D(1); let f = plain(async move || { Y(1).await; println!("a {}", x.0); }); println!("made"); drop(f); println!("t9"); }
fn t10() { let x = D(1); let mut f = Box::pin(plain(async move || { Y(1).await; println!("a {}", x.0); })); let mut c = Context::from_waker(Waker::noop()); assert!(f.as_mut().poll(&mut c).is_pending()); println!("began"); drop(f); println!("t10"); }
fn t11() { let x = D(1); let f = boxed(Box::new(async move || { Y(1).await; println!("a {}", x.0); 7 })); println!("made"); println!("{}", run(f)); println!("t11"); }
fn t12() { let (v, s) = ([1u8, 2, 3], "ab"); let c = async move |i: usize| { let r = &v[1..]; Y(2).await; r[i] as usize + s.len() }; println!("{}", run(c(0))); drop(c(1)); }
fn t13() { println!("{}", run(once1(async |i| i * 2))); run(call(&async || println!("x"))); async fn g() { println!("g"); } run(call(&g)); run(once(g)); run(call(&|| async { println!("h") })); run(once(&g)); }
fn t14() { let c = async |(a, b): (D, D), _: D| -> i32 { Y(1).await; println!("in"); a.0 + b.0 }; println!("{}", run(c((D(1), D(2)), D(3)))); drop(c((D(4), D(5)), D(6))); println!("t14"); }
fn main() { t1(); t2(); t3(); t4(); t5(); t6(); t7(); t8(); t9(); t10(); t11(); t12(); t13(); t14(); }
