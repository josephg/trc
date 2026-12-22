// Globs bring only what is visible: a private name does not clash, hide or shadow.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a { fn f() -> i64 { 1 } pub fn g() -> i64 { f() + 1 } struct T; pub struct U { pub v: i64 } const C: i64 = 1; pub(self) fn h() -> i64 { 1 } pub fn i() -> i64 { h() + C + { let _t = T; 0 } } }
mod b { pub fn f() -> i64 { 10 } fn g() -> i64 { 20 } pub struct T { pub v: i64 } struct U; pub const C: i64 = 30; pub(super) fn h() -> i64 { g() + { let _u = U; 0 } } }
use a::*;
use b::*;
mod c {
    pub use super::a::*;
    pub use super::b::*;
    pub mod d { use super::*; pub fn all() -> i64 { f() + g() + C } }
}
fn main() { p(f()); p(g()); p(T { v: 3 }.v); p(U { v: 4 }.v); p(C); p(h()); p(i()); p(c::d::all()); p(c::f()); }
