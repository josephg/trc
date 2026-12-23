// A fn that calls itself may know what its `impl Trait` is.
use std::fmt::Debug;
fn f(n: u32) -> impl Into<u32> + Copy { if n == 0 { return 1u32; } let x: u32 = f(n - 1); x + 1 }
fn g(n: u8) -> impl Copy + PartialEq<(u8, u64)> { if n == 0 { return (3u8, 4u64); } let (a, b): (u8, u64) = g(n - 1); (a + 1, b * 2) }
fn h<T: Copy>(n: u8, t: T) -> impl Iterator<Item = T> { let mut l = [t, t, t].into_iter(); if n > 0 { l = h::<T>(n - 1, t); l.next(); } l }
fn unit() -> impl Sized { fn same<O>(_: impl Fn() -> O, _: impl Fn() -> O) {} fn other() -> impl Sized {} same(other, unit); same(unit, other); other() }
fn known(_: impl Fn() -> u8) {} fn by_fn() -> impl Sized { known(by_fn); 0u8 }
fn arr() -> [impl Sized + Into<i32>; 2] { if false { let x = arr(); let _: &[i32] = &x; } [4, 5] }
struct D(u8); impl Drop for D { fn drop(&mut self) { unsafe { N += self.0; } } } static mut N: u8 = 0;
fn drops(n: u8) -> (impl Sized, u8) { let r: (D, u8) = if n > 0 { drops(n - 1) } else { (D(1), 0) }; let k = r.1 + 1; drop(r); (D(2), k) }
// By its bounds alone, as before.
fn sum(n: u8) -> impl Iterator<Item = u8> { let mut k = 0; if n > 0 { for x in sum(n - 1) { k += x; } } [n, k].into_iter() }
struct S; impl S { fn me(&self, n: u8) -> impl Fn(u8) -> u8 + use<> { if n > 0 { let k = self.me(n - 1)(1); assert!(k == 1 + 5); } |x| x + 5 } }
fn main() {
    let a: u32 = f(5).into(); assert!(a == 6); assert!(g(3) == (6, 32));
    assert!(h(1, 7u8).count() == 2 && h(0, "a").count() == 3);
    unit(); by_fn(); let [a, b] = arr(); assert!(a.into() + b.into() == 9);
    assert!(drops(2).1 == 3); assert!(unsafe { N } == 1 + 2 + 2 + 2);
    assert!(sum(3).count() == 2 && sum(3).last() == Some(3)); S.me(2);
}
