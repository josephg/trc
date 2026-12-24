// What a guard's `drop` finds after a panic in the middle of a new value: the old one.
use std::{cell::{Cell, UnsafeCell}, panic::catch_unwind};
type A = [u64; 9];
struct Tell<'a>(&'a Cell<A>);
impl Drop for Tell<'_> { fn drop(&mut self) { println!("at the end {:?}", self.0.get()); } }
#[inline] fn fresh(k: u64, d: u64) -> A { let mut a = [0; 9]; a[0] = 5; a[1] = k / d; a[2] = k; a }
#[inline] fn sum(k: u32, d: u32) -> A { let mut a = [0; 9]; a[0] = 5; a[1] = (i32::MAX - 9 + k as i32).div_euclid(d as i32) as u64; a[2] = k as u64; a }
#[inline(never)] fn write(k: u64, d: u64) { let a = Cell::new([1; 9]); let _t = Tell(&a); unsafe { a.as_ptr().write(fresh(k, d)); } }
#[inline(never)] fn assign(k: u64, d: u64) { let a = Cell::new([1; 9]); let _t = Tell(&a); unsafe { *a.as_ptr() = fresh(k, d); } }
#[inline(never)] fn checked(k: u64, d: u64) { let a = Cell::new([1; 9]); let _t = Tell(&a); unsafe { *a.as_ptr() = sum(k as u32, d as u32); } }
#[inline(never)] fn set(k: u64, d: u64) { let a = Cell::new([1; 9]); let _t = Tell(&a); a.set(fresh(k, d)); }
struct End<'a>(&'a UnsafeCell<A>); impl Drop for End<'_> { fn drop(&mut self) { println!("unsafe {:?}", unsafe { *self.0.get() }); } }
#[inline(never)] fn uns(k: u64, d: u64) { let a = UnsafeCell::new([1; 9]); let _t = End(&a); let b = fresh(k, d); unsafe { *a.get() = b; } }
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for d in std::hint::black_box([3u64, 0, 7]) { for f in [write, assign, checked, set, uns] { let _ = catch_unwind(|| f(7, d)); } }
}
