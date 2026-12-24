// A name of the module hides a trait that comes from a glob, but not one that comes as `_` or under another name.
mod a { pub trait T { fn f(&self) -> u8 { 1 } } impl T for u8 {} }
mod b { pub use crate::a::T as _; }
mod c { pub use crate::a::T as U; }
mod d { use crate::b::*; #[allow(dead_code)] struct T; pub fn f() -> u8 { 5u8.f() } }
mod e { use crate::c::*; #[allow(dead_code)] struct T; pub fn f() -> u8 { 5u8.f() } }
mod f { use crate::a::*; pub fn f() -> u8 { #[allow(dead_code)] fn t<T>(_: T) {} { use crate::a::T; 5u8.f() } } }
mod g { use crate::a::*; #[allow(dead_code)] struct V; pub fn f() -> u8 { struct T; let _ = T; 5u8.f() } }
fn main() { println!("{} {} {} {}", d::f(), e::f(), f::f(), g::f()); }
