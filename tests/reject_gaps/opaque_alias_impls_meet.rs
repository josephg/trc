#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A = impl Sized; #[define_opaque(A)] fn f() -> A { 1u8 } trait T {} impl T for A {} impl T for u8 {} fn main() { f(); }
