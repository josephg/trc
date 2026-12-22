// Ten levels down, everything private above is visible; siblings of ancestors through their parents.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a { fn x() -> i64 { 1 } struct S { v: i64 }
mod b { fn x() -> i64 { super::x() * 2 } impl super::S { fn b(&self) -> i64 { self.v } }
mod c { fn x() -> i64 { super::x() * 2 }
mod d { fn x() -> i64 { super::x() * 2 }
mod e { fn x() -> i64 { super::x() * 2 }
pub(in crate::a) fn go() -> i64 { let s = super::super::super::super::S { v: 3 }; s.v + s.b() + x() + super::x() + super::super::x() + super::super::super::x() + super::super::super::super::x() } }
pub(in crate::a) fn go() -> i64 { e::go() } } pub(in crate::a) use self::d::go; } pub(super) use c::go; }
pub fn go() -> i64 { b::go() } }
fn main() { p(a::go()); }
