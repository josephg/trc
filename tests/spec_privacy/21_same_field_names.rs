// Private and public fields of one name in different types; a private field and a public method of one name.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a { pub struct S { v: i64, n: i64 } impl S { pub fn v(&self) -> i64 { self.v } pub fn n(&self) -> fn(i64) -> i64 { inc } pub fn new() -> S { S { v: 1, n: 2 } } pub fn both(&self) -> i64 { self.n() (self.n) } } fn inc(x: i64) -> i64 { x + 1 } }
mod b { pub struct S { pub v: i64, pub s: super::a::S } }
fn main() { let t = b::S { v: 5, s: a::S::new() }; p(t.v); p(t.s.v()); p(t.s.n()(8)); p(t.s.both()); }
