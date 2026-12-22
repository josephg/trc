// Borrowed constants named by any path, with `::`, `$crate`, macros by path; operators on their fields.
#![allow(warnings)]
use std::ptr::eq; extern "C" { fn putchar(c: i32) -> i32; }
pub struct P { pub a: [u32; 5], pub b: u64 } pub const K: u32 = 5; pub struct Q([u64; 3]); pub mod w { macro_rules! arr { ($($x:expr),*) => { [$($x),*] } } pub(crate) use arr; }
macro_rules! d { () => { &$crate::P { a: [1, 2, 3, 4, 5], b: 6 } }; (q) => { &$crate::Q([7, 8, 9]) }; (r) => { &$crate::Q([7, 8, 9]).0 }; (n) => { &(100 / $crate::K) } }
#[inline(never)] fn a() -> &'static P { d!() } #[inline(never)] fn b() -> &'static Q { d!(q) } #[inline(never)] fn c() -> &'static [u64; 3] { d!(r) } #[inline(never)] fn e() -> &'static u32 { d!(n) }
#[inline(never)] fn f() -> &'static [u64; 4] { &w::arr![1, 2, 3, 4] } #[inline(never)] fn g() -> &'static u64 { crate::w::arr![4, 3, 2, 1].iter().next().unwrap() } #[inline(never)] fn h() -> &'static [u64] { &self::w::arr!(5, 6, 7, 8)[1..] }
#[inline(never)] fn i() -> &'static u32 { &(100 / crate::K) } #[inline(never)] fn j() -> &'static u32 { &(100 % self::K) } #[inline(never)] fn k() -> &'static [u64; 3] { &crate::Q([1, 2, 3]).0 }
trait T { const C: [u64; 3]; const N: u32; } impl T for u8 { const C: [u64; 3] = [4, 5, 6]; const N: u32 = 7; } impl u8x { } struct u8x;
#[inline(never)] fn l() -> &'static [u64; 3] { &<u8 as T>::C } #[inline(never)] fn m() -> &'static u32 { &(100 / <u8 as T>::N) } #[inline(never)] fn n() -> &'static u32 { match ::std::option::Option::Some([1u32, 2, 3]) { Some(ref x) => &x[1], _ => &0 } }
#[inline(never)] fn o() -> &'static [u32; 3] { let ::std::option::Option::Some(ref x) = ::std::option::Option::Some([1u32, 2, 3]) else { panic!() }; x }
#[inline(never)] fn q() -> &'static i32 { &<i32>::MAX }
#[inline(never)] fn over(n: u64) -> u64 { let x = [n; 60]; let mut s = 0; for i in x.iter() { s += *i; } s }
fn main() { let r = (a(), b(), c(), e(), f(), g(), h(), i(), j(), k(), l(), m(), n(), o(), q()); over(77); assert!(r.0.a[4] == 5 && r.0.b == 6); assert!(r.1.0[2] == 9); assert!(r.2[1] == 8); assert!(*r.3 == 20);
  assert!(r.4[3] == 4); assert!(*r.5 == 4); assert!(r.6[0] == 6); assert!(*r.7 == 20 && *r.8 == 0); assert!(r.9[1] == 2); assert!(r.10[2] == 6); assert!(*r.11 == 14); assert!(*r.12 == 2); assert!(r.13[2] == 3); assert!(*r.14 == !(1 << 31)); unsafe { putchar(65); } }
