// What a module imports for itself hides what its globs bring, also from those who import all of it; elements by macros with a path that are cut out.
pub mod e { pub type Result<T> = std::result::Result<T, ()>; pub fn who() -> u8 { 1 } }
pub use e::{Result, who};
pub mod m {
    use super::*; mod c { use super::*; use crate::{Result, who}; mod r { pub struct Result<A>(A); pub fn who() -> u8 { 2 } pub fn more() -> u8 { 3 } } pub use r::*; pub fn k() -> Result<u8> { Ok(who()) } }
    pub use c::*; pub fn f() -> Result<u8> { Ok(k()? + who() + more()) }
}
pub mod p { pub use std::{concat, stringify}; }
macro_rules! named { ($i:ident) => { pub fn $i() -> &'static str { crate::p::concat!("a", crate::p::stringify!($i), "b") } } }
named!(x);
macro_rules! kept { ([$e:expr] [$($d:tt)*]) => { $($d)* { $e } }; } pub(crate) use kept;
macro_rules! kept2 { ([$e:expr] [$($d:tt)*]) => { crate::kept! { [$e] [$($d)*] } }; } pub(crate) use kept2;
static mut S: u8 = 5; macro_rules! at { ($e:expr) => { |_: u8| &raw mut $e } }
fn main() {
    println!("{:?} {}", m::f(), x());
    let l: &[u8] = &[crate::kept!([1] []), crate::kept2!([2] [#[cfg(any())]]), self::kept2!([3] [#[cfg(all())]]), u8::MAX]; println!("{l:?}");
    println!("{}", unsafe { *at!(S)(0) });
}
