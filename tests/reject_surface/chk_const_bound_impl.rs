#![feature(const_trait_impl)]
const trait T { fn f(); } struct A; impl T for A { fn f() {} } const fn g<X: [const] T>() { X::f() } const _: () = g::<A>(); fn main() {}
