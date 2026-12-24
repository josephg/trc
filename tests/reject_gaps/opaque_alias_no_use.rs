#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A = impl Copy; #[define_opaque(A)] fn f() -> u8 { 1 } fn main() { f(); }
