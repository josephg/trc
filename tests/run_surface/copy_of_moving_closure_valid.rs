 use std::future::Future;
 pub struct P { a: String, n: u64 } async fn once<A, R>(a: A, f: impl AsyncFnOnce(A) -> R) -> R { f(a).await } fn cl<T>(f: impl FnMut(u8) -> T) -> T { let mut f = f; f(1) } fn fu(f: impl Future) {} fn fc(f: impl FnOnce()) {}
fn a() { let mut v = P { a: String::new(), n: 1 }; let c = |_z: u8| async { once(1u8, async move |_z: u8| { v.n ^= 5; }).await }; }
fn b() { let mut v = P { a: String::new(), n: 1 }; let c = |_z: u8| async { async move { v.n ^= 5; }.await }; }
fn c() { let mut v = P { a: String::new(), n: 1 }; let c = |_z: u8| async { fc(move || { v.n ^= 5; }) }; }
fn e() { let mut v = P { a: String::new(), n: 1 }; let c = |_z: u8| || { fc(move || { v.n ^= 5; }) }; }
fn g() { let mut v = P { a: String::new(), n: 1 }; let c = |_z: u8| async { once(1u8, async move |_z: u8| { v.n; }).await }; }
fn i() { let mut v = P { a: String::new(), n: 1 }; let r = &v.n; fu(async { once(1u8, async move |_z: u8| { v.n ^= 5; }).await }); r; }
fn j() { let v = 1; let c = |_z: u8| async { once(1u8, async move |_z: u8| { v; }).await; }; }
fn k() { let mut v = 1; let c = |_z: u8| async { let x = async move |_z: u8| { v ^= 5; }; }; }
fn l() { let mut v = 1; let c = |_z: u8| async move { let mut x = async |_z: u8| { v ^= 5; }; x(1).await }; }
fn m() { let mut v = 1; let c = |_z: u8| async { let mut x = async move |_z: u8| { v ^= 5; }; x(1).await; x(2).await }; }
fn n() { let mut v = 1; let r = &mut v; let mut c = |_z: u8| move || { *r += 1; }; }
fn main() {}
