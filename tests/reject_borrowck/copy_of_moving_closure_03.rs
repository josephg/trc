// lifetime
 use std::future::Future;
 pub struct P { a: String, n: u64 } async fn once<A, R>(a: A, f: impl AsyncFnOnce(A) -> R) -> R { f(a).await } fn cl<T>(f: impl FnMut(u8) -> T) -> T { let mut f = f; f(1) } fn fu(f: impl Future) {} fn fc(f: impl FnOnce()) {}
fn h() { let mut v = P { a: String::new(), n: 1 }; let mut c = |_z: u8| async { once(1u8, async |_z: u8| { v.n ^= 5; }).await }; } //~ ERROR
fn main() {}
