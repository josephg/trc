//@ a.rs
// Macros of another crate that make items in bodies; bodies with such items that are read in another crate.
#[macro_export] macro_rules! mk { ($n:ident, $v:expr) => { struct $n; impl $n { fn v(&self) -> i32 { $v } } } }
#[macro_export] macro_rules! wrap { ($n:ident) => { $crate::mk!($n, 4); } }
macro_rules! fs { ($n:ident) => { fn $n() -> i32 { 3 } } }
pub fn gen<T>(_: T) -> i32 { fs!(q); wrap!(U); q() + U.v() }
#[inline] pub fn inl() -> i32 { mk!(U, 2); U.v() }
//@ main.rs: a
use a::mk; use a::wrap as wr;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: i32) { unsafe { putchar(c + 48); } }
fn x() -> i32 { mk!(A, 5); A.v() }
fn y() -> i32 { a::mk!(A, 6); A.v() }
fn z() -> i32 { a::wrap!(A); A.v() }
use a::mk as mm; fn w() -> i32 { mm!(A, 2); A.v() }
fn main() { p(x()); p(y()); p(z()); p(a::gen(1)); p(a::inl()); p(w()); unsafe { putchar(10); } }
//@ expected
564722
