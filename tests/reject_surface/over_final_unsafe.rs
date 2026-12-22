#![feature(impl_restriction, final_associated_functions)]
trait T { final unsafe extern "C" fn f<X>(&self) {} } impl T for u8 { unsafe extern "C" fn f<X>(&self) {} } fn main() {}
