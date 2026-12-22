// Method lookup passes over inherent methods that are not visible: a trait's method of the same name, or a later step, is found.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
pub trait Tr { fn f(&self) -> i64; fn g(&self) -> i64 { 20 } }
mod a {
    pub struct S;
    impl S { fn f(&self) -> i64 { 1 } pub fn own(&self) -> i64 { self.f() * 10 + self.g() } fn g(&self) -> i64 { 3 } }
    impl crate::Tr for S { fn f(&self) -> i64 { 2 } }
    pub mod b { use crate::Tr; pub fn inside(s: &super::S) -> i64 { s.f() + Tr::f(s) * 100 } }
}
fn main() { let s = a::S; p(s.f()); p(s.g()); p(s.own()); p(a::b::inside(&s)); p((&s).f()); p(<a::S as Tr>::f(&s)); }
