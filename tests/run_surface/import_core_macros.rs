// Macros of the library that the compiler has built in are imported like others, under another name, too.
#![allow(unused_imports)]
use std::{assert_eq as same, concat, stringify, cfg, line, panic};
mod m { pub use std::matches as q; pub mod n { pub use core::assert; } }
mod glob { use super::m::*; pub fn f() -> bool { q!(Some(1), Some(1..3)) && !m2::g() } mod m2 { use super::super::m::q as r; pub fn g() -> bool { r!(1, 2) } } }
fn main() {
    m::n::assert!(glob::f() && m::q!(3, 1 | 3));
    same!(concat!("a", 1), "a1"); same!(stringify!(a), "a"); same!(cfg!(any()), false);
    if line!() == 0 { panic!("no line"); }
}
