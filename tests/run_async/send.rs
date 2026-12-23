// Futures that are `Send`, by what is there at an `.await`. Those that are not: tests/reject_async/send_*.rs
#![allow(unused)] use std::cell::Cell; struct Ns(*const u8); impl Drop for Ns { fn drop(&mut self) {} } impl Ns { fn v(&self) -> i32 { 1 } } fn ns() -> Ns { Ns(std::ptr::null()) } fn raw() -> *const u8 { std::ptr::null() } fn rp(p: *const u8) {} async fn fut() {} fn use_<T>(t: &T) {} fn use2<T, U>(t: &T, u: U) {} fn val<T>(t: &T) -> i32 { 1 } fn two<T, U>(t: T, u: U) {} fn c() -> bool { true } async fn f1() { let r = ns(); fut().await; } async fn f2() { fut().await; let r = ns(); } async fn f3<T>(t: T) { fut().await } use std::marker::PhantomData; struct Pd(PhantomData<*const u8>); async fn f5() { let s = Pd(PhantomData); fut().await; drop(s); } struct Nd(*const u8); impl Nd { fn n() -> Nd { Nd(raw()) } fn v(&self) -> i32 { 1 } fn v2(self) {} fn r(&self) -> &i32 { &5 } } async fn g1(c: &Cell<i32>) { c.set(2) } async fn g2(c: Cell<i32>) { c.set(2); fut().await } async fn g3<A, B>(a: A, b: B) { fut().await; } fn opq() -> impl Sized { raw() } fn opq2() -> impl Sized { 3 } fn send<T: Send>(t: T) {}
fn main() {
    send(async { let x = ns(); drop(x); fut().await });
    send(async { { let r = ns(); } fut().await; });
    send(async { { let r = ns(); let q = &r; } fut().await; });
    send(async { let p = raw(); fut().await; });
    send(async { let p = raw(); rp(p); fut().await; });
    send(async { let c = Cell::new(1); c.set(3); });
    send(async { let c = Cell::new(1); fut().await; });
    send(async { let c = Cell::new(1); c.set(3); fut().await; });
    send(async { for i in 0..3 { let r = ns(); drop(r); fut().await; } });
    send(async { for i in 0..3 { fut().await; let r = ns(); } });
    send(async { let r = ns(); if c() { return; } drop(r); fut().await; });
    send(async { two(fut().await, ns()); });
    send(async { use_(&ns()); fut().await; });
    send(async { let n = val(&ns()); fut().await; let m = n; });
    send(async { let n = ns().v(); fut().await; let m = n; });
    send(async { async { let r = ns(); }.await });
    send(f2());
    send(f3(3));
    send(async { f3(4).await });
    send(async { let Some(x) = Some(ns()) else { fut().await; return }; });
    send(async { let None = Some(ns()) else { fut().await; return }; });
    send(async { if val(&ns()) > 0 { fut().await } });
    send(async { let x = [ns(), ns()]; drop(x); fut().await });
    send(async { let r = ns(); let f = move || r.v(); f(); drop(f); });
    send(async { let r = ns(); let f = move || r.v(); drop(f); fut().await; });
    send(async { let _ = ns(); fut().await });
    send(async { let x = Nd::n(); x.v2(); fut().await; });
    send(async { let x = (1, Nd::n()); let r = &x.0; let y = 3; });
    send(async { let y = Nd::n().v(); fut().await; let z = y; });
    send(async { match Nd::n() { a => fut().await } });
    send(async { let Nd(p) = Nd::n(); fut().await });
    send(async { let c = Cell::new(1); async move { c.set(1); fut().await }.await });
    send(async { let c = Cell::new(1); g2(c).await });
    send(async { let x: &(dyn Fn() + Sync) = &|| (); fut().await; x(); });
    send(async { let x: &str = "abc"; fut().await; x.len(); });
    send(g3(3u8, Cell::new(1)));
    send(g3(3u8, 4));
    send(async { let r = opq2(); fut().await; drop(r) });
    send(async { let mut v = raw(); for i in 0..2 { fut().await; v = raw(); rp(v); } });
    send(async { let mut v = raw(); loop { v = raw(); rp(v); fut().await; } });
    send(async { unsafe { let p = raw(); if c() { *p; } } fut().await });
    send(async { let a = std::pin::pin!(fut()); a.await });
    send(async { let mut a = fut(); });
    send(async { let s = Pd(PhantomData); drop(s); fut().await; });
    send(async { let s = Pd(PhantomData); fut().await; });
}
