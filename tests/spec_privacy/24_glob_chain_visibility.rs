// Globs of globs: each step keeps the visibility of the name, and names that end up less visible than another drop out.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a { pub mod x { pub(in crate::a) fn f() -> i64 { 1 } pub fn g() -> i64 { 2 } pub(crate) fn h() -> i64 { 3 } } pub mod y { pub use super::x::*; pub fn f() -> i64 { 4 } } pub mod z { pub use super::x::*; pub fn all() -> i64 { f() + g() + h() } } pub fn f_of_z() -> i64 { z::f() } }
mod other { pub fn f() -> i64 { 50 } }
mod m { pub use crate::a::z::*; pub use crate::other::*; pub fn go() -> i64 { f() + h() } }
use a::y::*;
fn main() { p(f()); p(g()); p(h()); p(a::z::all()); p(a::f_of_z()); p(m::go()); p(m::f()); }
