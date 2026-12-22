// Items of impls, traits and `extern` blocks.
extern "C" { fn putchar(c: i32) -> i32; #[cfg(off)] fn missing(x: Nope, ...); #[cfg(off)] static X: u8; #[cfg(not(off))] fn abs(x: i32) -> i32; }
fn p(n: i64) { if n >= 10 { p(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
trait T { #[cfg(off)] type A: Missing; #[cfg(not(off))] type A; #[cfg(off)] const K: Nope = 1; const K: i64 = 2; #[cfg(off)] fn f(); #[cfg(off)] fn d(&self) -> i64 { 1 } #[cfg(not(off))] fn d(&self) -> i64 { 3 } fn e(&self) -> i64; }
struct S;
impl T for S { #[cfg(off)] type A = Nope; #[cfg(not(off))] type A = u16; #[cfg(off)] const K: i64 = 9; #[cfg(off)] fn d(&self) -> i64 { 9 } #[cfg(off)] fn e(&self) -> i64 { 9 } #[cfg(all())] fn e(&self) -> i64 { 4 } #[cfg(off)] m!(); }
#[cfg(off)] impl T for S {}
impl S { #[cfg(off)] pub fn g(&self) -> i64 { 9 } #[cfg(not(off))] pub fn g(&self) -> i64 { 5 } #[cfg(off)] const Q: i64 = 9; #[cfg(not(off))] const Q: i64 = 6; #[cfg(off)] fn e(&self) -> i64 { 9 } }
fn main() { p(S.d()); p(S.e()); p(S::K); p(S.g()); p(S::Q); p(core::mem::size_of::<<S as T>::A>() as i64); unsafe { p(abs(-7) as i64); } }
