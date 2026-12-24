//@ a.rs
#[macro_export] macro_rules! items { ($($i:item)*) => { $($i)* } }
#[macro_export] macro_rules! two { () => { 2 } }
#[macro_export] macro_rules! own { () => { 100 } }
pub mod inner { #[macro_export] macro_rules! three { () => { 3 } } }
//@ b.rs: a
pub use a::*;
//@ c.rs: a b
// Its own macro counts, not that of the glob.
pub use b::*;
#[macro_export] macro_rules! own { () => { 1 } }
//@ main.rs: c
// `#[macro_use]` takes macros that the crate hands on by `pub use m::*` too. Found by cratefuzz.
#[macro_use] extern crate c;
mod x { items! { pub fn f() -> i32 { two!() + three!() * 10 + own!() } } }
fn main() { println!("{}", x::f()); }
//@ expected
33
