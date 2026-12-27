// options: -A unused_imports
// What a `pub use` gives to other crates, and what it does not; rustc 1.101 names the same.
mod a { pub struct X; pub struct Y; pub fn low() {} pub mod in_a { pub fn deep() {} } }
pub mod b { pub struct Z; pub fn low_b() {} }
pub mod c { pub fn low_c() {} pub mod d { pub fn low_d() {} } }
mod e { pub mod f { pub fn low_f() {} } pub fn low_e() {} }
mod h { pub struct V { pub w: W } pub struct W; pub struct U; impl W { pub fn m(&self) {} } impl U { pub fn n(&self) {} } }
mod i { pub enum J { K, L } }
mod o { pub fn all() {} }
pub use a::X; pub use b::{self as bee, Z}; pub use c::d::low_d; pub use e::f; pub use h::V; pub use i::J::{self, K}; pub use o::*;
mod p { pub mod r { pub fn in_r() {} pub struct T; } } pub use p::r::{self as rr, T};
mod x { pub use self::y::{give, Kept}; pub mod y { pub fn give() {} pub struct Kept; pub struct Lost; } pub mod z { pub use super::y::Lost; } pub use self::z::*; pub fn used() { give() } }
pub use x::{used, Kept};
mod u { pub use self::v::*; mod v { pub fn in_v() {} pub fn not_v() {} } } pub fn w() { u::in_v() }
