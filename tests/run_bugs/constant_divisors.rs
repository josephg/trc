#![allow(warnings)]
trait T { const N: u32; const M: i32 = 3; fn g() -> u32 { *&(100 / Self::N) } } impl T for u8 { const N: u32 = 7; } struct W<const N: u32>; impl<const N: u32> W<N> { const D: u32 = N + 1; const U: usize = 4; } struct G<X>(X); impl<X> G<X> { const S: usize = std::mem::size_of::<X>(); }
#[inline(never)] fn a() -> &'static u32 { &(100 / <u8 as T>::N) } #[inline(never)] fn b() -> &'static i32 { &(100 / <u8 as T>::M) } #[inline(never)] fn c() -> &'static u32 { &(100 / W::<3>::D) } #[inline(never)] fn d() -> &'static usize { &(100 / W::<3>::U) } #[inline(never)] fn e() -> &'static usize { &(100 % G::<u32>::S) } #[inline(never)] fn f() -> &'static [u32; 2] { &[7 % u8::N, 9 / <u8 as T>::N] }
fn h<X: T>() -> u32 { let r = &(50 / X::N); *r }
#[inline(never)] fn over(n: u64) -> u64 { let x = [n; 60]; let mut s = 0; for i in x.iter() { s += *i; } s }
fn main() { let r = (a(), b(), c(), d(), e(), f()); over(77); assert!(*r.0 == 14 && *r.1 == 33); assert!(*r.2 == 25 && *r.3 == 25); assert!(*r.4 == 0); assert!(r.5[1] == 1); assert!(h::<u8>() == 7 && <u8 as T>::g() == 14); }
