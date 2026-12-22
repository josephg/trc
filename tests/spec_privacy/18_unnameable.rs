// Types that cannot be named from outside, since their module is private, may still be used through what is public in them.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    mod sealed { pub struct S { pub v: i64, w: i64 } impl S { pub fn sum(&self) -> i64 { self.v + self.w } pub(in crate::a) fn new() -> S { S { v: 1, w: 2 } } } pub trait Seal { fn s(&self) -> i64 { 50 } } }
    pub fn make() -> sealed::S { sealed::S::new() }
    pub trait Open: sealed::Seal { fn o(&self) -> i64 { self.s() + 1 } }
    impl sealed::Seal for i64 {}
    impl Open for i64 {}
    pub type Alias = sealed::S;
}
use a::Open;
fn main() { let s = a::make(); p(s.v); p(s.sum()); p(3i64.o()); let t: a::Alias = a::make(); let a::Alias { v, .. } = t; p(v); }
