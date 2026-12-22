//@ base.rs
#[macro_export] macro_rules! inc { ($e:expr) => { $crate::plus($e, 1) } }
pub fn plus(a: i64, b: i64) -> i64 { a + b }
#[macro_export] macro_rules! make { ($n:ident, $v:expr) => { pub fn $n() -> i64 { $v } } }
//@ a.rs: base io
#[macro_use] extern crate base;
#[macro_export] macro_rules! twice { ($e:expr) => { $crate::hidden::sum(base2!($e), $crate::hidden::one($e)) }; }
#[macro_export] macro_rules! base2 { ($e:expr) => { $crate::inner::inc!($e) } }
pub mod inner { pub use base::inc; }
pub mod hidden { pub fn sum(a: i64, b: i64) -> i64 { a + b } pub fn one(a: i64) -> i64 { a } }
macro_rules! local { ($($t:tt)*) => { $($t)* } }
local! { pub fn from_local() -> i64 { inc!(10) } }
make!(made, 77);
#[macro_export] macro_rules! ty { () => { $crate::P } }
#[macro_export] macro_rules! pat { ($x:pat) => { $crate::P { x: $x, .. } } }
pub struct P { pub x: i64, pub y: i64 }
#[macro_export] macro_rules! define { ($n:ident) => { macro_rules! $n { ($e:expr) => { $crate::hidden::one($e) + 1000 } } } }
#[macro_export] macro_rules! where_am_i { () => { (module_path!(), line!(), file!()) } }
pub fn place() -> (&'static str, u32, &'static str) { (module_path!(), line!(), file!()) }
pub mod deep { pub fn place() -> (&'static str, u32, u32) { (module_path!(), line!(), column!()) } pub fn text() -> &'static str { stringify!(a + 0x10 :: < b >) } pub fn both() -> &'static str { concat!("x", 1, true, 'c') } }
#[macro_export] macro_rules! count { () => { 0 }; ($h:tt $($t:tt)*) => { 1 + $crate::count!($($t)*) } }
pub fn check(a: i64) { assert!(a == 3, "never"); assert_eq!(a, 3); debug_assert!(a > 0); }
#[macro_export] macro_rules! hyg { ($e:expr) => { { let x = 5; $e + x } } }
pub fn gen<T: Copy>(x: T) -> (T, i64) { (x, base2!(4) + count!(a b c)) }
//@ main.rs: a io
use a::{ty, pat, P};
a::define!(added);
mod m { pub fn f() -> (&'static str, u32, &'static str) { a::where_am_i!() } }
fn tell(x: (&str, u32, &str)) { io::s(x.0); io::s(" "); io::s(x.2); io::s(" "); io::n(x.1 as i64); }
#[macro_use(base2)] extern crate a as other;
fn main() {
    io::n(a::twice!(20)); io::n(a::from_local()); io::n(a::made());
    let p: ty!() = P { x: 3, y: 4 }; let pat!(q) = p; io::n(q);
    io::n(added!(1));
    tell(a::place()); tell(m::f());
    let d = a::deep::place(); io::s(d.0); io::s(" "); io::n(d.1 as i64); io::n(d.2 as i64);
    io::s(a::deep::text()); io::s("\n"); io::s(a::deep::both()); io::s("\n");
    io::n(a::count!(x y (z w) [])); a::check(3);
    let x = 1; io::n(a::hyg!(x * 100));
    io::n(a::gen('c').1);
}
//@ expected
41
11
77
3
1001
a a.rs 14
main::m main.rs 3
a::deep 15
87
a + 0x10 :: < b >
x1truec
4
105
8
