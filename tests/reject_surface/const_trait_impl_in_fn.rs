#![feature(const_trait_impl, const_ops)]
const trait T { fn f(&self); } struct S; impl T for S { fn f(&self) {} } const fn g() { S.f() } fn main() { g() }
