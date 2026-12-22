#![feature(const_trait_impl, const_ops)]
const trait T { fn f(); } struct S; impl T for S { fn f() {} } const X: () = S::f(); fn main() { X }
