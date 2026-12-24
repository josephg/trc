#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A = u8; #[define_opaque(A)] fn f() -> A { 1 } fn main() { f(); }
