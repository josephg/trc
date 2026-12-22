#![feature(impl_restriction, final_associated_functions)]
trait T { final fn f(&self) {} } impl T for u8 { fn f(&self) {} } fn main() {}
