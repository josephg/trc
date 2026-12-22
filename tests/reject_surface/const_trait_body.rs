#![feature(const_trait_impl, const_ops)]
const trait T { fn f(); } fn g() {} struct S; const impl T for S { fn f() { g() } } fn main() {}
