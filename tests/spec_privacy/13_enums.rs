// Variants and their fields are as visible as the enum.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    pub enum E { A, B(i64), C { x: i64, y: i64 } }
    enum Inner { X(i64), Y }
    pub fn inner(n: i64) -> i64 { let i = if n > 0 { Inner::X(n) } else { Inner::Y }; match i { Inner::X(k) => k, Inner::Y => -1 } }
    pub(super) enum F { G = 40, H }
    pub mod v { pub use super::E::*; }
}
use a::E::{self, *};
fn val(e: &E) -> i64 { match e { A => 1, B(n) => *n, C { x, y } => *x * *y } }
fn main() { p(val(&a::E::A)); p(val(&B(2))); p(val(&E::C { x: 3, y: 4 })); p(a::inner(5)); p(a::inner(0)); p(a::F::G as i64 + a::F::H as i64); p(val(&a::v::C { y: 5, x: 5 })); }
