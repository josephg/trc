// Every kind of item, off with something that has no meaning but parses, and on.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[cfg(off)] fn f<T: Missing>(x: T) -> <T as Missing>::Out where T: Other<'static> { x.y::<Z>()? }
#[cfg(not(off))] fn f() -> i64 { 1 }
#[cfg(off)] pub(crate) async unsafe extern "C" fn g(self: Q, _: impl A + B, _: ...) {}
#[cfg(off)] struct S<const N: usize>([u8; N]);
#[cfg(not(off))] struct S { v: i64 }
#[cfg(off)] pub enum E { A(Missing) = 1, B { x: Y } }
#[cfg(not(off))] enum E { A }
#[cfg(off)] union U { a: u8, b: f32 }
#[cfg(off)] pub unsafe auto trait T {}
#[cfg(not(off))] trait T { fn t(&self) -> i64; }
#[cfg(off)] impl<'a, X: ?Sized> !T for &'a X where X: 'a {}
#[cfg(not(off))] impl T for S { fn t(&self) -> i64 { self.v } }
#[cfg(off)] type A<X = u8> = dyn Fn(X) -> [u8; 3];
#[cfg(not(off))] type A = i64;
#[cfg(off)] const K: f64 = 1.5e3;
#[cfg(not(off))] const K: A = 3;
#[cfg(off)] const _: () = { struct Q; };
#[cfg(off)] static mut Z: &[&dyn X] = &[];
#[cfg(not(off))] static Z: i64 = 4;
#[cfg(off)] extern crate nothing as n;
#[cfg(off)] extern "system" { static X: u8; type Y; fn z(_: ...); }
#[cfg(off)] use nothing::{self, a::{b as c, *}};
#[cfg(off)] macro_rules! m { () => { 0 } }
#[cfg(not(off))] macro_rules! m { () => { 5 } }
#[cfg(off)] m! { any tokens <- $ here }
#[cfg(off)] m!();
#[cfg(off)] macro mm($x:expr) { $x }
fn main() { p(f()); p(S { v: 2 }.t()); p(K); p(Z); p(m!()); match E::A { E::A => p(6) } }
