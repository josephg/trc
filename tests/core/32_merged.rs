// Bodies read a second time, opaque types and associated types with parameters together with shared constants, atomics and intrinsics.
use std::cell::Cell; use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*}; use std::mem::{size_of_val, align_of_val};
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: i64) { unsafe { if x < 0 { putchar(45); } let mut b = [0u8; 20]; let (mut n, mut u) = (0, x.unsigned_abs()); while { b[n] = 48 + (u % 10) as u8; n += 1; u /= 10; u > 0 } {} while n > 0 { n -= 1; putchar(b[n] as i32); } putchar(10); } }
struct D(i32); impl Drop for D { fn drop(&mut self) { p(-self.0 as i64); } }
trait Tr { fn v(&self) -> i64; } impl Tr for D { fn v(&self) -> i64 { self.0 as i64 } } impl Tr for Cell<i32> { fn v(&self) -> i64 { self.set(self.get() + 1); self.get() as i64 } }
const fn od(x: i32) -> impl Tr { D(x) } const fn oc(x: i32) -> impl Tr { Cell::new(x) } const fn on<T>() -> Option<impl Tr> { if true { None } else { Some(Cell::new(1)) } }
static N: AtomicUsize = AtomicUsize::new(0); static C32: [AtomicU32; 2] = [const { AtomicU32::new(5) }; 2];
struct H<T>(T); impl<T> H<T> { const Q: (Option<D>, Option<Cell<T>>) = (Some(D(3)), None); const E: Option<Cell<T>> = None; fn e() -> &'static Option<Cell<T>> { &Self::E } }
fn late(n: usize) -> i64 {
    let mut r = Default::default(); let k = &H::<u8>::Q.0; let c = &H::<u8>::E; let mut t = 0;
    for i in 0..n { let s = &r; t += (size_of_val(s) + align_of_val(s)) / std::mem::size_of::<usize>(); N.fetch_add(i, SeqCst); r = "abc"; t += size_of_val(r); }
    t as i64 + k.as_ref().map_or(0, |d| d.0 as i64) + c.is_none() as i64
}
fn sl(x: &str) -> usize { size_of_val(x) * 100 + align_of_val(x) } fn sm<T>(x: &[T]) -> usize { size_of_val(x) * 100 + align_of_val(x) } fn so<T>(x: &T) -> usize { size_of_val(x) * 100 + align_of_val(x) }
trait Lend { type It<'a, T: 'a> where Self: 'a; fn lend<'a, T>(&'a self, x: &'a T) -> Self::It<'a, T>; } impl Lend for u8 { type It<'a, T: 'a> = (&'a u8, &'a T); fn lend<'a, T>(&'a self, x: &'a T) -> (&'a u8, &'a T) { (self, x) } }
fn it(n: u32) -> impl Iterator<Item = u32> { (0..n).map(|x| x.rotate_left(4).count_ones() + x) }
fn main() {
    p(late(3)); p(N.load(Acquire) as i64); p(sl("hello") as i64); p(sm(&[1u16, 2, 3][..]) as i64); p(so(&7u64) as i64);
    for _ in 0..2 { let a = &on::<u8>(); p(a.is_none() as i64); let b = &oc(4); p(b.v()); p(b.v()); let c = &od(9); p(c.v()); p(50); }
    let (a, b) = (H::<u16>::e(), H::<D>::e()); p(a.is_none() as i64 + b.is_none() as i64);
    let x = 7u8.lend(&C32[1]); x.1.fetch_add(*x.0 as u32, AcqRel); p(C32[1].load(Relaxed) as i64); p(C32[0].load(Relaxed) as i64);
    let i = it(9); let j = it(4); p(i.chain(j).map(|x| (x as f64).sqrt().floor() as i64).sum::<i64>());
    let t = (1u128 << 90, 2.5f32, -1i128).clone(); p((t < (1u128 << 90, 2.75, -1)) as i64); p(i64::try_from(t.0 >> 60).unwrap()); p(u8::try_from(t.0).is_err() as i64); p(i8::try_from(t.2).unwrap() as i64);
    let h: (f64, i128, bool) = Default::default(); p((h == (0.0, 0, false)) as i64);
}
