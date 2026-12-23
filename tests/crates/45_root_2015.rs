// In edition 2015 the root has `core`, or `std`, as a name like others.
//@ a.rs: ; --edition 2015
#![no_std]
mod m { pub mod n { use super::super::{core, k}; pub fn f() -> i64 { (core::mem::size_of::<u16>() + k()) as i64 } } }
fn k() -> usize { 1 }
pub fn g() -> i64 { m::n::f() }
//@ b.rs: ; --edition 2015
mod core { pub fn f() -> i64 { 7 } }
pub fn g() -> i64 { self::core::f() }
//@ main.rs: a b io ; --edition 2021
fn main() { io::n(a::g()); io::n(b::g()); }
//@ expected
3
7
