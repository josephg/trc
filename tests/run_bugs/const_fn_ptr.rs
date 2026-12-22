extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
fn inc(a: u32) -> u32 { a + 1 }  trait T { const F: fn(u32) -> u32; const G: fn(u32) -> u32 = |x| x * 3; }  struct A;  impl T for A { const F: fn(u32) -> u32 = inc; }
struct B; impl T for B { const F: fn(u32) -> u32 = |x| x + 7; const G: fn(u32) -> u32 = <A as T>::F; }
fn f<X: T>() -> u32 { (X::F)(2) }
fn g<X: T>() -> u32 { let h = X::G; h(2) }
fn sz<T>() -> usize { core::mem::size_of::<T>() }
struct S<T>(T); trait W { const Z: Option2<fn(u8) -> u8>; const A: [fn(u8) -> u8; 2]; const T: (u8, fn(u8) -> u8); const O: fn(u8) -> u8 = Self::A[1]; const K: fn(Self) -> Self; }
enum Option2<T> { N, S(T) }
impl<X> W for S<X> { const Z: Option2<fn(u8) -> u8> = Option2::S(|x| x + 1); const A: [fn(u8) -> u8; 2] = [id, |x| x * 2]; const T: (u8, fn(u8) -> u8) = (4, |x| x + sz::<X>() as u8); const K: fn(Self) -> Self = |x| S(x.0); }
fn w<X: W>(x: X) -> u8 { let a = match X::Z { Option2::N => 0, Option2::S(f) => f(1) }; (X::K)(x); a + (X::A[1])(10) + (X::O)(3) + (X::T.1)(X::T.0) }
fn id<T>(t: T) -> T { t }
impl<T: Copy> S<T> { const F: fn(T) -> T = id::<T>; const N: fn() -> usize = sz::<T>; const C: fn(T) -> S<T> = S; fn m(&self) -> T { (Self::F)(self.0) } fn n(&self) -> usize { (Self::N)() } fn c(&self) -> T { let v = [Self::C, Self::C]; (v[1])(self.0).0 } }
trait U { const P: *const u8; const R: &'static u32; const Q: fn() -> u32; }
fn q() -> u32 { 77 }
impl U for A { const P: *const u8 = 5 as *const u8; const R: &'static u32 = &44; const Q: fn() -> u32 = q; }
fn u<X: U>() -> u32 { *X::R + X::P as usize as u32 + (X::Q)() }
fn main() { p(f::<A>() as isize); p(f::<B>() as isize); p(g::<A>() as isize); p(g::<B>() as isize); let s = S(5u8); p(s.m() as isize); p(s.n() as isize); p(S(7i64).n() as isize); p(s.c() as isize); p(u::<A>() as isize); p(w(S(1u16)) as isize); }
