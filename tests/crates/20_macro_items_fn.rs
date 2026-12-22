//@ a.rs
// Items of macros that are defined in fns, with names from outside; in two crates.
pub fn far() -> i32 { 6 }
#[macro_export] macro_rules! dr { ($n:ident) => { struct $n(i32); impl Drop for $n { fn drop(&mut self) { $crate::show(self.0 + $crate::far()); } } } }
extern "C" { fn putchar(c: i32) -> i32; }
pub fn show(c: i32) { unsafe { putchar(c + 48); } }
pub fn gen<T: Copy>(t: T, f: fn(T) -> i32) -> i32 { let k = 1; macro_rules! loc { ($m:ident) => { struct $m<U>(U); impl<U: Copy> $m<U> { fn g(&self, f: fn(U) -> i32) -> i32 { let k = 2; f(self.0) + k + far() } } dr!(Own); let _o = Own(k); } } loc!(A); A(t).g(f) + k }
#[inline] pub fn inl() -> i32 { macro_rules! loc { () => { fn h() -> i32 { far() } } } loc!(); h() }
//@ main.rs: a
use a::dr as mk;
fn main() { let c = 1; mk!(A); let _a = A(c); { macro_rules! w { ($n:ident) => { a::dr!($n); impl $n { fn v(&self) -> i32 { let c = 0; self.0 + c + a::far() } } } } w!(B); let b = B(2); a::show(b.v()); } a::show(a::gen(0i32, |x| x)); a::show(a::inl()); a::show(10 - 48); }
//@ expected
88796
7