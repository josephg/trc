#![feature(decl_macro, rustc_attrs, impl_restriction, final_associated_functions, register_tool)]
#![register_tool(lint)]
#[lint::whatever(x)]
#[rustc_nounwind]
#[diagnostic::opaque]
fn a() -> i32 { 1 }
mod m {
    pub impl(crate) trait T { fn f(&self) -> i32 { 1 } final fn g(&self) -> i32 { self.f() + 1 } }
    pub impl(self) unsafe trait U { }
    impl(in crate::m) trait V { }
    impl T for i32 { fn f(&self) -> i32 { 5 } }
    unsafe impl U for i32 {}
    fn hidden() -> i32 { 1 }
    #[rustc_macro_transparency = "semiopaque"]
    pub macro s() { here() }
    pub macro o() { V2 }
    pub struct V2;
}
use m::T;
fn here() -> i32 { 9 }
unsafe extern "C" { safe fn abs(x: i32) -> i32; }
fn main() { assert!(a() + 2.g() == 7 && m::s!() == 9 && abs(-3) == 3); let _x = m::o!(); }
