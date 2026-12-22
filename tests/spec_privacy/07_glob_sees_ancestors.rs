// `use super::*` brings the private items and private imports of an ancestor.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn f() -> i64 { 1 }
struct S { v: i64 }
mod util { pub fn u() -> i64 { 2 } pub fn w() -> i64 { 3 } }
use util::u;
use util::w as renamed;
mod t {
    use super::*;
    fn own() -> i64 { 100 }
    pub fn all() -> i64 { f() + u() * 10 + renamed() * 100 + S { v: 1000 }.v + own() }
    pub mod tt { use super::*; pub fn all() -> i64 { f() + u() + own() + util::w() } }
}
mod c { pub use super::*; }
mod d { pub fn g() -> i64 { crate::c::f() + super::c::u() } }
fn main() { p(t::all()); p(t::tt::all()); p(d::g()); p(c::f()); }
