#![allow(warnings)]
use std::{future::*, pin::*, task::*};
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); let mut c = Context::from_waker(Waker::noop()); let mut n = 0; loop { if let Poll::Ready(x) = f.as_mut().poll(&mut c) { return x; } n += 1; assert!(n < 100); } }
struct Y(u8); impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { Poll::Ready(()) } else { self.0 -= 1; Poll::Pending } } }
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("  drop {}", self.0); } }

async fn call<T>(f: &impl AsyncFn() -> T) -> T { f().await }
async fn once<T>(f: impl AsyncFnOnce() -> T) -> T { let r = f().await; println!("  once"); r }
#[derive(Debug, Clone, Copy)] struct L { n: usize, v: [i32; 9] } impl L { const fn new() -> L { L { n: 0, v: [0; 9] } } fn push(&mut self, i: i32) { self.v[self.n] = i; self.n += 1; } fn sum(&self) -> i32 { self.v[..self.n].iter().sum() } }
struct P { a: D, b: D, n: i32 }
fn p() -> P { P { a: D(1), b: D(2), n: 3 } }
fn t1() { let v = p(); let c = async move || { let a = v.a; Y(1).await; println!("in"); }; println!("made"); run(once(c)); println!("t1"); }
fn t2() { let v = p(); let c = async || { let a = v.a; Y(1).await; println!("in {}", v.n); }; println!("made"); run(once(c)); println!("t2"); }
fn t3() { let (v, w) = (p(), D(7)); let c = async move |k: D| { Y(1).await; if k.0 > 2 { drop(v.b); return 5; } println!("in {} {}", w.0, v.n); 6 }; let f = c(D(3)); println!("made"); println!("{}", run(f)); println!("t3"); }
fn t4() { let mut l = L::new(); let mut c = async |i: i32| { l.push(i); Y(1).await; l.push(i * 10); l.n }; println!("{}", run(c(1))); println!("{}", run(c(2))); println!("{l:?}"); }
fn t5() { let mut l = L::new(); l.push(1); let mut c = async move |i: i32| { let r = &mut l; r.push(i); Y(1).await; r.push(i * 10); r.sum() }; println!("{}", run(c(1))); println!("{}", run(c(2))); let mut o = async move |i| { Y(1).await; c(i).await }; println!("{}", run(o(3))); println!("{}", run(once(async move || o(4).await))); }
fn gen<T: Clone + std::fmt::Debug, F: AsyncFnMut(T) -> R, R: std::fmt::Debug>(t: T, mut f: F) -> impl Future<Output = [Option<R>; 3]> { async move { let mut l = [None, None, None]; for i in 0..3 { l[i] = Some(f(t.clone()).await); } l } }
fn t6() { let d = D(4); let mut n = 0; println!("{:?}", run(gen("ab", async |s| { Y(1).await; n += 1; (s, n, d.0) }))); println!("{:?}", run(gen([7u8; 3], async move |mut s: [u8; 3]| { Y(1).await; n += 1; s[1] = n as u8; let _k = &d; (s, n) }))); println!("t6 {n}"); }
fn t7() { let r: Result<i32, &str> = run(once(async || { let x: i32 = "12".parse().map_err(|_| "bad")?; let y: i32 = "z".parse().map_err(|_| "worse")?; Ok(x + y) })); println!("{r:?}"); }
fn t8() { let x = D(1); let y = [D(2), D(3)]; let c = async move || { let f = || y[1].0 + x.0; Y(1).await; let g = async || f() + y[0].0; g().await + g().await }; println!("{}", run(once(c))); println!("t8"); }
fn t9() { let c = async move |x: &str| -> usize { Y(1).await; x.len() }; let d = c; println!("{} {}", run(c("abc")), run(d.clone()("abcd"))); }
fn t10() { let x = D(1); let c = async move || { println!("{}", x.0) }; let f = [Some(c)]; for c in f { if let Some(c) = c { run(once(c)); } } println!("t10"); }
fn t11() { let s = [1u8, 2]; let b = Box::new(D(5)); let c = async move || { Y(1).await; let k: &[u8] = &s; let j = &b.0; Y(1).await; (k[1], j + 1) }; println!("{:?}", run(call(&c))); let f = Box::pin(once(c)); println!("{:?}", run(f)); }
fn t12() { let mut v = [None, None, None]; for i in 0..3 { let y = D(10 + i); v[i as usize] = Some(async move || { Y(1).await; y.0 }); } let c = v[1].take().unwrap(); drop(v); println!("one"); println!("{}", run(once(c))); }
fn outer(n: u32) -> Pin<Box<dyn Future<Output = u32>>> { let c = async move |k: u32| if n == 0 { k } else { outer(n - 1).await + k }; Box::pin(async move { c(2).await }) }
fn t13() { println!("{}", run(outer(5))); }
struct S<T>(T); impl<T: Clone> S<T> { async fn each(&self, f: impl AsyncFn(T) -> T) -> S<T> { S(f(self.0.clone()).await) } async fn me(&self) -> usize { let c = async |x: usize| x + std::mem::size_of_val(&self.0); c(1).await } }
fn t14() { let k = 5; let s = run(S(3i64).each(async |x| x + k)); println!("{} {}", s.0, run(s.me())); }
fn t15() { let mut o = Some(D(1)); let mut c = async move || { let d = o.take(); Y(1).await; d.map(|d| d.0) }; println!("{:?}", run(c())); println!("{:?}", run(once(c))); }
fn main() { t1(); t2(); t3(); t4(); t5(); t6(); t7(); t8(); t9(); t10(); t11(); t12(); t13(); t14(); t15(); }
