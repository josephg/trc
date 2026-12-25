// A crate that is never named, with an impl that makes a type open, is not there, but one is that is named only in a module that a macro makes.
//@ base.rs:
pub trait T<X> { fn n(&self) -> i64; }
impl T<u8> for u8 { fn n(&self) -> i64 { *self as i64 } }
pub fn t<X>(x: u8) -> i64 where u8: T<X> { x.n() }
//@ unnamed.rs: base
pub struct L;
impl base::T<L> for u8 { fn n(&self) -> i64 { 0 } }
//@ used.rs:
pub fn f() -> i64 { 5 }
//@ made/inner.rs
pub fn g() -> i64 { used::f() }
//@ main.rs: base unnamed used io
macro_rules! made { () => { #[path = "made/inner.rs"] mod inner; } }
made!();
fn main() { io::n(base::t(1)); io::n(inner::g()); }
//@ expected
1
5
