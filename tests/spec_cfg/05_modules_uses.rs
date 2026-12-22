// Modules and imports: which one a name means goes by cfg, also through globs.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[cfg(off)] mod a { pub fn f() -> i64 { nothing } fn f() {} }
#[cfg(not(off))] mod a { pub fn f() -> i64 { 1 } #[cfg(off)] pub fn g() -> i64 { 0 } #[cfg(off)] pub use super::nope::*; }
mod b { pub fn f() -> i64 { 2 } pub fn g() -> i64 { 3 } }
mod c { pub mod d { pub fn h() -> i64 { 4 } } pub mod e { pub fn h() -> i64 { 5 } } }
#[cfg(off)] use b::f;
#[cfg(not(off))] use a::f;
use b::*;
#[cfg(off)] use c::e::h; #[cfg_attr(off, cfg(on))] use c::d::h;
#[cfg(all())] #[cfg(any())] use c::e as d;
#[cfg(all())] #[cfg(all())] use c::e as d;
fn main() { p(f()); p(g()); p(h()); p(d::h()); }
