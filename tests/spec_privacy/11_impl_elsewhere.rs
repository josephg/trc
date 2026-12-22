// A private method belongs to the module of its impl, not to that of its type.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod ty { pub struct S { pub v: i64 } }
mod one { use crate::ty::S; impl S { fn a(&self) -> i64 { self.v } pub fn b(&self) -> i64 { self.a() + Self::K } const K: i64 = 10; } pub mod below { pub fn c(s: &super::S) -> i64 { s.a() + crate::ty::S::K * 2 } } }
mod two { impl super::ty::S { fn d(&self) -> i64 { self.b() * 2 } pub(super) fn e(&self) -> i64 { self.d() + 1 } } }
fn main() { let s = ty::S { v: 1 }; p(s.b()); p(one::below::c(&s)); p(s.e()); }
