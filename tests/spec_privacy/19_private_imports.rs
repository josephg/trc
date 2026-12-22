// A plain `use` is private to its module and those below; siblings may hold the same names.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod src { pub fn f() -> i64 { 1 } pub fn g() -> i64 { 2 } }
mod a { use crate::src::f; pub fn go() -> i64 { f() + b::go() } mod b { use super::f; pub fn go() -> i64 { f() * 10 + super::f() * 100 + super::super::a::f() * 1000 } } }
mod c { use crate::src::g as f; pub fn go() -> i64 { f() } pub(super) use crate::src::g; }
use src::*;
fn main() { p(a::go()); p(c::go()); p(c::g()); p(f() + g()); }
