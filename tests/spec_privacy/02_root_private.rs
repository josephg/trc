// What is private in the root is visible in the whole crate.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
struct S { x: i64 }
impl S { fn get(&self) -> i64 { self.x } const K: i64 = 4; }
struct T(i64, i64);
enum E { A { v: i64 }, B }
fn f() -> i64 { 1 }
const C: i64 = 2;
static D: i64 = 3;
trait Tr { fn tr(&self) -> i64; }
type Al = S;
mod hidden { pub fn g() -> i64 { 9 } pub mod h { pub(super) fn i() -> i64 { 10 } } pub fn i() -> i64 { h::i() } }
mod a { pub mod b { pub mod c {
    use crate::{Tr, E, hidden::g};
    impl Tr for crate::T { fn tr(&self) -> i64 { self.0 * 10 + self.1 } }
    pub fn all() {
        crate::p(crate::f()); crate::p(crate::C); crate::p(super::super::super::D);
        let s = crate::S { x: 5 }; crate::p(s.x); crate::p(s.get()); crate::p(crate::Al::K); crate::p(crate::T(6, 7).tr());
        let e = E::A { v: 8 }; crate::p(match e { E::A { v } => v, E::B => 0 }); crate::p(g()); crate::p(crate::hidden::i());
    }
} } }
fn main() { a::b::c::all(); }
