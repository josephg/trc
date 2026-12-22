// Patterns and struct updates from outside: `..` covers private fields; updates need all fields visible.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    #[derive(Clone, Copy)] pub struct S { pub x: i64, y: i64, pub z: i64 }
    #[derive(Clone, Copy)] pub struct V { pub x: i64, pub(crate) y: i64 }
    pub struct T(pub i64, i64);
    pub fn s() -> S { S { x: 1, y: 2, z: 3 } }
    pub fn t() -> T { T(4, 5) }
    pub mod b { pub fn upd() -> i64 { let s = super::S { x: 10, ..super::s() }; s.x + s.y + s.z } }
    impl T { pub fn sum(&self) -> i64 { self.0 + self.1 } }
}
fn main() {
    let a::S { x, .. } = a::s(); p(x);
    let a::S { z: ref q, x: _, .. } = a::s(); p(*q);
    match a::s() { a::S { x: 1, z, .. } => p(z), a::S { .. } => p(0) }
    if let a::S { x: 2, .. } = a::s() { p(0) } else { p(6) }
    let a::T { 0: v, .. } = a::t(); p(v); p(a::t().sum());
    let w = a::V { x: 7, ..a::V { x: 0, y: 8 } }; p(w.x * 10 + w.y); p(a::b::upd());
}
