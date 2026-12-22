// Constructors of tuple structs: as visible as the least visible field, for calls, patterns and as fn values.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    pub struct P(i64, pub i64);
    pub struct Q(pub i64, pub(crate) i64);
    pub struct U;
    pub struct E();
    impl P { pub fn new(x: i64) -> P { P(x, x + 1) } pub fn first(&self) -> i64 { let P(a, _) = self; *a } }
    pub mod b { use super::P; pub fn sw(s: P) -> P { let P(a, b) = s; P(b, a) } pub fn ap() -> i64 { super::super::apply(|x| P(x, 0), 5).0 } }
}
fn apply<R, F: Fn(i64) -> R>(f: F, x: i64) -> R { f(x) }
fn main() {
    let s = a::b::sw(a::P::new(1)); p(s.1); p(s.first()); p(a::b::ap());
    let a::Q(x, y) = a::Q(3, 4); p(x * 10 + y);
    let f = a::Q; p(f(1, 2).0);
    match a::U { a::U => p(6) } match a::E() { a::E() => p(7) }
    let q = a::Q { 0: 8, 1: 9 }; let a::Q { 1: z, .. } = q; p(z);
}
