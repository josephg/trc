// What only the bound asks: an `async` closure whose future needs the closure is `AsyncFnMut` but not `FnMut`.
use std::future::Future;
fn mu(_: impl AsyncFnMut()) {} fn sh(_: impl AsyncFn()) {} fn f<T: Future>(_: impl Fn() -> T) {} fn m<T: Future>(_: impl FnMut() -> T) {} fn o<T: Future>(_: impl FnOnce() -> T) {}
struct S(i32); impl S { fn r(&self) {} }
fn main() { let mut n = 1; mu(async || n += 1); o(async || n += 1); let s = &S(1); f(async || s.r()); f(async move || s.r()); m(async || { let _x = n; }); let k = 5; o(async move || { let _x = k; }); sh(async move || { let _x = k; }); println!("{} {}", s.0, n); }
