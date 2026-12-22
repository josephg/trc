// A name with a public and a private meaning: imports and globs take the one that is visible.
#![allow(non_snake_case)]
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    pub struct S(i64);
    impl S { pub fn new() -> S { S(5) } pub fn get(&self) -> i64 { self.0 } }
    struct T { v: i64 }
    pub fn T() -> i64 { let t = T { v: 6 }; t.v }
    pub mod m { pub fn n() -> i64 { 7 } }
    fn m() -> i64 { 8 }
    pub fn call() -> i64 { m() }
    pub use self::own::X;
    mod own { pub struct X { pub v: i64 } #[allow(dead_code)] fn X() -> i64 { 0 } }
}
mod g { pub use crate::a::*; }
mod h { pub use crate::a::{S, T, m}; }
fn S() -> i64 { 9 }
use a::S as Q;
mod user { use crate::a::S; fn S() -> i64 { 10 } pub fn both() -> i64 { S() + S::new().get() } }
fn main() { let s: Q = Q::new(); p(s.get()); p(a::T()); p(g::T()); p(h::T()); p(a::m::n()); p(g::m::n() + h::m::n()); p(a::call()); p(S()); p(user::both()); p(a::X { v: 11 }.v); let _: h::S = g::S::new(); }
