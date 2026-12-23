// What rustc drops, and in which order, when a panic unwinds (docs/design/unwind.md).
use std::panic::*; use std::future::Future; use std::task::*;
struct D(u32, bool); impl Drop for D { fn drop(&mut self) { println!("  d{}", self.0); if self.1 { panic!("x") } } }
fn d(n: u32) -> D { D(n, false) } fn b(n: u32) -> D { D(n, true) } fn boom() -> D { panic!("x") }
fn two(_: D, _: D, _: D) {}
fn ret() -> D { let _l = d(1); let _k = b(2); let _j = d(3); d(4) }
fn par(_a: D, (_b, _): (D, D), _: D) { boom(); }
fn loopy(c: bool) { let x = d(1); for i in 0..2 { if i == 1 { boom(); } if c { let _y = x; return } } }
struct S { a: D, b: D, c: D } enum E { A(D, D) }
struct Y(bool); impl Future for Y { type Output = (); fn poll(mut self: std::pin::Pin<&mut Self>, _: &mut Context) -> Poll<()> { if self.0 { panic!("x") } self.0 = true; Poll::Pending } }
fn t(n: &str, f: impl FnOnce()) { println!("{n}"); println!("  -> {}", catch_unwind(AssertUnwindSafe(f)).is_err()); }
fn main() {
    set_hook(Box::new(|_| {}));
    t("args", || two(d(1), d(2), boom()));
    t("array", || { let _ = [d(1), d(2), boom(), d(3)]; });
    t("struct", || { let _ = S { a: d(1), b: boom(), c: d(3) }; });
    t("ret", || { ret(); });
    t("params", || par(d(1), (d(2), d(3)), d(4)));
    t("fields", || { let _s = S { a: b(1), b: d(2), c: d(3) }; });
    t("enum", || { let _s = E::A(b(1), d(2)); let _t = d(9); });
    t("vec", || { drop(vec![d(1), b(2), d(3)]); });
    t("arr", || { drop([d(1), b(2), d(3)]); });
    t("box", || { let _x = Box::new(b(1)); });
    t("assign", || { let mut x = b(1); let _g = d(8); x = d(2); let _z = d(9); let _ = &x; });
    t("temps", || { let v = (d(5), &d(1), { d(2); boom() }); let _ = v; });
    t("moved", || { let x = d(1); let y = d(2); drop(x); boom(); drop(y); });
    t("maybe", || { let x = d(1); if std::hint::black_box(true) { drop(x); } boom(); });
    t("loop", || loopy(false));
    t("part", || { let s = S { a: d(1), b: d(2), c: d(3) }; drop(s.b); boom(); let _ = (&s.a, &s.c); });
    t("match", || { let o = Some(d(1)); if let Some(x) = o { let _w = d(2); boom(); drop(x); } });
    t("closure", || { let x = d(1); let f = move || { let _y = &x; boom(); }; f(); });
    let mut f = Box::pin(async { let _a = d(1); let _b = d(2); Y(false).await; });
    let mut cx = Context::from_waker(Waker::noop());
    let _ = f.as_mut().poll(&mut cx);
    t("async", || { let _ = f.as_mut().poll(&mut cx); });
    t("again", || { let r = catch_unwind(AssertUnwindSafe(|| { let _ = f.as_mut().poll(&mut cx); })); println!("  {:?}", r.unwrap_err().downcast_ref::<&str>()); });
    let r = catch_unwind(|| { let _a = b(1); let _b = b(2); }); println!("{}", r.is_err());
}
