#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] trait T {} type A = impl Sized; #[define_opaque(A)] fn f() -> A { 1u8 } impl T for (A, A) {} impl T for (u8, i32) {} fn main() { f(); }
