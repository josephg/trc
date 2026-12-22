#![feature(const_trait_impl, const_ops)]
fn g() {} const trait T { fn f() { g() } } fn main() {}
