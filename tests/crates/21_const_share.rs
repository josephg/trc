//@ l.rs
// Constants with room for a cell or a drop, used from another crate: shared if there is none in the value, else new at each use.
use std::cell::Cell;
pub struct D(pub i32); pub static LOG: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0); impl Drop for D { fn drop(&mut self) { LOG.fetch_add(self.0, std::sync::atomic::Ordering::SeqCst); } }
pub struct W(pub u8, pub Option<Cell<u8>>);
pub const N: Option<Cell<i32>> = None; pub const S: Option<Cell<i32>> = Some(Cell::new(1)); pub const V: W = W(7, None); pub const ND: Option<D> = None; pub const SD: Option<D> = Some(D(3));
pub struct G<T>(pub T); impl<T> G<T> { pub const NO: (Option<Cell<T>>, u32) = (None, 11); #[inline] pub fn a() -> &'static (Option<Cell<T>>, u32) { &Self::NO } }
//@ main.rs: l io
use l::*; extern "C" { fn exit(c: i32) -> !; }
fn f() -> &'static Option<std::cell::Cell<i32>> { &N } fn g() -> &'static W { &V } fn h() -> &'static Option<D> { &ND }
fn dirt(n: u32) -> u32 { let a = [n; 64]; let mut s = 0u32; for x in a { s = s.wrapping_add(x); } s }
fn ck(b: bool, n: i32) { if !b { unsafe { exit(n) } } }
fn main() {
    let a = (f(), g(), h(), G::<u8>::a(), G::<D>::a()); dirt(!0); ck(a.0.is_none() && a.1.0 == 7 && a.1.1.is_none() && a.2.is_none() && a.3.1 == 11 && a.4.1 == 11 && a.4.0.is_none(), 1);
    for i in 0..3 { if let Some(c) = &S { c.set(c.get() + 1); ck(c.get() == 2, 2); } { let r = &SD; ck(r.is_some(), 3); } ck(LOG.load(std::sync::atomic::Ordering::SeqCst) == 3 * (i + 1), 4); }
    io::n(LOG.load(std::sync::atomic::Ordering::SeqCst) as i64);
}
//@ expected
9
