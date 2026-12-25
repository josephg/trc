// `use a::m as _;` of macros, which gives them no name.
extern "C" { fn putchar(c: i32) -> i32; }
#[macro_use]
mod m {
    macro_rules! a { () => { 65 } }
    macro_rules! b { () => { 66 } }
    pub(crate) use {a, b};
    pub fn f() -> i32 { 10 }
    pub trait T { fn c(&self) -> i32 { 67 } }
    pub trait U { fn d(&self) -> i32 { 68 } }
    impl T for u8 {}
    impl U for u8 {}
}
#[allow(unused_imports)]
use m::{a as _, b as _, f as _};
use m::{T as _, U as _};
fn main() { for c in [m::a!(), b!(), 0u8.c(), 0u8.d(), m::f()] { unsafe { putchar(c); } } }
