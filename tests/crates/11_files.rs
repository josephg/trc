//@ a/lib.rs: io ; --crate-name a
pub mod x;
mod y { pub mod z; pub fn y() -> i64 { z::z() + super::x::x() } }
pub use y::y;
#[path = "odd.rs"] pub mod w;
macro_rules! more { () => { pub mod late; } }
more!();
pub fn t<T>(_: T) -> i64 { x::inner::i() }
//@ a/x.rs
pub mod inner;
pub fn x() -> i64 { inner::i() + 1 }
//@ a/x/inner.rs
pub fn i() -> i64 { io::s("i"); 100 }
//@ a/y/z.rs
pub fn z() -> i64 { line!() as i64 * 1000 }
//@ a/odd.rs
pub fn w() -> &'static str { concat!(file!(), " ", module_path!()) }
//@ a/late.rs
#[macro_export] macro_rules! l { () => { $crate::late::l() } }
pub fn l() -> i64 { 3 }
//@ main.rs: a io
fn main() { io::n(a::y()); io::s(a::w::w()); io::s("\n"); io::n(a::l!()); io::n(a::t(1)); }
//@ expected
i1101
a/odd.rs a::w
3
i100
