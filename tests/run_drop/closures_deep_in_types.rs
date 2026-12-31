// edition: 2024
// Values with a closure of the same body deep in their types are dropped, wherever they lie, and `needs_drop` says so.
use std::{cell::RefCell, future::Future, mem::needs_drop, pin::pin, task::{Context, Poll, Waker}};
thread_local!(static LOG: RefCell<Vec<String>> = const { RefCell::new(vec![]) });
fn log(s: impl ToString) { LOG.with(|l| l.borrow_mut().push(s.to_string())) }
struct D<F: FnOnce()>(Option<F>); impl<F: FnOnce()> Drop for D<F> { fn drop(&mut self) { (self.0.take().unwrap())() } }
fn op<F: FnOnce()>(f: F) -> impl Drop { D(Some(f)) }
fn sized<F: FnOnce()>(f: F) -> impl Sized { D(Some(f)) }
fn opt<F: FnOnce()>(f: F) -> Option<impl Sized> { Some(D(Some(f))) }
fn pair<F: FnOnce()>(f: F) -> (u8, impl Sized) { (1, D(Some(f))) }
fn holds<T>(t: T) -> impl Sized { (t, 1u8) }
fn plain<F: Fn() -> u8>(f: F) -> impl Fn() -> u8 { f }
fn twice<F: FnOnce()>(f: F) -> impl Sized { holds(op(f)) }
trait Make { fn make<F: FnOnce()>(&self, f: F) -> impl Sized; type A; fn assoc(&self) -> Self::A; }
struct M; impl Make for M { fn make<F: FnOnce()>(&self, f: F) -> impl Sized { D(Some(f)) } type A = D<fn()>; fn assoc(&self) -> D<fn()> { D(Some(|| log("assoc"))) } }
struct S<T> { t: T, n: u8 } enum E<T> { A(T), B }
fn nd<T>(_: &T) -> bool { needs_drop::<T>() }
struct Once(bool); impl Future for Once { type Output = (); fn poll(mut self: std::pin::Pin<&mut Self>, _: &mut Context) -> Poll<()> { if std::mem::replace(&mut self.0, true) { Poll::Ready(()) } else { Poll::Pending } } }
async fn afn<T>(t: T) { let _t = t; Once(false).await; log("afn runs on"); }
fn fut<T>(t: T) -> impl Future<Output = ()> { async move { let _t = t; Once(false).await; } }
fn poll<F: Future>(f: F) -> bool { let mut f = pin!(f); f.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_ready() }
fn generic<F: FnOnce() + Clone>(f: F) { let a = op(f.clone()); let b = S { t: sized(f.clone()), n: 1 }; let c = [Some(op(f))]; log(format!("generic {} {} {}", nd(&a), nd(&b), nd(&c))); }
fn main() {
    let n = 1;
    { let a = op(|| log("op")); log(nd(&a)); } { let a = opt(|| log("opt")); log(nd(&a)); } { let a = pair(|| log("pair")); log(nd(&a)); } { let a = twice(|| log("twice")); log(nd(&a)); }
    { let a = plain(move || n); log(nd(&a)); log(a()); } { let s = String::from("s"); let a = plain(move || s.len() as u8); log(nd(&a)); }
    { let a = holds(|| log(n)); log(nd(&a)); } { let a = holds(op(|| log("held"))); log(nd(&a)); } { let a = holds(D(Some(|| log("direct")))); log(nd(&a)); }
    { let a = S { t: op(|| log("struct")), n: 2 }; log(nd(&a)); let S { n, .. } = &a; log(n); } { let S { t, n } = S { t: op(|| log("taken")), n: 3 }; log(n); drop(t); log("after"); }
    { let a = (op(|| log("tuple 0")), 5, op(|| log("tuple 2"))); log(nd(&a)); } { let a = Some(op(|| log("some"))); log(nd(&a)); if let Some(x) = a { log("moved"); let _y = x; } log("behind"); }
    { let a = [D(Some(|| log("array")))]; log(nd(&a)); } { let mut a = [Some(op(|| log("array of opaque"))), None]; log(nd(&a)); a[0] = None; log("replaced"); }
    { let mut a = E::A(op(|| log("enum"))); log(nd(&a)); if n == 1 { a = E::B; } log("B"); } { let a = Box::new(op(|| log("box"))); log(nd(&*a)); } { let a = vec![op(|| log("vec"))]; log(nd(&a[0])); }
    { let a: Box<dyn Drop> = Box::new(op(|| log("dyn"))); log(nd(&a)); } { let a = std::rc::Rc::new(op(|| log("rc"))); let _b = a.clone(); drop(a); log("rc lives"); }
    { let a = M.make(|| log("method of a trait")); log(nd(&a)); } { let a = M.assoc(); log(nd(&a)); }
    { let a = op(|| log("captured")); let c = move || { let _a = &a; }; log(nd(&c)); c(); log("called"); } { let a = op(|| log("given up")); let c = move || drop(a); log(nd(&c)); c(); log("called once"); }
    { let a = async { let _d = op(|| log("async")); Once(false).await; }; log(nd(&a)); log(poll(a)); } { let a = async { let _d = op(|| log("never polled")); }; drop(a); }
    { let d = op(|| log("moved into async")); let a = async move { let _d = d; Once(false).await; }; log(nd(&a)); } { let a = afn(op(|| log("arg of async fn"))); log(nd(&a)); log(poll(a)); }
    { let a = fut(op(|| log("fut"))); log(nd(&a)); let b = Some(a); log(nd(&b)); } { let a = S { t: afn(op(|| log("future in a struct"))), n: 0 }; log(nd(&a)); }
    { let a = if n == 1 { Some(op(|| log("if"))) } else { None }; log(a.is_some()); } for i in 0..2 { let _a = op(move || log(i)); if i == 0 { continue; } log("loop"); }
    { let c = async || { let _d = op(|| log("async closure")); Once(false).await; }; log(nd(&c)); log(poll(c())); } generic(|| log("g"));
    LOG.with(|l| println!("{}", l.borrow().join("\n")));
}
